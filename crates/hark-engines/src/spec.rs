use std::path::Path;

use sherpa_onnx::{
    OfflineModelConfig, OfflineMoonshineModelConfig, OfflineTransducerModelConfig,
    OfflineWhisperModelConfig,
};

use crate::{Error, Result};

/// Ids accepted by [`load`](crate::load).
pub const ENGINE_IDS: &[&str] = &[
    "moonshine-tiny",
    "moonshine-base",
    "whisper-tiny",
    "whisper-base",
    "parakeet-tdt",
];

#[derive(Clone, Copy)]
enum Arch {
    Moonshine,
    Whisper { prefix: &'static str },
    ParakeetTdt,
}

/// Static facts about an engine.
#[derive(Clone, Copy)]
pub struct EngineInfo {
    /// Engine id (same as the `hark-models` model id).
    pub id: &'static str,
    /// Whether contextual biasing is wired for this engine.
    pub hotwords: bool,
    arch: Arch,
}

impl std::fmt::Debug for EngineInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineInfo")
            .field("id", &self.id)
            .field("hotwords", &self.hotwords)
            .finish()
    }
}

/// Looks up an engine by id.
pub fn info(id: &str) -> Option<EngineInfo> {
    let (id, arch) = match id {
        "moonshine-tiny" => ("moonshine-tiny", Arch::Moonshine),
        "moonshine-base" => ("moonshine-base", Arch::Moonshine),
        "whisper-tiny" => ("whisper-tiny", Arch::Whisper { prefix: "tiny.en" }),
        "whisper-base" => ("whisper-base", Arch::Whisper { prefix: "base.en" }),
        "parakeet-tdt" => ("parakeet-tdt", Arch::ParakeetTdt),
        _ => return None,
    };
    Some(EngineInfo {
        id,
        hotwords: matches!(arch, Arch::ParakeetTdt),
        arch,
    })
}

fn file(dir: &Path, name: &str) -> Result<String> {
    let path = dir.join(name);
    if !path.is_file() {
        return Err(Error::MissingFile(path.display().to_string()));
    }
    Ok(path.to_string_lossy().into_owned())
}

impl EngineInfo {
    pub(crate) fn model_config(&self, dir: &Path, threads: usize) -> Result<OfflineModelConfig> {
        let mut config = OfflineModelConfig {
            num_threads: threads.max(1) as i32,
            ..Default::default()
        };
        match self.arch {
            Arch::Moonshine => {
                config.moonshine = OfflineMoonshineModelConfig {
                    preprocessor: Some(file(dir, "preprocess.onnx")?),
                    encoder: Some(file(dir, "encode.int8.onnx")?),
                    uncached_decoder: Some(file(dir, "uncached_decode.int8.onnx")?),
                    cached_decoder: Some(file(dir, "cached_decode.int8.onnx")?),
                    merged_decoder: None,
                };
                config.tokens = Some(file(dir, "tokens.txt")?);
            }
            Arch::Whisper { prefix } => {
                config.whisper = OfflineWhisperModelConfig {
                    encoder: Some(file(dir, &format!("{prefix}-encoder.int8.onnx"))?),
                    decoder: Some(file(dir, &format!("{prefix}-decoder.int8.onnx"))?),
                    language: Some("en".into()),
                    task: Some("transcribe".into()),
                    ..Default::default()
                };
                config.tokens = Some(file(dir, &format!("{prefix}-tokens.txt"))?);
            }
            Arch::ParakeetTdt => {
                config.transducer = OfflineTransducerModelConfig {
                    encoder: Some(file(dir, "encoder.int8.onnx")?),
                    decoder: Some(file(dir, "decoder.int8.onnx")?),
                    joiner: Some(file(dir, "joiner.int8.onnx")?),
                };
                config.tokens = Some(file(dir, "tokens.txt")?);
                config.model_type = Some("nemo_transducer".into());
            }
        }
        Ok(config)
    }
}
