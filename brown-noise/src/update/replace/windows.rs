use std::path::Path;
use std::process::Command;

use anyhow::Context as _;

use crate::update::package::Restart;
use crate::update::{Release, log};

const UNINSTALLER: &str = "unins000.exe";

pub fn with(
    installer: &Path,
    _release: &Release,
    program: &Path,
    folder: &Path,
    restart: Restart,
) -> anyhow::Result<Command> {
    let program_folder = program.parent().context("a program is in a folder")?;
    let mut command = Command::new(installer);
    command.args(options(program_folder, folder, restart));
    Ok(command)
}

fn options(program_folder: &Path, folder: &Path, restart: Restart) -> Vec<String> {
    let mut options = vec![
        "/VERYSILENT".to_owned(),
        "/SUPPRESSMSGBOXES".to_owned(),
        "/NORESTART".to_owned(),
        format!("/LOG={}", log(folder).display()),
        format!("/DIR={}", program_folder.display()),
        format!("/START={}", restart.options().join(" ")),
    ];
    if !program_folder.join(UNINSTALLER).exists() {
        options.push("/PORTABLE=yes".to_owned());
    }
    options
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use super::*;

    #[test]
    fn updates_the_folder_it_runs_from() {
        let folder = env::temp_dir().join(format!("brown-noise-options-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let portable = "/PORTABLE=yes".to_owned();
        let found = options(&folder, &folder, Restart { is_playing: false });
        assert!(found.contains(&format!("/DIR={}", folder.display())));
        assert!(found.contains(&portable));
        let start = format!("/START=--updated-from {} --paused", env!("CARGO_PKG_VERSION"));
        assert!(found.contains(&start));

        fs::write(folder.join(UNINSTALLER), "").unwrap();
        assert!(!options(&folder, &folder, Restart { is_playing: true }).contains(&portable));
        fs::remove_dir_all(&folder).unwrap();
    }
}
