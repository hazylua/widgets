use super::Place;
use super::motion::Swells;
use crate::filters::LowPass;

const SOFT_CUT: f32 = 1200.0;
const LOWEST: f32 = 0.35;

pub trait Source {
    fn new(place: Place) -> Self;
    fn next(&mut self) -> f32;
}

pub struct Soft<S> {
    source: S,
    filter: LowPass,
}

impl<S: Source> Source for Soft<S> {
    fn new(place: Place) -> Self {
        Self { source: S::new(place), filter: LowPass::new(SOFT_CUT, place.rate) }
    }

    fn next(&mut self) -> f32 {
        self.filter.next(self.source.next())
    }
}

pub struct Swell<S> {
    source: S,
    swells: Swells,
}

impl<S: Source> Source for Swell<S> {
    fn new(place: Place) -> Self {
        Self { source: S::new(place), swells: Swells::new(place) }
    }

    fn next(&mut self) -> f32 {
        self.swells.tick();
        self.source.next() * (LOWEST + (1.0 - LOWEST) * self.swells.height)
    }
}
