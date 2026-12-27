use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

pub struct Instance {
    _lock: File,
    call: PathBuf,
}

impl Instance {
    pub fn first(folder: &Path) -> io::Result<Option<Self>> {
        let lock = File::create(folder.join("running.lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(error)) => return Err(error),
        }
        let instance = Self { _lock: lock, call: call(folder) };
        instance.take_call();
        Ok(Some(instance))
    }

    pub fn take_call(&self) -> bool {
        fs::remove_file(&self.call).is_ok()
    }
}

pub fn call_first(folder: &Path) -> io::Result<()> {
    fs::write(call(folder), "")
}

fn call(folder: &Path) -> PathBuf {
    folder.join("show-window")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_calls_the_first() {
        let folder = std::env::temp_dir().join(format!("brown-noise-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let first = Instance::first(&folder).unwrap().unwrap();
        assert!(Instance::first(&folder).unwrap().is_none());
        assert!(!first.take_call());
        call_first(&folder).unwrap();
        assert!(first.take_call() && !first.take_call());
        drop(first);
        assert!(Instance::first(&folder).unwrap().is_some());
        fs::remove_dir_all(&folder).unwrap();
    }
}
