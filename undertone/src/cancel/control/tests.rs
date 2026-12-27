use super::*;
use crate::cancel::drive::Voice;
use crate::noise::{Noise, Sound};

const MICROPHONE_RATE: u32 = 8000;
const SPEAKER_RATE: f64 = 11_025.0;

struct Room {
    hum: fn(f64) -> f64,
    delay: fn(f64) -> f64,
    speaker_gain: f32,
    noise: f32,
}

const ROOM: Room = Room {
    hum: |seconds| 0.02 * (TAU * 119.93 * seconds).sin(),
    delay: |_| 0.09,
    speaker_gain: 0.3,
    noise: 0.02,
};

struct Outcome {
    failure: Option<Failure>,
    before: f64,
    after: f64,
    loudest_drive: f32,
    control: Control,
}

impl Outcome {
    fn decibels(&self) -> f64 {
        20.0 * (self.after / self.before).log10()
    }
}

fn run(room: &Room, seconds: f64) -> Outcome {
    let rate = f64::from(MICROPHONE_RATE);
    let mut control = Control::new(MICROPHONE_RATE);
    let mut noise = Noise::new(Sound::Brown, 9, MICROPHONE_RATE as f32);
    let mut voice: Option<(Arc<Drive>, Voice)> = None;
    let mut played: Vec<f32> = Vec::new();
    let mut heard = Vec::new();
    let mut failure = None;
    for index in 0..(seconds * rate) as usize {
        let time = index as f64 / rate;
        while (played.len() as f64) < (time + 0.01) * SPEAKER_RATE {
            played.push(voice.as_mut().map_or(0.0, |(_, voice)| voice.next()));
        }
        let at = |seconds: f64| {
            let place = seconds * SPEAKER_RATE;
            if place < 0.0 {
                return 0.0;
            }
            let (whole, part) = (place as usize, place.fract() as f32);
            played[whole] * (1.0 - part) + played[whole + 1] * part
        };
        let arrived = time - (room.delay)(time);
        let speaker = (at(arrived) + 0.4 * at(arrived - 0.0037)) * room.speaker_gain;
        let sample = (room.hum)(time) as f32 + speaker + noise.next()[0] * room.noise;
        heard.push(sample);
        if let Err(cause) = control.hear(sample) {
            failure = Some(cause);
            break;
        }
        if let Some(drive) = control.drive()
            && voice.as_ref().is_none_or(|(playing, _)| !Arc::ptr_eq(playing, drive))
        {
            voice = Some((Arc::clone(drive), Voice::new(Arc::clone(drive), SPEAKER_RATE as f32)));
        }
    }
    let level = |samples: &[f32]| {
        let powers = (90..150).map(|hertz| hums::level_at(samples, f64::from(hertz), rate));
        powers.map(|level| level.norm_sqr()).sum::<f64>().sqrt()
    };
    let window = 4 * MICROPHONE_RATE as usize;
    Outcome {
        failure,
        before: level(&heard[..window]),
        after: level(&heard[heard.len() - window..]),
        loudest_drive: played.iter().fold(0.0, |most, sample| most.max(sample.abs())),
        control,
    }
}

#[test]
fn a_hum_gets_quieter() {
    let outcome = run(&ROOM, 20.0);
    assert_eq!(outcome.control.stage(), Stage::Canceling);
    assert!(outcome.decibels() < -15.0, "{} dB", outcome.decibels());
    let shown = f64::from(outcome.control.reductions()[0].decibels);
    assert!((shown - outcome.decibels()).abs() < 4.0, "{shown} and {}", outcome.decibels());
}

#[test]
fn works_at_any_delay() {
    for delay in [|_| 0.012, |_| 0.05, |_| 0.21, |_| 0.35] {
        let outcome = run(&Room { delay, ..ROOM }, 25.0);
        assert!(outcome.decibels() < -12.0, "{} dB at {} s", outcome.decibels(), delay(0.0));
    }
}

#[test]
fn follows_a_hum_that_changes_speed() {
    let hum = |seconds: f64| 0.02 * (TAU * 120.0 * seconds + 2.0 * (seconds * 0.3).sin()).sin();
    let outcome = run(&Room { hum, ..ROOM }, 40.0);
    assert!(outcome.decibels() < -10.0, "{} dB", outcome.decibels());
}

#[test]
fn a_microphone_with_its_own_clock_does_not_undo_it() {
    let outcome = run(&Room { delay: |seconds| 0.09 + seconds * 1e-4, ..ROOM }, 120.0);
    assert_eq!(outcome.control.stage(), Stage::Canceling);
    assert!(outcome.decibels() < -12.0, "{} dB", outcome.decibels());
}

#[test]
fn recovers_when_the_sound_skips() {
    let delay = |seconds: f64| if seconds < 15.0 { 0.09 } else { 0.0942 };
    let outcome = run(&Room { delay, ..ROOM }, 45.0);
    assert_eq!((outcome.failure.clone(), outcome.control.stage()), (None, Stage::Canceling));
    assert!(outcome.decibels() < -12.0, "{} dB", outcome.decibels());
}

#[test]
fn says_why_it_cannot_cancel() {
    let quiet = run(&Room { hum: |_| 0.0, ..ROOM }, 10.0);
    assert_eq!(quiet.failure, Some(Failure::NoHum));
    let deaf = run(&Room { speaker_gain: 0.0, ..ROOM }, 10.0);
    assert_eq!(deaf.failure, Some(Failure::SpeakersNotHeard));
    let weak = run(&Room { speaker_gain: 0.02, noise: 0.0005, ..ROOM }, 10.0);
    assert_eq!(weak.failure, Some(Failure::SpeakersTooQuiet));
}

#[test]
fn gives_up_when_it_cannot_make_the_hum_quieter() {
    let delay = |seconds: f64| 0.09 + 0.004 * (seconds * 4.0).sin();
    let outcome = run(&Room { delay, ..ROOM }, 120.0);
    assert!(outcome.failure.is_some());
    assert!(outcome.loudest_drive < 0.4, "{}", outcome.loudest_drive);
}
