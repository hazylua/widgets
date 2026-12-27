use super::*;
use crate::filters::LowPass;

const RATE: f32 = 48_000.0;
const SECONDS: usize = 40;

fn left(sound: Sound, rate: f32) -> Vec<f32> {
    let mut noise = Noise::new(sound, 7, rate);
    (0..SECONDS * rate as usize).map(|_| noise.next()[0]).collect()
}

fn decibels(samples: &[f32]) -> f64 {
    let power: f64 = samples.iter().map(|&sample| f64::from(sample).powi(2)).sum();
    10.0 * (power / samples.len() as f64).log10()
}

fn octave_above(samples: &[f32], low: f32) -> f64 {
    let size = 1 << 15;
    let mut planner = realfft::RealFftPlanner::<f32>::new();
    let transform = planner.plan_fft_forward(size);
    let mut power = 0.0;
    for part in samples.chunks_exact(size) {
        let mut input: Vec<f32> = part
            .iter()
            .enumerate()
            .map(|(index, sample)| {
                let turn = std::f32::consts::TAU * index as f32 / size as f32;
                sample * (0.5 - 0.5 * turn.cos())
            })
            .collect();
        let mut bins = transform.make_output_vec();
        transform.process(&mut input, &mut bins).unwrap();
        let bin = |hertz: f32| (hertz * size as f32 / RATE) as usize;
        power +=
            bins[bin(low)..bin(low * 2.0)].iter().map(|bin| f64::from(bin.norm_sqr())).sum::<f64>();
    }
    10.0 * power.log10()
}

fn as_heard(samples: &[f32]) -> f64 {
    let mut bass = LowPass::new(120.0, RATE);
    let heard: Vec<f32> = samples.iter().map(|&sample| sample - bass.next(sample)).collect();
    decibels(&heard)
}

#[test]
fn brown_loses_three_decibels_per_octave_band() {
    let samples = left(Sound::Brown, RATE);
    for low in [100.0, 400.0, 1600.0] {
        let drop = octave_above(&samples, low) - octave_above(&samples, low * 2.0);
        assert!((drop - 3.0).abs() < 0.8, "{drop} at {low}");
    }
}

#[test]
fn deep_has_less_treble_and_bright_has_more() {
    let treble = |sound| octave_above(&left(sound, RATE), 3200.0);
    let brown = treble(Sound::Brown);
    assert!(treble(Sound::Deep) < brown - 6.0);
    assert!(treble(Sound::Bright) > brown + 6.0);
}

#[test]
fn no_sound_clips_or_is_much_louder_than_brown() {
    let brown = as_heard(&left(Sound::Brown, RATE));
    for sound in Sound::ALL {
        let samples = left(sound, RATE);
        let peak = samples.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let heard = as_heard(&samples) - brown;
        println!("{sound:?}: peak {peak:.2}, level {:.1}, heard {heard:+.1}", decibels(&samples));
        assert!(peak < 1.0, "{sound:?} peaks at {peak}");
        assert!(heard < 2.0, "{sound:?} is {heard} dB louder");
    }
}

#[test]
fn sounds_alike_at_every_sample_rate() {
    for sound in Sound::ALL {
        let at = |rate| decibels(&left(sound, rate));
        assert!((at(44_100.0) - at(96_000.0)).abs() < 1.0, "{sound:?}");
    }
}

#[test]
fn left_and_right_differ() {
    let mut noise = Noise::new(Sound::Brown, 7, RATE);
    let (mut together, mut power) = (0.0, 0.0);
    for _ in 0..SECONDS * RATE as usize {
        let [left, right] = noise.next().map(f64::from);
        together += left * right;
        power += left * left;
    }
    assert!((together / power).abs() < 0.2);
}
