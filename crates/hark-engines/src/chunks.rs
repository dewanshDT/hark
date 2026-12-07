const RATE: usize = 16_000;
const FRAME: usize = RATE / 50;

/// Longest audio handed to a recognizer in one call; Whisper's window and a safe bound for the
/// others, whose memory grows with input length.
pub(crate) const MAX_SEGMENT_SAMPLES: usize = 30 * RATE;

const SEARCH_BACK: usize = 5 * RATE;

/// Splits `samples` into pieces of at most `max` samples, cutting at the quietest 20 ms frame
/// in the last few seconds of each piece.
pub(crate) fn split(samples: &[f32], max: usize) -> Vec<&[f32]> {
    let mut out = Vec::new();
    let mut rest = samples;
    while rest.len() > max {
        let from = max.saturating_sub(SEARCH_BACK.min(max / 2));
        let cut = quietest(&rest[from..max]) + from;
        out.push(&rest[..cut]);
        rest = &rest[cut..];
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

fn quietest(window: &[f32]) -> usize {
    window
        .chunks(FRAME)
        .enumerate()
        .map(|(i, f)| (i, f.iter().map(|s| s * s).sum::<f32>()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(window.len(), |(i, _)| i * FRAME + FRAME / 2)
        .clamp(1, window.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_input_is_one_piece() {
        let s = vec![0.1; 1000];
        assert_eq!(split(&s, MAX_SEGMENT_SAMPLES).len(), 1);
        assert!(split(&[], MAX_SEGMENT_SAMPLES).is_empty());
    }

    #[test]
    fn long_input_is_capped_and_lossless() {
        let s = vec![0.1; 9 * 60 * RATE];
        let parts = split(&s, MAX_SEGMENT_SAMPLES);
        assert!(parts.iter().all(|p| p.len() <= MAX_SEGMENT_SAMPLES));
        assert_eq!(parts.iter().map(|p| p.len()).sum::<usize>(), s.len());
    }

    #[test]
    fn cuts_in_the_pause() {
        let mut s = vec![0.5; 40 * RATE];
        let pause = 27 * RATE..27 * RATE + 4000;
        s[pause.clone()].fill(0.0);
        let parts = split(&s, MAX_SEGMENT_SAMPLES);
        assert!(pause.contains(&parts[0].len()));
    }
}
