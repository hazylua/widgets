use std::fs::File;
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use std::{env, thread};

use crate::messages::message;
use crate::wire::{Report, Request};

const STOP_PATIENCE: Duration = Duration::from_secs(5);

pub enum News {
    Report(Report),
    Ended,
}

pub struct Python {
    child: Child,
    requests: Option<ChildStdin>,
    news: Receiver<News>,
}

impl Python {
    pub fn start(output: &Path, wake: impl Fn() + Send + 'static) -> Result<Self, String> {
        let folder = folder();
        let program = program_in(&folder);
        if !program.exists() {
            return Err(message!("python.notSetUp", path = folder.display()));
        }
        Self::run(command(&program, &folder, output), output, wake)
            .map_err(|error| message!("python.notStarted", cause = error))
    }

    fn run(
        mut command: Command,
        output: &Path,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(log(output))?)
            .spawn()?;
        let requests = child.stdin.take();
        let reports = child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
        let (sender, news) = mpsc::channel();
        let listen = move || {
            for line in BufReader::new(reports).lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(report) => {
                        let _window_closed = sender.send(News::Report(report));
                    }
                    Err(error) => eprintln!("can't read a report: {error}"),
                }
                wake();
            }
            let _window_closed = sender.send(News::Ended);
            wake();
        };
        let python = Self { child, requests, news };
        thread::Builder::new().name("reports".to_owned()).spawn(listen)?;
        Ok(python)
    }

    pub fn news(&self) -> Option<News> {
        self.news.try_recv().ok()
    }

    pub fn ask(&mut self, request: &Request) {
        let Some(requests) = &mut self.requests else { return };
        let sent = serde_json::to_vec(request).map_err(io::Error::from).and_then(|mut line| {
            line.push(b'\n');
            requests.write_all(&line)
        });
        if let Err(error) = sent {
            eprintln!("can't ask Python: {error}");
        }
    }
}

impl Drop for Python {
    fn drop(&mut self) {
        self.requests = None;
        let asked = Instant::now();
        while asked.elapsed() < STOP_PATIENCE {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _already_ended = self.child.kill();
        let _status = self.child.wait();
    }
}

fn log(output: &Path) -> PathBuf {
    output.join("python.log")
}

fn command(program: &Path, folder: &Path, output: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .args(["-m", "poe_tools.app.main", "--output"])
        .arg(output)
        .current_dir(folder)
        .env("PYTHONUTF8", "1");
    hide_console(&mut command);
    command
}

#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

fn folder() -> PathBuf {
    let beside = env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(|folder| folder.join("python")));
    beside
        .filter(|folder| folder.exists())
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("python"))
}

fn program_in(folder: &Path) -> PathBuf {
    let program = if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" };
    folder.join(".venv").join(program)
}

#[cfg(unix)]
#[cfg(test)]
mod tests {
    use super::*;

    fn with_script(name: &str, script: &str, check: impl FnOnce(Python, &Path)) {
        let output = env::temp_dir().join(format!("poe-tools-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&output).unwrap();
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        check(Python::run(command, &output, || {}).unwrap(), &output);
        std::fs::remove_dir_all(&output).unwrap();
    }

    fn next(python: &Python) -> News {
        python.news.recv_timeout(Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn hears_reports_and_the_end() {
        let script = r#"echo nonsense; echo '{"type":"tools","tools":[]}'; echo why >&2"#;
        with_script("hears", script, |python, output| {
            assert!(matches!(next(&python), News::Report(Report::Tools { .. })));
            assert!(matches!(next(&python), News::Ended));
            assert_eq!(std::fs::read_to_string(log(output)).unwrap(), "why\n");
        });
    }

    #[test]
    fn python_gets_the_requests_and_ends_when_the_window_closes() {
        with_script("asks", "cat >&2; echo done >&2", |mut python, output| {
            python.ask(&Request::Press { tool: "a".into(), button: 0 });
            drop(python);
            let heard = std::fs::read_to_string(log(output)).unwrap();
            assert_eq!(heard, "{\"type\":\"press\",\"tool\":\"a\",\"button\":0}\ndone\n");
        });
    }
}
