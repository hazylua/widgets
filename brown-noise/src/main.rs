#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod fade;
mod filters;
mod icon;
mod instance;
mod messages;
mod noise;
mod playback;
mod random;
mod settings;
mod spectrum;
mod tap;
mod tray;
mod window;

use std::time::{Duration, SystemTime};
use std::{env, fs};

use anyhow::Context as _;

use instance::{Call, Instance};
use playback::Playback;
use settings::Settings;
use window::Start;

const QUIT: &str = "--quit";
const QUIT_PATIENCE: Duration = Duration::from_secs(8);

fn main() -> anyhow::Result<()> {
    let is_login = env::args().any(|argument| argument == autostart::AT_LOGIN);
    let folder = settings::folder().context("there's no folder for settings")?;
    fs::create_dir_all(&folder)?;
    if env::args().any(|argument| argument == QUIT) {
        return Ok(instance::quit_first(&folder, QUIT_PATIENCE)?);
    }
    let Some(instance) = Instance::first(&folder)? else {
        instance::call_first(&folder, Call::Show)?;
        return Ok(());
    };
    let mut settings = Settings::load(&folder);
    if !is_login {
        settings.is_hidden = false;
    }
    if settings.start_at_login
        && let Err(error) = autostart::set(true)
    {
        eprintln!("can't start at login: {error}");
    }
    let seed = SystemTime::UNIX_EPOCH.elapsed().map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let playback = Playback::start(settings.sound, settings.volume, seed)?;
    if is_login {
        playback.play(settings.login_fade_seconds as f32);
    } else {
        playback.play(window::SHORT_FADE);
    }
    window::run(Start { is_login, folder, instance, settings, playback })
}
