use std::path::Path;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use hark_config::{
    CaptionAlign, CaptionCorner, CaptionPosition, CleanupBackend, Config, DEFAULT_CLEANUP_MODEL,
    FAST_CLEANUP_MODEL, MemoryLoad, set_string_table, set_value,
};
use hark_core::session::{AfterMode, ShortcutMode};
use toml_edit::{Array, Value};

use crate::frb_generated::StreamSink;
use crate::paths;

/// A heard to meant replacement.
#[derive(Clone, PartialEq)]
pub struct FfiReplacement {
    /// What the engine hears.
    pub heard: String,
    /// What it should have been.
    pub meant: String,
}

/// Every setting the app edits. Enumerations travel as their `config.toml` spelling.
#[derive(Clone, PartialEq)]
pub struct FfiSettings {
    /// Shortcut keys, joined with `+` in the file.
    pub shortcut: Vec<String>,
    /// `hold` or `toggle`.
    pub start_mode: String,
    /// `[shortcut] auto_stop_s`: seconds of silence that finish a toggle dictation; 0 is off.
    pub auto_stop_s: i32,
    /// `insert` or `review`.
    pub insert_mode: String,
    /// `[app] open_at_login`.
    pub open_at_login: bool,
    /// `[app] start_sound`.
    pub start_sound: bool,
    /// Language code.
    pub language: String,
    /// `bottom`, `top`, `corner` or `compact`.
    pub placement: String,
    /// `left` or `right`.
    pub corner_side: String,
    /// `left`, `center` or `right`.
    pub alignment: String,
    /// Caption font size.
    pub caption_size: i32,
    /// Caption lines.
    pub caption_lines: i32,
    /// Caption background opacity, 0 to 1.
    pub caption_background: f64,
    /// Points between caption lines, 0 to 16.
    pub caption_line_gap: i32,
    /// Caption text colour, `#RRGGBB`.
    pub caption_text_color: String,
    /// Caption band colour, `#RRGGBB`.
    pub caption_background_color: String,
    /// Speech model id.
    pub speech_model_id: String,
    /// Whether clean-up runs.
    pub cleanup_enabled: bool,
    /// `qwen3-4b` or `gemma3-1b`.
    pub cleanup_model_id: String,
    /// Drop standalone filler words (um, uh), with or without clean-up.
    pub remove_fillers: bool,
    /// Words to bias toward.
    pub vocabulary: Vec<String>,
    /// Replacements in file order.
    pub replacements: Vec<FfiReplacement>,
    /// Days to keep history; -1 forever, 0 none.
    pub retention_days: i32,
    /// `on_talk` or `always`.
    pub load_policy: String,
    /// Seconds before models unload.
    pub unload_after_seconds: i32,
    /// Keep audio recordings.
    pub keep_recordings: bool,
    /// `[behaviour] first_run_done`.
    pub first_run_done: bool,
    /// `[app] first_run_step`: where the welcome flow resumes.
    pub first_run_step: i32,
    /// `[updates] auto_check`.
    pub auto_check_updates: bool,
}

/// Loads the settings, writing a default `config.toml` first if there is none.
pub fn config_get() -> Result<FfiSettings> {
    let path = paths::config_path()?;
    let cfg = Config::load_or_create(&path)?;
    let text = std::fs::read_to_string(&path).context("reading config.toml")?;
    Ok(settings_of(&cfg, &text))
}

/// Writes the settings that differ from what is on disk, leaving comments and everything
/// else in `config.toml` alone, then tells the agent to reload.
pub fn config_set(settings: FfiSettings) -> Result<()> {
    let path = paths::config_path()?;
    let cfg = Config::load_or_create(&path)?;
    let text = std::fs::read_to_string(&path).context("reading config.toml")?;
    let current = settings_of(&cfg, &text);
    let out = apply(&text, &current, &settings)?;
    if out != text {
        write_atomic(&path, &out)?;
        crate::api::agent::reload();
    }
    Ok(())
}

/// Emits the settings each time `config.toml` changes on disk.
pub fn config_watch(sink: StreamSink<FfiSettings>) -> Result<()> {
    let path = paths::config_path()?;
    let mut last = stamp(&path);
    loop {
        std::thread::sleep(Duration::from_millis(750));
        let now = stamp(&path);
        if now != last {
            last = now;
            if let Ok(s) = config_get()
                && sink.add(s).is_err()
            {
                return Ok(());
            }
        }
    }
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text).context("writing config.toml")?;
    std::fs::rename(&tmp, path).context("replacing config.toml")?;
    Ok(())
}

fn app_item(text: &str, key: &str) -> Option<toml_edit::Item> {
    let doc = text.parse::<toml_edit::DocumentMut>().ok()?;
    doc.get("app")?.get(key).cloned()
}

fn app_flag(text: &str, key: &str, default: bool) -> bool {
    app_item(text, key)
        .and_then(|i| i.as_bool())
        .unwrap_or(default)
}

fn cleanup_id(model: &str) -> &'static str {
    if model.contains("gemma") {
        "gemma3-1b"
    } else {
        "qwen3-4b"
    }
}

fn cleanup_model(id: &str) -> &'static str {
    if id == "gemma3-1b" {
        FAST_CLEANUP_MODEL
    } else {
        DEFAULT_CLEANUP_MODEL
    }
}

fn settings_of(cfg: &Config, text: &str) -> FfiSettings {
    let open_at_login = app_flag(text, "open_at_login", true);
    let start_sound = app_flag(text, "start_sound", false);
    let first_run_step = app_item(text, "first_run_step")
        .and_then(|i| i.as_integer())
        .unwrap_or(0) as i32;
    FfiSettings {
        shortcut: cfg.shortcut.key.split('+').map(str::to_owned).collect(),
        start_mode: match cfg.shortcut.mode {
            ShortcutMode::Toggle => "toggle",
            _ => "hold",
        }
        .into(),
        auto_stop_s: cfg.shortcut.auto_stop_s as i32,
        insert_mode: match cfg.behaviour.after {
            AfterMode::Review => "review",
            _ => "insert",
        }
        .into(),
        open_at_login,
        start_sound,
        language: cfg.engine.language.clone(),
        placement: match cfg.captions.position {
            CaptionPosition::Bottom => "bottom",
            CaptionPosition::Top => "top",
            CaptionPosition::Corner => "corner",
            CaptionPosition::Compact => "compact",
        }
        .into(),
        corner_side: match cfg.captions.corner {
            CaptionCorner::Left => "left",
            CaptionCorner::Right => "right",
        }
        .into(),
        alignment: match cfg.captions.align {
            CaptionAlign::Left => "left",
            CaptionAlign::Center => "center",
            CaptionAlign::Right => "right",
        }
        .into(),
        caption_size: cfg.captions.size as i32,
        caption_lines: cfg.captions.lines as i32,
        caption_background: cfg.captions.background,
        caption_line_gap: cfg.captions.line_gap as i32,
        caption_text_color: cfg.captions.text_color.clone(),
        caption_background_color: cfg.captions.background_color.clone(),
        speech_model_id: cfg.engine.name.clone(),
        cleanup_enabled: cfg.cleanup.backend != CleanupBackend::Off,
        cleanup_model_id: cleanup_id(&cfg.cleanup.model).into(),
        remove_fillers: cfg.cleanup.remove_fillers,
        vocabulary: cfg.vocabulary.words.clone(),
        replacements: cfg
            .vocabulary
            .replace
            .iter()
            .map(|(h, m)| FfiReplacement {
                heard: h.clone(),
                meant: m.clone(),
            })
            .collect(),
        retention_days: cfg.history.keep_days,
        load_policy: match cfg.memory.load {
            MemoryLoad::OnTalk => "on_talk",
            MemoryLoad::Always => "always",
        }
        .into(),
        unload_after_seconds: cfg.memory.unload_after_s as i32,
        keep_recordings: cfg.history.keep_audio,
        first_run_done: cfg.behaviour.first_run_done,
        first_run_step,
        auto_check_updates: cfg.updates.auto_check,
    }
}

type Entry = (&'static str, &'static str, Value);

fn entries(s: &FfiSettings) -> Vec<Entry> {
    let mut words = Array::new();
    for w in &s.vocabulary {
        words.push(w.as_str());
    }
    let v = vec![
        ("shortcut", "key", s.shortcut.join("+").into()),
        ("shortcut", "mode", s.start_mode.as_str().into()),
        ("shortcut", "auto_stop_s", i64::from(s.auto_stop_s).into()),
        ("behaviour", "after", s.insert_mode.as_str().into()),
        ("app", "open_at_login", s.open_at_login.into()),
        ("app", "start_sound", s.start_sound.into()),
        ("engine", "language", s.language.as_str().into()),
        ("engine", "name", s.speech_model_id.as_str().into()),
        ("captions", "position", s.placement.as_str().into()),
        ("captions", "corner", s.corner_side.as_str().into()),
        ("captions", "align", s.alignment.as_str().into()),
        ("captions", "size", i64::from(s.caption_size).into()),
        ("captions", "lines", i64::from(s.caption_lines).into()),
        ("captions", "background", s.caption_background.into()),
        ("captions", "line_gap", i64::from(s.caption_line_gap).into()),
        (
            "captions",
            "text_color",
            s.caption_text_color.as_str().into(),
        ),
        (
            "captions",
            "background_color",
            s.caption_background_color.as_str().into(),
        ),
        (
            "cleanup",
            "backend",
            if s.cleanup_enabled { "llama" } else { "off" }.into(),
        ),
        ("cleanup", "remove_fillers", s.remove_fillers.into()),
        ("vocabulary", "words", Value::Array(words)),
        ("history", "keep_days", i64::from(s.retention_days).into()),
        ("history", "keep_audio", s.keep_recordings.into()),
        ("behaviour", "first_run_done", s.first_run_done.into()),
        ("app", "first_run_step", i64::from(s.first_run_step).into()),
        ("updates", "auto_check", s.auto_check_updates.into()),
        ("memory", "load", s.load_policy.as_str().into()),
        (
            "memory",
            "unload_after_s",
            i64::from(s.unload_after_seconds).into(),
        ),
    ];
    v
}

fn apply(text: &str, current: &FfiSettings, next: &FfiSettings) -> Result<String> {
    let mut out = text.to_owned();
    for (old, new) in entries(current).into_iter().zip(entries(next)) {
        if old.2.to_string() == new.2.to_string() {
            continue;
        }
        out = set_value(&out, new.0, new.1, new.2)?;
    }
    if next.cleanup_enabled
        && (!current.cleanup_enabled || current.cleanup_model_id != next.cleanup_model_id)
    {
        out = set_value(
            &out,
            "cleanup",
            "model",
            cleanup_model(&next.cleanup_model_id),
        )?;
    }
    if current.replacements != next.replacements {
        let pairs: Vec<_> = next
            .replacements
            .iter()
            .map(|r| (r.heard.clone(), r.meant.clone()))
            .collect();
        out = set_string_table(&out, "vocabulary.replace", &pairs)?;
    }
    Ok(out)
}
