//! What the app knows about each model beyond the manifest: names, accuracy and memory.

use hark_models::Kind;

pub struct Spec {
    pub id: &'static str,
    pub manifest_id: &'static str,
    pub kind: Kind,
    pub name: &'static str,
    pub description: &'static str,
    /// Speech: word error rate on LibriSpeech (M1 run). Clean-up: words still wrong after it.
    pub wer_pct: f64,
    pub memory_mb: u32,
    pub recommended: bool,
}

pub const SPECS: &[Spec] = &[
    Spec {
        id: "moonshine-base",
        manifest_id: "moonshine-base",
        kind: Kind::Stt,
        name: "Moonshine Base",
        description: "Best all-rounder for English · ~460 MB while talking",
        wer_pct: 7.1,
        memory_mb: 460,
        recommended: true,
    },
    Spec {
        id: "moonshine-tiny",
        manifest_id: "moonshine-tiny",
        kind: Kind::Stt,
        name: "Moonshine Tiny",
        description: "A little less accurate · ~230 MB",
        wer_pct: 8.9,
        memory_mb: 230,
        recommended: false,
    },
    Spec {
        id: "whisper-base",
        manifest_id: "whisper-base",
        kind: Kind::Stt,
        name: "Whisper Base",
        description: "Small and steady · ~320 MB",
        wer_pct: 9.6,
        memory_mb: 320,
        recommended: false,
    },
    Spec {
        id: "whisper-tiny",
        manifest_id: "whisper-tiny",
        kind: Kind::Stt,
        name: "Whisper Tiny",
        description: "Small · ~200 MB",
        wer_pct: 9.8,
        memory_mb: 200,
        recommended: false,
    },
    Spec {
        id: "parakeet-tdt",
        manifest_id: "parakeet-tdt",
        kind: Kind::Stt,
        name: "Parakeet TDT",
        description: "Most accurate · larger download",
        wer_pct: 3.0,
        memory_mb: 900,
        recommended: false,
    },
    Spec {
        id: "qwen3-4b",
        manifest_id: "qwen3-4b-instruct",
        kind: Kind::Llm,
        name: "Qwen3 4B",
        description: "Gets 99% of words right after clean-up and leaves text that was already fine untouched · 2.4 GB on disk, ~4 GB while working",
        wer_pct: 1.0,
        memory_mb: 3900,
        recommended: true,
    },
    Spec {
        id: "gemma3-1b",
        manifest_id: "gemma3-1b-it",
        kind: Kind::Llm,
        name: "Gemma 3 1B",
        description: "Faster, but changed 11% of words in text that was already fine · ~1.2 GB while working",
        wer_pct: 13.0,
        memory_mb: 1200,
        recommended: false,
    },
];

pub fn spec(id: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.id == id)
}
