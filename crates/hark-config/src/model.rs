use std::path::PathBuf;
use std::time::Duration;

use hark_core::session::{AfterMode, SessionConfig, ShortcutMode};
use hark_core::shortcut::Shortcut;
use hark_core::vad::VadConfig;
use hark_core::vocab::Replacer;
use serde::{Deserialize, Serialize};
use toml_edit::DocumentMut;

use crate::defaults::{DEFAULT_CLEANUP_MODEL, DEFAULT_ENGINE, DEFAULT_PASTE_LAST, default_toml};
use crate::reader::Section;
use crate::{ConfigError, paths};

macro_rules! choice_enum {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$vm])* $variant),+ }
        impl $name {
            pub(crate) const OPTIONS: &[(&str, $name)] = &[$(($text, $name::$variant)),+];
        }
    };
}

choice_enum! {
    /// Where captions appear on screen.
    CaptionPosition {
        /// Bottom centre.
        Bottom = "bottom",
        /// Top centre.
        Top = "top",
        /// A screen corner (see [`CaptionCorner`]).
        Corner = "corner",
        /// One narrow line at the bottom centre; older words slide off to the left.
        Compact = "compact",
    }
}

choice_enum! {
    /// Which side the corner caption sits on.
    CaptionCorner {
        /// Left.
        Left = "left",
        /// Right.
        Right = "right",
    }
}

choice_enum! {
    /// Caption text alignment.
    CaptionAlign {
        /// Left aligned.
        Left = "left",
        /// Centred.
        Center = "center",
        /// Right aligned.
        Right = "right",
    }
}

choice_enum! {
    /// When speech models are loaded.
    MemoryLoad {
        /// Load when the user starts talking, unload after a while.
        OnTalk = "on_talk",
        /// Keep loaded.
        Always = "always",
    }
}

choice_enum! {
    /// Cleanup backend.
    CleanupBackend {
        /// No cleanup.
        Off = "off",
        /// In-process llama.cpp with a GGUF.
        Llama = "llama",
        /// A local OpenAI-compatible server.
        Server = "server",
    }
}

/// `[engine]`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineConfig {
    /// Engine name, e.g. `moonshine-base`.
    pub name: String,
    /// CPU threads; 0 means automatic.
    pub threads: u32,
    /// Language code.
    pub language: String,
}

/// `[audio]`
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AudioConfig {
    /// Input device index or name fragment; empty means the system default.
    pub device: String,
}

/// `[storage]`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageConfig {
    /// Data directory override.
    pub dir: Option<PathBuf>,
    /// Python-TUI compatibility: keep each session's audio.
    pub keep_audio: bool,
}

/// `[vocabulary]` and `[vocabulary.replace]`
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Vocabulary {
    /// Words engines should be biased toward.
    pub words: Vec<String>,
    /// `(heard, meant)` pairs in file order.
    pub replace: Vec<(String, String)>,
}

/// `[cleanup]`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupConfig {
    /// Which backend, if any.
    pub backend: CleanupBackend,
    /// GGUF path or `org/repo/file.gguf` (llama) or model name (server).
    pub model: String,
    /// Server base URL.
    pub url: String,
    /// Drop standalone filler words (um, uh) from every segment, with or without a backend.
    pub remove_fillers: bool,
}

/// `[shortcut]`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutConfig {
    /// Key in the format of [`hark_core::shortcut`], e.g. `fn` or `ctrl+option+space`.
    pub key: String,
    /// Hold or toggle.
    pub mode: ShortcutMode,
    /// Toggle mode: finish after this many seconds without speech; 0 is off.
    pub auto_stop_s: u32,
    /// Chord that inserts the last dictation again; empty when switched off.
    pub paste_last: String,
}

impl ShortcutConfig {
    /// The parsed key; falls back to fn for a value that was not validated.
    pub fn trigger(&self) -> Shortcut {
        Shortcut::parse(&self.key).unwrap_or_default()
    }

    /// The parsed paste-last chord, or `None` when it is switched off.
    pub fn paste_trigger(&self) -> Option<Shortcut> {
        Shortcut::parse(&self.paste_last).ok()
    }
}

/// `[behaviour]`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Behaviour {
    /// Insert right away or review first.
    pub after: AfterMode,
    /// Undo window in seconds.
    pub undo_seconds: u32,
    /// The welcome flow has been completed (or skipped).
    pub first_run_done: bool,
}

/// `[captions]`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Captions {
    /// Screen position.
    pub position: CaptionPosition,
    /// Corner side when `position` is `corner`.
    pub corner: CaptionCorner,
    /// Text alignment.
    pub align: CaptionAlign,
    /// Text size in points.
    pub size: u32,
    /// Number of caption lines.
    pub lines: u32,
    /// Backdrop opacity, 0 to 1.
    pub background: f64,
    /// Points between caption lines, 0 to 16.
    pub line_gap: u32,
    /// Caption text colour, `#RRGGBB`.
    pub text_color: String,
    /// Caption band colour, `#RRGGBB`.
    pub background_color: String,
}

/// Parses `#RRGGBB` (case-insensitive) into its channels.
pub fn parse_hex_color(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// `[memory]`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryConfig {
    /// Load policy.
    pub load: MemoryLoad,
    /// Seconds of inactivity before models are unloaded.
    pub unload_after_s: u32,
}

/// `[history]`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    /// Days to keep sessions: 0 keeps nothing, -1 keeps forever.
    pub keep_days: i32,
    /// Keep each session's audio.
    pub keep_audio: bool,
}

/// `[app]`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    /// Open Hark when the user logs in.
    pub open_at_login: bool,
    /// Play a short sound when listening starts.
    pub start_sound: bool,
}

/// `[updates]`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatesConfig {
    /// Check GitHub for a newer release at startup and once a day. Never downloads by itself.
    pub auto_check: bool,
}

/// The whole config with defaults filled in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// `[engine]`
    pub engine: EngineConfig,
    /// `[audio]`
    pub audio: AudioConfig,
    /// `[vad]`
    pub vad: VadConfig,
    /// `[storage]`
    pub storage: StorageConfig,
    /// `[vocabulary]`
    pub vocabulary: Vocabulary,
    /// `[cleanup]`
    pub cleanup: CleanupConfig,
    /// `[shortcut]`
    pub shortcut: ShortcutConfig,
    /// `[behaviour]`
    pub behaviour: Behaviour,
    /// `[captions]`
    pub captions: Captions,
    /// `[memory]`
    pub memory: MemoryConfig,
    /// `[history]`
    pub history: History,
    /// `[app]`
    pub app: AppConfig,
    /// `[updates]`
    pub updates: UpdatesConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self::parse(&default_toml()).expect("built-in default config is valid")
    }
}

impl Config {
    /// Parses and validates config text. Missing keys take their defaults; unknown keys are ignored.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let doc: DocumentMut = text
            .parse()
            .map_err(|e: toml_edit::TomlError| ConfigError::Parse(e.to_string()))?;
        let root = doc.as_table();

        let engine = Section::new(root, "engine")?;
        let audio = Section::new(root, "audio")?;
        let vad = Section::new(root, "vad")?;
        let storage = Section::new(root, "storage")?;
        let vocab = Section::new(root, "vocabulary")?;
        let cleanup = Section::new(root, "cleanup")?;
        let shortcut = Section::new(root, "shortcut")?;
        let behaviour = Section::new(root, "behaviour")?;
        let captions = Section::new(root, "captions")?;
        let memory = Section::new(root, "memory")?;
        let history = Section::new(root, "history")?;
        let app = Section::new(root, "app")?;
        let updates = Section::new(root, "updates")?;

        let defaults = hark_core::vad::VadConfig::default();
        let name = engine.string("name", DEFAULT_ENGINE)?;
        if name.is_empty() {
            return Err(ConfigError::invalid("engine.name", "must not be empty"));
        }
        let shortcut_key = shortcut.string("key", hark_core::shortcut::DEFAULT_KEY)?;
        if let Err(e) = Shortcut::parse(&shortcut_key) {
            return Err(ConfigError::invalid("shortcut.key", e.to_string()));
        }
        let paste_last = shortcut.string("paste_last", DEFAULT_PASTE_LAST)?;
        let paste_last = if paste_last.eq_ignore_ascii_case("off") {
            String::new()
        } else {
            paste_last
        };
        if !paste_last.is_empty() {
            match Shortcut::parse(&paste_last) {
                Ok(Shortcut::Chord(..) | Shortcut::Key(_)) => {}
                Ok(_) => {
                    return Err(ConfigError::invalid(
                        "shortcut.paste_last",
                        "must be a key combination such as ctrl+option+v",
                    ));
                }
                Err(e) => return Err(ConfigError::invalid("shortcut.paste_last", e.to_string())),
            }
            if Shortcut::parse(&paste_last).ok() == Shortcut::parse(&shortcut_key).ok() {
                return Err(ConfigError::invalid(
                    "shortcut.paste_last",
                    "must differ from shortcut.key",
                ));
            }
        }
        let cleanup_backend =
            cleanup.choice("backend", CleanupBackend::Off, CleanupBackend::OPTIONS)?;
        let mut cleanup_model = cleanup.string("model", "")?;
        if cleanup_backend == CleanupBackend::Llama && cleanup_model.is_empty() {
            cleanup_model = DEFAULT_CLEANUP_MODEL.to_owned();
        }
        let storage_dir = storage.string("dir", "")?;

        Ok(Self {
            engine: EngineConfig {
                name,
                threads: engine.int_in("threads", 0, 0, 1024)? as u32,
                language: engine.string("language", "en")?,
            },
            audio: AudioConfig {
                device: audio.string_or_int("device", "")?,
            },
            vad: VadConfig {
                threshold_db: vad.float_in("threshold_db", defaults.threshold_db, 0.0, 60.0)?,
                floor_db: vad.float_in("floor_db", defaults.floor_db, -120.0, 0.0)?,
                min_speech_ms: vad.float_in(
                    "min_speech_ms",
                    defaults.min_speech_ms,
                    0.0,
                    10_000.0,
                )?,
                silence_ms: vad.float_in("silence_ms", defaults.silence_ms, 0.0, 10_000.0)?,
                max_chunk_s: vad.float_in("max_chunk_s", defaults.max_chunk_s, 1.0, 120.0)?,
                preroll_ms: vad.float_in("preroll_ms", defaults.preroll_ms, 0.0, 5_000.0)?,
            },
            storage: StorageConfig {
                dir: (!storage_dir.is_empty())
                    .then(|| paths::expand_home(PathBuf::from(storage_dir))),
                keep_audio: storage.boolean("keep_audio", true)?,
            },
            vocabulary: read_vocabulary(&vocab)?,
            cleanup: CleanupConfig {
                backend: cleanup_backend,
                model: cleanup_model,
                url: cleanup.string("url", "")?,
                remove_fillers: cleanup.boolean("remove_fillers", true)?,
            },
            shortcut: ShortcutConfig {
                key: shortcut_key,
                paste_last,
                mode: shortcut.choice(
                    "mode",
                    ShortcutMode::Hold,
                    &[
                        ("hold", ShortcutMode::Hold),
                        ("toggle", ShortcutMode::Toggle),
                    ],
                )?,
                auto_stop_s: shortcut.int_in("auto_stop_s", 4, 0, 60)? as u32,
            },
            behaviour: Behaviour {
                after: behaviour.choice(
                    "after",
                    AfterMode::Insert,
                    &[("insert", AfterMode::Insert), ("review", AfterMode::Review)],
                )?,
                undo_seconds: behaviour.int_in("undo_seconds", 5, 0, 300)? as u32,
                first_run_done: behaviour.boolean("first_run_done", false)?,
            },
            captions: Captions {
                position: captions.choice(
                    "position",
                    CaptionPosition::Bottom,
                    CaptionPosition::OPTIONS,
                )?,
                corner: captions.choice("corner", CaptionCorner::Left, CaptionCorner::OPTIONS)?,
                align: captions.choice("align", CaptionAlign::Center, CaptionAlign::OPTIONS)?,
                size: captions.int_in("size", 20, 8, 120)? as u32,
                lines: captions.int_in("lines", 2, 1, 8)? as u32,
                background: captions.float_in("background", 0.8, 0.0, 1.0)?,
                line_gap: captions.int_in("line_gap", 0, 0, 16)? as u32,
                text_color: captions.hex_color("text_color", "#FFFFFF")?,
                background_color: captions.hex_color("background_color", "#080808")?,
            },
            memory: MemoryConfig {
                load: memory.choice("load", MemoryLoad::OnTalk, MemoryLoad::OPTIONS)?,
                unload_after_s: memory.int_in("unload_after_s", 120, 0, 86_400)? as u32,
            },
            history: History {
                keep_days: history.int_in("keep_days", 30, -1, 36_500)? as i32,
                keep_audio: history.boolean("keep_audio", true)?,
            },
            app: AppConfig {
                open_at_login: app.boolean("open_at_login", true)?,
                start_sound: app.boolean("start_sound", false)?,
            },
            updates: UpdatesConfig {
                auto_check: updates.boolean("auto_check", true)?,
            },
        })
    }

    /// Reads and validates the file at `path`, writing the default config first if it is missing.
    pub fn load_or_create(path: &std::path::Path) -> Result<Self, ConfigError> {
        let io = |source| ConfigError::Io {
            path: path.to_owned(),
            source,
        };
        if !path.exists() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(io)?;
            }
            std::fs::write(path, default_toml()).map_err(io)?;
        }
        Self::parse(&std::fs::read_to_string(path).map_err(io)?)
    }

    /// The vocabulary replacer for this config.
    pub fn replacer(&self) -> Replacer {
        Replacer::new(
            self.vocabulary
                .replace
                .iter()
                .map(|(h, m)| (h.as_str(), m.as_str())),
        )
    }

    /// The dictation state machine settings derived from this config.
    pub fn session_config(&self) -> SessionConfig {
        SessionConfig {
            shortcut: self.shortcut.mode,
            after: self.behaviour.after,
            undo_window: Duration::from_secs(self.behaviour.undo_seconds.into()),
            cleanup: self.cleanup.backend != CleanupBackend::Off,
            ..SessionConfig::default()
        }
    }
}

fn read_vocabulary(vocab: &Section) -> Result<Vocabulary, ConfigError> {
    let words = match vocab.array("words")? {
        None => Vec::new(),
        Some(arr) => arr
            .iter()
            .map(|v| {
                v.as_str().map(|s| s.trim().to_owned()).ok_or_else(|| {
                    ConfigError::invalid("vocabulary.words", "expected a list of strings")
                })
            })
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|w| !w.is_empty())
            .collect(),
    };
    let mut replace = Vec::new();
    if let Some(table) = vocab.table("replace")? {
        for (heard, item) in table.iter() {
            let meant = item.as_str().ok_or_else(|| {
                ConfigError::invalid(format!("vocabulary.replace.{heard}"), "expected a string")
            })?;
            replace.push((heard.to_owned(), meant.to_owned()));
        }
    }
    Ok(Vocabulary { words, replace })
}
