use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::mpsc::{self, Sender};

use realfft::num_complex::Complex64;

use super::*;
use crate::tap::Tap;

const RATE: f32 = 48_000.0;

fn player() -> (Player, Sender<Change>) {
    let shared = Arc::new(Shared {
        tap: Tap::new(16),
        rate: AtomicU32::new(0),
        seconds_left: AtomicU32::new(0),
        is_silent: AtomicBool::new(true),
        is_open: AtomicBool::new(false),
        times_opened: AtomicU32::new(0),
        problem: Mutex::new(None),
    });
    let (changes, incoming) = mpsc::channel();
    (Player::new(Sound::Brown, 1.0, 3, incoming, shared), changes)
}

fn run(player: &mut Player, seconds: f32) -> Vec<f32> {
    let mut samples = Vec::new();
    for _ in 0..(seconds * 100.0) as usize {
        player.start_block();
        samples.extend((0..(player.rate / 100.0) as usize).map(|_| player.next()[0]));
        player.end_block();
    }
    samples
}

fn level(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

fn largest_step(samples: &[f32]) -> f32 {
    samples.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn is_silent_until_it_plays_and_after_it_pauses() {
    let (mut player, changes) = player();
    assert_eq!(level(&run(&mut player, 0.2)), 0.0);
    changes.send(Change::Play { fade_seconds: 1.0 }).unwrap();
    run(&mut player, 1.0);
    assert!(level(&run(&mut player, 1.0)) > 0.05);
    assert!(!player.shared.is_silent.load(Ordering::Relaxed));
    changes.send(Change::Pause { fade_seconds: 0.5 }).unwrap();
    run(&mut player, 0.6);
    assert_eq!(level(&run(&mut player, 0.2)), 0.0);
    assert!(player.shared.is_silent.load(Ordering::Relaxed));
}

#[test]
fn a_slow_fade_gets_louder_all_the_way() {
    let (mut player, changes) = player();
    changes.send(Change::Play { fade_seconds: 60.0 }).unwrap();
    let levels: Vec<f32> = (0..6).map(|_| level(&run(&mut player, 10.0))).collect();
    assert!(levels.is_sorted(), "{levels:?}");
    assert!(levels[0] < levels[5] / 100.0, "{levels:?}");
}

#[test]
fn nothing_clicks_when_the_sound_or_device_changes() {
    let (mut player, changes) = player();
    changes.send(Change::Play { fade_seconds: 0.0 }).unwrap();
    let usual = largest_step(&run(&mut player, 5.0));
    changes.send(Change::Sound(Sound::Deep)).unwrap();
    changes.send(Change::Volume(0.2)).unwrap();
    assert!(largest_step(&run(&mut player, 1.0)) < usual * 1.3);
    player.open_at(RATE * 2.0);
    changes.send(Change::Volume(1.0)).unwrap();
    let after = run(&mut player, 1.0);
    assert!(after[0].abs() < 0.001 && largest_step(&after) < usual * 1.3);
}

#[test]
fn volume_changes_what_is_heard_but_not_what_is_drawn() {
    let (mut player, changes) = player();
    changes.send(Change::Play { fade_seconds: 0.0 }).unwrap();
    changes.send(Change::Volume(0.0)).unwrap();
    run(&mut player, 1.0);
    assert!(level(&run(&mut player, 1.0)) < 1e-6);
    let mut drawn = [0.0; 16];
    player.shared.tap.copy_latest(&mut drawn);
    assert!(level(&drawn) > 0.0);
}

#[test]
fn canceling_goes_on_while_the_noise_is_paused_and_ignores_the_volume() {
    let (mut player, changes) = player();
    let drive = Arc::new(Drive::silent([100.0].into_iter()));
    drive.tones[0].set_wave(Complex64::new(0.1, 0.0));
    changes.send(Change::Volume(0.0)).unwrap();
    changes.send(Change::Drive(Arc::clone(&drive))).unwrap();
    run(&mut player, 0.5);
    assert!((level(&run(&mut player, 1.0)) - 0.1 * FRAC_1_SQRT_2).abs() < 0.001);
    assert!(!player.shared.is_silent.load(Ordering::Relaxed));
    drive.silence();
    run(&mut player, 1.0);
    assert!(player.shared.is_silent.load(Ordering::Relaxed));
}

#[test]
fn the_noise_comes_back_after_the_last_hush() {
    let (mut player, changes) = player();
    changes.send(Change::Play { fade_seconds: 0.0 }).unwrap();
    let usual = level(&run(&mut player, 5.0));
    for change in [Change::Hush, Change::Hush, Change::EndHush] {
        changes.send(change).unwrap();
        run(&mut player, 1.0);
        assert!(level(&run(&mut player, 1.0)) < usual / 500.0);
    }
    changes.send(Change::EndHush).unwrap();
    run(&mut player, 1.0);
    assert!((level(&run(&mut player, 5.0)) / usual - 1.0).abs() < 0.3);
}
