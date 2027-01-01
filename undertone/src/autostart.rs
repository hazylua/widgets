use std::path::Path;
use std::{env, io};

pub const AT_LOGIN: &str = "--at-login";

const NAME: &str = "undertone";

pub fn set(on: bool) -> io::Result<()> {
    let program = env::current_exe()?;
    if on { platform::turn_on(&program) } else { platform::turn_off(NAME) }
}

pub fn turn_off_named(name: &str) -> io::Result<()> {
    platform::turn_off(name)
}

#[cfg(windows)]
mod platform {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Output};

    use super::{AT_LOGIN, NAME, Path, env, io};

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn turn_on(program: &Path) -> io::Result<()> {
        turn_on_in(KEY, program)
    }

    pub fn turn_off(name: &str) -> io::Result<()> {
        turn_off_in(KEY, name)
    }

    fn turn_on_in(key: &str, program: &Path) -> io::Result<()> {
        let value = format!("\"{}\" {AT_LOGIN}", program.display());
        check(registry(&["add", key, "/v", NAME, "/t", "REG_SZ", "/d", &value, "/f"])?)
    }

    fn turn_off_in(key: &str, name: &str) -> io::Result<()> {
        if registry(&["query", key, "/v", name])?.status.success() {
            check(registry(&["delete", key, "/v", name, "/f"])?)?;
        }
        Ok(())
    }

    fn check(done: Output) -> io::Result<()> {
        if done.status.success() {
            return Ok(());
        }
        Err(io::Error::other(String::from_utf8_lossy(&done.stderr).trim().to_owned()))
    }

    fn registry(arguments: &[&str]) -> io::Result<Output> {
        let windows = env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
        Command::new(Path::new(&windows).join("System32").join("reg.exe"))
            .args(arguments)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn turns_on_and_off() {
            let key = format!(r"HKCU\Software\undertone-test-{}", std::process::id());
            turn_on_in(&key, Path::new(r"C:\Some folder\undertone.exe")).unwrap();
            let found = registry(&["query", &key, "/v", NAME]).unwrap();
            let text = String::from_utf8_lossy(&found.stdout).into_owned();
            assert!(text.contains(r#""C:\Some folder\undertone.exe" --at-login"#), "{text}");
            turn_off_in(&key, NAME).unwrap();
            assert!(!registry(&["query", &key, "/v", NAME]).unwrap().status.success());
            turn_off_in(&key, NAME).unwrap();
            check(registry(&["delete", &key, "/f"]).unwrap()).unwrap();
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::fs;
    use std::path::PathBuf;

    use super::{AT_LOGIN, NAME, Path, io};
    use widget_shell::folders::config_home;

    pub fn turn_on(program: &Path) -> io::Result<()> {
        let file = file(NAME)?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, entry(program))
    }

    pub fn turn_off(name: &str) -> io::Result<()> {
        match fs::remove_file(file(name)?) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn file(name: &str) -> io::Result<PathBuf> {
        let home = config_home().ok_or(io::ErrorKind::NotFound)?;
        Ok(home.join("autostart").join(format!("{name}.desktop")))
    }

    fn entry(program: &Path) -> String {
        let program = quoted(&program.to_string_lossy());
        format!(
            "[Desktop Entry]\nType=Application\nName=undertone\nExec={program} {AT_LOGIN}\nTerminal=false\n"
        )
    }

    // https://specifications.freedesktop.org/desktop-entry-spec/latest/exec-variables.html
    fn quoted(path: &str) -> String {
        let mut quoted = String::from("\"");
        for letter in path.chars() {
            match letter {
                '"' | '`' | '$' => quoted.extend(['\\', '\\', letter]),
                '\\' => quoted.push_str(r"\\\\"),
                '%' => quoted.push_str("%%"),
                _ => quoted.push(letter),
            }
        }
        quoted + "\""
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn quotes_paths_as_the_desktop_entry_rules_ask() {
            let line = |path: &str| {
                let entry = entry(Path::new(path));
                entry.lines().find(|line| line.starts_with("Exec=")).unwrap().to_owned()
            };
            assert_eq!(line("/opt/my apps/noise"), r#"Exec="/opt/my apps/noise" --at-login"#);
            assert_eq!(line("/a$b/100%"), r#"Exec="/a\\$b/100%%" --at-login"#);
        }
    }
}
