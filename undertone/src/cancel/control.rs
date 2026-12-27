use std::f64::consts::TAU;
use std::sync::Arc;

use realfft::num_complex::Complex64;

use super::drive::{Drive, Oscillator, PILOT_OFFSETS};
use super::hums::{self, Hum};
use super::path::Path;
use super::{Failure, Reduction};
use crate::hearing::hann;

const SETTLE_SECONDS: f64 = 1.0;
const WINDOW_SECONDS: f64 = 2.0;
const STEP_SECONDS: f64 = 0.01;

const MEASURING_LEVEL: f64 = 0.02;
const PILOT_SHARE: f64 = 0.02;
const LEAST_ABOVE_FLOOR: f64 = 4.0;
const LOUDEST: f64 = 0.3;

const GAIN_PER_DELAY: f64 = 0.35;
const SHORTEST_DELAY: f64 = 0.08;
const TURN_GAIN: f64 = 0.4;
const FASTEST_TURN: f64 = TAU;
const TURN_FROM: f64 = 0.3;

const AVERAGE_SECONDS: f64 = 0.2;
const LEVEL_SECONDS: f64 = 0.5;
const LOUDER: f64 = 1.5;
const LOUDER_SECONDS: f64 = 0.4;
const USELESS: f64 = 0.9;
const USELESS_SECONDS: f64 = 8.0;
const GOOD_SECONDS: f64 = 30.0;
const MOST_TRIES: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Finding,
    Measuring,
    Canceling,
}

pub struct Control {
    rate: f64,
    stage: Stage,
    heard: Vec<f32>,
    clock: usize,
    drive: Option<Arc<Drive>>,
    tones: Vec<Tone>,
    tries: u32,
}

struct Tone {
    slot: usize,
    hum: Hum,
    floor: f64,
    carrier: Oscillator,
    pilots: [Oscillator; 4],
    pilot_level: f64,
    pilot_sums: [Complex64; 4],
    path: Option<Path>,
    wave: Complex64,
    turn: f64,
    pushed: Complex64,
    average: Complex64,
    power: f64,
    seconds_louder: f64,
    seconds_useless: f64,
}

impl Control {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: f64::from(rate),
            stage: Stage::Finding,
            heard: Vec::new(),
            clock: 0,
            drive: None,
            tones: Vec::new(),
            tries: 0,
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn drive(&self) -> Option<&Arc<Drive>> {
        self.drive.as_ref()
    }

    pub fn reductions(&self) -> Vec<Reduction> {
        let of = |tone: &Tone| {
            let left = (tone.power + tone.pilot_power()) / tone.hum.level.powi(2);
            Reduction { hertz: tone.hum.hertz as f32, decibels: (10.0 * left.log10()) as f32 }
        };
        self.tones.iter().map(of).collect()
    }

    pub fn start_over(&mut self) {
        if let Some(drive) = self.drive.take() {
            drive.silence();
        }
        self.tones.clear();
        self.heard.clear();
        self.clock = 0;
        self.stage = Stage::Finding;
    }

    pub fn hear(&mut self, sample: f32) -> Result<(), Failure> {
        match self.stage {
            Stage::Finding => self.find(sample),
            Stage::Measuring => self.measure(sample),
            Stage::Canceling => self.cancel(sample),
        }
    }

    fn samples(&self, seconds: f64) -> usize {
        (seconds * self.rate) as usize
    }

    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.clock = 0;
    }

    fn find(&mut self, sample: f32) -> Result<(), Failure> {
        self.clock += 1;
        if self.clock > self.samples(SETTLE_SECONDS) {
            self.heard.push(sample);
        }
        if self.heard.len() < self.samples(hums::SECONDS) {
            return Ok(());
        }
        let heard = std::mem::take(&mut self.heard);
        let hums = hums::find(&heard, self.rate);
        if hums.is_empty() {
            return Err(Failure::NoHum);
        }
        let quiet = &heard[heard.len() - self.samples(WINDOW_SECONDS)..];
        self.tones = hums
            .iter()
            .enumerate()
            .map(|(slot, &hum)| Tone::new(slot, hum, quiet, self.rate))
            .collect();
        let drive = Drive::silent(hums.iter().map(|hum| hum.hertz));
        for tone in &drive.tones {
            tone.set_pilot(MEASURING_LEVEL);
        }
        self.drive = Some(Arc::new(drive));
        self.enter(Stage::Measuring);
        Ok(())
    }

    fn measure(&mut self, sample: f32) -> Result<(), Failure> {
        self.clock += 1;
        let (start, window) = (self.samples(SETTLE_SECONDS), self.samples(WINDOW_SECONDS));
        let weight = if self.clock > start { hann(self.clock - start - 1, window) } else { 0.0 };
        for tone in &mut self.tones {
            tone.listen(sample, weight);
        }
        if self.clock < start + window {
            return Ok(());
        }
        let Some(drive) = self.drive.clone() else { return Ok(()) };
        let mut failure = Failure::SpeakersNotHeard;
        for mut tone in std::mem::take(&mut self.tones) {
            let slot = &drive.tones[tone.slot];
            match tone.start(window) {
                Ok(()) => {
                    slot.set_pilot(tone.pilot_level);
                    self.tones.push(tone);
                }
                Err(cause) => {
                    slot.set_pilot(0.0);
                    failure = cause;
                }
            }
        }
        if self.tones.is_empty() {
            return Err(failure);
        }
        self.enter(Stage::Canceling);
        Ok(())
    }

    fn cancel(&mut self, sample: f32) -> Result<(), Failure> {
        let window = self.samples(WINDOW_SECONDS);
        let place = self.clock % window;
        self.clock += 1;
        for tone in &mut self.tones {
            let error = tone.listen(sample, hann(place, window));
            tone.push_against(error, self.rate);
        }
        if place + 1 == window {
            for tone in &mut self.tones {
                tone.follow_path(window);
            }
        }
        let step = self.samples(STEP_SECONDS);
        if !self.clock.is_multiple_of(step) {
            return Ok(());
        }
        let seconds = step as f64 / self.rate;
        let Some(drive) = &self.drive else { return Ok(()) };
        for tone in &mut self.tones {
            tone.steer(seconds);
            drive.tones[tone.slot].set_wave(tone.wave);
        }
        if self.clock > self.samples(GOOD_SECONDS) {
            self.tries = 0;
        }
        if self.tones.iter().any(Tone::has_failed) {
            self.tries += 1;
            self.start_over();
            if self.tries == MOST_TRIES {
                return Err(Failure::NotQuieter);
            }
        }
        Ok(())
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.start_over();
    }
}

impl Tone {
    fn new(slot: usize, hum: Hum, quiet: &[f32], rate: f64) -> Self {
        let near = PILOT_OFFSETS.map(|offset| hum.hertz + offset);
        let floor = near.map(|hertz| hums::level_at(quiet, hertz, rate).norm_sqr());
        Self {
            slot,
            hum,
            floor: (floor.iter().sum::<f64>() / 4.0).sqrt(),
            carrier: Oscillator::new(hum.hertz, rate),
            pilots: near.map(|hertz| Oscillator::new(hertz, rate)),
            pilot_level: MEASURING_LEVEL,
            pilot_sums: [Complex64::ZERO; 4],
            path: None,
            wave: Complex64::ZERO,
            turn: 0.0,
            pushed: Complex64::ZERO,
            average: Complex64::ZERO,
            power: hum.level.powi(2),
            seconds_louder: 0.0,
            seconds_useless: 0.0,
        }
    }

    fn listen(&mut self, sample: f32, weight: f64) -> Complex64 {
        let sample = 2.0 * f64::from(sample);
        for (sum, pilot) in self.pilot_sums.iter_mut().zip(&mut self.pilots) {
            *sum += pilot.next().conj() * sample * weight;
        }
        self.carrier.next().conj() * sample
    }

    fn take_pilots(&mut self, window: usize) -> [Complex64; 4] {
        let scale = 1.0 / (window as f64 * self.pilot_level);
        std::mem::take(&mut self.pilot_sums).map(|sum| sum * scale)
    }

    fn start(&mut self, window: usize) -> Result<(), Failure> {
        let pilots = self.take_pilots(window);
        let level = pilots.iter().map(|pilot| pilot.norm()).sum::<f64>() / 4.0 * self.pilot_level;
        if level < self.floor * LEAST_ABOVE_FLOOR {
            return Err(Failure::SpeakersNotHeard);
        }
        let path = Path::measure(pilots).ok_or(Failure::SpeakersNotHeard)?;
        let needed = self.hum.level / path.response.norm();
        if needed > LOUDEST {
            return Err(Failure::SpeakersTooQuiet);
        }
        self.pilot_level = needed * PILOT_SHARE;
        self.path = Some(path);
        Ok(())
    }

    fn push_against(&mut self, error: Complex64, rate: f64) {
        let Some(path) = &self.path else { return };
        let gain = GAIN_PER_DELAY / path.delay.max(SHORTEST_DELAY);
        let push = -error / path.response * (gain / rate);
        self.wave += push;
        self.pushed += push;
        self.average += (error - self.average) / (AVERAGE_SECONDS * rate);
    }

    fn steer(&mut self, seconds: f64) {
        let Some(path) = &self.path else { return };
        let needed = self.hum.level / path.response.norm();
        let pushed = std::mem::take(&mut self.pushed);
        if self.wave.norm() > TURN_FROM * needed {
            self.turn += TURN_GAIN * (pushed / self.wave).im;
            self.turn = self.turn.clamp(-FASTEST_TURN, FASTEST_TURN);
        }
        self.wave *= Complex64::cis(self.turn * seconds);
        self.wave *= (LOUDEST / self.wave.norm().max(LOUDEST)).min(1.0);
        self.power += (self.average.norm_sqr() - self.power) * (seconds / LEVEL_SECONDS);
        let share = self.power.sqrt() / self.hum.level;
        let count = |held: f64, is_so: bool| if is_so { held + seconds } else { 0.0 };
        self.seconds_louder = count(self.seconds_louder, share > LOUDER);
        self.seconds_useless = count(self.seconds_useless, share > USELESS);
    }

    fn pilot_power(&self) -> f64 {
        let response = self.path.as_ref().map_or(0.0, |path| path.response.norm());
        PILOT_OFFSETS.len() as f64 * (self.pilot_level * response).powi(2)
    }

    fn follow_path(&mut self, window: usize) {
        let pilots = self.take_pilots(window);
        if let Some(path) = &mut self.path {
            path.follow(pilots);
        }
    }

    fn has_failed(&self) -> bool {
        self.seconds_louder > LOUDER_SECONDS || self.seconds_useless > USELESS_SECONDS
    }
}

#[cfg(test)]
mod tests;
