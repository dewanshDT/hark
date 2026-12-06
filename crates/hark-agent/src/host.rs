//! The real operating system, through `hark-platform`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use hark_platform::{
    AppInfo, Hotkey, InsertMethod, InsertOutcome, KeyMsg, Pane, Permissions, SecureInput, Shortcut,
};

use hark_update::Release;

use crate::ports::{Host, Input};
use crate::update_runner::{self, UpdateRunner};

/// [`Host`] over `hark-platform`.
pub struct RealHost {
    capture_esc: Arc<AtomicBool>,
    keys: Sender<KeyMsg>,
    hotkey: Option<Hotkey>,
    shortcut: Shortcut,
    paste: Option<Shortcut>,
    can_paste: bool,
    warned: bool,
    updates: UpdateRunner,
}

impl RealHost {
    /// Key events go to `keys`, update progress to `inputs`.
    pub fn new(keys: Sender<KeyMsg>, inputs: Sender<Input>) -> Self {
        Self {
            capture_esc: Arc::new(AtomicBool::new(false)),
            keys,
            hotkey: None,
            shortcut: Shortcut::default(),
            paste: None,
            can_paste: false,
            warned: false,
            updates: UpdateRunner::new(inputs),
        }
    }
}

/// `settings\hark_settings.exe` in the install folder, or next to the agent in a dev build.
#[cfg(windows)]
pub fn settings_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [
        dir.join("settings").join("hark_settings.exe"),
        dir.join("hark_settings.exe"),
    ]
    .into_iter()
    .find(|p| p.exists())
}

/// `Contents/Helpers/Hark Settings.app` next to `Contents/MacOS/hark-agent`.
#[cfg(not(windows))]
pub fn settings_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe
        .parent()?
        .parent()?
        .join("Helpers")
        .join("Hark Settings.app");
    app.exists().then_some(app)
}

/// Opens (or focuses) Hark Settings, starting it on `page` when it is not running.
pub fn open_settings(page: Option<&str>) {
    let Some(app) = settings_app() else { return };
    #[cfg(windows)]
    let mut cmd = Command::new(app);
    #[cfg(not(windows))]
    let mut cmd = {
        let mut cmd = Command::new("open");
        cmd.arg("-a").arg(app);
        if page.is_some() {
            cmd.arg("--args");
        }
        cmd
    };
    if let Some(page) = page {
        cmd.args(["--page", page]);
    }
    if let Err(e) = cmd.spawn() {
        tracing::warn!("cannot open Hark Settings: {e}");
    }
}

fn edit_config(
    edit: impl FnOnce(&str) -> Result<String, hark_config::ConfigError>,
) -> Result<(), String> {
    let path = hark_config::config_path().map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let text = edit(&text).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

impl Host for RealHost {
    fn frontmost_app(&self) -> Option<AppInfo> {
        hark_platform::frontmost_app()
    }

    fn insert(&mut self, text: &str, target: Option<i32>) -> Result<InsertOutcome, String> {
        hark_platform::insert_text(text, target, InsertMethod::Paste).map_err(|e| e.to_string())
    }

    fn copy(&mut self, text: &str) -> Result<(), String> {
        hark_platform::copy_to_clipboard(text).map_err(|e| e.to_string())
    }

    fn undo(&mut self, pid: i32) -> bool {
        hark_platform::undo_last(pid)
    }

    fn permissions(&self) -> Permissions {
        hark_platform::permissions()
    }

    fn request_microphone(&mut self) {
        hark_platform::request_microphone(|granted| tracing::info!(granted, "microphone prompt"));
    }

    fn request_accessibility(&mut self) {
        hark_platform::request_accessibility();
    }

    fn open_pane(&mut self, pane: Pane) {
        if let Err(e) = hark_platform::open_settings(pane) {
            tracing::warn!("cannot open System Settings: {e}");
        }
    }

    fn activate(&mut self, pid: i32) -> bool {
        hark_platform::activate_app(pid)
    }

    fn set_capture_esc(&mut self, on: bool) {
        self.capture_esc.store(on, Ordering::SeqCst);
    }

    fn set_shortcut(&mut self, shortcut: Shortcut) {
        if let Some(h) = &self.hotkey {
            h.set_shortcut(shortcut.clone());
        }
        self.shortcut = shortcut;
    }

    fn set_paste_shortcut(&mut self, shortcut: Option<Shortcut>) {
        if let Some(h) = &self.hotkey {
            h.set_paste_shortcut(shortcut.clone());
        }
        self.paste = shortcut;
    }

    fn set_can_paste(&mut self, can: bool) {
        if self.can_paste != can {
            self.can_paste = can;
            if let Some(h) = &self.hotkey {
                h.set_can_paste(can);
            }
        }
    }

    fn set_recording(&mut self, on: bool) -> bool {
        match &self.hotkey {
            Some(h) => {
                h.set_recording(on);
                true
            }
            None => false,
        }
    }

    fn ensure_hotkey(&mut self) -> bool {
        if self.hotkey.is_some() {
            return true;
        }
        match Hotkey::start(
            self.keys.clone(),
            Arc::clone(&self.capture_esc),
            self.shortcut.clone(),
        ) {
            Ok(h) => {
                tracing::info!("key tap running");
                h.set_paste_shortcut(self.paste.clone());
                h.set_can_paste(self.can_paste);
                self.hotkey = Some(h);
                self.warned = false;
                true
            }
            Err(e) => {
                if !self.warned {
                    tracing::warn!("no key tap: {e}");
                    self.warned = true;
                }
                false
            }
        }
    }

    fn settings_app_available(&self) -> bool {
        settings_app().is_some()
    }

    fn open_settings_app(&mut self, page: Option<&str>) {
        open_settings(page);
    }

    fn set_login_item(&mut self, enabled: bool) -> Result<(), String> {
        hark_platform::set_login_item(enabled).map_err(|e| e.to_string())
    }

    fn login_item_enabled(&self) -> bool {
        hark_platform::login_item_enabled()
    }

    fn play_start_sound(&mut self) {
        hark_platform::play_sound("Tink");
    }

    fn rss_bytes(&self, pid: Option<u32>) -> Option<u64> {
        crate::mem::rss_bytes(pid)
    }

    fn secure_input(&self) -> Option<SecureInput> {
        hark_platform::secure_input()
    }

    fn open_logs(&mut self) {
        #[cfg(windows)]
        let opener = "explorer.exe";
        #[cfg(not(windows))]
        let opener = "open";
        if let Err(e) = Command::new(opener).arg(crate::logging::log_dir()).spawn() {
            tracing::warn!("cannot open the log folder: {e}");
        }
    }

    fn check_for_update(&mut self, job: u64, current: &str) {
        self.updates.check(job, current);
    }

    fn download_update(&mut self, job: u64, release: Release) {
        self.updates.download(job, release);
    }

    fn cancel_update_download(&mut self) {
        self.updates.cancel();
    }

    fn install_update(&mut self, zip: &Path) -> Result<(), String> {
        self.updates.install(zip)
    }

    fn install_exited(&mut self) -> Option<bool> {
        self.updates.installer_exited()
    }

    fn signing_identity_present(&self) -> bool {
        update_runner::identity_present()
    }

    fn take_after_update_marker(&mut self) -> bool {
        hark_update::take_after_update_marker()
    }

    fn write_config_bool(&mut self, section: &str, key: &str, value: bool) -> Result<(), String> {
        edit_config(|t| hark_config::set_value(t, section, key, value))
    }

    fn write_config_str(&mut self, section: &str, key: &str, value: &str) -> Result<(), String> {
        edit_config(|t| hark_config::set_value(t, section, key, value))
    }
}
