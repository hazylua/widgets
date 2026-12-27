mod brown;
mod colors;
mod machines;
mod matched;
mod motion;
mod nature;
mod presets;

use serde::{Deserialize, Serialize};

use brown::{Bright, Brown, Deep};
use colors::{Blue, Flat, Green, Pink, Violet};
use machines::{Cabin, Fan, Train};
use matched::Matched;
pub use matched::{BANDS, Profile, SILENT_BAND, band_edges};
use nature::{Rain, Stream, Waves, Wind};
use presets::{Soft, Source, Swell};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sound {
    #[default]
    Brown,
    Deep,
    Bright,
    White,
    Pink,
    Green,
    Blue,
    Violet,
    Waves,
    Rain,
    Wind,
    Stream,
    Cabin,
    Fan,
    Train,
    SoftWhite,
    SoftPink,
    SoftGreen,
    SwellGreen,
    SoftBlue,
    SwellBlue,
    SoftViolet,
    SwellViolet,
    Matched(Profile),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    White,
    Violet,
    Blue,
    Green,
    Pink,
    Brown,
}

impl Color {
    pub const ALL: [Color; 6] =
        [Color::White, Color::Violet, Color::Blue, Color::Green, Color::Pink, Color::Brown];

    pub fn of(sound: Sound) -> Option<Self> {
        Self::ALL.into_iter().find(|color| color.presets().contains(&sound))
    }

    pub fn presets(self) -> &'static [Sound] {
        match self {
            Color::White => &[Sound::White, Sound::SoftWhite, Sound::Rain, Sound::Stream],
            Color::Violet => &[Sound::Violet, Sound::SoftViolet, Sound::SwellViolet],
            Color::Blue => &[Sound::Blue, Sound::SoftBlue, Sound::SwellBlue],
            Color::Green => &[Sound::Green, Sound::SoftGreen, Sound::SwellGreen],
            Color::Pink => &[Sound::Pink, Sound::SoftPink, Sound::Wind, Sound::Fan],
            Color::Brown => &[
                Sound::Brown,
                Sound::Deep,
                Sound::Bright,
                Sound::Waves,
                Sound::Cabin,
                Sound::Train,
            ],
        }
    }
}

impl Sound {
    fn level(self) -> f32 {
        match self {
            Sound::Brown => 0.20,
            Sound::Deep => 0.28,
            Sound::Bright => 0.18,
            Sound::White => 0.054,
            Sound::Pink => 0.06,
            Sound::Green => 0.06,
            Sound::Blue => 0.09,
            Sound::Violet => 0.057,
            Sound::Waves => 0.24,
            Sound::Rain => 0.074,
            Sound::Wind => 0.066,
            Sound::Stream => 0.13,
            Sound::Cabin => 0.18,
            Sound::Fan => 0.09,
            Sound::Train => 0.20,
            Sound::SoftWhite => 0.145,
            Sound::SoftPink => 0.109,
            Sound::SoftGreen => 0.066,
            Sound::SwellGreen => 0.074,
            Sound::SoftBlue => 0.43,
            Sound::SwellBlue => 0.107,
            Sound::SoftViolet => 0.345,
            Sound::SwellViolet => 0.069,
            Sound::Matched(profile) => profile.level(),
        }
    }
}

pub struct Noise {
    channels: [Channel; 2],
}

impl Noise {
    pub fn new(sound: Sound, seed: u64, rate: f32) -> Self {
        let channel = |side| Channel {
            voice: Voice::new(
                sound,
                Place { seed: seed.wrapping_add(side), side, shared: seed, rate },
            ),
            level: sound.level(),
        };
        Self { channels: [channel(0), channel(1)] }
    }

    pub fn next(&mut self) -> [f32; 2] {
        self.channels.each_mut().map(|channel| channel.voice.next() * channel.level)
    }
}

#[derive(Clone, Copy)]
struct Place {
    seed: u64,
    side: u64,
    shared: u64,
    rate: f32,
}

struct Channel {
    voice: Voice,
    level: f32,
}

macro_rules! voices {
    ($($name:ident($voice:ty)),+ $(,)?) => {
        enum Voice {
            $($name($voice),)+
            Matched(Matched),
        }

        impl Voice {
            fn new(sound: Sound, place: Place) -> Self {
                match sound {
                    $(Sound::$name => Voice::$name(<$voice>::new(place)),)+
                    Sound::Matched(profile) => Voice::Matched(Matched::new(profile, place)),
                }
            }

            fn next(&mut self) -> f32 {
                match self {
                    $(Voice::$name(voice) => voice.next(),)+
                    Voice::Matched(voice) => voice.next(),
                }
            }
        }
    };
}

voices! {
    Brown(Brown),
    Deep(Deep),
    Bright(Bright),
    White(Flat),
    Pink(Pink),
    Green(Green),
    Blue(Blue),
    Violet(Violet),
    Waves(Waves),
    Rain(Rain),
    Wind(Wind),
    Stream(Stream),
    Cabin(Cabin),
    Fan(Fan),
    Train(Train),
    SoftWhite(Soft<Flat>),
    SoftPink(Soft<Pink>),
    SoftGreen(Soft<Green>),
    SwellGreen(Swell<Green>),
    SoftBlue(Soft<Blue>),
    SwellBlue(Swell<Blue>),
    SoftViolet(Soft<Violet>),
    SwellViolet(Swell<Violet>),
}

#[cfg(test)]
mod tests;
