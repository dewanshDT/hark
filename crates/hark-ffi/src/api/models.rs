use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use hark_models::{
    CancelToken, Kind, Manifest, Model, ModelStore, Platform, Status, fits_ram,
    is_experimental_language, primary_language, recommend,
};

use crate::frb_generated::StreamSink;
use crate::models_table::{SPECS, Spec, spec};
use crate::paths;

const MEASURE_CLIP: &[u8] = include_bytes!("../../assets/measure-clip.wav");
const SPEED_FILE: &str = "model-speed.json";
const CHECK_FILE: &str = "cleanup-check.json";

/// A model the app can offer.
pub struct FfiModel {
    /// Id the settings refer to.
    pub id: String,
    /// `speech` or `cleanup`.
    pub kind: String,
    /// Display name.
    pub name: String,
    /// One line for the picker.
    pub description: String,
    /// `not_downloaded`, `downloading` or `ready`.
    pub status: String,
    /// Percent of words right, when measured.
    pub accuracy: Option<f64>,
    /// Times real time on this device, if measured.
    pub speed: Option<f64>,
    /// Clean-up models: seconds per sentence from the last check on this device.
    pub seconds_per_segment: Option<f64>,
    /// Memory while working.
    pub memory_mb: u32,
    /// Download size.
    pub disk_mb: u32,
    /// Whether it is the suggested choice.
    pub recommended: bool,
    /// Language codes it can transcribe, or `*` for every language Whisper knows.
    pub languages: Vec<String>,
    /// Whether it can detect the language itself.
    pub auto_language: bool,
    /// Whether it honours the vocabulary list.
    pub vocabulary: bool,
    /// Licence of the weights.
    pub license: String,
    /// `recommended`, `option` or `experimental`.
    pub tier: String,
    /// Why this machine cannot run it, if it cannot.
    pub unavailable: Option<String>,
}

/// Models that can run a language here, best first.
pub struct FfiRecommendation {
    /// Model ids; the first is the pick.
    pub ids: Vec<String>,
    /// Whether the language is poorly served by every model, so the picker says so.
    pub experimental: bool,
}

/// Download progress, or its end.
pub struct FfiDownloadEvent {
    /// Which model.
    pub model_id: String,
    /// 0 to 1.
    pub fraction: f64,
    /// True on the last event, whether it finished, was cancelled or failed.
    pub done: bool,
    /// Set when the download failed.
    pub error: Option<String>,
}

static ACTIVE: Mutex<Option<HashMap<String, CancelToken>>> = Mutex::new(None);

fn active<T>(f: impl FnOnce(&mut HashMap<String, CancelToken>) -> T) -> T {
    let mut g = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

fn store() -> ModelStore {
    ModelStore::new(paths::models_root())
}

fn speeds() -> HashMap<String, f64> {
    paths::data_dir()
        .ok()
        .and_then(|d| std::fs::read(d.join(SPEED_FILE)).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_speed(id: &str, speed: f64) -> Result<()> {
    let dir = paths::data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let mut all = speeds();
    all.insert(id.to_owned(), speed);
    std::fs::write(dir.join(SPEED_FILE), serde_json::to_vec_pretty(&all)?)?;
    Ok(())
}

fn checks() -> HashMap<String, f64> {
    paths::data_dir()
        .ok()
        .and_then(|d| std::fs::read(d.join(CHECK_FILE)).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_check(id: &str, seconds: f64) -> Result<()> {
    let dir = paths::data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let mut all = checks();
    all.insert(id.to_owned(), seconds);
    std::fs::write(dir.join(CHECK_FILE), serde_json::to_vec_pretty(&all)?)?;
    Ok(())
}

fn total_ram_mb() -> u64 {
    static TOTAL: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *TOTAL.get_or_init(|| {
        let bytes = sysinfo::System::new().map_or(0, |mut sys| {
            sys.refresh_memory();
            sys.total_memory()
        });
        if bytes == 0 {
            return 1 << 20;
        }
        bytes / (1024 * 1024)
    })
}

fn gb(mb: u64) -> String {
    let g = mb as f64 / 1024.0;
    if g < 10.0 {
        format!("{g:.1} GB")
    } else {
        format!("{} GB", g.round())
    }
}

fn unavailable(m: &Model, total_mb: u64) -> Option<String> {
    let caps = m.caps()?;
    (!fits_ram(m, total_mb)).then(|| {
        format!(
            "Needs about {} of memory to run well; this machine has {}.",
            gb(caps.ram_mb * 2),
            gb(total_mb)
        )
    })
}

fn tier_name(t: hark_models::Tier) -> &'static str {
    match t {
        hark_models::Tier::Recommended => "recommended",
        hark_models::Tier::Option => "option",
        hark_models::Tier::Experimental => "experimental",
    }
}

fn model_of(store: &ModelStore, s: &Spec, speeds: &HashMap<String, f64>) -> Result<FfiModel> {
    let ready = matches!(store.status(s.manifest_id)?, Status::Ready { .. });
    let downloading = active(|a| a.contains_key(s.id)) || store.is_downloading(s.manifest_id);
    let manifest = store.models().iter().find(|m| m.id == s.manifest_id);
    let size = manifest.map_or(0, |m| m.total_size());
    let caps = manifest.and_then(|m| m.caps());
    Ok(FfiModel {
        id: s.id.into(),
        kind: if s.kind == Kind::Stt {
            "speech"
        } else {
            "cleanup"
        }
        .into(),
        name: s.name.into(),
        description: s.description.into(),
        status: if downloading {
            "downloading"
        } else if ready {
            "ready"
        } else {
            "not_downloaded"
        }
        .into(),
        accuracy: s.wer_pct.map(|w| 100.0 - w),
        speed: speeds.get(s.id).copied(),
        seconds_per_segment: (s.kind == Kind::Llm)
            .then(|| checks().get(s.id).copied())
            .flatten(),
        memory_mb: caps.map_or(s.memory_mb, |c| c.ram_mb as u32),
        disk_mb: size.div_ceil(1_000_000) as u32,
        recommended: s.recommended,
        languages: caps.map_or_else(|| vec!["en".into()], |c| c.languages.clone()),
        auto_language: caps.is_some_and(|c| c.auto_language),
        vocabulary: caps.is_some_and(|c| c.vocabulary),
        license: caps.map(|c| c.license.clone()).unwrap_or_default(),
        tier: caps.map_or("option", |c| tier_name(c.tier)).into(),
        unavailable: manifest.and_then(|m| unavailable(m, total_ram_mb())),
    })
}

fn offered(store: &ModelStore, s: &Spec) -> bool {
    if s.kind != Kind::Stt {
        return true;
    }
    store
        .models()
        .iter()
        .find(|m| m.id == s.manifest_id)
        .is_some_and(|m| m.supports_platform(Platform::current()))
}

fn manifest_of(store: &ModelStore) -> Manifest {
    Manifest {
        models: store.models().to_vec(),
    }
}

/// Models that can run `language` here, best first. `auto` asks for language detection.
pub fn models_recommend(language: String) -> Result<FfiRecommendation> {
    let manifest = manifest_of(&store());
    let ids = recommend(&manifest, &language, Platform::current(), total_ram_mb())
        .into_iter()
        .filter_map(|m| SPECS.iter().find(|s| s.manifest_id == m.id))
        .map(|s| s.id.to_owned())
        .collect();
    Ok(FfiRecommendation {
        ids,
        experimental: is_experimental_language(&language),
    })
}

/// Languages some model here can transcribe, `*` standing for all Whisper's, plus `auto` when a
/// model can detect the language.
pub fn models_languages() -> Result<Vec<String>> {
    let store = store();
    let mut codes: Vec<String> = Vec::new();
    let mut auto = false;
    for m in store.models().iter().filter(|m| m.kind == Kind::Stt) {
        let Some(caps) = m.caps() else { continue };
        if !m.supports_platform(Platform::current()) || !fits_ram(m, total_ram_mb()) {
            continue;
        }
        auto |= caps.auto_language;
        for l in &caps.languages {
            let l = if l == "*" {
                l.clone()
            } else {
                primary_language(l)
            };
            if !codes.contains(&l) {
                codes.push(l);
            }
        }
    }
    if auto {
        codes.push("auto".into());
    }
    Ok(codes)
}

/// Models of one kind (`speech` or `cleanup`) with their install state.
pub fn models_list(kind: String) -> Result<Vec<FfiModel>> {
    let want = match kind.as_str() {
        "speech" => Kind::Stt,
        "cleanup" => Kind::Llm,
        other => bail!("unknown model kind `{other}`"),
    };
    let store = store();
    let speeds = speeds();
    SPECS
        .iter()
        .filter(|s| s.kind == want && offered(&store, s))
        .map(|s| model_of(&store, s, &speeds))
        .collect()
}

/// Downloads a model (resuming), emitting progress; ends after the last event.
pub fn models_download(id: String, sink: StreamSink<FfiDownloadEvent>) -> Result<()> {
    let s = spec(&id).ok_or_else(|| anyhow!("unknown model `{id}`"))?;
    let token = CancelToken::new();
    let already = active(|a| {
        if a.contains_key(&id) {
            return true;
        }
        a.insert(id.clone(), token.clone());
        false
    });
    if already {
        return Ok(());
    }
    let event = |fraction: f64, done: bool, error: Option<String>| FfiDownloadEvent {
        model_id: id.clone(),
        fraction,
        done,
        error,
    };
    let mut last = (Instant::now(), -1.0_f64);
    let result = store().download(
        s.manifest_id,
        |p| {
            let f = p.downloaded as f64 / p.total.max(1) as f64;
            if f - last.1 >= 0.01 || last.0.elapsed() > Duration::from_millis(250) {
                last = (Instant::now(), f);
                let _ = sink.add(event(f.min(0.999), false, None));
            }
        },
        &token,
    );
    active(|a| a.remove(&id));
    let last_event = match result {
        Ok(_) => event(1.0, true, None),
        Err(_) if token.is_cancelled() => event(0.0, true, None),
        Err(e) => event(0.0, true, Some(e.to_string())),
    };
    let _ = sink.add(last_event);
    Ok(())
}

/// Stops a running download; the partial data is kept for resume.
pub fn models_cancel(id: String) {
    active(|a| {
        if let Some(t) = a.get(&id) {
            t.cancel();
        }
    });
}

/// Deletes an installed model and any partial download.
pub fn models_delete(id: String) -> Result<()> {
    let s = spec(&id).ok_or_else(|| anyhow!("unknown model `{id}`"))?;
    store().remove(s.manifest_id)?;
    Ok(())
}

/// Runs the speed test on this device and stores the result.
///
/// The engines live in `hark-rs` (this library links none), so this runs
/// `hark-rs bench <clip> --engines <id>` and reads its JSON.
pub fn models_measure(id: String) -> Result<FfiModel> {
    let s = spec(&id).ok_or_else(|| anyhow!("unknown model `{id}`"))?;
    if s.kind != Kind::Stt {
        bail!("speed can only be measured for speech models");
    }
    let store = store();
    if !matches!(store.status(s.manifest_id)?, Status::Ready { .. }) {
        bail!("download {} first", s.name);
    }
    let rs = find_hark_rs().ok_or_else(|| anyhow!("hark-rs was not found next to the app"))?;
    let tmp = tempdir()?;
    let clip = tmp.join("clip.wav");
    let json = tmp.join("result.json");
    std::fs::write(&clip, MEASURE_CLIP)?;
    let mut cmd = Command::new(&rs);
    no_window(&mut cmd);
    let status = cmd
        .arg("bench")
        .arg(&clip)
        .args(["--engines", s.manifest_id, "--threads", "0", "--json"])
        .arg(&json)
        .env("HARK_MODELS_DIR", store.root())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .with_context(|| format!("starting {}", rs.display()))?;
    let result = std::fs::read(&json);
    let _ = std::fs::remove_dir_all(&tmp);
    if !status.success() {
        bail!("the speed test failed ({status})");
    }
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&result?)?;
    let rtf = rows
        .first()
        .and_then(|r| r["rtf"].as_f64())
        .filter(|r| *r > 0.0)
        .ok_or_else(|| anyhow!("the speed test returned no result"))?;
    save_speed(s.id, 1.0 / rtf)?;
    model_of(&store, s, &speeds())
}

/// Keeps a console window from flashing up when the settings app runs a CLI helper on Windows.
fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(cmd, 0x0800_0000);
    #[cfg(not(windows))]
    let _ = cmd;
}

fn tempdir() -> Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("hark-measure-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn find_hark_rs() -> Option<PathBuf> {
    let explicit = paths::overrides()
        .hark_rs
        .or_else(|| std::env::var_os("HARK_RS_BIN").map(PathBuf::from));
    if explicit.is_some() {
        return explicit;
    }
    let name = if cfg!(windows) {
        "hark-rs.exe"
    } else {
        "hark-rs"
    };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        dirs.push(exe_dir.join("../Resources"));
        dirs.push(exe_dir.join(".."));
        // Hark.app/Contents/Helpers/Hark Settings.app/Contents/MacOS → Hark.app/Contents/MacOS (D44)
        dirs.push(exe_dir.join("../../../../MacOS"));
        dirs.push(exe_dir);
    }
    dirs.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// How a clean-up model did on this machine.
pub struct FfiCleanupCheck {
    /// Which model.
    pub model_id: String,
    /// Mean seconds per segment.
    pub seconds_per_segment: f64,
    /// Percent of words changed in text that was already fine.
    pub keep_changed_pct: f64,
}

/// Times a clean-up model on this device by running `hark-rs bench-cleanup-child`.
pub fn models_check_cleanup(id: String) -> Result<FfiCleanupCheck> {
    let s = spec(&id).ok_or_else(|| anyhow!("unknown model `{id}`"))?;
    if s.kind != Kind::Llm {
        bail!("only clean-up models can be checked");
    }
    let store = store();
    if !matches!(store.status(s.manifest_id)?, Status::Ready { .. }) {
        bail!("download {} first", s.name);
    }
    let rs = find_hark_rs().ok_or_else(|| anyhow!("hark-rs was not found next to the app"))?;
    let mut cmd = Command::new(&rs);
    no_window(&mut cmd);
    let out = cmd
        .args(["bench-cleanup-child", s.manifest_id, "0", "--json"])
        .env("HARK_MODELS_DIR", store.root())
        .stderr(Stdio::null())
        .output()
        .with_context(|| format!("starting {}", rs.display()))?;
    if !out.status.success() {
        bail!("the check failed ({})", out.status);
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let row: serde_json::Value = stdout
        .lines()
        .rev()
        .find(|l| l.starts_with('{'))
        .and_then(|l| serde_json::from_str(l).ok())
        .ok_or_else(|| anyhow!("the check returned no result"))?;
    let seconds_per_segment = row["mean_s"].as_f64().unwrap_or(f64::MAX);
    if seconds_per_segment.is_finite() {
        save_check(s.id, seconds_per_segment)?;
    }
    Ok(FfiCleanupCheck {
        model_id: id,
        seconds_per_segment,
        keep_changed_pct: row["keep_wer"].as_f64().unwrap_or(100.0),
    })
}

/// What Hark keeps on disk.
pub struct FfiStorage {
    /// Installed models, in MB.
    pub models_mb: f64,
    /// How many models are installed.
    pub model_count: u32,
    /// Saved recordings, in MB.
    pub recordings_mb: f64,
    /// How many recordings.
    pub recording_count: u32,
}

/// Disk use of the model cache and the saved recordings.
pub fn storage_figures() -> Result<FfiStorage> {
    let store = store();
    let mut models = 0u64;
    let mut model_count = 0u32;
    for s in SPECS {
        if matches!(store.status(s.manifest_id)?, Status::Ready { .. }) {
            model_count += 1;
            models += dir_size(&store.root().join(s.manifest_id)).0;
        }
    }
    let (rec, rec_count) = dir_size(&paths::data_dir()?.join("audio"));
    Ok(FfiStorage {
        models_mb: models as f64 / 1e6,
        model_count,
        recordings_mb: rec as f64 / 1e6,
        recording_count: rec_count as u32,
    })
}

fn dir_size(dir: &Path) -> (u64, u64) {
    let mut bytes = 0;
    let mut files = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => stack.push(e.path()),
                Ok(m) => {
                    bytes += m.len();
                    files += 1;
                }
                Err(_) => {}
            }
        }
    }
    (bytes, files)
}
