mod device;
mod player;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use std::{io, thread};

use crate::noise::Sound;
use crate::tap::Tap;
use player::{Change, Player};

pub const TAPPED: usize = 8192;

const RETRY: Duration = Duration::from_secs(2);
const UNTIL_FADED: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NoDevice,
    Refused(String),
}

struct Shared {
    tap: Tap,
    rate: AtomicU32,
    seconds_left: AtomicU32,
    is_silent: AtomicBool,
    is_open: AtomicBool,
    problem: Mutex<Option<Problem>>,
}

enum Order {
    Play,
    Pause,
    Lost(u64),
}

pub struct Playback {
    shared: Arc<Shared>,
    changes: Sender<Change>,
    orders: Sender<Order>,
}

impl Playback {
    pub fn start(sound: Sound, volume: f32, seed: u64) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            tap: Tap::new(TAPPED * 2),
            rate: AtomicU32::new(0),
            seconds_left: AtomicU32::new(0),
            is_silent: AtomicBool::new(true),
            is_open: AtomicBool::new(false),
            problem: Mutex::new(None),
        });
        let (changes, incoming) = mpsc::channel();
        let player = Player::new(sound, volume, seed, incoming, Arc::clone(&shared));
        let (orders, received) = mpsc::channel();
        let keeper = Keeper {
            player: Arc::new(Mutex::new(player)),
            shared: Arc::clone(&shared),
            orders: orders.clone(),
        };
        thread::Builder::new().name("playback".to_owned()).spawn(move || keeper.run(&received))?;
        Ok(Self { shared, changes, orders })
    }

    pub fn play(&self, fade_seconds: f32) {
        self.send(Change::Play { fade_seconds }, Some(Order::Play));
    }

    pub fn restart(&self, fade_seconds: f32) {
        self.send(Change::Restart { fade_seconds }, Some(Order::Play));
    }

    pub fn pause(&self, fade_seconds: f32) {
        self.send(Change::Pause { fade_seconds }, Some(Order::Pause));
    }

    pub fn set_volume(&self, volume: f32) {
        self.send(Change::Volume(volume), None);
    }

    pub fn set_sound(&self, sound: Sound) {
        self.send(Change::Sound(sound), None);
    }

    fn send(&self, change: Change, order: Option<Order>) {
        self.changes.send(change).expect("the keeper holds the player until this is dropped");
        if let Some(order) = order {
            self.orders.send(order).expect("the keeper runs until this is dropped");
        }
    }

    pub fn is_sounding(&self) -> bool {
        self.shared.is_open.load(Ordering::Relaxed)
            && !self.shared.is_silent.load(Ordering::Relaxed)
    }

    pub fn seconds_left_rising(&self) -> f32 {
        f32::from_bits(self.shared.seconds_left.load(Ordering::Relaxed))
    }

    pub fn sample_rate(&self) -> u32 {
        self.shared.rate.load(Ordering::Relaxed)
    }

    pub fn copy_latest(&self, into: &mut [f32]) {
        self.shared.tap.copy_latest(into);
    }

    pub fn problem(&self) -> Option<Problem> {
        self.shared.problem.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

struct Keeper {
    player: Arc<Mutex<Player>>,
    shared: Arc<Shared>,
    orders: Sender<Order>,
}

impl Keeper {
    fn run(self, received: &mpsc::Receiver<Order>) {
        let mut is_wanted = false;
        let mut stream = None;
        let mut opened = 0;
        loop {
            let order = match (is_wanted, &stream) {
                (true, None) => received.recv_timeout(RETRY),
                (false, Some(_)) => received.recv_timeout(UNTIL_FADED),
                _ => received.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match order {
                Ok(Order::Play) => is_wanted = true,
                Ok(Order::Pause) => is_wanted = false,
                Ok(Order::Lost(lost)) if lost == opened => stream = None,
                Ok(Order::Lost(_)) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if !is_wanted && self.shared.is_silent.load(Ordering::Relaxed) {
                stream = None;
            }
            if is_wanted && stream.is_none() {
                opened += 1;
                let (orders, lost) = (self.orders.clone(), opened);
                let on_lost = move || {
                    let _keeper_ended = orders.send(Order::Lost(lost));
                };
                let result = device::open(&self.player, &self.shared, on_lost);
                let problem = result.as_ref().err().cloned();
                *self.shared.problem.lock().unwrap_or_else(PoisonError::into_inner) = problem;
                stream = result.ok();
            }
            self.shared.is_open.store(stream.is_some(), Ordering::Relaxed);
        }
    }
}
