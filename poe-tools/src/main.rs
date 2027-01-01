#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod messages;
mod python;
mod tools;
mod tray;
mod window;
mod wire;

use std::time::Duration;
use std::{env, fs};

use anyhow::Context as _;
use widget_shell::folders;
use widget_shell::instance::{self, Call, Instance};

const QUIT: &str = "--quit";
const QUIT_PATIENCE: Duration = Duration::from_secs(8);

fn main() -> anyhow::Result<()> {
    let folder = folders::config_home().context("there's no folder for settings")?;
    let folder = folder.join("poe-tools");
    fs::create_dir_all(&folder)?;
    if env::args().any(|argument| argument == QUIT) {
        return Ok(instance::quit_first(&folder, QUIT_PATIENCE)?);
    }
    match Instance::first(&folder)? {
        Some(instance) => window::run(folder, instance),
        None => Ok(instance::call_first(&folder, Call::Show)?),
    }
}
