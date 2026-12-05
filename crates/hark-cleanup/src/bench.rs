//! The reference cleanup benchmark (`hark/bench_cleanup.py`): 8 segments that need fixing and
//! 6 that are already clean, scored by word error rate against hand-written text.

use std::time::Instant;

use hark_core::cleanup::{accept, build_messages, for_model, tidy_reply};

use crate::backend::{CleanupBackend, Result};
use crate::wer::{normalize, word_errors};

/// Vocabulary given to the model for every sample.
pub const WORDS: [&str; 6] = [
    "Dewansh",
    "Hark",
    "Storm",
    "Moonshine",
    "Wispr Flow",
    "Whistle",
];

/// Segments that need cleanup: `(raw engine-style text, what a careful human would write)`.
pub const FIX: [(&str, &str); 8] = [
    (
        "um so hi my name is devansh and i'm testing hark",
        "So hi, my name is Dewansh and I'm testing Hark.",
    ),
    (
        "let's meet on tuesday no wait wednesday at three",
        "Let's meet on Wednesday at three.",
    ),
    (
        "uh i think the mool shah base model is like pretty good",
        "I think the Moonshine base model is pretty good.",
    ),
    (
        "can you uh send me the the report by friday",
        "Can you send me the report by Friday?",
    ),
    (
        "we need to fix the storm sink bug before the release you know",
        "We need to fix the Storm sync bug before the release.",
    ),
    (
        "so basically i mean the latency is about two hundred milliseconds",
        "So basically the latency is about two hundred milliseconds.",
    ),
    (
        "the meeting is at four sorry five pm in the main room",
        "The meeting is at five pm in the main room.",
    ),
    (
        "whisper flow does this kind of cleanup automatically",
        "Wispr Flow does this kind of cleanup automatically.",
    ),
];

/// Segments that are already clean and must come back unchanged.
pub const KEEP: [&str; 6] = [
    "The weather was cold, so we stayed inside and read for most of the afternoon.",
    "Please add milk, eggs and bread to the shopping list.",
    "I don't think that's the right approach, but let's try it anyway.",
    "The train leaves at seven fifteen from platform two.",
    "She said the results would be ready by the end of the week.",
    "Our team shipped three features this sprint and fixed a dozen bugs.",
];

/// Result for one sample.
#[derive(Debug, Clone)]
pub struct Row {
    /// Input text.
    pub raw: String,
    /// Expected text.
    pub want: String,
    /// Model output after tidying.
    pub out: String,
    /// Whether the guards accepted the output.
    pub accepted: bool,
    /// Model time in seconds.
    pub seconds: f64,
    /// Word errors of the text that would be used (raw when rejected).
    pub errors: usize,
    /// Words in the expected text.
    pub words: usize,
    /// Whether the used text equals the expected text.
    pub exact: bool,
}

/// All rows for one model plus load time and memory.
#[derive(Debug, Clone)]
pub struct BenchResult {
    /// Backend model id.
    pub model: String,
    /// Seconds to construct the backend.
    pub load_seconds: f64,
    /// Peak resident set size of the process in MB, if available.
    pub peak_mb: Option<u64>,
    /// One row per sample, fix samples first.
    pub rows: Vec<Row>,
}

/// Aggregates of a [`BenchResult`].
#[derive(Debug, Clone, Copy)]
pub struct Summary {
    /// Mean seconds per segment.
    pub mean_s: f64,
    /// Slowest segment in seconds.
    pub max_s: f64,
    /// Word error rate (percent) on the fix samples.
    pub fix_wer: f64,
    /// Word error rate (percent) on the keep samples.
    pub keep_wer: f64,
    /// Samples the guards rejected.
    pub rejected: usize,
    /// Samples whose used text matched exactly.
    pub exact: usize,
}

fn wer_pct(rows: &[Row]) -> f64 {
    let errors: usize = rows.iter().map(|r| r.errors).sum();
    let words: usize = rows.iter().map(|r| r.words).sum();
    100.0 * errors as f64 / words.max(1) as f64
}

/// Word error rate (percent) of the fix samples with no cleanup at all.
pub fn raw_fix_wer() -> f64 {
    let errors: usize = FIX
        .iter()
        .map(|(raw, want)| word_errors(&normalize(want), &normalize(raw)))
        .sum();
    let words: usize = FIX.iter().map(|(_, want)| normalize(want).len()).sum();
    100.0 * errors as f64 / words as f64
}

impl BenchResult {
    /// Computes the table figures.
    pub fn summary(&self) -> Summary {
        let (fix, keep) = self.rows.split_at(FIX.len());
        let times = || self.rows.iter().map(|r| r.seconds);
        Summary {
            mean_s: times().sum::<f64>() / self.rows.len() as f64,
            max_s: times().fold(0.0, f64::max),
            fix_wer: wer_pct(fix),
            keep_wer: wer_pct(keep),
            rejected: self.rows.iter().filter(|r| !r.accepted).count(),
            exact: self.rows.iter().filter(|r| r.exact).count(),
        }
    }

    /// Column header matching [`table_row`](Self::table_row).
    pub fn table_header() -> String {
        format!(
            "{:<44} {:>7} {:>6} {:>6} {:>8} {:>8} {:>9} {:>9} {:>6}",
            "model",
            "mean s",
            "max s",
            "load s",
            "peak MB",
            "fix WER",
            "keep WER",
            "rejected",
            "exact"
        )
    }

    /// One table line in the reference format.
    pub fn table_row(&self) -> String {
        let s = self.summary();
        let n = self.rows.len();
        let name = self.model.strip_suffix(".gguf").unwrap_or(&self.model);
        let peak = self.peak_mb.unwrap_or(0);
        format!(
            "{name:<44} {:7.2} {:6.2} {:6.1} {peak:8} {:7.1}% {:8.1}% {:>5}/{n:<3} {:>3}/{n}",
            s.mean_s, s.max_s, self.load_seconds, s.fix_wer, s.keep_wer, s.rejected, s.exact,
        )
    }
}

/// Process peak resident set size in MB (not measured off Unix).
#[cfg(not(unix))]
pub fn peak_rss_mb() -> Option<u64> {
    None
}

/// Process peak resident set size in MB.
#[cfg(unix)]
pub fn peak_rss_mb() -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `usage` is a valid out-pointer for getrusage.
    let usage = unsafe {
        if libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) != 0 {
            return None;
        }
        usage.assume_init()
    };
    let max = u64::try_from(usage.ru_maxrss).ok()?;
    Some(if cfg!(target_os = "macos") {
        max >> 20
    } else {
        max >> 10
    })
}

/// Loads a backend with `backend_factory(threads)` and runs every sample through it with no
/// context, after one untimed warm-up call.
pub fn bench<B: CleanupBackend>(
    backend_factory: impl FnOnce(usize) -> Result<B>,
    threads: usize,
) -> Result<BenchResult> {
    let start = Instant::now();
    let mut backend = backend_factory(threads)?;
    let load_seconds = start.elapsed().as_secs_f64();
    let words: Vec<String> = WORDS.iter().map(|w| (*w).to_owned()).collect();
    let model = backend.model_id().to_owned();

    let mut run = |raw: &str| -> Result<(String, f64)> {
        let messages = for_model(build_messages(raw, &[], &words), &model);
        let t = Instant::now();
        let reply = backend.chat(&messages)?;
        Ok((tidy_reply(&reply), t.elapsed().as_secs_f64()))
    };
    run("warm up")?;

    let samples = FIX.iter().copied().chain(KEEP.iter().map(|s| (*s, *s)));
    let mut rows = Vec::new();
    for (raw, want) in samples {
        let (out, seconds) = run(raw)?;
        let accepted = accept(raw, &out);
        let got = if accepted { out.as_str() } else { raw };
        let reference = normalize(want);
        rows.push(Row {
            raw: raw.to_owned(),
            want: want.to_owned(),
            accepted,
            seconds,
            errors: word_errors(&reference, &normalize(got)),
            words: reference.len(),
            exact: got.trim() == want.trim(),
            out,
        });
    }
    Ok(BenchResult {
        model,
        load_seconds,
        peak_mb: peak_rss_mb(),
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Locality;
    use hark_core::cleanup::ChatMessage;

    struct Echo;
    impl CleanupBackend for Echo {
        fn chat(&mut self, messages: &[ChatMessage]) -> Result<String> {
            let last = &messages.last().unwrap().content;
            Ok(last.rsplit("CURRENT segment:\n").next().unwrap().to_owned())
        }
        fn locality(&self) -> Locality {
            Locality::OnDevice
        }
        fn model_id(&self) -> &str {
            "echo.gguf"
        }
    }

    #[test]
    fn echo_backend_scores_like_no_cleanup() {
        let r = bench(|_| Ok(Echo), 1).unwrap();
        let s = r.summary();
        assert_eq!(r.rows.len(), 14);
        assert!((s.fix_wer - raw_fix_wer()).abs() < 1e-9);
        assert_eq!(s.keep_wer, 0.0);
        assert!(r.table_row().starts_with("echo "));
    }
}
