use std::path::Path;
use std::time::Duration;
use std::{fs, io};

use crate::{autostart, instance};
use widget_shell::folders::config_home;

const NAME: &str = "brown-noise-widget";
const KEPT: [&str; 2] = ["settings.toml", "window.ron"];

pub fn take_over(folder: &Path, patience: Duration) {
    let moved = config_home().map(|home| take_over_from(&home.join(NAME), folder, patience));
    for done in [moved.unwrap_or(Ok(())), autostart::turn_off_named(NAME)] {
        if let Err(error) = done {
            eprintln!("can't take over from {NAME}: {error}");
        }
    }
}

fn take_over_from(former: &Path, folder: &Path, patience: Duration) -> io::Result<()> {
    if !former.is_dir() {
        return Ok(());
    }
    instance::quit_first(former, patience)?;
    if !folder.exists() {
        fs::create_dir_all(folder)?;
        for name in KEPT.iter().filter(|name| former.join(name).exists()) {
            fs::copy(former.join(name), folder.join(name))?;
        }
    }
    fs::remove_dir_all(former)
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    #[test]
    fn keeps_the_settings_once() {
        let home = env::temp_dir().join(format!("undertone-former-{}", std::process::id()));
        let (former, folder) = (home.join(NAME), home.join("undertone"));
        let take_over = || take_over_from(&former, &folder, Duration::ZERO).unwrap();
        take_over();
        assert!(!folder.exists());

        for text in ["volume = 0.3", "volume = 0.9"] {
            fs::create_dir_all(former.join("update")).unwrap();
            fs::write(former.join("settings.toml"), text).unwrap();
            take_over();
            assert!(!former.exists());
            let kept = fs::read_to_string(folder.join("settings.toml")).unwrap();
            assert_eq!(kept, "volume = 0.3");
        }
        fs::remove_dir_all(home).unwrap();
    }
}
