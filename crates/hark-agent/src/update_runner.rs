//! The real side of in-app updates: worker threads for the check and the download, and the
//! detached installer.

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use hark_update::{Cancel, Release, Version};

use crate::ports::{Input, UpdateEvent};

const IDENTITY: &str = "Hark Local Signing";

/// Runs update work off the controller's thread and reports back as [`Input::Update`].
pub struct UpdateRunner {
    tx: Sender<Input>,
    cancel: Cancel,
    installer: Option<Child>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

impl UpdateRunner {
    /// Events go to `tx`.
    pub fn new(tx: Sender<Input>) -> Self {
        Self {
            tx,
            cancel: Cancel::new(),
            installer: None,
        }
    }

    /// Checks GitHub on a thread.
    pub fn check(&self, job: u64, current: &str) {
        let tx = self.tx.clone();
        let current = current.to_owned();
        spawn("hark-update-check", move || {
            let result = Version::parse(&current)
                .map_err(|e| e.to_string())
                .and_then(|v| hark_update::check(&v).map_err(|e| e.to_string()));
            let _ = tx.send(Input::Update(UpdateEvent::Checked {
                job,
                at_ms: now_ms(),
                result,
            }));
        });
    }

    /// Downloads `release` on a thread.
    pub fn download(&mut self, job: u64, release: Release) {
        self.cancel = Cancel::new();
        let cancel = self.cancel.clone();
        let tx = self.tx.clone();
        spawn("hark-update-download", move || {
            let mut last = 101u8;
            let current =
                Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version::new(0, 0, 0));
            let result = hark_update::download(&current, &release, &cancel, |done, total| {
                let pct = (done * 100 / total.max(1)).min(100) as u8;
                if pct != last {
                    last = pct;
                    let _ = tx.send(Input::Update(UpdateEvent::Progress { job, pct }));
                }
            })
            .map_err(|e| e.to_string());
            let _ = tx.send(Input::Update(UpdateEvent::Downloaded { job, result }));
        });
    }

    /// Stops the running download.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// Starts `install.sh --from-zip <zip> --after-update` in its own session with its output
    /// in `update.log`, so it outlives the agent it is about to quit.
    pub fn install(&mut self, zip: &Path) -> Result<(), String> {
        let script = bundled_script().ok_or("this copy of Hark has no installer")?;
        let dir = crate::logging::log_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("update.log"))
            .map_err(|e| e.to_string())?;
        let err = log.try_clone().map_err(|e| e.to_string())?;
        let mut cmd = Command::new("/bin/sh");
        cmd.arg(script)
            .arg("--from-zip")
            .arg(zip)
            .arg("--after-update")
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(err);
        detach(&mut cmd);
        self.installer = Some(cmd.spawn().map_err(|e| e.to_string())?);
        Ok(())
    }

    /// `Some(success)` once the installer has exited.
    pub fn installer_exited(&mut self) -> Option<bool> {
        let status = self.installer.as_mut()?.try_wait().ok()??;
        self.installer = None;
        Some(status.success())
    }
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    if let Err(e) = thread::Builder::new().name(name.into()).spawn(f) {
        tracing::warn!("cannot start {name}: {e}");
    }
}

/// `Contents/Resources/install.sh` next to `Contents/MacOS/hark-agent`.
fn bundled_script() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let script = exe.parent()?.parent()?.join("Resources").join("install.sh");
    script.is_file().then_some(script)
}

#[cfg(unix)]
fn detach(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: setsid is async-signal-safe and touches no memory.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
}

#[cfg(not(unix))]
fn detach(_: &mut Command) {}

/// Whether `security find-identity` output lists the local signing identity.
pub fn lists_identity(output: &str) -> bool {
    output
        .lines()
        .any(|l| l.contains(&format!("\"{IDENTITY}\"")))
}

/// Whether the local signing identity exists in the keychain. Without `-v`, as install.sh does:
/// a self-signed certificate is not "valid" to `security` but still signs.
pub fn identity_present() -> bool {
    Command::new("security")
        .args(["find-identity", "-p", "codesigning"])
        .stdin(Stdio::null())
        .output()
        .is_ok_and(|o| lists_identity(&String::from_utf8_lossy(&o.stdout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_identity_in_security_output() {
        let with = "  1) ABCDEF0123 \"Hark Local Signing\"\n     1 identities found\n";
        assert!(lists_identity(with));
        assert!(!lists_identity("     0 identities found\n"));
        assert!(!lists_identity("  1) AB \"Hark Local Signing 2\"\n"));
    }
}
