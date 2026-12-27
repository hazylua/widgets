use std::f32::consts::TAU;

use super::Place;
use crate::filters::LowPass;
use crate::random::White;

const RETUNE_EVERY: u32 = 64;
const SWELL_SECONDS: [f64; 2] = [11.0, 17.3];
const RIGHT_LAGS: f64 = 0.06;
const GUST_SECONDS: f32 = 2.5;
const GUST_CUT: f32 = 0.25;
const DROPS: usize = 12;
const SILENT: f32 = 0.0005;

pub struct Clock {
    rate: f32,
    sample: u64,
}

impl Clock {
    pub fn new(rate: f32) -> Self {
        Self { rate, sample: 0 }
    }

    pub fn tick(&mut self) -> Option<f64> {
        let now = self.sample;
        self.sample += 1;
        now.is_multiple_of(u64::from(RETUNE_EVERY)).then(|| now as f64 / f64::from(self.rate))
    }
}

pub struct Swells {
    clock: Clock,
    lag: f64,
    pub height: f32,
}

impl Swells {
    pub fn new(place: Place) -> Self {
        Self { clock: Clock::new(place.rate), lag: RIGHT_LAGS * place.side as f64, height: 0.0 }
    }

    pub fn tick(&mut self) -> bool {
        let Some(seconds) = self.clock.tick() else { return false };
        let [short, long] = SWELL_SECONDS.map(|period| {
            0.5 - 0.5 * ((seconds / period - self.lag) * std::f64::consts::TAU).cos()
        });
        self.height = (0.65 * short + 0.35 * long) as f32;
        true
    }
}

pub struct Gusts {
    random: White,
    ticks: u32,
    ticks_per_gust: u32,
    target: f32,
    smooth: [LowPass; 2],
}

impl Gusts {
    pub fn new(seed: u64, rate: f32) -> Self {
        let ticks_per_second = rate / RETUNE_EVERY as f32;
        Self {
            random: White::new(seed),
            ticks: 0,
            ticks_per_gust: (GUST_SECONDS * ticks_per_second) as u32,
            target: 0.5,
            smooth: [GUST_CUT; 2].map(|cutoff| LowPass::new(cutoff, ticks_per_second)),
        }
    }

    pub fn next(&mut self) -> f32 {
        if self.ticks.is_multiple_of(self.ticks_per_gust) {
            self.target = self.random.share();
        }
        self.ticks = self.ticks.wrapping_add(1);
        self.smooth.iter_mut().fold(self.target, |input, filter| filter.next(input))
    }
}

#[derive(Clone, Copy)]
pub struct Rainfall {
    pub per_second: f32,
    pub hertz: [f32; 2],
    pub seconds: [f32; 2],
    pub climb: f32,
}

pub struct Drops {
    random: White,
    fall: Rainfall,
    rate: f32,
    drops: [Drop; DROPS],
}

#[derive(Clone, Copy, Default)]
struct Drop {
    turn: f32,
    step: f32,
    climb: f32,
    level: f32,
    keep: f32,
}

impl Drops {
    pub fn new(seed: u64, fall: Rainfall, rate: f32) -> Self {
        Self { random: White::new(!seed), fall, rate, drops: [Drop::default(); DROPS] }
    }

    pub fn next(&mut self) -> f32 {
        if self.random.share() < self.fall.per_second / self.rate {
            self.start_one();
        }
        let mut sum = 0.0;
        for drop in self.drops.iter_mut().filter(|drop| drop.level > SILENT) {
            sum += (drop.turn * TAU).sin() * drop.level;
            drop.turn = (drop.turn + drop.step).fract();
            drop.step *= drop.climb;
            drop.level *= drop.keep;
        }
        sum
    }

    fn start_one(&mut self) {
        let Some(drop) = self.drops.iter_mut().find(|drop| drop.level <= SILENT) else { return };
        let mut between = |[low, high]: [f32; 2]| low * (high / low).powf(self.random.share());
        let hertz = between(self.fall.hertz);
        let samples = between(self.fall.seconds) * self.rate;
        *drop = Drop {
            turn: 0.0,
            step: hertz / self.rate,
            climb: self.fall.climb.powf(1.0 / samples),
            level: self.random.share().powi(2),
            keep: (-1.0 / samples).exp(),
        };
    }
}
