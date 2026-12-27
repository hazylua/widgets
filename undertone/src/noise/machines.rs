use super::Place;
use super::brown::{AIR_CUT, Brown};
use crate::filters::{Hum, LowPass};

const CABIN_CUT: f32 = 450.0;
const CABIN_HUM: f32 = 95.0;
const CABIN_HUM_WIDTH: f32 = 45.0;

const FAN_AIR: f32 = 900.0;
const FAN_TONES: [f32; 2] = [118.0, 236.0];
const FAN_TONE_WIDTH: f32 = 3.0;

const TRAIN_CUT: f32 = 350.0;
const TRAIN_SECONDS: f32 = 1.3;
const TRAIN_KNOCKS: [(f32, f32); 2] = [(0.0, 1.0), (0.17, 0.7)];
const TRAIN_KNOCK: f32 = 210.0;
const TRAIN_KNOCK_WIDTH: f32 = 160.0;
const TRAIN_ATTACK: f32 = 0.004;
const TRAIN_DECAY: f32 = 0.05;

pub struct Cabin {
    brown: Brown,
    muffle: LowPass,
    hum: Hum,
    air: LowPass,
}

impl Cabin {
    pub fn new(place: Place) -> Self {
        Self {
            brown: Brown::new(place),
            muffle: LowPass::new(CABIN_CUT, place.rate),
            hum: Hum::new(CABIN_HUM, CABIN_HUM_WIDTH, place.rate),
            air: LowPass::new(AIR_CUT, place.rate),
        }
    }

    pub fn next(&mut self) -> f32 {
        let brown = self.brown.next();
        let white = &mut self.brown.white;
        let rush = self.air.next_of_white(white);
        self.muffle.next(brown) + 0.45 * self.hum.next(white.next()) + 0.03 * rush
    }
}

pub struct Fan {
    brown: Brown,
    air: LowPass,
    tones: [Hum; 2],
}

impl Fan {
    pub fn new(place: Place) -> Self {
        Self {
            brown: Brown::new(place),
            air: LowPass::new(FAN_AIR, place.rate),
            tones: FAN_TONES.map(|tone| Hum::new(tone, FAN_TONE_WIDTH, place.rate)),
        }
    }

    pub fn next(&mut self) -> f32 {
        let body = self.brown.next();
        let white = &mut self.brown.white;
        let air = self.air.next_of_white(white);
        let [low, high] = &mut self.tones;
        0.5 * body + 0.5 * air + 0.22 * low.next(white.next()) + 0.08 * high.next(white.next())
    }
}

pub struct Train {
    brown: Brown,
    muffle: LowPass,
    air: LowPass,
    knock: Hum,
    seconds: f32,
    step: f32,
}

impl Train {
    pub fn new(place: Place) -> Self {
        Self {
            brown: Brown::new(place),
            muffle: LowPass::new(TRAIN_CUT, place.rate),
            air: LowPass::new(AIR_CUT, place.rate),
            knock: Hum::new(TRAIN_KNOCK, TRAIN_KNOCK_WIDTH, place.rate),
            seconds: 0.0,
            step: 1.0 / place.rate,
        }
    }

    pub fn next(&mut self) -> f32 {
        self.seconds += self.step;
        if self.seconds >= TRAIN_SECONDS {
            self.seconds -= TRAIN_SECONDS;
        }
        let strike: f32 =
            TRAIN_KNOCKS.iter().map(|&(at, strength)| strength * strike(self.seconds - at)).sum();
        let brown = self.brown.next();
        let white = &mut self.brown.white;
        let air = self.air.next_of_white(white);
        self.muffle.next(brown) + 0.04 * air + 0.55 * strike * self.knock.next(white.next())
    }
}

fn strike(since: f32) -> f32 {
    if since < 0.0 {
        return 0.0;
    }
    (since / TRAIN_ATTACK).min(1.0) * (-since / TRAIN_DECAY).exp()
}
