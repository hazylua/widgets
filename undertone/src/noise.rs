mod brown;
mod colors;
mod machines;
mod motion;
mod nature;

use serde::{Deserialize, Serialize};

use brown::{Bright, Brown, Deep};
use colors::{Blue, Flat, Green, Pink, Violet};
use machines::{Cabin, Fan, Train};
use nature::{Rain, Stream, Waves, Wind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Brown,
    Colors,
    Nature,
    Machines,
}

impl Section {
    pub const ALL: [Section; 4] =
        [Section::Brown, Section::Colors, Section::Nature, Section::Machines];

    pub fn of(sound: Sound) -> Self {
        Self::ALL
            .into_iter()
            .find(|section| section.sounds().contains(&sound))
            .unwrap_or(Section::Brown)
    }

    pub fn sounds(self) -> &'static [Sound] {
        match self {
            Section::Brown => &[Sound::Brown, Sound::Deep, Sound::Bright],
            Section::Colors => {
                &[Sound::White, Sound::Pink, Sound::Green, Sound::Blue, Sound::Violet]
            }
            Section::Nature => &[Sound::Waves, Sound::Rain, Sound::Wind, Sound::Stream],
            Section::Machines => &[Sound::Cabin, Sound::Fan, Sound::Train],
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
    ($($name:ident($voice:ident)),+ $(,)?) => {
        enum Voice {
            $($name($voice)),+
        }

        impl Voice {
            fn new(sound: Sound, place: Place) -> Self {
                match sound {
                    $(Sound::$name => Voice::$name($voice::new(place))),+
                }
            }

            fn next(&mut self) -> f32 {
                match self {
                    $(Voice::$name(voice) => voice.next()),+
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
}

#[cfg(test)]
mod tests;
