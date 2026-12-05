//! The microphone level shown in the Listening chip: RMS of each audio frame in dBFS, mapped
//! onto 0 to 1, smoothed with a fast attack and a slow release, and sampled at about 15 Hz into a
//! short history. Time is counted in samples, so it needs no clock.

use hark_overlay::Levels;

const SAMPLE_RATE: f32 = 16_000.0;
const FLOOR_DB: f32 = -60.0;
const CEIL_DB: f32 = -10.0;
const ATTACK_S: f32 = 0.03;
const RELEASE_S: f32 = 0.3;
const SAMPLES_PER_STEP: usize = 1_067;

/// Maps a frame's RMS (full scale 1.0) to 0 to 1: -60 dBFS and below is 0, -10 dBFS and above 1.
pub fn normalise(rms: f32) -> f32 {
    let db = 20.0 * rms.max(1e-6).log10();
    ((db - FLOOR_DB) / (CEIL_DB - FLOOR_DB)).clamp(0.0, 1.0)
}

/// Smoothed level and its recent history.
#[derive(Debug, Clone, Default)]
pub struct LevelMeter {
    smoothed: f32,
    since_step: usize,
    history: Levels,
}

impl LevelMeter {
    /// Takes one audio frame.
    pub fn feed(&mut self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
        let target = normalise(rms);
        let tau = if target > self.smoothed {
            ATTACK_S
        } else {
            RELEASE_S
        };
        let dt = samples.len() as f32 / SAMPLE_RATE;
        self.smoothed += (target - self.smoothed) * (1.0 - (-dt / tau).exp());
        self.since_step += samples.len();
        while self.since_step >= SAMPLES_PER_STEP {
            self.since_step -= SAMPLES_PER_STEP;
            self.history.rotate_left(1);
            self.history[4] = (self.smoothed * 100.0).round() as u8;
        }
    }

    /// The last five samples, oldest first, each 0 to 100.
    pub fn levels(&self) -> Levels {
        self.history
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amp: f32, n: usize) -> Vec<f32> {
        vec![amp; n]
    }

    #[test]
    fn maps_minus_60_to_minus_10_db() {
        assert_eq!(normalise(0.0), 0.0);
        assert_eq!(normalise(10f32.powf(-60.0 / 20.0)), 0.0);
        assert!((normalise(10f32.powf(-35.0 / 20.0)) - 0.5).abs() < 1e-4);
        assert_eq!(normalise(10f32.powf(-10.0 / 20.0)), 1.0);
        assert_eq!(normalise(1.0), 1.0);
    }

    #[test]
    fn silence_never_changes_the_history() {
        let mut m = LevelMeter::default();
        for _ in 0..100 {
            m.feed(&tone(0.0, 480));
        }
        assert_eq!(m.levels(), [0; 5]);
    }

    #[test]
    fn steps_about_fifteen_times_a_second() {
        let mut m = LevelMeter::default();
        for _ in 0..33 {
            m.feed(&tone(0.3, 480));
        }
        let filled = m.levels().iter().filter(|l| **l > 0).count();
        assert_eq!(filled, 5);
        let mut m = LevelMeter::default();
        m.feed(&tone(0.3, 480));
        m.feed(&tone(0.3, 480));
        assert_eq!(m.levels(), [0; 5], "960 samples is less than one step");
        m.feed(&tone(0.3, 480));
        assert_eq!(m.levels()[..4], [0; 4]);
        assert!(m.levels()[4] > 0);
    }

    #[test]
    fn attack_is_faster_than_release() {
        let mut m = LevelMeter::default();
        m.feed(&tone(0.3, 480));
        let rose = m.smoothed;
        for _ in 0..4 {
            m.feed(&tone(0.3, 480));
        }
        let peak = m.smoothed;
        m.feed(&tone(0.0, 480));
        let fell = peak - m.smoothed;
        assert!(rose > 0.4 * normalise(0.3), "attack {rose}");
        assert!(fell < 0.2 * peak, "release dropped {fell} of {peak}");
    }
}
