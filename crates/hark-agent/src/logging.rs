//! The local log file: size-rotated, never leaves the machine.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const KEEP: usize = 3;
const NAME: &str = "agent.log";

/// `~/Library/Logs/Hark` on macOS, the local data directory elsewhere.
pub fn log_dir() -> PathBuf {
    let dirs = directories::BaseDirs::new();
    #[cfg(target_os = "macos")]
    if let Some(d) = &dirs {
        return d.home_dir().join("Library/Logs/Hark");
    }
    dirs.map_or_else(
        || PathBuf::from("."),
        |d| d.data_local_dir().join("hark/logs"),
    )
}

/// The current log file and its rotated siblings, oldest first.
pub fn log_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = (1..=KEEP)
        .rev()
        .map(|i| dir.join(format!("{NAME}.{i}")))
        .chain(std::iter::once(dir.join(NAME)))
        .filter(|p| p.is_file())
        .collect();
    files.dedup();
    files
}

/// A log file that rolls over to `agent.log.1`, `.2`, `.3` at 2 MB.
pub struct RotatingFile {
    dir: PathBuf,
    file: File,
    size: u64,
    max: u64,
}

impl RotatingFile {
    /// Opens (appending) `agent.log` in `dir`, creating the directory.
    pub fn open(dir: &Path) -> io::Result<Self> {
        Self::open_with(dir, MAX_BYTES)
    }

    fn open_with(dir: &Path, max: u64) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(NAME))?;
        let size = file.metadata()?.len();
        Ok(Self {
            dir: dir.to_owned(),
            file,
            size,
            max,
        })
    }

    fn rotate(&mut self) -> io::Result<()> {
        for i in (1..KEEP).rev() {
            let from = self.dir.join(format!("{NAME}.{i}"));
            if from.exists() {
                fs::rename(&from, self.dir.join(format!("{NAME}.{}", i + 1)))?;
            }
        }
        fs::rename(self.dir.join(NAME), self.dir.join(format!("{NAME}.1")))?;
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(NAME))?;
        self.size = 0;
        Ok(())
    }
}

impl Write for RotatingFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.size > 0 && self.size + buf.len() as u64 > self.max {
            self.rotate()?;
        }
        let n = self.file.write(buf)?;
        self.size += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Starts logging to the rotating file. Falls back to stderr if the file cannot be opened.
pub fn init() {
    let builder = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(true);
    match RotatingFile::open(&log_dir()) {
        Ok(file) => builder.with_writer(Mutex::new(file)).init(),
        Err(e) => {
            builder.with_writer(io::stderr).init();
            tracing::warn!("cannot open the log file: {e}");
        }
    }
}

/// Logs any panic, with its location and a backtrace, before the abort that
/// `panic = "abort"` turns it into. Call after [`init`].
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let backtrace = std::backtrace::Backtrace::force_capture();
        tracing::error!(
            "panic on thread {}: {info}\n{backtrace}",
            thread.name().unwrap_or("unnamed")
        );
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_and_keeps_three() {
        let dir = tempfile::tempdir().unwrap();
        let mut f = RotatingFile::open_with(dir.path(), 100).unwrap();
        for i in 0..20 {
            writeln!(f, "line {i:02} {}", "x".repeat(30)).unwrap();
        }
        let files = log_files(dir.path());
        assert_eq!(files.len(), 4);
        assert!(files.last().unwrap().ends_with("agent.log"));
        for p in &files {
            assert!(fs::metadata(p).unwrap().len() <= 100 + 40);
        }
        let newest = fs::read_to_string(files.last().unwrap()).unwrap();
        assert!(newest.contains("line 19"));
    }
}
