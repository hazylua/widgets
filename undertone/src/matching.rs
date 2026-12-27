mod measure;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{io, thread};

use crate::microphone::Microphone;
use crate::noise::Profile;
use crate::playback::{Playback, Problem, TAPPED};
use crate::tap::Tap;

const SETTLE_SECONDS: f32 = 1.0;
const SECONDS: f32 = 10.0;
const STOP_CHECK: Duration = Duration::from_millis(200);

#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    Microphone(Problem),
    MicrophoneStopped(Problem),
    Silence,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Off,
    Listening { seconds_left: f32 },
    Matched(Profile),
    Failed(Failure),
}

struct Shared {
    state: Mutex<State>,
    tap: Tap,
    rate: AtomicU32,
    is_stopped: AtomicBool,
}

impl Shared {
    fn new(state: State) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(state),
            tap: Tap::new(TAPPED * 2),
            rate: AtomicU32::new(0),
            is_stopped: AtomicBool::new(false),
        })
    }

    fn set(&self, state: State) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }
}

pub struct Matcher {
    playback: Arc<Playback>,
    shared: Arc<Shared>,
}

impl Matcher {
    pub fn new(playback: Arc<Playback>) -> Self {
        Self { playback, shared: Shared::new(State::Off) }
    }

    pub fn start(&mut self, wake: impl Fn() + Send + 'static) -> io::Result<()> {
        self.stop();
        self.shared = Shared::new(State::Listening { seconds_left: SECONDS });
        let (playback, shared) = (Arc::clone(&self.playback), Arc::clone(&self.shared));
        let work = move || {
            shared.set(match listen(&playback, &shared) {
                Ok(Some(profile)) => State::Matched(profile),
                Ok(None) => State::Off,
                Err(failure) => State::Failed(failure),
            });
            wake();
        };
        thread::Builder::new().name("match".to_owned()).spawn(work)?;
        Ok(())
    }

    pub fn stop(&mut self) {
        self.shared.is_stopped.store(true, Ordering::Relaxed);
        self.shared = Shared::new(State::Off);
    }

    pub fn state(&self) -> State {
        self.shared.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn is_listening(&self) -> bool {
        matches!(self.state(), State::Listening { .. })
    }

    pub fn take_match(&mut self) -> Option<Profile> {
        let State::Matched(profile) = self.state() else { return None };
        self.stop();
        Some(profile)
    }

    pub fn sample_rate(&self) -> u32 {
        self.shared.rate.load(Ordering::Relaxed)
    }

    pub fn copy_latest(&self, into: &mut [f32]) {
        self.shared.tap.copy_latest(into);
    }
}

fn listen(playback: &Playback, shared: &Shared) -> Result<Option<Profile>, Failure> {
    let _hush = playback.hush();
    let (sender, incoming) = mpsc::channel();
    let microphone = Microphone::open(sender).map_err(Failure::Microphone)?;
    shared.rate.store(microphone.rate, Ordering::Relaxed);
    let rate = microphone.rate as f32;
    let settled = (SETTLE_SECONDS * rate) as usize;
    let wanted = settled + (SECONDS * rate) as usize;
    let mut heard = Vec::with_capacity(wanted);
    while heard.len() < wanted {
        if shared.is_stopped.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let block = match incoming.recv_timeout(STOP_CHECK) {
            Ok(block) => block.map_err(Failure::MicrophoneStopped)?,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(Failure::MicrophoneStopped(Problem::NoDevice));
            }
        };
        for &sample in &block {
            shared.tap.push(sample);
        }
        heard.extend(block);
        let seconds_left = (wanted.saturating_sub(heard.len()) as f32 / rate).min(SECONDS);
        shared.set(State::Listening { seconds_left });
    }
    measure::measure(&heard[settled..], f64::from(rate)).map(Some).ok_or(Failure::Silence)
}
