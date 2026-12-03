//! Energy voice-activity detection and speech chunking.
//!
//! A 30 ms frame is speech when it is `threshold_db` above a tracked background level and above
//! an absolute floor. The [`Segmenter`] turns speech runs into [`Chunk`]s: it keeps a short
//! pre-roll, closes a chunk after `silence_ms` of quiet, and force-splits long monologues at the
//! quietest frame near `max_chunk_s`. Behaviour matches the Python reference (`hark/vad.py`).

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Sample rate the whole pipeline runs at.
pub const SAMPLE_RATE: u32 = 16_000;
/// Samples per analysis frame (30 ms).
pub const FRAME_SAMPLES: usize = 480;
/// Duration of one frame in seconds.
pub const FRAME_S: f64 = FRAME_SAMPLES as f64 / SAMPLE_RATE as f64;

const TAIL_FRAMES: usize = 7;
const SPLIT_WINDOW_S: f64 = 2.0;

/// The `[vad]` knobs. Defaults match the Python reference.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VadConfig {
    /// How far above the background noise counts as speech.
    pub threshold_db: f64,
    /// Nothing quieter than this is ever speech.
    pub floor_db: f64,
    /// Blips shorter than this are ignored.
    pub min_speech_ms: f64,
    /// This much quiet ends a chunk.
    pub silence_ms: f64,
    /// Long monologues are split at about this length.
    pub max_chunk_s: f64,
    /// Audio kept from just before speech starts.
    pub preroll_ms: f64,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            threshold_db: 9.0,
            floor_db: -55.0,
            min_speech_ms: 200.0,
            silence_ms: 600.0,
            max_chunk_s: 15.0,
            preroll_ms: 300.0,
        }
    }
}

/// A completed stretch of speech.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    /// 16 kHz mono samples.
    pub samples: Vec<f32>,
    /// Seconds since the stream started where the chunk begins.
    pub start: f64,
    /// Seconds since the stream started where the chunk ends.
    pub end: f64,
}

impl Chunk {
    /// Length in seconds.
    pub fn duration(&self) -> f64 {
        self.samples.len() as f64 / f64::from(SAMPLE_RATE)
    }
}

/// Mean power of a frame in dB (with a tiny epsilon so silence is finite).
pub fn frame_db(frame: &[f32]) -> f64 {
    let sum: f64 = frame.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    10.0 * (sum / frame.len() as f64 + 1e-12).log10()
}

/// Adaptive-noise-floor speech detector, one frame at a time.
#[derive(Debug, Clone)]
pub struct EnergyVad {
    threshold_db: f64,
    floor_db: f64,
    noise_db: Option<f64>,
}

impl EnergyVad {
    /// Creates a detector with the given threshold over noise and absolute floor.
    pub fn new(threshold_db: f64, floor_db: f64) -> Self {
        Self {
            threshold_db,
            floor_db,
            noise_db: None,
        }
    }

    /// Classifies a frame's level and updates the tracked background.
    ///
    /// The background follows quickly downward and slowly upward, and mostly learns from
    /// non-speech so a long sentence does not raise it.
    pub fn is_speech(&mut self, db: f64) -> bool {
        let noise = self.noise_db.get_or_insert(db);
        let speech = db > *noise + self.threshold_db && db > self.floor_db;
        let rate = if db < *noise {
            0.2
        } else if !speech {
            0.02
        } else {
            0.0005
        };
        *noise += rate * (db - *noise);
        speech
    }
}

fn frames_for(ms: f64) -> usize {
    ((ms / 1000.0 / FRAME_S).round_ties_even() as usize).max(1)
}

/// Streaming chunker: push audio of any length, collect finished chunks.
#[derive(Debug, Clone)]
pub struct Segmenter {
    vad: EnergyVad,
    min_speech: usize,
    silence: usize,
    max_frames: usize,
    preroll: VecDeque<Vec<f32>>,
    preroll_len: usize,
    frames: Vec<f32>,
    dbs: Vec<f64>,
    in_speech: bool,
    voiced_run: usize,
    quiet_run: usize,
    t: f64,
    chunk_start: f64,
    level_db: f64,
    pending: Vec<f32>,
}

impl Segmenter {
    /// Creates a segmenter from the `[vad]` settings.
    pub fn new(cfg: &VadConfig) -> Self {
        Self {
            vad: EnergyVad::new(cfg.threshold_db, cfg.floor_db),
            min_speech: frames_for(cfg.min_speech_ms),
            silence: frames_for(cfg.silence_ms),
            max_frames: (cfg.max_chunk_s / FRAME_S).round_ties_even() as usize,
            preroll: VecDeque::new(),
            preroll_len: frames_for(cfg.preroll_ms),
            frames: Vec::new(),
            dbs: Vec::new(),
            in_speech: false,
            voiced_run: 0,
            quiet_run: 0,
            t: 0.0,
            chunk_start: 0.0,
            level_db: -100.0,
            pending: Vec::new(),
        }
    }

    /// Level of the most recent frame, for a live meter.
    pub fn level_db(&self) -> f64 {
        self.level_db
    }

    /// Whether speech is currently in progress.
    pub fn in_speech(&self) -> bool {
        self.in_speech
    }

    /// Feeds any amount of audio and returns the chunks it completed.
    pub fn push(&mut self, samples: &[f32]) -> Vec<Chunk> {
        self.pending.extend_from_slice(samples);
        let usable = self.pending.len() / FRAME_SAMPLES * FRAME_SAMPLES;
        let data: Vec<f32> = self.pending.drain(..usable).collect();
        data.as_chunks::<FRAME_SAMPLES>()
            .0
            .iter()
            .filter_map(|f| self.frame(f))
            .collect()
    }

    /// The speech heard so far in the chunk that has not closed yet, trailing silence included,
    /// or `None` outside speech. For live partial transcripts; it does not change the segmenter.
    pub fn open_chunk(&self) -> Option<Chunk> {
        if !self.in_speech || self.frames.is_empty() {
            return None;
        }
        Some(Chunk {
            samples: self.frames.clone(),
            start: self.chunk_start,
            end: self.chunk_start + self.frames.len() as f64 / SAMPLE_RATE as f64,
        })
    }

    /// Ends the input (stop or pause): emits whatever speech is in progress and drops any
    /// partial frame.
    pub fn flush(&mut self) -> Option<Chunk> {
        self.pending.clear();
        if !self.in_speech || self.frames.is_empty() {
            self.in_speech = false;
            return None;
        }
        let n = self.frames.len() / FRAME_SAMPLES - self.quiet_run.saturating_sub(TAIL_FRAMES);
        Some(self.emit(n, true))
    }

    fn frame(&mut self, frame: &[f32]) -> Option<Chunk> {
        let db = frame_db(frame);
        self.level_db = db;
        let speech = self.vad.is_speech(db);
        let t = self.t;
        self.t += FRAME_S;

        if !self.in_speech {
            self.preroll.push_back(frame.to_vec());
            if self.preroll.len() > self.preroll_len {
                self.preroll.pop_front();
            }
            self.voiced_run = if speech { self.voiced_run + 1 } else { 0 };
            if self.voiced_run >= self.min_speech {
                self.in_speech = true;
                let n = self.preroll.len();
                self.frames = self.preroll.drain(..).flatten().collect();
                self.dbs = vec![db; n];
                self.chunk_start = t + FRAME_S - n as f64 * FRAME_S;
                self.quiet_run = 0;
            }
            return None;
        }

        self.frames.extend_from_slice(frame);
        self.dbs.push(db);
        self.quiet_run = if speech { 0 } else { self.quiet_run + 1 };
        let len = self.dbs.len();
        if self.quiet_run >= self.silence {
            let keep = len - self.quiet_run + self.quiet_run.min(TAIL_FRAMES);
            return Some(self.emit(keep, true));
        }
        if len >= self.max_frames {
            let window = (len / 2).min((SPLIT_WINDOW_S / FRAME_S).round_ties_even() as usize);
            let tail = &self.dbs[len - window..];
            let quietest = tail
                .iter()
                .enumerate()
                .fold(
                    (0, f64::INFINITY),
                    |best, (i, &d)| if d < best.1 { (i, d) } else { best },
                )
                .0;
            return Some(self.emit(len - window + quietest + 1, false));
        }
        None
    }

    fn emit(&mut self, n: usize, end_speech: bool) -> Chunk {
        let samples = self.frames[..n * FRAME_SAMPLES].to_vec();
        let chunk = Chunk {
            samples,
            start: self.chunk_start,
            end: self.chunk_start + n as f64 * FRAME_S,
        };
        if end_speech {
            self.in_speech = false;
            self.voiced_run = 0;
            self.frames.clear();
            self.dbs.clear();
        } else {
            self.frames.drain(..n * FRAME_SAMPLES);
            self.dbs.drain(..n);
            self.chunk_start = chunk.end;
        }
        chunk
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
        }
    }

    fn noise(rng: &mut Lcg, s: f64, amp: f32) -> Vec<f32> {
        (0..(s * 16000.0) as usize)
            .map(|_| rng.next() * amp * 1.7)
            .collect()
    }

    fn burst(rng: &mut Lcg, s: f64) -> Vec<f32> {
        let n = (s * 16000.0) as usize;
        let mut out = noise(rng, s, 0.003);
        for (i, x) in out.iter_mut().enumerate().take(n) {
            let t = i as f32 / 16000.0;
            *x += 0.2
                * (std::f32::consts::TAU * 220.0 * t).sin()
                * (0.6 + 0.4 * (std::f32::consts::TAU * 3.0 * t).sin());
        }
        out
    }

    fn run(audio: &[f32], cfg: VadConfig) -> Vec<Chunk> {
        let mut seg = Segmenter::new(&cfg);
        let mut out: Vec<Chunk> = audio.chunks(1024).flat_map(|b| seg.push(b)).collect();
        out.extend(seg.flush());
        out
    }

    fn cat(parts: &[Vec<f32>]) -> Vec<f32> {
        parts.concat()
    }

    #[test]
    fn open_chunk_tracks_speech_in_progress() {
        let mut rng = Lcg(7);
        let mut seg = Segmenter::new(&VadConfig::default());
        seg.push(&noise(&mut rng, 1.0, 0.003));
        assert!(seg.open_chunk().is_none());
        seg.push(&burst(&mut rng, 1.5));
        let open = seg.open_chunk().expect("speech is open");
        assert!(open.duration() > 1.0 && open.duration() < 2.0);
        assert!(open.start < 1.1);
        let before = seg.clone().flush().unwrap();
        assert!(open.samples.len() >= before.samples.len());
        seg.push(&noise(&mut rng, 2.0, 0.003));
        assert!(seg.open_chunk().is_none());
    }

    #[test]
    fn silence_yields_nothing() {
        let mut rng = Lcg(1);
        assert!(run(&noise(&mut rng, 5.0, 0.003), VadConfig::default()).is_empty());
    }

    #[test]
    fn two_utterances_two_chunks() {
        let mut rng = Lcg(2);
        let audio = cat(&[
            noise(&mut rng, 1.0, 0.003),
            burst(&mut rng, 2.0),
            noise(&mut rng, 1.5, 0.003),
            burst(&mut rng, 3.0),
            noise(&mut rng, 1.5, 0.003),
        ]);
        let chunks = run(&audio, VadConfig::default());
        assert_eq!(chunks.len(), 2);
        assert!((chunks[0].start - 1.0).abs() < 0.4 && (chunks[0].end - 3.0).abs() < 0.4);
        assert!((chunks[1].start - 4.5).abs() < 0.4 && (chunks[1].duration() - 3.0).abs() < 0.6);
    }

    #[test]
    fn blip_ignored() {
        let mut rng = Lcg(3);
        let audio = cat(&[
            noise(&mut rng, 1.0, 0.003),
            burst(&mut rng, 0.09),
            noise(&mut rng, 1.0, 0.003),
        ]);
        assert!(run(&audio, VadConfig::default()).is_empty());
    }

    #[test]
    fn long_speech_is_split() {
        let mut rng = Lcg(4);
        let audio = cat(&[
            noise(&mut rng, 1.0, 0.003),
            burst(&mut rng, 40.0),
            noise(&mut rng, 1.0, 0.003),
        ]);
        let chunks = run(&audio, VadConfig::default());
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|c| c.duration() <= 15.1));
        let total: f64 = chunks.iter().map(Chunk::duration).sum();
        assert!((total - 40.0).abs() < 1.0);
    }

    #[test]
    fn flush_mid_utterance() {
        let mut rng = Lcg(5);
        let mut seg = Segmenter::new(&VadConfig::default());
        seg.push(&cat(&[noise(&mut rng, 1.0, 0.003), burst(&mut rng, 2.0)]));
        let tail = seg.flush().expect("tail chunk");
        assert!(tail.duration() > 1.5);
    }

    #[test]
    fn block_size_does_not_change_boundaries() {
        let mut rng = Lcg(6);
        let audio = cat(&[
            noise(&mut rng, 1.0, 0.003),
            burst(&mut rng, 2.0),
            noise(&mut rng, 1.5, 0.003),
        ]);
        let a = run(&audio, VadConfig::default());
        let mut seg = Segmenter::new(&VadConfig::default());
        let mut b: Vec<Chunk> = audio.chunks(7).flat_map(|c| seg.push(c)).collect();
        b.extend(seg.flush());
        assert_eq!(a, b);
    }

    #[test]
    fn default_knobs_match_python() {
        let c = VadConfig::default();
        assert_eq!(
            (c.threshold_db, c.floor_db, c.min_speech_ms),
            (9.0, -55.0, 200.0)
        );
        assert_eq!(
            (c.silence_ms, c.max_chunk_s, c.preroll_ms),
            (600.0, 15.0, 300.0)
        );
    }
}
