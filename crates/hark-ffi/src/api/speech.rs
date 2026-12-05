use anyhow::Result;

/// What one transcription cost, measured inside the process.
pub struct FfiTranscription {
    /// The recognised text.
    pub text: String,
    /// Length of the audio.
    pub audio_s: f64,
    /// Time to create the recognizer.
    pub load_ms: f64,
    /// Time to decode.
    pub decode_ms: f64,
    /// Decode time divided by audio length.
    pub rtf: f64,
    /// Resident memory before the model loaded.
    pub rss_before_kb: u64,
    /// Resident memory right after the decode.
    pub rss_after_kb: u64,
    /// The process's peak resident memory (`VmHWM`).
    pub rss_peak_kb: u64,
}

/// Transcribes a WAV file with an installed speech model. Android builds only.
pub fn speech_transcribe_file(
    model_id: String,
    wav_path: String,
    threads: u32,
) -> Result<FfiTranscription> {
    transcribe(&model_id, &wav_path, threads)
}

#[cfg(target_os = "android")]
fn transcribe(model_id: &str, wav_path: &str, threads: u32) -> Result<FfiTranscription> {
    use std::time::Instant;

    use anyhow::anyhow;
    use hark_audio::{FileSource, Pace};
    use hark_models::ModelStore;

    use crate::models_table::spec;
    use crate::paths;

    let s = spec(model_id).ok_or_else(|| anyhow!("unknown model `{model_id}`"))?;
    let dir = ModelStore::new(paths::models_root()).path(s.manifest_id)?;
    let audio = FileSource::open(wav_path, Pace::Fast)?;
    let audio_s = audio.duration().as_secs_f64();

    let rss_before_kb = proc_status_kb("VmRSS:");
    let t = Instant::now();
    let mut engine = hark_engines::load(s.manifest_id, &dir, threads as usize, &[])?;
    let load_ms = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let text = engine.transcribe(audio.samples())?;
    let decode = t.elapsed().as_secs_f64();
    Ok(FfiTranscription {
        text,
        audio_s,
        load_ms,
        decode_ms: decode * 1e3,
        rtf: decode / audio_s.max(f64::EPSILON),
        rss_before_kb,
        rss_after_kb: proc_status_kb("VmRSS:"),
        rss_peak_kb: proc_status_kb("VmHWM:"),
    })
}

#[cfg(not(target_os = "android"))]
fn transcribe(_: &str, _: &str, _: u32) -> Result<FfiTranscription> {
    anyhow::bail!("on-device speech is only linked into the Android build")
}

#[cfg(target_os = "android")]
fn proc_status_kb(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix(key))
                .and_then(|v| v.split_whitespace().next()?.parse().ok())
        })
        .unwrap_or(0)
}
