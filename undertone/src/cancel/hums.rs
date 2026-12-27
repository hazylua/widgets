use std::f64::consts::TAU;
use std::ops::Range;

use realfft::RealFftPlanner;
use realfft::num_complex::Complex64;

pub const MOST: usize = 4;
pub const SECONDS: f64 = 4.0;

const HERTZ: Range<f64> = 30.0..500.0;
const APART: f64 = 10.0;
const NEIGHBORS: Range<f64> = 1.5..12.0;
const ABOVE_NEIGHBORS: f64 = 60.0;
const QUIETEST: f64 = 1e-5;
const PIECE_SECONDS: f64 = 0.25;
const STEADY: f64 = 0.4;
const HEARD_SHARE: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hum {
    pub hertz: f64,
    pub level: f64,
}

pub fn find(samples: &[f32], rate: f64) -> Vec<Hum> {
    let powers = powers(samples);
    let per_bin = rate / samples.len() as f64;
    let bins = (HERTZ.start / per_bin) as usize..(HERTZ.end / per_bin) as usize;
    let mut found: Vec<Hum> = bins
        .filter(|&bin| stands_out(&powers, bin, per_bin))
        .map(|bin| (bin as f64 + off_center(&powers, bin)) * per_bin)
        .map(|hertz| Hum { hertz, level: level_at(samples, hertz, rate).norm() })
        .filter(|hum| hum.level > QUIETEST && is_steady(samples, *hum, rate))
        .collect();
    let heard = |hum: &Hum| hum.level * a_weight(hum.hertz);
    found.sort_by(|a, b| heard(b).total_cmp(&heard(a)));
    let quietest = found.first().map_or(0.0, heard) * HEARD_SHARE;
    let mut kept: Vec<Hum> = Vec::new();
    for hum in found {
        let is_apart = kept.iter().all(|other| (other.hertz - hum.hertz).abs() >= APART);
        if is_apart && heard(&hum) >= quietest && kept.len() < MOST {
            kept.push(hum);
        }
    }
    kept
}

pub fn level_at(samples: &[f32], hertz: f64, rate: f64) -> Complex64 {
    let mut sum = Complex64::ZERO;
    for (index, &sample) in samples.iter().enumerate() {
        let wave = Complex64::cis(-TAU * hertz * index as f64 / rate);
        sum += wave * f64::from(sample) * hann(index, samples.len());
    }
    sum * 2.0 / samples.len() as f64
}

pub fn hann(index: usize, length: usize) -> f64 {
    1.0 - (TAU * index as f64 / length as f64).cos()
}

fn powers(samples: &[f32]) -> Vec<f64> {
    let transform = RealFftPlanner::<f64>::new().plan_fft_forward(samples.len());
    let mut input: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(index, &sample)| f64::from(sample) * hann(index, samples.len()))
        .collect();
    let mut bins = transform.make_output_vec();
    transform.process(&mut input, &mut bins).expect("the buffers were made by this transform");
    bins.iter().map(|bin| bin.norm_sqr()).collect()
}

fn stands_out(powers: &[f64], bin: usize, per_bin: f64) -> bool {
    let is_top = powers[bin] > powers[bin - 1] && powers[bin] >= powers[bin + 1];
    if !is_top {
        return false;
    }
    let [near, far] = [NEIGHBORS.start, NEIGHBORS.end].map(|hertz| (hertz / per_bin) as usize);
    let below = bin.saturating_sub(far)..bin - near;
    let above = bin + near + 1..(bin + far + 1).min(powers.len());
    let mut neighbors: Vec<f64> = [&powers[below], &powers[above]].concat();
    neighbors.sort_by(f64::total_cmp);
    powers[bin] > neighbors[neighbors.len() / 2] * ABOVE_NEIGHBORS
}

fn off_center(powers: &[f64], bin: usize) -> f64 {
    let [left, top, right] = [bin - 1, bin, bin + 1].map(|bin| powers[bin].sqrt());
    if right > left {
        (2.0 * right - top) / (right + top)
    } else {
        (top - 2.0 * left) / (left + top)
    }
}

fn is_steady(samples: &[f32], hum: Hum, rate: f64) -> bool {
    samples
        .chunks_exact((PIECE_SECONDS * rate) as usize)
        .map(|piece| level_at(piece, hum.hertz, rate).norm() / hum.level)
        .all(|share| (STEADY..1.0 / STEADY).contains(&share))
}

// https://en.wikipedia.org/wiki/A-weighting#A
fn a_weight(hertz: f64) -> f64 {
    let square = hertz * hertz;
    let [first, second, third, fourth] =
        [20.6_f64, 107.7, 737.9, 12_194.0].map(|corner| square + corner * corner);
    1.2589 * 12_194_f64.powi(2) * square * square / (first * (second * third).sqrt() * fourth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::{Noise, Sound};

    const RATE: f64 = 8000.0;

    fn heard(tones: &[(f64, f64)], noise: f32) -> Vec<f32> {
        let mut brown = Noise::new(Sound::Brown, 5, RATE as f32);
        let samples = 0..(SECONDS * RATE) as usize;
        samples
            .map(|index| {
                let wave = |&(hertz, level): &(f64, f64)| {
                    level * (TAU * hertz * index as f64 / RATE + hertz).sin()
                };
                tones.iter().map(wave).sum::<f64>() as f32 + brown.next()[0] * noise
            })
            .collect()
    }

    #[test]
    fn finds_steady_hums_in_noise_and_how_loud_they_are() {
        let found = find(&heard(&[(59.97, 0.02), (120.31, 0.01), (302.6, 0.004)], 0.02), RATE);
        assert_eq!(found.len(), 3, "{found:?}");
        for (hertz, level) in [(59.97, 0.02), (120.31, 0.01), (302.6, 0.004)] {
            let hum = found.iter().find(|hum| (hum.hertz - hertz).abs() < 0.02);
            assert!(hum.is_some_and(|hum| (hum.level / level - 1.0).abs() < 0.1), "{found:?}");
        }
    }

    #[test]
    fn noise_has_no_hum() {
        assert_eq!(find(&heard(&[], 1.0), RATE), []);
    }

    #[test]
    fn a_beat_is_not_a_hum() {
        let mut samples = heard(&[(80.0, 0.1)], 0.01);
        for (index, sample) in samples.iter_mut().enumerate() {
            let since_beat = (index as f32 / RATE as f32 * 2.0).fract() / 2.0;
            *sample *= (-since_beat / 0.08).exp();
        }
        assert_eq!(find(&samples, RATE), []);
    }
}
