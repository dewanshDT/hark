use std::path::Path;

use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig};

use crate::hotwords;
use crate::spec::EngineInfo;
use crate::{Error, Locality, Result, SpeechEngine};

pub(crate) struct SherpaEngine {
    info: EngineInfo,
    recognizer: OfflineRecognizer,
}

impl SherpaEngine {
    pub(crate) fn load(
        info: EngineInfo,
        dir: &Path,
        threads: usize,
        hotwords: &[String],
        language: Option<&str>,
    ) -> Result<Self> {
        let mut config = OfflineRecognizerConfig {
            model_config: info.model_config(dir, threads, language)?,
            ..Default::default()
        };
        crate::check_memory(info.id, crate::memory::available_mb())?;
        let hotwords_file = (info.hotwords && !hotwords.is_empty())
            .then(|| hotwords::configure(&mut config, dir, hotwords))
            .transpose()?;
        let recognizer =
            OfflineRecognizer::create(&config).ok_or_else(|| Error::Load(info.id.to_owned()));
        if let Some(path) = hotwords_file {
            let _ = std::fs::remove_file(path);
        }
        Ok(Self {
            info,
            recognizer: recognizer?,
        })
    }
}

impl SherpaEngine {
    fn decode(&mut self, samples: &[f32]) -> Result<String> {
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(16_000, samples);
        self.recognizer.decode(&stream);
        let result = stream
            .get_result()
            .ok_or_else(|| Error::Input("recognizer returned no result".into()))?;
        Ok(result.text.trim().to_owned())
    }
}

impl SpeechEngine for SherpaEngine {
    fn id(&self) -> &str {
        self.info.id
    }

    fn locality(&self) -> Locality {
        Locality::OnDevice
    }

    fn transcribe(&mut self, samples_16k: &[f32]) -> Result<String> {
        let mut parts = Vec::new();
        for chunk in crate::chunks::split(samples_16k, crate::chunks::MAX_SEGMENT_SAMPLES) {
            let text = self.decode(chunk)?;
            if !text.is_empty() {
                parts.push(text);
            }
        }
        Ok(parts.join(" "))
    }

    fn supports_hotwords(&self) -> bool {
        self.info.hotwords
    }
}
