use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

use anyhow::{Context as _, ensure};

use crate::messages::message;
use crate::start::VERSION;
use crate::update::Release;
use crate::update::package::Restart;

const PROGRAM: &str = "brown-noise";
const BESIDE_IT: [&str; 4] =
    ["README.txt", "LICENSE.txt", "licenses/Apache-2.0.txt", "licenses/Rust-crates.txt"];

pub fn with(
    archive: &Path,
    release: &Release,
    program: &Path,
    _folder: &Path,
    restart: Restart,
) -> anyhow::Result<Command> {
    let unpacked = unpack(archive)?;
    let version = Command::new(unpacked.join(PROGRAM)).arg(VERSION).output()?.stdout;
    let expected = release.version.to_string();
    ensure!(version.trim_ascii() == expected.as_bytes(), message!("update.unusable"));

    let program_folder = program.parent().context("a program is in a folder")?;
    for name in BESIDE_IT {
        let old = program_folder.join(name);
        if old.exists() {
            swap(&unpacked.join(name), &old)?;
        }
    }
    swap(&unpacked.join(PROGRAM), program)?;
    let mut command = Command::new(program);
    command.args(restart.options());
    Ok(command)
}

fn unpack(archive: &Path) -> anyhow::Result<PathBuf> {
    let name = archive.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let folder = archive.with_file_name(name.trim_end_matches(".tar.gz"));
    let parent = archive.parent().context("a download is in a folder")?;
    let done = Command::new("tar").arg("-xzf").arg(archive).arg("-C").arg(parent).status()?;
    ensure!(done.success(), message!("update.notUnpacked"));
    Ok(folder)
}

fn swap(new: &Path, old: &Path) -> io::Result<()> {
    let mut beside = old.as_os_str().to_owned();
    beside.push(".new");
    let copied = fs::copy(new, &beside).and_then(|_| fs::rename(&beside, old));
    if copied.is_err() {
        let _was_never_made = fs::remove_file(&beside);
    }
    copied
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;
    use crate::update::Version;

    fn archive(folder: &Path, version: &str) -> PathBuf {
        let name = "brown-noise-9.9.9-linux";
        let packed = folder.join(name);
        fs::create_dir_all(packed.join("licenses")).unwrap();
        let program = packed.join(PROGRAM);
        fs::write(&program, format!("#!/bin/sh\necho {version}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        for name in BESIDE_IT {
            fs::write(packed.join(name), "new").unwrap();
        }
        let archive = folder.join(format!("{name}.tar.gz"));
        let mut tar = Command::new("tar");
        tar.arg("-czf").arg(&archive).arg("-C").arg(folder).arg(name);
        assert!(tar.status().unwrap().success());
        fs::remove_dir_all(packed).unwrap();
        archive
    }

    fn update(name: &str, version: &str, check: impl FnOnce(&Path, anyhow::Result<Command>)) {
        let folder = env::temp_dir().join(format!("brown-noise-{name}-{}", std::process::id()));
        let installed = folder.join("installed");
        fs::create_dir_all(&installed).unwrap();
        fs::write(installed.join("renamed"), "old").unwrap();
        fs::write(installed.join("README.txt"), "old").unwrap();
        let archive = archive(&folder, version);
        let version = Version::parse("9.9.9").unwrap();
        let release = Release { version, url: String::new(), sha256: [0; 32] };
        let restart = Restart { is_playing: true };
        let command = with(&archive, &release, &installed.join("renamed"), &folder, restart);
        check(&installed, command);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn replaces_the_program_and_only_the_files_it_has() {
        update("replace", "9.9.9", |installed, command| {
            let answer = command.unwrap().output().unwrap();
            assert_eq!(answer.stdout, b"9.9.9\n");
            assert_eq!(fs::read_to_string(installed.join("README.txt")).unwrap(), "new");
            assert_eq!(fs::read_dir(installed).unwrap().count(), 2);
        });
    }

    #[test]
    fn a_program_that_does_not_run_replaces_nothing() {
        update("unusable", "broken", |installed, command| {
            assert!(command.is_err());
            assert_eq!(fs::read_to_string(installed.join("renamed")).unwrap(), "old");
            assert_eq!(fs::read_to_string(installed.join("README.txt")).unwrap(), "old");
        });
    }
}
