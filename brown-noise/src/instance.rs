use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Show,
    Quit,
}

pub struct Instance {
    _lock: File,
    folder: PathBuf,
}

impl Instance {
    pub fn first(folder: &Path) -> io::Result<Option<Self>> {
        let lock = File::create(folder.join("running.lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(error)) => return Err(error),
        }
        let instance = Self { _lock: lock, folder: folder.to_owned() };
        while instance.take_call().is_some() {}
        Ok(Some(instance))
    }

    pub fn take_call(&self) -> Option<Call> {
        [Call::Quit, Call::Show]
            .into_iter()
            .find(|&call| fs::remove_file(file(&self.folder, call)).is_ok())
    }
}

pub fn call_first(folder: &Path, call: Call) -> io::Result<()> {
    fs::write(file(folder, call), "")
}

pub fn quit_first(folder: &Path, patience: Duration) -> io::Result<()> {
    let asked = Instant::now();
    while Instance::first(folder)?.is_none() {
        if asked.elapsed() > patience {
            return Err(io::ErrorKind::TimedOut.into());
        }
        call_first(folder, Call::Quit)?;
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn file(folder: &Path, call: Call) -> PathBuf {
    folder.join(match call {
        Call::Show => "show-window",
        Call::Quit => "quit",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_folder(name: &str, check: impl FnOnce(&Path)) {
        let folder =
            std::env::temp_dir().join(format!("brown-noise-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        check(&folder);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_second_start_calls_the_first() {
        in_folder("second", |folder| {
            let first = Instance::first(folder).unwrap().unwrap();
            assert!(Instance::first(folder).unwrap().is_none());
            assert_eq!(first.take_call(), None);
            call_first(folder, Call::Show).unwrap();
            assert_eq!(first.take_call(), Some(Call::Show));
            assert_eq!(first.take_call(), None);
            call_first(folder, Call::Show).unwrap();
            drop(first);
            let next = Instance::first(folder).unwrap().unwrap();
            assert_eq!(next.take_call(), None);
        });
    }

    #[test]
    fn quits_the_first_and_waits_for_it() {
        in_folder("quit", |folder| {
            let patience = Duration::from_secs(10);
            quit_first(folder, patience).unwrap();
            let first = Instance::first(folder).unwrap().unwrap();
            assert!(quit_first(folder, Duration::ZERO).is_err());
            let running = thread::spawn(move || {
                while first.take_call() != Some(Call::Quit) {
                    thread::sleep(Duration::from_millis(10));
                }
            });
            quit_first(folder, patience).unwrap();
            running.join().unwrap();
        });
    }
}
