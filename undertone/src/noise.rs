use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::filters::{Hum, LowPass};
use crate::random::White;

const BROWN_FROM: f32 = 20.0;
const RUMBLE_CUT: f32 = 18.0;
const DEEP_CUT: f32 = 120.0;
const AIR_CUT: f32 = 2500.0;
const CABIN_CUT: f32 = 450.0;
const CABIN_HUM: f32 = 95.0;
const CABIN_HUM_WIDTH: f32 = 45.0;
const SWELL_SECONDS: [f64; 2] = [11.0, 17.3];
const SWELL_CUTS: [f32; 2] = [180.0, 2200.0];
const RETUNE_EVERY: u32 = 64;
const RIGHT_LAGS: f64 = 0.06;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sound {
    #[default]
    Brown,
    Deep,
    Bright,
    Cabin,
    Waves,
}

impl Sound {
    pub const ALL: [Sound; 5] =
        [Sound::Brown, Sound::Deep, Sound::Bright, Sound::Cabin, Sound::Waves];

    fn level(self) -> f32 {
        match self {
            Sound::Brown => 0.20,
            Sound::Deep => 0.28,
            Sound::Bright => 0.18,
            Sound::Cabin => 0.18,
            Sound::Waves => 0.24,
        }
    }
}

pub struct Noise {
    channels: [Channel; 2],
}

impl Noise {
    pub fn new(sound: Sound, seed: u64, rate: f32) -> Self {
        Self {
            channels: [
                Channel::new(sound, seed, rate, 0.0),
                Channel::new(sound, seed.wrapping_add(1), rate, RIGHT_LAGS),
            ],
        }
    }

    pub fn next(&mut self) -> [f32; 2] {
        self.channels.each_mut().map(Channel::next)
    }
}

struct Channel {
    white: White,
    brown: LowPass,
    rumble: LowPass,
    color: Color,
    level: f32,
}

enum Color {
    Brown,
    Deep(LowPass),
    Bright(LowPass),
    Cabin { muffle: LowPass, hum: Hum, air: LowPass },
    Waves { filter: LowPass, swell: Swell },
}

impl Channel {
    fn new(sound: Sound, seed: u64, rate: f32, lag: f64) -> Self {
        let color = match sound {
            Sound::Brown => Color::Brown,
            Sound::Deep => Color::Deep(LowPass::new(DEEP_CUT, rate)),
            Sound::Bright => Color::Bright(LowPass::new(AIR_CUT, rate)),
            Sound::Cabin => Color::Cabin {
                muffle: LowPass::new(CABIN_CUT, rate),
                hum: Hum::new(CABIN_HUM, CABIN_HUM_WIDTH, rate),
                air: LowPass::new(AIR_CUT, rate),
            },
            Sound::Waves => Color::Waves {
                filter: LowPass::new(SWELL_CUTS[0], rate),
                swell: Swell::new(rate, lag),
            },
        };
        Self {
            white: White::new(seed),
            brown: LowPass::new(BROWN_FROM, rate),
            rumble: LowPass::new(RUMBLE_CUT, rate),
            color,
            level: sound.level(),
        }
    }

    fn next(&mut self) -> f32 {
        let low = self.brown.next(self.white.next()) * self.brown.gain_for_white();
        let brown = low - self.rumble.next(low);
        let sample = match &mut self.color {
            Color::Brown => brown,
            Color::Deep(filter) => filter.next(brown),
            Color::Bright(air) => brown + 0.22 * air.next(self.white.next()) * air.gain_for_white(),
            Color::Cabin { muffle, hum, air } => {
                let rush = air.next(self.white.next()) * air.gain_for_white();
                muffle.next(brown) + 0.45 * hum.next(self.white.next()) + 0.03 * rush
            }
            Color::Waves { filter, swell } => {
                if let Some(height) = swell.next() {
                    let [low, high] = SWELL_CUTS;
                    filter.retune(low * (high / low).powf(height), swell.rate);
                }
                filter.next(brown) * swell.loudness()
            }
        };
        sample * self.level
    }
}

struct Swell {
    rate: f32,
    sample: u64,
    lag: f64,
    height: f32,
}

impl Swell {
    fn new(rate: f32, lag: f64) -> Self {
        Self { rate, sample: 0, lag, height: 0.0 }
    }

    fn next(&mut self) -> Option<f32> {
        let is_due = self.sample.is_multiple_of(u64::from(RETUNE_EVERY));
        if is_due {
            let seconds = self.sample as f64 / f64::from(self.rate);
            let [short, long] =
                SWELL_SECONDS.map(|period| 0.5 - 0.5 * ((seconds / period - self.lag) * TAU).cos());
            self.height = (0.65 * short + 0.35 * long) as f32;
        }
        self.sample += 1;
        is_due.then_some(self.height)
    }

    fn loudness(&self) -> f32 {
        0.3 + 0.9 * self.height
    }
}

#[cfg(test)]
mod tests;
