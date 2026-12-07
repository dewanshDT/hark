use std::path::Path;

use sherpa_onnx::{
    OfflineCanaryModelConfig, OfflineCohereTranscribeModelConfig, OfflineModelConfig,
    OfflineMoonshineModelConfig, OfflineSenseVoiceModelConfig, OfflineTransducerModelConfig,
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
    "parakeet-tdt-v3",
    "moonshine-v2-tiny",
    "moonshine-v2-base",
    "moonshine-v2-base-es",
    "whisper-small",
    "whisper-turbo",
    "sensevoice-small",
    "canary-180m-flash",
    "cohere-transcribe",
];

#[derive(Clone, Copy)]
enum Arch {
    Moonshine,
    MoonshineV2,
    Whisper {
        prefix: &'static str,
        multilingual: bool,
    },
    ParakeetTdt,
    SenseVoice,
    Canary,
    Cohere,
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
        "moonshine-v2-tiny" => ("moonshine-v2-tiny", Arch::MoonshineV2),
        "moonshine-v2-base" => ("moonshine-v2-base", Arch::MoonshineV2),
        "moonshine-v2-base-es" => ("moonshine-v2-base-es", Arch::MoonshineV2),
        "whisper-tiny" => ("whisper-tiny", Arch::whisper_en("tiny.en")),
        "whisper-base" => ("whisper-base", Arch::whisper_en("base.en")),
        "whisper-small" => ("whisper-small", Arch::whisper_multi("small")),
        "whisper-turbo" => ("whisper-turbo", Arch::whisper_multi("turbo")),
        "parakeet-tdt" => ("parakeet-tdt", Arch::ParakeetTdt),
        "parakeet-tdt-v3" => ("parakeet-tdt-v3", Arch::ParakeetTdt),
        "sensevoice-small" => ("sensevoice-small", Arch::SenseVoice),
        "canary-180m-flash" => ("canary-180m-flash", Arch::Canary),
        "cohere-transcribe" => ("cohere-transcribe", Arch::Cohere),
        _ => return None,
    };
    Some(EngineInfo {
        id,
        // Parakeet v3's tokenizer ignores the biasing list (measured), so only v2 is wired.
        hotwords: id == "parakeet-tdt",
        arch,
    })
}

impl Arch {
    fn whisper_en(prefix: &'static str) -> Self {
        Self::Whisper {
            prefix,
            multilingual: false,
        }
    }

    fn whisper_multi(prefix: &'static str) -> Self {
        Self::Whisper {
            prefix,
            multilingual: true,
        }
    }
}

fn file(dir: &Path, name: &str) -> Result<String> {
    let path = dir.join(name);
    if !path.is_file() {
        return Err(Error::MissingFile(path.display().to_string()));
    }
    Ok(path.to_string_lossy().into_owned())
}

impl EngineInfo {
    pub(crate) fn model_config(
        &self,
        dir: &Path,
        threads: usize,
        language: Option<&str>,
    ) -> Result<OfflineModelConfig> {
        let language = language
            .map(hark_models::primary_language)
            .filter(|l| !l.is_empty() && l != "auto");
        let language = language.as_deref();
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
            Arch::MoonshineV2 => {
                config.moonshine = OfflineMoonshineModelConfig {
                    encoder: Some(file(dir, "encoder_model.ort")?),
                    merged_decoder: Some(file(dir, "decoder_model_merged.ort")?),
                    ..Default::default()
                };
                config.tokens = Some(file(dir, "tokens.txt")?);
            }
            Arch::Whisper {
                prefix,
                multilingual,
            } => {
                config.whisper = OfflineWhisperModelConfig {
                    encoder: Some(file(dir, &format!("{prefix}-encoder.int8.onnx"))?),
                    decoder: Some(file(dir, &format!("{prefix}-decoder.int8.onnx"))?),
                    language: Some(if multilingual {
                        language.unwrap_or_default().into()
                    } else {
                        "en".into()
                    }),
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
            Arch::SenseVoice => {
                config.sense_voice = OfflineSenseVoiceModelConfig {
                    model: Some(file(dir, "model.int8.onnx")?),
                    language: Some(language.unwrap_or_default().into()),
                    use_itn: true,
                };
                config.tokens = Some(file(dir, "tokens.txt")?);
            }
            Arch::Canary => {
                let lang: String = language.unwrap_or("en").into();
                config.canary = OfflineCanaryModelConfig {
                    encoder: Some(file(dir, "encoder.int8.onnx")?),
                    decoder: Some(file(dir, "decoder.int8.onnx")?),
                    src_lang: Some(lang.clone()),
                    tgt_lang: Some(lang),
                    use_pnc: true,
                };
                config.tokens = Some(file(dir, "tokens.txt")?);
            }
            Arch::Cohere => {
                config.cohere_transcribe = OfflineCohereTranscribeModelConfig {
                    encoder: Some(file(dir, "encoder.int8.onnx")?),
                    decoder: Some(file(dir, "decoder.int8.onnx")?),
                    language: Some(language.unwrap_or("en").into()),
                    use_punct: true,
                    use_itn: true,
                };
                config.tokens = Some(file(dir, "tokens.txt")?);
            }
        }
        Ok(config)
    }
}
