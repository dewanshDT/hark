//! One session's audio path: chunking, transcription, vocabulary, fillers and clean-up.

use std::time::{Duration, Instant};

use hark_core::Segment;
use hark_core::vad::{Chunk, Segmenter, VadConfig};
use hark_core::vocab::Replacer;

use crate::ports::{Recognizer, Tidier};

/// How often the open chunk is re-decoded for a live partial caption.
pub const PARTIAL_EVERY: Duration = Duration::from_millis(250);

/// Something the pipeline produced, in the order it happened.
#[derive(Debug, Clone, PartialEq)]
pub enum Produced {
    /// Speech started or stopped.
    Speech(bool),
    /// A live caption for the chunk in progress.
    Partial {
        /// Closed segments plus the open chunk.
        text: String,
        /// Words that will not change any more.
        stable_words: usize,
    },
    /// A chunk was transcribed; clean-up, if any, follows.
    Segment(Segment),
    /// Clean-up finished for a segment.
    Cleaned {
        /// Index of the segment.
        index: usize,
        /// The accepted rewrite.
        clean: Option<String>,
        /// A rewrite the guard rejected.
        rejected: Option<String>,
        /// How long it took.
        clean_ms: u64,
    },
    /// Clean-up failed for a segment.
    CleanFailed(String),
    /// A decode failed; the session goes on.
    DecodeFailed(String),
}

/// What a pipeline needs to know up front.
pub struct PipelineParams<'a> {
    /// Engine id, recorded on each segment.
    pub engine: &'a str,
    /// Heard -> meant replacements.
    pub replacements: &'a [(String, String)],
    /// Chunking.
    pub vad: &'a VadConfig,
    /// The filler pass, when fillers are to be removed.
    pub fillers: Option<fn(&str) -> String>,
}

/// The state of one dictation's audio path.
pub struct Pipeline {
    engine_id: String,
    replacer: Replacer,
    segmenter: Segmenter,
    fillers: Option<fn(&str) -> String>,
    segments: Vec<Segment>,
    clean_ms: Vec<Option<u64>>,
    last_partial: String,
    last_partial_at: Option<Instant>,
    last_open_samples: usize,
    speaking: bool,
}

impl Pipeline {
    /// A fresh pipeline.
    pub fn new(p: PipelineParams<'_>) -> Self {
        Self {
            engine_id: p.engine.to_owned(),
            replacer: Replacer::new(p.replacements.iter().map(|(h, m)| (h.as_str(), m.as_str()))),
            segmenter: Segmenter::new(p.vad),
            fillers: p.fillers,
            segments: Vec::new(),
            clean_ms: Vec::new(),
            last_partial: String::new(),
            last_partial_at: None,
            last_open_samples: 0,
            speaking: false,
        }
    }

    /// Whether speech is in progress.
    pub fn in_speech(&self) -> bool {
        self.segmenter.in_speech()
    }

    /// Time until the next live caption is due, or `None` outside speech.
    pub fn partial_in(&self) -> Option<Duration> {
        if !self.segmenter.in_speech() {
            return None;
        }
        let since = self.last_partial_at.map_or(PARTIAL_EVERY, |t| t.elapsed());
        Some(PARTIAL_EVERY.saturating_sub(since))
    }

    /// The segments so far.
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Clean-up time per segment.
    pub fn clean_ms(&self) -> &[Option<u64>] {
        &self.clean_ms
    }

    /// The text to deliver: each segment's best text, joined.
    pub fn text(&self) -> String {
        join(self.segments.iter().map(Segment::best))
    }

    /// What the engine said, with no layers on top.
    pub fn raw_text(&self) -> String {
        join(self.segments.iter().map(|s| s.raw.as_str()))
    }

    /// Feeds audio; completed chunks are transcribed and cleaned.
    pub fn push(
        &mut self,
        samples: &[f32],
        rec: &mut dyn Recognizer,
        mut tidy: Option<&mut dyn Tidier>,
        out: &mut dyn FnMut(Produced),
    ) {
        let queued = Instant::now();
        let chunks = self.segmenter.push(samples);
        let now = self.segmenter.in_speech();
        if !chunks.is_empty() && !now && !self.speaking {
            out(Produced::Speech(true));
            self.speaking = true;
        }
        if now != self.speaking {
            self.speaking = now;
            out(Produced::Speech(now));
        }
        for chunk in chunks {
            self.process(
                chunk,
                queued,
                rec,
                tidy.as_mut().map(|t| &mut **t as &mut dyn Tidier),
                out,
            );
        }
    }

    /// Ends the audio: the chunk in progress is transcribed too.
    pub fn finish(
        &mut self,
        rec: &mut dyn Recognizer,
        tidy: Option<&mut dyn Tidier>,
        out: &mut dyn FnMut(Produced),
    ) {
        if let Some(chunk) = self.segmenter.flush() {
            self.process(chunk, Instant::now(), rec, tidy, out);
        }
    }

    fn normalise(&self, raw: &str) -> String {
        let replaced = self.replacer.apply(raw);
        match self.fillers {
            Some(f) => f(&replaced),
            None => replaced,
        }
    }

    fn process(
        &mut self,
        chunk: Chunk,
        queued: Instant,
        rec: &mut dyn Recognizer,
        tidy: Option<&mut dyn Tidier>,
        out: &mut dyn FnMut(Produced),
    ) {
        self.last_open_samples = 0;
        let started = Instant::now();
        let raw = match rec.transcribe(&chunk.samples) {
            Ok(raw) => raw,
            Err(e) => {
                out(Produced::DecodeFailed(e));
                return;
            }
        };
        let proc_s = started.elapsed().as_secs_f64();
        let text = self.normalise(&raw);
        if text.trim().is_empty() {
            return;
        }
        let mut seg =
            Segment::new(chunk.start, chunk.end, raw, &self.engine_id).with_replaced(text);
        seg.proc_s = proc_s;
        seg.latency_s = queued.elapsed().as_secs_f64();
        let index = self.segments.len();
        let to_clean = seg.text.clone();
        self.segments.push(seg.clone());
        self.clean_ms.push(None);
        out(Produced::Segment(seg));

        let Some(tidy) = tidy else { return };
        match tidy.clean(&to_clean) {
            Ok(done) => {
                let seg = &mut self.segments[index];
                seg.clean.clone_from(&done.clean);
                seg.clean_rejected.clone_from(&done.rejected);
                self.clean_ms[index] = Some(done.ms);
                out(Produced::Cleaned {
                    index,
                    clean: done.clean,
                    rejected: done.rejected,
                    clean_ms: done.ms,
                });
            }
            Err(e) => out(Produced::CleanFailed(e)),
        }
    }

    /// Re-decodes the open chunk when a caption is due and reports it if it changed.
    pub fn partial(&mut self, rec: &mut dyn Recognizer, out: &mut dyn FnMut(Produced)) {
        if self
            .last_partial_at
            .is_some_and(|t| t.elapsed() < PARTIAL_EVERY)
        {
            return;
        }
        let Some(open) = self.segmenter.open_chunk() else {
            return;
        };
        self.last_partial_at = Some(Instant::now());
        if open.samples.len() <= self.last_open_samples {
            return;
        }
        let raw = match rec.transcribe(&open.samples) {
            Ok(raw) => raw,
            Err(e) => {
                tracing::debug!("partial decode failed: {e}");
                return;
            }
        };
        self.last_open_samples = open.samples.len();
        self.last_partial_at = Some(Instant::now());
        let open_text = self.normalise(&raw);
        let stable_words = self
            .segments
            .iter()
            .map(|s| s.text.split_whitespace().count())
            .sum();
        let text = join(
            self.segments
                .iter()
                .map(|s| s.text.as_str())
                .chain(std::iter::once(open_text.trim())),
        );
        if text.is_empty() || text == self.last_partial {
            return;
        }
        self.last_partial.clone_from(&text);
        out(Produced::Partial { text, stable_words });
    }
}

fn join<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    parts
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
