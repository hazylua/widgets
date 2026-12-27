use super::Place;
use super::presets::Source;
use crate::filters::{Hum, LowPass};
use crate::random::White;

const REFERENCE_RATE: f32 = 48_000.0;
const PINK_STEPS: [f32; 6] = [12.0, 48.0, 192.0, 768.0, 3072.0, 12_288.0];
const PINK_GAIN: f32 = 16.0;
const GREEN_CENTER: f32 = 500.0;
const GREEN_WIDTH: f32 = 450.0;
const GREEN_REST: f32 = 0.25;

pub struct Flat {
    white: White,
    gain: f32,
}

impl Source for Flat {
    fn new(place: Place) -> Self {
        Self { white: White::new(place.seed), gain: (place.rate / REFERENCE_RATE).sqrt() }
    }

    fn next(&mut self) -> f32 {
        self.white.next() * self.gain
    }
}

pub struct Pink {
    flat: Flat,
    steps: [LowPass; PINK_STEPS.len()],
}

impl Source for Pink {
    fn new(place: Place) -> Self {
        let steps = PINK_STEPS.map(|cutoff| LowPass::new(cutoff, place.rate));
        Self { flat: Flat::new(place), steps }
    }

    fn next(&mut self) -> f32 {
        self.steps.iter_mut().fold(self.flat.next() * PINK_GAIN, |input, step| {
            let low = step.next(input);
            low + (input - low) / 2.0
        })
    }
}

pub struct Green {
    pink: Pink,
    middle: Hum,
}

impl Source for Green {
    fn new(place: Place) -> Self {
        let middle = Hum::new(GREEN_CENTER, GREEN_WIDTH, place.rate);
        Self { pink: Pink::new(place), middle }
    }

    fn next(&mut self) -> f32 {
        self.middle.next(self.pink.flat.white.next()) + GREEN_REST * self.pink.next()
    }
}

struct Rise {
    last: f32,
    gain: f32,
}

impl Rise {
    fn new(place: Place) -> Self {
        Self { last: 0.0, gain: place.rate / REFERENCE_RATE }
    }

    fn next(&mut self, input: f32) -> f32 {
        (input - std::mem::replace(&mut self.last, input)) * self.gain
    }
}

pub struct Blue {
    pink: Pink,
    rise: Rise,
}

impl Source for Blue {
    fn new(place: Place) -> Self {
        Self { pink: Pink::new(place), rise: Rise::new(place) }
    }

    fn next(&mut self) -> f32 {
        self.rise.next(self.pink.next())
    }
}

pub struct Violet {
    flat: Flat,
    rise: Rise,
}

impl Source for Violet {
    fn new(place: Place) -> Self {
        Self { flat: Flat::new(place), rise: Rise::new(place) }
    }

    fn next(&mut self) -> f32 {
        self.rise.next(self.flat.next())
    }
}
