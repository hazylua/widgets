use std::f64::consts::TAU;

use super::Place;
use super::brown::Brown;
use super::colors::Flat;
use super::motion::{Clock, Drops, Gusts, Rainfall};
use crate::filters::{Hum, LowPass};

const SWELL_SECONDS: [f64; 2] = [11.0, 17.3];
const SWELL_CUTS: [f32; 2] = [180.0, 2200.0];
const RIGHT_LAGS: f64 = 0.06;

const RAIN_BAND: [f32; 2] = [900.0, 7000.0];
const RAIN_DROPS: Rainfall =
    Rainfall { per_second: 70.0, hertz: [1500.0, 6000.0], seconds: [0.002, 0.008], climb: 1.0 };

const STREAM_BAND: [f32; 2] = [250.0, 1500.0];
const STREAM_BUBBLES: Rainfall =
    Rainfall { per_second: 45.0, hertz: [350.0, 1500.0], seconds: [0.012, 0.05], climb: 1.15 };

const WIND_CENTERS: [f32; 2] = [160.0, 900.0];
const WIND_WIDTH: f32 = 0.7;

pub struct Waves {
    brown: Brown,
    filter: LowPass,
    clock: Clock,
    rate: f32,
    lag: f64,
    height: f32,
}

impl Waves {
    pub fn new(place: Place) -> Self {
        Self {
            brown: Brown::new(place),
            filter: LowPass::new(SWELL_CUTS[0], place.rate),
            clock: Clock::new(place.rate),
            rate: place.rate,
            lag: RIGHT_LAGS * place.side as f64,
            height: 0.0,
        }
    }

    pub fn next(&mut self) -> f32 {
        if let Some(seconds) = self.clock.tick() {
            let [short, long] =
                SWELL_SECONDS.map(|period| 0.5 - 0.5 * ((seconds / period - self.lag) * TAU).cos());
            self.height = (0.65 * short + 0.35 * long) as f32;
            self.filter.retune(between(SWELL_CUTS, self.height), self.rate);
        }
        self.filter.next(self.brown.next()) * (0.3 + 0.9 * self.height)
    }
}

struct Rush {
    flat: Flat,
    low: LowPass,
    high: LowPass,
}

impl Rush {
    fn new([low, high]: [f32; 2], place: Place) -> Self {
        Self {
            flat: Flat::new(place),
            low: LowPass::new(low, place.rate),
            high: LowPass::new(high, place.rate),
        }
    }

    fn next(&mut self) -> f32 {
        let rush = self.high.next(self.flat.next());
        rush - self.low.next(rush)
    }
}

pub struct Rain {
    hiss: Rush,
    ground: Brown,
    drops: Drops,
}

impl Rain {
    pub fn new(place: Place) -> Self {
        Self {
            hiss: Rush::new(RAIN_BAND, place),
            ground: Brown::new(place),
            drops: Drops::new(place.seed, RAIN_DROPS, place.rate),
        }
    }

    pub fn next(&mut self) -> f32 {
        self.hiss.next() + 0.35 * self.ground.next() + 0.9 * self.drops.next()
    }
}

pub struct Stream {
    flow: Rush,
    bed: Brown,
    bubbles: Drops,
}

impl Stream {
    pub fn new(place: Place) -> Self {
        Self {
            flow: Rush::new(STREAM_BAND, place),
            bed: Brown::new(place),
            bubbles: Drops::new(place.seed, STREAM_BUBBLES, place.rate),
        }
    }

    pub fn next(&mut self) -> f32 {
        self.flow.next() + 0.15 * self.bed.next() + 0.35 * self.bubbles.next()
    }
}

pub struct Wind {
    brown: Brown,
    howl: Hum,
    gusts: Gusts,
    clock: Clock,
    rate: f32,
    strength: f32,
}

impl Wind {
    pub fn new(place: Place) -> Self {
        let center = WIND_CENTERS[0];
        Self {
            brown: Brown::new(place),
            howl: Hum::new(center, center * WIND_WIDTH, place.rate),
            gusts: Gusts::new(place.shared, place.rate),
            clock: Clock::new(place.rate),
            rate: place.rate,
            strength: 0.0,
        }
    }

    pub fn next(&mut self) -> f32 {
        if self.clock.tick().is_some() {
            self.strength = self.gusts.next();
            let center = between(WIND_CENTERS, self.strength);
            self.howl.retune(center, center * WIND_WIDTH, self.rate);
        }
        let howl = self.howl.next(self.brown.white.next());
        (howl + 0.6 * self.brown.next()) * (0.25 + self.strength)
    }
}

fn between([low, high]: [f32; 2], share: f32) -> f32 {
    low * (high / low).powf(share)
}
