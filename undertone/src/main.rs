#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod cancel;
mod fade;
mod filters;
mod former;
mod hearing;
mod icon;
mod matching;
mod messages;
mod microphone;
mod noise;
mod playback;
mod random;
mod settings;
mod spectrum;
mod start;
mod tap;
mod tray;
mod update;
mod window;

use std::time::{Duration, SystemTime};
use std::{env, fs};

use anyhow::Context as _;

use playback::Playback;
use settings::Settings;
use start::Options;
use widget_shell::instance::{self, Call, Instance};
use window::Start;

const QUIT_PATIENCE: Duration = Duration::from_secs(8);

fn main() -> anyhow::Result<()> {
    let options = Options::read(env::args().skip(1));
    if options.shows_version {
        println!("{}", update::current_version());
        return Ok(());
    }
    let folder = settings::folder().context("there's no folder for settings")?;
    former::take_over(&folder, QUIT_PATIENCE);
    fs::create_dir_all(&folder)?;
    if options.quits || options.updated_from.is_some() {
        instance::quit_first(&folder, QUIT_PATIENCE)?;
    }
    if options.quits {
        return Ok(());
    }
    let Some(instance) = Instance::first(&folder)? else {
        instance::call_first(&folder, Call::Show)?;
        return Ok(());
    };
    let mut settings = Settings::load(&folder);
    if options.is_by_hand() {
        settings.is_hidden = false;
    }
    if settings.start_at_login
        && let Err(error) = autostart::set(true)
    {
        eprintln!("can't start at login: {error}");
    }
    let seed = SystemTime::UNIX_EPOCH.elapsed().map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let playback = Playback::start(settings.sound, settings.volume, seed)?;
    if options.is_paused {
        playback.pause(0.0);
    } else if options.is_login {
        playback.play(settings.login_fade_seconds as f32);
    } else {
        playback.play(window::SHORT_FADE);
    }
    window::run(Start { options, folder, instance, settings, playback })
}
