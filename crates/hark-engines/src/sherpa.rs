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

impl SpeechEngine for SherpaEngine {
    fn id(&self) -> &str {
        self.info.id
    }

    fn locality(&self) -> Locality {
        Locality::OnDevice
    }

    fn transcribe(&mut self, samples_16k: &[f32]) -> Result<String> {
        if samples_16k.is_empty() {
            return Ok(String::new());
        }
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(16_000, samples_16k);
        self.recognizer.decode(&stream);
        let result = stream
            .get_result()
            .ok_or_else(|| Error::Input("recognizer returned no result".into()))?;
        Ok(result.text.trim().to_owned())
    }

    fn supports_hotwords(&self) -> bool {
        self.info.hotwords
    }
}
