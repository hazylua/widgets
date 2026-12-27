use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;

use super::Shared;
use crate::fade::Fade;
use crate::noise::{Noise, Sound};

const BLEND_SECONDS: f32 = 0.6;
const ONSET_SECONDS: f32 = 0.05;
const VOLUME_SECONDS: f32 = 0.03;

pub enum Change {
    Play { fade_seconds: f32 },
    Restart { fade_seconds: f32 },
    Pause { fade_seconds: f32 },
    Volume(f32),
    Sound(Sound),
}

pub struct Player {
    changes: Receiver<Change>,
    shared: Arc<Shared>,
    rate: f32,
    seed: u64,
    sound: Sound,
    noise: Noise,
    leaving: Option<Noise>,
    blend: f32,
    fade: Fade,
    onset: f32,
    volume: f32,
    wanted_volume: f32,
}

impl Player {
    pub fn new(
        sound: Sound,
        volume: f32,
        seed: u64,
        changes: Receiver<Change>,
        shared: Arc<Shared>,
    ) -> Self {
        let rate = cpal::SAMPLE_RATE_48K as f32;
        Self {
            changes,
            shared,
            rate,
            seed,
            sound,
            noise: Noise::new(sound, seed, rate),
            leaving: None,
            blend: 0.0,
            fade: Fade::silent(),
            onset: 0.0,
            volume,
            wanted_volume: volume,
        }
    }

    pub fn open_at(&mut self, rate: f32) {
        self.onset = 0.0;
        if rate != self.rate {
            self.fade.change_rate(self.rate, rate);
            self.rate = rate;
            self.leaving = None;
            self.noise = self.fresh_noise();
        }
    }

    fn fresh_noise(&mut self) -> Noise {
        self.seed = self.seed.wrapping_add(2);
        Noise::new(self.sound, self.seed, self.rate)
    }

    pub fn start_block(&mut self) {
        while let Ok(change) = self.changes.try_recv() {
            match change {
                Change::Play { fade_seconds } => self.fade.rise(fade_seconds, self.rate),
                Change::Restart { fade_seconds } => {
                    self.onset = 0.0;
                    self.fade.restart(fade_seconds, self.rate);
                }
                Change::Pause { fade_seconds } => self.fade.fall(fade_seconds, self.rate),
                Change::Volume(volume) => self.wanted_volume = volume,
                Change::Sound(sound) => {
                    self.sound = sound;
                    let fresh = self.fresh_noise();
                    self.leaving = Some(std::mem::replace(&mut self.noise, fresh));
                    self.blend = 0.0;
                }
            }
        }
    }

    pub fn next(&mut self) -> [f32; 2] {
        let mut sample = self.noise.next();
        if let Some(leaving) = &mut self.leaving {
            let old = leaving.next();
            let (rising, falling) = (self.blend * FRAC_PI_2).sin_cos();
            sample = [0, 1].map(|side| sample[side] * rising + old[side] * falling);
            self.blend += 1.0 / (BLEND_SECONDS * self.rate);
            if self.blend >= 1.0 {
                self.leaving = None;
            }
        }
        self.onset = (self.onset + 1.0 / (ONSET_SECONDS * self.rate)).min(1.0);
        let faded = self.fade.next() * self.onset;
        self.shared.tap.push((sample[0] + sample[1]) * FRAC_1_SQRT_2 * faded);
        self.volume += (self.wanted_volume - self.volume) / (VOLUME_SECONDS * self.rate);
        let gain = faded * self.volume * self.volume;
        sample.map(|side| (side * gain).clamp(-1.0, 1.0))
    }

    pub fn end_block(&self) {
        let left = self.fade.seconds_left_rising(self.rate);
        self.shared.seconds_left.store(left.to_bits(), Ordering::Relaxed);
        self.shared.is_silent.store(self.fade.is_silent(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests;
