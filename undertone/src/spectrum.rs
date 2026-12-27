use std::f32::consts::TAU;
use std::ops::Range;
use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};

const LOWEST: f32 = 30.0;
const HIGHEST: f32 = 16_000.0;
const DECIBELS: Range<f32> = -66.0..-22.0;
const RISE_PER_SECOND: f32 = 14.0;
const FALL_PER_SECOND: f32 = 1.1;
const CAP_HOLD_SECONDS: f32 = 0.5;
const CAP_PULL: f32 = 1.6;

#[derive(Clone, Copy, Debug, Default)]
pub struct Bar {
    pub height: f32,
    pub cap: f32,
    held_for: f32,
    cap_speed: f32,
}

pub struct Spectrum {
    transform: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    input: Vec<f32>,
    bins: Vec<Complex<f32>>,
    power_below: Vec<f32>,
    bars: Vec<Bar>,
}

impl Spectrum {
    pub fn new(samples: usize, bars: usize) -> Self {
        let transform = RealFftPlanner::new().plan_fft_forward(samples);
        let window =
            (0..samples).map(|index| 1.0 - (TAU * index as f32 / samples as f32).cos()).collect();
        Self {
            input: transform.make_input_vec(),
            bins: transform.make_output_vec(),
            power_below: Vec::new(),
            window,
            transform,
            bars: vec![Bar::default(); bars],
        }
    }

    pub fn bars(&self) -> &[Bar] {
        &self.bars
    }

    pub fn is_flat(&self) -> bool {
        self.bars.iter().all(|bar| bar.cap <= 0.0)
    }

    pub fn follow(&mut self, samples: &[f32], rate: f32, seconds: f32) {
        for ((input, sample), window) in self.input.iter_mut().zip(samples).zip(&self.window) {
            *input = sample * window;
        }
        self.transform
            .process(&mut self.input, &mut self.bins)
            .expect("the buffers were made by this transform");
        self.sum_power();
        let count = self.bars.len() as f32;
        let hertz_per_bin = rate / self.window.len() as f32;
        let edge = |index: usize| {
            LOWEST * (HIGHEST / LOWEST).powf(index as f32 / count) / hertz_per_bin + 0.5
        };
        for index in 0..self.bars.len() {
            let power = self.power_up_to(edge(index + 1)) - self.power_up_to(edge(index));
            self.bars[index].move_to(height(power), seconds);
        }
    }

    pub fn settle(&mut self, seconds: f32) {
        for bar in &mut self.bars {
            bar.move_to(0.0, seconds);
        }
    }

    fn sum_power(&mut self) {
        let samples = self.window.len() as f32;
        let hann_spread = 1.5;
        let scale = 4.0 / (samples * samples * hann_spread);
        let mut sum = 0.0;
        self.power_below.clear();
        self.power_below.push(0.0);
        for bin in &self.bins {
            sum += bin.norm_sqr() * scale;
            self.power_below.push(sum);
        }
    }

    fn power_up_to(&self, bin: f32) -> f32 {
        let last = self.power_below.len() - 1;
        let whole = (bin as usize).min(last - 1);
        let (low, high) = (self.power_below[whole], self.power_below[whole + 1]);
        low + (high - low) * (bin - whole as f32).min(1.0)
    }
}

impl Bar {
    fn move_to(&mut self, wanted: f32, seconds: f32) {
        self.height = if wanted > self.height {
            self.height + (wanted - self.height) * (RISE_PER_SECOND * seconds).min(1.0)
        } else {
            (self.height - FALL_PER_SECOND * seconds).max(wanted)
        };
        if self.height >= self.cap {
            self.cap = self.height;
            self.held_for = 0.0;
            self.cap_speed = 0.0;
            return;
        }
        self.held_for += seconds;
        if self.held_for > CAP_HOLD_SECONDS {
            self.cap_speed += CAP_PULL * seconds;
            self.cap = (self.cap - self.cap_speed * seconds).max(self.height);
        }
    }
}

fn height(power: f32) -> f32 {
    let decibels = 10.0 * power.max(f32::MIN_POSITIVE).log10();
    ((decibels - DECIBELS.start) / (DECIBELS.end - DECIBELS.start)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;
    const SAMPLES: usize = 8192;
    const BARS: usize = 36;

    fn tone(hertz: f32, level: f32) -> Vec<f32> {
        (0..SAMPLES).map(|index| level * (TAU * hertz * index as f32 / RATE).sin()).collect()
    }

    fn highest(spectrum: &Spectrum) -> usize {
        let bars = spectrum.bars().iter().enumerate();
        bars.max_by(|a, b| a.1.height.total_cmp(&b.1.height)).unwrap().0
    }

    #[test]
    fn a_tone_lifts_the_bar_at_its_frequency() {
        for hertz in [50.0_f32, 440.0, 1000.0, 12_000.0] {
            let mut spectrum = Spectrum::new(SAMPLES, BARS);
            spectrum.follow(&tone(hertz, 0.02), RATE, 1.0);
            let place = (hertz / LOWEST).ln() / (HIGHEST / LOWEST).ln() * BARS as f32;
            assert_eq!(highest(&spectrum), place as usize, "{hertz} Hz");
        }
    }

    #[test]
    fn a_full_tone_is_zero_decibels() {
        let mut spectrum = Spectrum::new(SAMPLES, BARS);
        spectrum.follow(&tone(1000.0, 1.0), RATE, 1.0);
        let decibels = 10.0 * spectrum.power_below.last().unwrap().log10();
        assert!(decibels.abs() < 0.1, "{decibels}");
    }

    #[test]
    fn caps_wait_and_then_fall_to_nothing() {
        let mut spectrum = Spectrum::new(SAMPLES, BARS);
        spectrum.follow(&tone(1000.0, 0.1), RATE, 1.0);
        let bar = highest(&spectrum);
        let top = spectrum.bars()[bar].cap;
        spectrum.settle(0.3);
        assert_eq!(spectrum.bars()[bar].cap, top);
        assert!(spectrum.bars()[bar].height < top);
        for _ in 0..100 {
            spectrum.settle(0.033);
        }
        assert!(spectrum.is_flat());
    }
}
