mod control;
mod drive;
mod hums;
mod microphone;
mod path;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{io, thread};

use crate::playback::{Playback, Problem, TAPPED};
use crate::tap::Tap;
use control::{Control, Stage};
use microphone::Microphone;

pub use drive::{Drive, Voice};

const STOP_CHECK: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reduction {
    pub hertz: f32,
    pub decibels: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    Microphone(Problem),
    MicrophoneStopped(Problem),
    Speakers(Problem),
    NoHum,
    SpeakersNotHeard,
    SpeakersTooQuiet,
    NotQuieter,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Off,
    Finding,
    Measuring,
    Canceling(Vec<Reduction>),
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

pub struct Canceler {
    playback: Arc<Playback>,
    shared: Arc<Shared>,
}

impl Canceler {
    pub fn new(playback: Arc<Playback>) -> Self {
        Self { playback, shared: Shared::new(State::Off) }
    }

    pub fn start(&mut self) -> io::Result<()> {
        self.stop();
        self.shared = Shared::new(State::Finding);
        let (playback, shared) = (Arc::clone(&self.playback), Arc::clone(&self.shared));
        let work = move || {
            let failure = cancel(&playback, &shared).err();
            shared.set(failure.map_or(State::Off, State::Failed));
        };
        thread::Builder::new().name("cancel".to_owned()).spawn(work)?;
        Ok(())
    }

    pub fn stop(&mut self) {
        self.shared.is_stopped.store(true, Ordering::Relaxed);
        self.shared = Shared::new(State::Off);
    }

    pub fn state(&self) -> State {
        self.shared.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn is_on(&self) -> bool {
        !matches!(self.state(), State::Off | State::Failed(_))
    }

    pub fn sample_rate(&self) -> u32 {
        self.shared.rate.load(Ordering::Relaxed)
    }

    pub fn copy_latest(&self, into: &mut [f32]) {
        self.shared.tap.copy_latest(into);
    }
}

fn cancel(playback: &Playback, shared: &Shared) -> Result<(), Failure> {
    let (sender, heard) = mpsc::channel();
    let microphone = Microphone::open(sender).map_err(Failure::Microphone)?;
    shared.rate.store(microphone.rate, Ordering::Relaxed);
    let speakers = playback.hold_open();
    let mut control = Control::new(microphone.rate);
    let mut opened = None;
    let mut stage = None;
    while !shared.is_stopped.load(Ordering::Relaxed) {
        let block = match heard.recv_timeout(STOP_CHECK) {
            Ok(block) => block.map_err(Failure::MicrophoneStopped)?,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(Failure::MicrophoneStopped(Problem::NoDevice));
            }
        };
        for &sample in &block {
            shared.tap.push(sample);
        }
        if let Some(problem) = playback.problem() {
            return Err(Failure::Speakers(problem));
        }
        let Some(now) = playback.times_opened() else { continue };
        if opened.replace(now).is_some_and(|before| before != now) {
            control.start_over();
        }
        for &sample in &block {
            control.hear(sample)?;
        }
        if stage.replace(control.stage()) != Some(control.stage()) {
            speakers.hush(control.stage() != Stage::Canceling);
            if control.stage() == Stage::Measuring
                && let Some(drive) = control.drive()
            {
                speakers.play(Arc::clone(drive));
            }
        }
        shared.set(match control.stage() {
            Stage::Finding => State::Finding,
            Stage::Measuring => State::Measuring,
            Stage::Canceling => State::Canceling(control.reductions()),
        });
    }
    Ok(())
}
