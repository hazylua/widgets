use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::Place;
use crate::filters::Hum;
use crate::hearing::a_weight;
use crate::random::White;

pub const BANDS: usize = 26;
pub const SILENT_BAND: i8 = i8::MIN;

const PER_OCTAVE: f64 = 3.0;
const BAND_OF_1000: f64 = 15.0;
const WIDTH: f32 = 0.25;
const HIGHEST_SHARE_OF_RATE: f32 = 0.4;
const LOUDEST: f64 = 0.2;
const LOUDEST_AS_HEARD: f64 = 0.035;
const RING_SECONDS: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile(pub [i8; BANDS]);

impl Profile {
    fn powers(self) -> [f64; BANDS] {
        self.0.map(
            |level| {
                if level == SILENT_BAND { 0.0 } else { 10_f64.powf(f64::from(level) / 10.0) }
            },
        )
    }

    pub fn level(self) -> f32 {
        let powers = self.powers();
        let all: f64 = powers.iter().sum();
        if all == 0.0 {
            return 0.0;
        }
        let weighted = |(band, power): (usize, &f64)| power * a_weight(center(band)).powi(2);
        let heard: f64 = powers.iter().enumerate().map(weighted).sum();
        (LOUDEST / all.sqrt()).min(LOUDEST_AS_HEARD / heard.sqrt()) as f32
    }
}

fn center(band: usize) -> f64 {
    1000.0 * 2_f64.powf((band as f64 - BAND_OF_1000) / PER_OCTAVE)
}

pub fn band_edges(band: usize) -> Range<f64> {
    let half = 2_f64.powf(0.5 / PER_OCTAVE);
    center(band) / half..center(band) * half
}

struct Band {
    white: White,
    filters: [Hum; 2],
    gain: f32,
}

pub struct Matched {
    bands: Vec<Band>,
}

impl Matched {
    pub fn new(profile: Profile, place: Place) -> Self {
        let bands = profile.powers().into_iter().enumerate();
        let bands = bands.filter(|&(_, power)| power > 0.0).filter_map(|(band, power)| {
            let hertz = center(band) as f32;
            let filters = || [(); 2].map(|()| Hum::new(hertz, hertz * WIDTH, place.rate));
            (hertz < place.rate * HIGHEST_SHARE_OF_RATE).then(|| Band {
                white: White::new(place.seed.wrapping_add((band as u64 + 1) << 32)),
                filters: filters(),
                gain: power.sqrt() as f32 / level_for_white(filters(), place.rate),
            })
        });
        Self { bands: bands.collect() }
    }

    pub fn next(&mut self) -> f32 {
        let sound = |band: &mut Band| {
            let [first, second] = &mut band.filters;
            second.next(first.next(band.white.next())) * band.gain
        };
        self.bands.iter_mut().map(sound).sum()
    }
}

fn level_for_white([mut first, mut second]: [Hum; 2], rate: f32) -> f32 {
    let samples = (RING_SECONDS * rate) as usize;
    let click = std::iter::once(1.0).chain(std::iter::repeat_n(0.0, samples));
    click.map(|input| second.next(first.next(input)).powi(2)).sum::<f32>().sqrt()
}
