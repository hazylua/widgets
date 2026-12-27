use super::*;
use crate::hearing::a_weight;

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

fn spectrum(samples: &[f32], rate: f32) -> Vec<(f64, f64)> {
    let size = 1 << 15;
    let transform = realfft::RealFftPlanner::<f32>::new().plan_fft_forward(size);
    let mut power = vec![0.0; size / 2 + 1];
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
        for (sum, bin) in power.iter_mut().zip(bins) {
            *sum += f64::from(bin.norm_sqr());
        }
    }
    let scale = 8.0 / 3.0 / (size as f64).powi(2) / (samples.len() / size) as f64 * 2.0;
    let hertz = |bin: usize| bin as f64 * f64::from(rate) / size as f64;
    power.into_iter().enumerate().map(|(bin, power)| (hertz(bin), power * scale)).collect()
}

fn octave_above(spectrum: &[(f64, f64)], low: f64) -> f64 {
    let band = spectrum.iter().filter(|(hertz, _)| (low..low * 2.0).contains(hertz));
    10.0 * band.map(|(_, power)| power).sum::<f64>().log10()
}

fn as_heard(spectrum: &[(f64, f64)]) -> f64 {
    let heard = spectrum.iter().filter(|(hertz, _)| *hertz < 20_000.0);
    10.0 * heard.map(|&(hertz, power)| power * a_weight(hertz).powi(2)).sum::<f64>().log10()
}

fn sounds() -> impl Iterator<Item = Sound> {
    Color::ALL.into_iter().flat_map(|color| color.presets()).copied()
}

#[test]
fn each_color_has_its_slope() {
    for (sound, slope) in [
        (Sound::Brown, -3.0),
        (Sound::Pink, 0.0),
        (Sound::White, 3.0),
        (Sound::Blue, 6.0),
        (Sound::Violet, 9.0),
    ] {
        let spectrum = spectrum(&left(sound, RATE), RATE);
        for low in [100.0, 400.0, 1600.0] {
            let rise = octave_above(&spectrum, low * 2.0) - octave_above(&spectrum, low);
            assert!((rise - slope).abs() < 0.8, "{sound:?} rises {rise} at {low}");
        }
    }
}

#[test]
fn deep_has_less_treble_and_bright_has_more() {
    let treble = |sound| octave_above(&spectrum(&left(sound, RATE), RATE), 3200.0);
    let brown = treble(Sound::Brown);
    assert!(treble(Sound::Deep) < brown - 6.0);
    assert!(treble(Sound::Bright) > brown + 6.0);
}

#[test]
fn soft_presets_have_less_treble() {
    let treble = |sound| {
        let spectrum = spectrum(&left(sound, RATE), RATE);
        octave_above(&spectrum, 6400.0) - octave_above(&spectrum, 400.0)
    };
    for (plain, soft) in [
        (Sound::White, Sound::SoftWhite),
        (Sound::Pink, Sound::SoftPink),
        (Sound::Green, Sound::SoftGreen),
        (Sound::Blue, Sound::SoftBlue),
        (Sound::Violet, Sound::SoftViolet),
    ] {
        assert!(treble(soft) < treble(plain) - 6.0, "{soft:?}");
    }
}

#[test]
fn no_sound_clips_or_is_much_louder_than_brown() {
    let brown = as_heard(&spectrum(&left(Sound::Brown, RATE), RATE));
    for sound in sounds() {
        let samples = left(sound, RATE);
        let peak = samples.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let heard = as_heard(&spectrum(&samples, RATE)) - brown;
        println!("{sound:?}: peak {peak:.2}, level {:.1}, heard {heard:+.1}", decibels(&samples));
        assert!(peak < 1.0, "{sound:?} peaks at {peak}");
        assert!(heard < 3.0, "{sound:?} is {heard} dB louder");
    }
}

#[test]
fn sounds_alike_at_every_sample_rate() {
    for sound in sounds() {
        let at = |rate| as_heard(&spectrum(&left(sound, rate), rate));
        let apart = at(44_100.0) - at(96_000.0);
        assert!(apart.abs() < 1.0, "{sound:?} is {apart} dB apart");
    }
}

#[test]
fn every_sound_is_a_preset_of_one_color() {
    for color in Color::ALL {
        for &sound in color.presets() {
            assert_eq!(Color::of(sound), Some(color));
        }
    }
    assert_eq!(sounds().count(), 23);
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

fn matched(decibels: &[(usize, i8)]) -> Profile {
    let mut bands = [SILENT_BAND; BANDS];
    for &(band, level) in decibels {
        bands[band] = level;
    }
    Profile(bands)
}

#[test]
fn a_matched_noise_has_the_levels_of_its_profile() {
    let levels = [(2, 0), (3, -3), (4, -12), (12, -20)];
    let spectrum = spectrum(&left(Sound::Matched(matched(&levels)), RATE), RATE);
    let level = |band| {
        let edges = band_edges(band);
        let inside = spectrum.iter().filter(|(hertz, _)| edges.contains(hertz));
        10.0 * inside.map(|(_, power)| power).sum::<f64>().log10()
    };
    for (band, wanted) in levels {
        let apart = level(band) - level(2) - f64::from(wanted);
        assert!(apart.abs() < 3.0, "band {band} is {apart} dB off");
    }
    assert!(level(20) - level(2) < -40.0);
}

#[test]
fn a_matched_noise_neither_clips_nor_is_louder_than_brown() {
    let brown = as_heard(&spectrum(&left(Sound::Brown, RATE), RATE));
    println!("brown {brown}");
    for levels in [&[(1, 0), (2, 0)][..], &[(15, 0)], &[(3, -10), (20, 0), (25, 0)], &[]] {
        let samples = left(Sound::Matched(matched(levels)), RATE);
        let peak = samples.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!(peak < 1.0, "{levels:?} peaks at {peak}");
        let heard = as_heard(&spectrum(&samples, RATE)) - brown;
        assert!(heard < 1.0, "{levels:?} is {heard} dB louder");
    }
}
