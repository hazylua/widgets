use std::f32::consts::TAU;

use crate::random::White;

pub struct LowPass {
    share: f32,
    held: f32,
}

impl LowPass {
    pub fn new(cutoff: f32, rate: f32) -> Self {
        Self { share: share(cutoff, rate), held: 0.0 }
    }

    pub fn retune(&mut self, cutoff: f32, rate: f32) {
        self.share = share(cutoff, rate);
    }

    pub fn next(&mut self, input: f32) -> f32 {
        self.held += self.share * (input - self.held);
        self.held
    }

    pub fn next_of_white(&mut self, white: &mut White) -> f32 {
        self.next(white.next()) * self.gain_for_white()
    }

    fn gain_for_white(&self) -> f32 {
        ((2.0 - self.share) / self.share).sqrt()
    }
}

fn share(cutoff: f32, rate: f32) -> f32 {
    1.0 - (-TAU * cutoff / rate).exp()
}

pub struct Hum {
    turn: f32,
    keep: f32,
    held: [f32; 2],
    gain: f32,
}

impl Hum {
    pub fn new(center: f32, width: f32, rate: f32) -> Self {
        let mut hum = Self { turn: 0.0, keep: 0.0, held: [0.0; 2], gain: 0.0 };
        hum.retune(center, width, rate);
        hum
    }

    pub fn retune(&mut self, center: f32, width: f32, rate: f32) {
        let keep = (-TAU * width / 2.0 / rate).exp();
        let turn = 2.0 * keep * (TAU * center / rate).cos();
        let square = keep * keep;
        let power = (1.0 + square) / ((1.0 - square) * ((1.0 + square).powi(2) - turn * turn));
        self.turn = turn;
        self.keep = square;
        self.gain = 1.0 / power.sqrt();
    }

    pub fn next(&mut self, input: f32) -> f32 {
        let output = input * self.gain + self.turn * self.held[0] - self.keep * self.held[1];
        self.held = [output, self.held[0]];
        output
    }
}
