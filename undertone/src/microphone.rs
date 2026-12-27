use std::sync::mpsc::Sender;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Error, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};

use crate::playback::Problem;

pub type Heard = Result<Vec<f32>, Problem>;

pub struct Microphone {
    pub rate: u32,
    _stream: Stream,
}

impl Microphone {
    pub fn open(heard: Sender<Heard>) -> Result<Self, Problem> {
        let device = cpal::default_host().default_input_device().ok_or(Problem::NoDevice)?;
        let supported = device.default_input_config()?;
        let config = supported.config();
        let stream = match supported.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config, heard),
            SampleFormat::F64 => build::<f64>(&device, config, heard),
            SampleFormat::I32 => build::<i32>(&device, config, heard),
            SampleFormat::I24 => build::<cpal::I24>(&device, config, heard),
            SampleFormat::I16 => build::<i16>(&device, config, heard),
            SampleFormat::U8 => build::<u8>(&device, config, heard),
            other => return Err(Problem::Refused(other.to_string())),
        }?;
        stream.play()?;
        Ok(Self { rate: config.sample_rate, _stream: stream })
    }
}

fn build<T: SizedSample>(
    device: &cpal::Device,
    config: StreamConfig,
    heard: Sender<Heard>,
) -> Result<Stream, Error>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let failed = heard.clone();
    device.build_input_stream(
        config,
        move |input: &[T], _| {
            let _canceling_ended = heard.send(Ok(input.chunks(channels).map(mix).collect()));
        },
        move |error| match error.kind() {
            ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => {}
            _ => {
                let _canceling_ended = failed.send(Err(error.into()));
            }
        },
        None,
    )
}

fn mix<T: SizedSample>(frame: &[T]) -> f32
where
    f32: FromSample<T>,
{
    frame.iter().map(|&sample| f32::from_sample(sample)).sum::<f32>() / frame.len() as f32
}
