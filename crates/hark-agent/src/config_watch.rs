//! Notices when `config.toml` changes.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, SystemTime};

use hark_config::Config;

use crate::ports::Input;

/// Polls a file's modification time and parses it once it has stopped changing.
pub struct ConfigWatcher {
    path: PathBuf,
    applied: Option<SystemTime>,
    seen: Option<SystemTime>,
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl ConfigWatcher {
    /// Starts watching; the file as it is now counts as already applied.
    pub fn new(path: &Path) -> Self {
        let now = mtime(path);
        Self {
            path: path.to_owned(),
            applied: now,
            seen: now,
        }
    }

    /// Call about once a second. Returns the new config (or why it is invalid) after the file
    /// changed and then stayed unchanged for one poll, so half-written files are not parsed.
    pub fn poll(&mut self) -> Option<Result<Box<Config>, String>> {
        let current = mtime(&self.path);
        if current != self.seen {
            self.seen = current;
            return None;
        }
        if current == self.applied || current.is_none() {
            return None;
        }
        self.applied = current;
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) => return Some(Err(e.to_string())),
        };
        Some(
            Config::parse(&text)
                .map(Box::new)
                .map_err(|e| e.to_string()),
        )
    }
}

/// Runs a watcher on its own thread, sending [`Input::Config`] on changes.
pub fn spawn(path: PathBuf, tx: Sender<Input>) {
    let _ = thread::Builder::new()
        .name("hark-config-watch".into())
        .spawn(move || {
            let mut watcher = ConfigWatcher::new(&path);
            loop {
                thread::sleep(Duration::from_secs(1));
                if let Some(result) = watcher.poll()
                    && tx.send(Input::Config(result)).is_err()
                {
                    return;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bump(path: &Path, text: &str, secs: u64) {
        std::fs::write(path, text).unwrap();
        let f = std::fs::File::options().write(true).open(path).unwrap();
        f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }

    #[test]
    fn applies_after_the_file_settles() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        bump(&path, "", 1000);
        let mut w = ConfigWatcher::new(&path);
        assert!(w.poll().is_none());

        bump(&path, "[captions]\nsize = 30\n", 2000);
        assert!(w.poll().is_none(), "first sight of a change waits");
        let cfg = w.poll().expect("settled").expect("valid");
        assert_eq!(cfg.captions.size, 30);
        assert!(w.poll().is_none());

        bump(&path, "[captions]\nsize = \"big\"\n", 3000);
        w.poll();
        assert!(w.poll().expect("settled").is_err());
    }
}
