use std::sync::Mutex;

use anyhow::{Result, anyhow};
use hark_update::{Cancel, CheckResult, Target, Updater, Version};

use crate::frb_generated::StreamSink;
use crate::paths;

/// A newer Android build on GitHub Releases.
pub struct FfiAndroidRelease {
    /// The new version.
    pub version: String,
    /// Release notes, Markdown.
    pub notes: String,
    /// The release page.
    pub url: String,
    /// APK size in bytes.
    pub size: u64,
}

/// Progress of an update download, or its end.
pub struct FfiUpdateProgress {
    /// Bytes so far.
    pub done_bytes: u64,
    /// Total bytes, 0 if unknown.
    pub total_bytes: u64,
    /// Set on the last event when the verified APK is on disk.
    pub path: Option<String>,
    /// Set on the last event when the download failed or was cancelled.
    pub error: Option<String>,
}

static CANCEL: Mutex<Option<Cancel>> = Mutex::new(None);
static LATEST: Mutex<Option<hark_update::Release>> = Mutex::new(None);

fn updater(current: &Version) -> Result<Updater> {
    let dir = paths::data_dir()?.join("updates");
    Ok(Updater::with_cache_dir(current, dir))
}

fn current() -> Result<Version> {
    Ok(Version::parse(env!("CARGO_PKG_VERSION"))?)
}

/// Looks for a newer arm64 APK; `None` when this build is the latest.
pub fn android_update_check() -> Result<Option<FfiAndroidRelease>> {
    let current = current()?;
    let result = updater(&current)?
        .check_for(&current, Target::AndroidArm64)
        .map_err(|e| anyhow!("{e}"))?;
    match result {
        CheckResult::UpToDate => Ok(None),
        CheckResult::Available(r) => {
            let out = FfiAndroidRelease {
                version: r.version.to_string(),
                notes: r.notes.clone(),
                url: r.url.clone(),
                size: r.zip.size,
            };
            *LATEST.lock().unwrap_or_else(|e| e.into_inner()) = Some(*r);
            Ok(Some(out))
        }
    }
}

/// Downloads the release found by [`android_update_check`], verifying its sha256; ends with an
/// event carrying the file path or an error.
pub fn android_update_download(sink: StreamSink<FfiUpdateProgress>) -> Result<()> {
    let release = LATEST
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| anyhow!("no update to download"))?;
    let current = current()?;
    let cancel = Cancel::new();
    *CANCEL.lock().unwrap_or_else(|e| e.into_inner()) = Some(cancel.clone());
    let dir = paths::data_dir()?.join("updates");
    let result = updater(&current)?.download(&release, &dir, &cancel, |done, total| {
        let _ = sink.add(FfiUpdateProgress {
            done_bytes: done,
            total_bytes: total,
            path: None,
            error: None,
        });
    });
    *CANCEL.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let last = match result {
        Ok(p) => FfiUpdateProgress {
            done_bytes: release.zip.size,
            total_bytes: release.zip.size,
            path: Some(p.display().to_string()),
            error: None,
        },
        Err(e) => FfiUpdateProgress {
            done_bytes: 0,
            total_bytes: 0,
            path: None,
            error: Some(e.to_string()),
        },
    };
    let _ = sink.add(last);
    Ok(())
}

/// Stops a running update download.
pub fn android_update_cancel() {
    if let Some(c) = CANCEL.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        c.cancel();
    }
}
