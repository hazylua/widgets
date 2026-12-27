use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Error, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

use super::player::Player;
use super::{Problem, Shared};

pub fn open(
    player: &Arc<Mutex<Player>>,
    shared: &Shared,
    on_lost: impl FnMut() + Send + 'static,
) -> Result<Stream, Problem> {
    let device = cpal::default_host().default_output_device().ok_or(Problem::NoDevice)?;
    let supported = device.default_output_config().map_err(problem)?;
    let config = supported.config();
    shared.rate.store(config.sample_rate, Ordering::Relaxed);
    let rate = config.sample_rate as f32;
    player.lock().unwrap_or_else(PoisonError::into_inner).open_at(rate);

    let player = Arc::clone(player);
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, config, player, on_lost),
        SampleFormat::F64 => build::<f64>(&device, config, player, on_lost),
        SampleFormat::I32 => build::<i32>(&device, config, player, on_lost),
        SampleFormat::I24 => build::<cpal::I24>(&device, config, player, on_lost),
        SampleFormat::I16 => build::<i16>(&device, config, player, on_lost),
        SampleFormat::U8 => build::<u8>(&device, config, player, on_lost),
        other => return Err(Problem::Refused(other.to_string())),
    }
    .map_err(problem)?;
    stream.play().map_err(problem)?;
    Ok(stream)
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    player: Arc<Mutex<Player>>,
    mut on_lost: impl FnMut() + Send + 'static,
) -> Result<Stream, Error> {
    let channels = usize::from(config.channels);
    device.build_output_stream(
        config,
        move |output: &mut [T], _| {
            let mut player = player.lock().unwrap_or_else(PoisonError::into_inner);
            player.start_block();
            for frame in output.chunks_mut(channels) {
                write_frame(frame, player.next());
            }
            player.end_block();
        },
        move |error| match error.kind() {
            ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => {}
            _ => on_lost(),
        },
        None,
    )
}

fn write_frame<T: SizedSample + FromSample<f32>>(frame: &mut [T], [left, right]: [f32; 2]) {
    match frame {
        [only] => *only = T::from_sample((left + right) / 2.0),
        [first, second, rest @ ..] => {
            *first = T::from_sample(left);
            *second = T::from_sample(right);
            rest.fill(T::EQUILIBRIUM);
        }
        [] => {}
    }
}

fn problem(error: Error) -> Problem {
    match error.kind() {
        ErrorKind::DeviceNotAvailable => Problem::NoDevice,
        _ => Problem::Refused(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_every_channel_layout() {
        let mut mono = [9.0_f32];
        write_frame(&mut mono, [0.2, 0.4]);
        assert!((mono[0] - 0.3).abs() < 1e-6);
        let mut surround = [9.0_f32; 6];
        write_frame(&mut surround, [0.2, 0.4]);
        assert_eq!(surround, [0.2, 0.4, 0.0, 0.0, 0.0, 0.0]);
        let mut whole = [9_i16; 2];
        write_frame(&mut whole, [0.0, 2.0]);
        assert_eq!(whole, [0, i16::MAX]);
    }
}
