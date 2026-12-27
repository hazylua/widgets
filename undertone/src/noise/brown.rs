use super::Place;
use crate::filters::LowPass;
use crate::random::White;

pub const AIR_CUT: f32 = 2500.0;

const BROWN_FROM: f32 = 20.0;
const RUMBLE_CUT: f32 = 18.0;
const DEEP_CUT: f32 = 120.0;
const AIR: f32 = 0.22;

pub struct Brown {
    pub white: White,
    low: LowPass,
    rumble: LowPass,
}

impl Brown {
    pub fn new(place: Place) -> Self {
        Self {
            white: White::new(place.seed),
            low: LowPass::new(BROWN_FROM, place.rate),
            rumble: LowPass::new(RUMBLE_CUT, place.rate),
        }
    }

    pub fn next(&mut self) -> f32 {
        let low = self.low.next_of_white(&mut self.white);
        low - self.rumble.next(low)
    }
}

pub struct Deep {
    brown: Brown,
    filter: LowPass,
}

impl Deep {
    pub fn new(place: Place) -> Self {
        Self { brown: Brown::new(place), filter: LowPass::new(DEEP_CUT, place.rate) }
    }

    pub fn next(&mut self) -> f32 {
        self.filter.next(self.brown.next())
    }
}

pub struct Bright {
    brown: Brown,
    air: LowPass,
}

impl Bright {
    pub fn new(place: Place) -> Self {
        Self { brown: Brown::new(place), air: LowPass::new(AIR_CUT, place.rate) }
    }

    pub fn next(&mut self) -> f32 {
        self.brown.next() + AIR * self.air.next_of_white(&mut self.brown.white)
    }
}
