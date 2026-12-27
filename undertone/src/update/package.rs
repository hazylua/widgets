use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs, io, thread};

use anyhow::{Context as _, bail};

use super::{Release, current_version, replace};
use crate::messages::message;
use crate::start::{PAUSED, UPDATED_FROM};

const ATTEMPTS: u32 = 40;
const PAUSE: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug)]
pub struct Restart {
    pub is_playing: bool,
}

impl Restart {
    pub fn options(self) -> Vec<String> {
        let mut options = vec![UPDATED_FROM.to_owned(), current_version().to_owned()];
        if !self.is_playing {
            options.push(PAUSED.to_owned());
        }
        options
    }
}

pub struct Package {
    program: PathBuf,
    folder: PathBuf,
    downloads: PathBuf,
}

impl Package {
    pub fn for_this_program(folder: &Path) -> io::Result<Self> {
        Ok(Self::new(&env::current_exe()?, folder))
    }

    pub fn new(program: &Path, folder: &Path) -> Self {
        let downloads = folder.join("update");
        Self { program: program.to_owned(), folder: folder.to_owned(), downloads }
    }

    pub fn delete_downloads(&self) {
        for _ in 0..ATTEMPTS {
            match fs::remove_dir_all(&self.downloads) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => thread::sleep(PAUSE),
                _ => return,
            }
        }
        eprintln!("can't delete {}", self.downloads.display());
    }

    pub fn save(&self, name: &str, package: &[u8]) -> anyhow::Result<PathBuf> {
        let file = self.downloads.join(name);
        fs::create_dir_all(&self.downloads)?;
        fs::write(&file, package)?;
        Ok(file)
    }

    pub fn install(&self, file: &Path, release: &Release, restart: Restart) -> anyhow::Result<()> {
        let mut command: Command =
            replace::with(file, release, &self.program, &self.folder, restart)?;
        let mut successor = command.spawn().context(message!("update.notStarted"))?;
        let ended = successor.wait()?;
        bail!(message!("update.ended", status = ended))
    }
}
