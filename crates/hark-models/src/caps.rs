use serde::Deserialize;

use crate::manifest::{Kind, Manifest, Model};

/// Operating system a model can run on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Platform {
    /// macOS.
    #[serde(rename = "macos")]
    MacOs,
    /// Windows.
    #[serde(rename = "windows")]
    Windows,
    /// Linux desktop.
    #[serde(rename = "linux")]
    Linux,
    /// Android.
    #[serde(rename = "android")]
    Android,
}

impl Platform {
    /// The platform this binary was built for.
    pub fn current() -> Self {
        if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// Whether this is a desktop OS.
    pub fn is_desktop(self) -> bool {
        self != Self::Android
    }
}

/// How prominently a model is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// Can be the default pick for some language.
    Recommended,
    /// Listed, never auto-picked first.
    Option,
    /// Listed with an "experimental" flag.
    Experimental,
}

/// What a speech-to-text model can do.
#[derive(Debug, Clone, Deserialize)]
pub struct Caps {
    /// BCP-47 primary language codes, or `["*"]` for every language Whisper knows.
    pub languages: Vec<String>,
    /// Whether the model can detect the spoken language itself.
    pub auto_language: bool,
    /// Whether custom vocabulary (hotwords) is honoured.
    pub vocabulary: bool,
    /// Platforms the model runs on.
    pub platforms: Vec<Platform>,
    /// Peak working set while transcribing, in MiB.
    pub ram_mb: u64,
    /// Licence of the weights.
    pub license: String,
    /// How prominently to offer the model.
    pub tier: Tier,
}

/// Normalises `en-US`, `EN_us`, ... to the primary subtag `en`; `auto` is kept.
pub fn primary_language(lang: &str) -> String {
    lang.split(['-', '_'])
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

impl Model {
    /// Capabilities of a speech-to-text model.
    pub fn caps(&self) -> Option<&Caps> {
        self.caps.as_ref()
    }

    /// Whether the model can transcribe `lang` (`"auto"` asks for language detection).
    pub fn supports_language(&self, lang: &str) -> bool {
        let Some(caps) = self.caps() else {
            return false;
        };
        let lang = primary_language(lang);
        if lang == "auto" {
            return caps.auto_language;
        }
        caps.languages.iter().any(|l| l == "*" || *l == lang)
    }

    /// Whether the model runs on `platform`.
    pub fn supports_platform(&self, platform: Platform) -> bool {
        self.caps().is_some_and(|c| c.platforms.contains(&platform))
    }
}

/// Languages whose accuracy is poor on every model; the picker flags them.
pub fn is_experimental_language(lang: &str) -> bool {
    matches!(primary_language(lang).as_str(), "hi")
}

/// Margin factor: a model is offered only if the machine has this many times its working set.
const RAM_HEADROOM: u64 = 2;

/// Whether a machine with `total_ram_mb` can comfortably run the model.
pub fn fits_ram(model: &Model, total_ram_mb: u64) -> bool {
    model
        .caps()
        .is_some_and(|c| c.ram_mb.saturating_mul(RAM_HEADROOM) <= total_ram_mb)
}

fn priority(lang: &str, platform: Platform) -> &'static [&'static str] {
    let desktop = platform.is_desktop();
    match (lang, desktop) {
        ("auto", true) => &["whisper-turbo", "parakeet-tdt-v3", "sensevoice-small"],
        ("auto", false) => &["whisper-small", "sensevoice-small"],
        ("en", true) => &["parakeet-tdt", "moonshine-v2-base", "parakeet-tdt-v3"],
        ("en", false) => &["moonshine-v2-base", "canary-180m-flash"],
        ("zh" | "ja" | "ko" | "yue", _) => &["sensevoice-small"],
        ("de", true) => &["cohere-transcribe", "whisper-turbo", "parakeet-tdt-v3"],
        ("de" | "fr" | "es", false) => &["canary-180m-flash"],
        (_, true) => &["parakeet-tdt-v3", "whisper-turbo"],
        (_, false) => &["whisper-small"],
    }
}

/// Models able to run `language` on this machine, best first.
///
/// The first item is the recommendation. Models that do not fit `total_ram_mb` are left out.
pub fn recommend<'a>(
    manifest: &'a Manifest,
    language: &str,
    platform: Platform,
    total_ram_mb: u64,
) -> Vec<&'a Model> {
    let lang = primary_language(language);
    let order = priority(&lang, platform);
    let mut found: Vec<&Model> = manifest
        .models
        .iter()
        .filter(|m| m.kind == Kind::Stt)
        .filter(|m| m.supports_language(&lang) && m.supports_platform(platform))
        .filter(|m| fits_ram(m, total_ram_mb))
        .collect();
    found.sort_by_key(|m| {
        let rank = order
            .iter()
            .position(|id| *id == m.id)
            .unwrap_or(order.len());
        let tier = m.caps().map_or(Tier::Experimental, |c| c.tier);
        (rank, tier, m.total_size())
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(lang: &str, platform: Platform, ram: u64) -> Vec<String> {
        recommend(&Manifest::embedded(), lang, platform, ram)
            .iter()
            .map(|m| m.id.clone())
            .collect()
    }

    fn first(lang: &str, platform: Platform, ram: u64) -> String {
        ids(lang, platform, ram).remove(0)
    }

    #[test]
    fn every_stt_model_has_caps() {
        for m in &Manifest::embedded().models {
            assert_eq!(m.caps().is_some(), m.kind == Kind::Stt, "{}", m.id);
        }
    }

    #[test]
    fn english_defaults() {
        assert_eq!(first("en", Platform::Linux, 16_000), "parakeet-tdt");
        assert_eq!(first("en-US", Platform::MacOs, 16_000), "parakeet-tdt");
        assert_eq!(first("en", Platform::Android, 8_000), "moonshine-v2-base");
    }

    #[test]
    fn european_defaults() {
        assert_eq!(first("fr", Platform::Windows, 16_000), "parakeet-tdt-v3");
        assert_eq!(first("pl", Platform::Windows, 16_000), "parakeet-tdt-v3");
        assert_eq!(first("es", Platform::Android, 6_000), "canary-180m-flash");
        assert_eq!(first("pl", Platform::Android, 6_000), "whisper-small");
    }

    #[test]
    fn german_needs_ram_for_cohere() {
        assert_eq!(first("de", Platform::Linux, 16_000), "cohere-transcribe");
        assert_eq!(first("de", Platform::Linux, 8_000), "cohere-transcribe");
        assert_eq!(first("de", Platform::Linux, 6_000), "whisper-turbo");
        assert_eq!(first("de", Platform::Linux, 4_000), "parakeet-tdt-v3");
        assert_eq!(first("de", Platform::Android, 6_000), "canary-180m-flash");
    }

    #[test]
    fn cjk_uses_sensevoice_everywhere() {
        for lang in ["zh", "ja", "ko", "yue"] {
            assert_eq!(first(lang, Platform::Linux, 16_000), "sensevoice-small");
            assert_eq!(first(lang, Platform::Android, 4_000), "sensevoice-small");
        }
    }

    #[test]
    fn other_languages_fall_back_to_whisper() {
        assert_eq!(first("hi", Platform::Linux, 16_000), "whisper-turbo");
        assert_eq!(first("hi", Platform::Android, 6_000), "whisper-small");
        assert!(is_experimental_language("hi"));
        assert!(!is_experimental_language("de"));
    }

    #[test]
    fn auto_only_offers_detecting_models() {
        let m = Manifest::embedded();
        for model in recommend(&m, "auto", Platform::Linux, 16_000) {
            assert!(model.caps().unwrap().auto_language, "{}", model.id);
        }
        assert_eq!(first("auto", Platform::Linux, 16_000), "whisper-turbo");
        assert_eq!(first("auto", Platform::Android, 6_000), "whisper-small");
    }

    #[test]
    fn small_machines_drop_big_models() {
        let list = ids("en", Platform::Linux, 2_000);
        assert!(!list.contains(&"parakeet-tdt".to_owned()));
        assert!(list.contains(&"moonshine-v2-base".to_owned()));
        assert!(ids("en", Platform::Linux, 100).is_empty());
    }

    #[test]
    fn platforms_filter() {
        assert!(!ids("en", Platform::Android, 64_000).contains(&"parakeet-tdt".to_owned()));
        assert!(ids("en", Platform::Linux, 64_000).contains(&"parakeet-tdt".to_owned()));
    }

    #[test]
    fn language_support() {
        let m = Manifest::embedded();
        assert!(m.get("whisper-turbo").unwrap().supports_language("xx"));
        assert!(m.get("whisper-turbo").unwrap().supports_language("auto"));
        assert!(!m.get("parakeet-tdt").unwrap().supports_language("de"));
        assert!(
            m.get("canary-180m-flash")
                .unwrap()
                .supports_language("DE_de")
        );
        assert!(!m.get("silero-vad").unwrap().supports_language("en"));
        assert!(
            !m.get("cohere-transcribe")
                .unwrap()
                .supports_language("auto")
        );
    }

    #[test]
    fn vocabulary_only_on_parakeet_v2() {
        let m = Manifest::embedded();
        let with: Vec<_> = m
            .models
            .iter()
            .filter(|x| x.caps().is_some_and(|c| c.vocabulary))
            .map(|x| x.id.as_str())
            .collect();
        assert_eq!(with, ["parakeet-tdt"]);
    }
}
