use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use directories::ProjectDirs;

use crate::download::{agent, fetch};
use crate::extract;
use crate::manifest::{Archive, Manifest, Model};
use crate::{Error, Result};

const COMPLETE: &str = ".complete";
const PARTIAL_DIR: &str = ".partial";

/// Installation state of a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Nothing on disk.
    Missing,
    /// An interrupted download that can be resumed.
    Partial {
        /// Bytes already downloaded.
        bytes: u64,
    },
    /// Installed and verified.
    Ready {
        /// See [`ModelStore::path`].
        path: PathBuf,
    },
}

/// Download progress across all files of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Bytes received so far.
    pub downloaded: u64,
    /// Total bytes expected.
    pub total: u64,
}

/// Cooperative cancellation flag; clones share state.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// A token that is not cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Requests cancellation.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Default cache root: `~/Library/Application Support/Hark/models` on macOS,
/// `$XDG_DATA_HOME/hark/models` on Linux; `HARK_MODELS_DIR` overrides both.
pub fn default_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("HARK_MODELS_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    ProjectDirs::from("", "", "Hark")
        .map(|d| d.data_dir().join("models"))
        .unwrap_or_else(|| PathBuf::from("models"))
}

/// A model cache rooted at a directory.
#[derive(Debug)]
pub struct ModelStore {
    root: PathBuf,
    manifest: Manifest,
    read_timeout: Duration,
}

impl ModelStore {
    /// A store over the embedded manifest.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self::with_manifest(root, Manifest::embedded())
    }

    /// A store at [`default_root`].
    pub fn open_default() -> Self {
        Self::new(default_root())
    }

    /// A store over a custom manifest (used by tests).
    pub fn with_manifest(root: impl Into<PathBuf>, manifest: Manifest) -> Self {
        Self {
            root: root.into(),
            manifest,
            read_timeout: Duration::from_secs(30),
        }
    }

    /// Sets the per-read network timeout (default 30 s).
    pub fn with_read_timeout(mut self, timeout: Duration) -> Self {
        self.read_timeout = timeout;
        self
    }

    /// Cache root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// All known models.
    pub fn models(&self) -> &[Model] {
        &self.manifest.models
    }

    /// Installation state of `id`. Offline.
    pub fn status(&self, id: &str) -> Result<Status> {
        let model = self.manifest.get(id)?;
        if self.model_dir(id).join(COMPLETE).is_file() {
            return Ok(Status::Ready {
                path: self.installed_path(model),
            });
        }
        let bytes: u64 = model
            .files
            .iter()
            .filter_map(|f| fs::metadata(self.part_path(&f.sha256)).ok())
            .map(|m| m.len())
            .sum();
        Ok(if bytes > 0 {
            Status::Partial { bytes }
        } else {
            Status::Missing
        })
    }

    /// Location of an installed model. Offline: never downloads.
    ///
    /// For a model made of a single plain file (VAD, GGUF) this is that file; otherwise it is
    /// the model directory.
    pub fn path(&self, id: &str) -> Result<PathBuf> {
        match self.status(id)? {
            Status::Ready { path } => Ok(path),
            _ => Err(Error::NotInstalled(id.to_owned())),
        }
    }

    /// Downloads (resuming), verifies and installs `id`, returning its [`path`](Self::path).
    ///
    /// A file whose digest does not match is deleted and [`Error::Corrupt`] is returned; the
    /// next call fetches it again. Cancelling keeps partial data for resume.
    pub fn download(
        &self,
        id: &str,
        mut progress: impl FnMut(Progress),
        cancel: &CancelToken,
    ) -> Result<PathBuf> {
        let model = self.manifest.get(id)?;
        if let Status::Ready { path } = self.status(id)? {
            return Ok(path);
        }
        let partial = self.root.join(PARTIAL_DIR);
        fs::create_dir_all(&partial)?;

        let total = model.total_size();
        let agent = agent(self.read_timeout);
        let mut done = 0u64;
        for spec in &model.files {
            let part = self.part_path(&spec.sha256);
            fetch(&agent, spec, &part, cancel, |n| {
                progress(Progress {
                    downloaded: done + n,
                    total,
                });
            })?;
            done += spec.size;
        }

        let staging = self.root.join(format!("{id}.installing"));
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging)?;
        for spec in &model.files {
            let part = self.part_path(&spec.sha256);
            match spec.archive {
                Some(Archive::TarBz2) => extract::tar_bz2(&part, &staging)?,
                None => fs::copy(&part, staging.join(spec.file_name())).map(drop)?,
            }
        }
        fs::write(staging.join(COMPLETE), b"")?;

        let dir = self.model_dir(id);
        let _ = fs::remove_dir_all(&dir);
        fs::rename(&staging, &dir)?;
        for spec in &model.files {
            let _ = fs::remove_file(self.part_path(&spec.sha256));
        }
        Ok(self.installed_path(model))
    }

    /// Deletes an installed model and any partial download.
    pub fn remove(&self, id: &str) -> Result<()> {
        let model = self.manifest.get(id)?;
        let _ = fs::remove_dir_all(self.model_dir(id));
        for spec in &model.files {
            let _ = fs::remove_file(self.part_path(&spec.sha256));
        }
        Ok(())
    }

    fn model_dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    fn part_path(&self, sha256: &str) -> PathBuf {
        self.root.join(PARTIAL_DIR).join(format!("{sha256}.part"))
    }

    fn installed_path(&self, model: &Model) -> PathBuf {
        let dir = self.model_dir(&model.id);
        match model.files.as_slice() {
            [only] if only.archive.is_none() => dir.join(only.file_name()),
            _ => dir,
        }
    }
}
