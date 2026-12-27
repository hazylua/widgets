use std::path::{Path, PathBuf};
use std::{env, fs, io};

use serde::{Deserialize, Serialize};

use crate::noise::{Profile, Sound};

const PORTABLE_MARKER: &str = "portable.txt";

pub const FADES: [u32; 7] = [0, 10, 30, 60, 300, 600, 1800];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sound: Sound,
    pub matched: Option<Profile>,
    pub volume: f32,
    pub login_fade_seconds: u32,
    pub start_at_login: bool,
    pub keep_on_top: bool,
    pub check_for_updates: bool,
    pub is_hidden: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sound: Sound::default(),
            matched: None,
            volume: 0.5,
            login_fade_seconds: 60,
            start_at_login: true,
            keep_on_top: false,
            check_for_updates: true,
            is_hidden: false,
        }
    }
}

impl Settings {
    pub fn load(folder: &Path) -> Self {
        let text = fs::read_to_string(file(folder)).unwrap_or_default();
        let mut settings: Self = toml::from_str(&text).unwrap_or_default();
        settings.volume = if settings.volume.is_finite() {
            settings.volume.clamp(0.0, 1.0)
        } else {
            Self::default().volume
        };
        settings.login_fade_seconds = settings.login_fade_seconds.min(FADES[FADES.len() - 1]);
        settings
    }

    pub fn save(&self, folder: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        let unfinished = folder.join("settings.toml.new");
        fs::write(&unfinished, text)?;
        fs::rename(unfinished, file(folder))
    }
}

fn file(folder: &Path) -> PathBuf {
    folder.join("settings.toml")
}

pub fn folder() -> Option<PathBuf> {
    portable().or_else(|| config_home().map(|home| home.join("undertone")))
}

fn portable() -> Option<PathBuf> {
    portable_in(env::current_exe().ok()?.parent()?)
}

fn portable_in(program_folder: &Path) -> Option<PathBuf> {
    program_folder.join(PORTABLE_MARKER).exists().then(|| program_folder.join("data"))
}

#[cfg(windows)]
pub fn config_home() -> Option<PathBuf> {
    env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(not(windows))]
pub fn config_home() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".config")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::BANDS;

    fn with_file(name: &str, text: &str, check: impl FnOnce(&Path)) {
        let folder = env::temp_dir().join(format!("undertone-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(file(&folder), text).unwrap();
        check(&folder);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn comes_back_as_it_was_saved() {
        with_file("saved", "", |folder| {
            assert_eq!(Settings::load(folder), Settings::default());
            let settings = Settings {
                sound: Sound::Matched(Profile([-3; BANDS])),
                matched: Some(Profile([-3; BANDS])),
                volume: 0.3,
                login_fade_seconds: 600,
                start_at_login: false,
                keep_on_top: true,
                check_for_updates: false,
                is_hidden: true,
            };
            settings.save(folder).unwrap();
            assert_eq!(Settings::load(folder), settings);
        });
    }

    #[test]
    fn a_file_edited_by_hand_cannot_break_the_sound() {
        with_file("loud", "volume = 40.0\nlogin_fade_seconds = 999999", |folder| {
            let settings = Settings::load(folder);
            assert_eq!((settings.volume, settings.login_fade_seconds), (1.0, 1800));
        });
        with_file("nan", "volume = nan", |folder| assert_eq!(Settings::load(folder).volume, 0.5));
        with_file("broken", "volume = [", |folder| {
            assert_eq!(Settings::load(folder), Settings::default());
        });
    }

    #[test]
    fn a_portable_copy_keeps_its_settings_beside_itself() {
        with_file("portable", "", |folder| {
            assert_eq!(portable_in(folder), None);
            fs::write(folder.join(PORTABLE_MARKER), "").unwrap();
            assert_eq!(portable_in(folder), Some(folder.join("data")));
        });
    }
}
