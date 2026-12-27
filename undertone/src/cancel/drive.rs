use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use realfft::num_complex::{Complex, Complex32, Complex64};

pub const PILOT_OFFSETS: [f64; 4] = [-4.0, -3.0, 3.0, 4.0];

const SMOOTH_SECONDS: f64 = 0.02;
const SILENT: f64 = 1e-6;

pub struct Oscillator {
    turn: Complex64,
    step: Complex64,
}

impl Oscillator {
    pub fn new(hertz: f64, rate: f64) -> Self {
        Self { turn: Complex::new(1.0, 0.0), step: Complex64::cis(TAU * hertz / rate) }
    }

    pub fn next(&mut self) -> Complex64 {
        let turn = self.turn;
        self.turn *= self.step;
        turn
    }
}

pub struct DriveTone {
    pub hertz: f64,
    wave: AtomicU64,
    pilot: AtomicU32,
}

impl DriveTone {
    pub fn set_wave(&self, wave: Complex64) {
        let [re, im] = [wave.re, wave.im].map(|part| u64::from((part as f32).to_bits()));
        self.wave.store(re << 32 | im, Ordering::Relaxed);
    }

    pub fn set_pilot(&self, level: f64) {
        self.pilot.store((level as f32).to_bits(), Ordering::Relaxed);
    }

    fn wave(&self) -> Complex64 {
        let bits = self.wave.load(Ordering::Relaxed);
        let [re, im] = [bits >> 32, bits].map(|part| f32::from_bits(part as u32));
        let wave = Complex32::new(re, im);
        Complex::new(f64::from(wave.re), f64::from(wave.im))
    }

    fn pilot(&self) -> f64 {
        f64::from(f32::from_bits(self.pilot.load(Ordering::Relaxed)))
    }
}

pub struct Drive {
    pub tones: Vec<DriveTone>,
}

impl Drive {
    pub fn silent(hertz: impl Iterator<Item = f64>) -> Self {
        let tone = |hertz| DriveTone { hertz, wave: AtomicU64::new(0), pilot: AtomicU32::new(0) };
        Self { tones: hertz.map(tone).collect() }
    }

    pub fn silence(&self) {
        for tone in &self.tones {
            tone.set_wave(Complex::ZERO);
            tone.set_pilot(0.0);
        }
    }
}

struct Sounding {
    carrier: Oscillator,
    pilots: [Oscillator; 4],
    wave: Complex64,
    pilot: f64,
}

pub struct Voice {
    drive: Arc<Drive>,
    tones: Vec<Sounding>,
    share: f64,
}

impl Voice {
    pub fn new(drive: Arc<Drive>, rate: f32) -> Self {
        let rate = f64::from(rate);
        let sounding = |tone: &DriveTone| Sounding {
            carrier: Oscillator::new(tone.hertz, rate),
            pilots: PILOT_OFFSETS.map(|offset| Oscillator::new(tone.hertz + offset, rate)),
            wave: Complex::ZERO,
            pilot: 0.0,
        };
        let tones = drive.tones.iter().map(sounding).collect();
        Self { drive, tones, share: 1.0 - (-1.0 / (SMOOTH_SECONDS * rate)).exp() }
    }

    pub fn next(&mut self) -> f32 {
        let mut sum = 0.0;
        for (sounding, tone) in self.tones.iter_mut().zip(&self.drive.tones) {
            sounding.wave += (tone.wave() - sounding.wave) * self.share;
            sounding.pilot += (tone.pilot() - sounding.pilot) * self.share;
            let pilots: f64 = sounding.pilots.iter_mut().map(|pilot| pilot.next().re).sum();
            sum += (sounding.wave * sounding.carrier.next()).re + sounding.pilot * pilots;
        }
        sum as f32
    }

    pub fn is_silent(&self) -> bool {
        self.tones.iter().all(|tone| tone.wave.norm() < SILENT && tone.pilot < SILENT)
    }
}
