use realfft::RealFftPlanner;

use crate::hearing::hann;
use crate::noise::{BANDS, Profile, SILENT_BAND, band_edges};

const FRAME_SECONDS: f64 = 0.17;
const LOUD_SHARE: f64 = 0.9;
const QUIET_SHARE: f64 = 0.1;
const ABOVE_QUIET: f64 = 3.0;
const LEAST_CHANGING: f64 = 0.2;
const LEAST_DECIBELS: f64 = -30.0;
const QUIETEST: f64 = 1e-10;

pub fn measure(samples: &[f32], rate: f64) -> Option<Profile> {
    let frames = frames(samples, rate);
    if frames.is_empty() {
        return None;
    }
    let level = |share: f64| -> [f64; BANDS] {
        std::array::from_fn(|band| {
            let mut powers: Vec<f64> = frames.iter().map(|frame| frame[band]).collect();
            powers.sort_by(f64::total_cmp);
            powers[(share * (powers.len() - 1) as f64) as usize]
        })
    };
    let (loud, quiet) = (level(LOUD_SHARE), level(QUIET_SHARE));
    let changing: [f64; BANDS] =
        std::array::from_fn(|band| (loud[band] - quiet[band] * ABOVE_QUIET).max(0.0));
    let sum = |powers: &[f64]| powers.iter().sum::<f64>();
    let is_steady = sum(&changing) < sum(&loud) * LEAST_CHANGING;
    let powers = if is_steady { loud } else { changing };
    let most = powers.iter().copied().fold(0.0, f64::max);
    (most > QUIETEST).then(|| {
        Profile(powers.map(|power| {
            let decibels = 10.0 * (power / most).log10();
            if decibels >= LEAST_DECIBELS { decibels.round() as i8 } else { SILENT_BAND }
        }))
    })
}

fn frames(samples: &[f32], rate: f64) -> Vec<[f64; BANDS]> {
    let length = (FRAME_SECONDS * rate) as usize;
    let transform = RealFftPlanner::<f64>::new().plan_fft_forward(length);
    let mut bins = transform.make_output_vec();
    let per_bin = rate / length as f64;
    samples
        .windows(length)
        .step_by(length / 2)
        .map(|frame| {
            let mut input: Vec<f64> = frame
                .iter()
                .enumerate()
                .map(|(index, &sample)| f64::from(sample) * hann(index, length))
                .collect();
            transform
                .process(&mut input, &mut bins)
                .expect("the buffers were made by this transform");
            let scale = 2.0 / (length as f64).powi(2);
            std::array::from_fn(|band| {
                let edges = band_edges(band);
                let powers = bins.iter().enumerate().map(|(bin, value)| {
                    let (low, high) = ((bin as f64 - 0.5) * per_bin, (bin as f64 + 0.5) * per_bin);
                    let inside = (high.min(edges.end) - low.max(edges.start)).max(0.0) / per_bin;
                    inside * value.norm_sqr() * scale
                });
                powers.sum()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::*;
    use crate::noise::{Noise, Sound};

    const RATE: f64 = 24_000.0;

    fn heard(sound: impl Fn(f64) -> f64, hiss: f32) -> Vec<f32> {
        let mut white = Noise::new(Sound::White, 5, RATE as f32);
        let samples = 0..(10.0 * RATE) as usize;
        samples.map(|index| sound(index as f64 / RATE) as f32 + white.next()[0] * hiss).collect()
    }

    fn beat(seconds: f64) -> f64 {
        let since_hit = (seconds * 2.0).fract() / 2.0;
        0.05 * (-since_hit / 0.12).exp() * (TAU * 55.0 * since_hit).sin()
    }

    fn band_at(hertz: f64) -> usize {
        (0..BANDS).find(|&band| band_edges(band).contains(&hertz)).unwrap()
    }

    #[test]
    fn a_beat_gives_its_bass_without_the_hiss_of_the_microphone() {
        let Profile(bands) = measure(&heard(beat, 0.05), RATE).unwrap();
        let loudest = bands.iter().position(|&level| level == 0).unwrap();
        assert!(loudest.abs_diff(band_at(55.0)) <= 1, "{bands:?}");
        assert!(bands[band_at(1000.0)..].iter().all(|&level| level == SILENT_BAND), "{bands:?}");
    }

    #[test]
    fn a_held_note_gives_its_pitch() {
        let note = |seconds: f64| {
            let turn = TAU * 660.0 * seconds + 3.0 * (TAU * 5.5 * seconds).sin();
            0.03 * turn.sin()
        };
        let Profile(bands) = measure(&heard(note, 0.02), RATE).unwrap();
        assert_eq!(bands[band_at(660.0)], 0, "{bands:?}");
        assert!(bands[..band_at(300.0)].iter().all(|&level| level < -15), "{bands:?}");
    }

    #[test]
    fn silence_has_no_profile() {
        assert_eq!(measure(&heard(|_| 0.0, 0.0), RATE), None);
        assert_eq!(measure(&[], RATE), None);
    }
}
