//! Files in `%LOCALAPPDATA%\asus-gpu-toggle`: settings, log, and what one run leaves for the next.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const LOG_LIMIT: u64 = 256 * 1024;

#[derive(Clone)]
pub struct Store(PathBuf);

impl Store {
    pub fn open() -> Self {
        let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
        let dir = base.join("asus-gpu-toggle");
        let _ = fs::create_dir_all(&dir); // a failure shows up at the first write
        Self(dir)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn config(&self) -> String {
        fs::read_to_string(self.path("config.ini")).unwrap_or_default()
    }

    pub fn log(&self, message: &str) {
        let path = self.path("log.txt");
        if fs::metadata(&path).is_ok_and(|m| m.len() > LOG_LIMIT) {
            let _ = fs::remove_file(&path);
        }
        let t = winsafe::GetLocalTime();
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(
                f,
                "{}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}  {message}",
                t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
            );
        }
    }

    /// Held while a switch runs, so that only one does. `None` if another run has it.
    pub fn lock(&self) -> io::Result<Option<File>> {
        let file = File::create(self.path("lock"))?;
        Ok(file.try_lock().is_ok().then_some(file))
    }

    /// Remembers that something happened now.
    pub fn stamp(&self, name: &str) -> Option<u128> {
        let now = now_ms();
        match fs::write(self.path(name), now.to_string()) {
            Ok(()) => Some(now),
            Err(e) => {
                self.log(&format!("cannot write {name}: {e}"));
                None
            }
        }
    }

    pub fn stamped(&self, name: &str) -> Option<u128> {
        fs::read_to_string(self.path(name)).ok()?.trim().parse().ok()
    }

    pub fn stamped_within(&self, name: &str, ms: u128) -> bool {
        self.stamped(name).is_some_and(|t| now_ms().checked_sub(t).is_some_and(|age| age < ms))
    }

    pub fn forget(&self, name: &str) {
        let _ = fs::remove_file(self.path(name));
    }
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}
