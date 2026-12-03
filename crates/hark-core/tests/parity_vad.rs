//! Chunk-boundary parity with the Python chunker.
//!
//! Set `HARK_PARITY_WAV` (16 kHz mono 16-bit WAV) and `HARK_PARITY_JSON` (output of
//! `scripts/vad_boundaries.py` for the same WAV) to run; otherwise the test passes without doing anything.

use hark_core::vad::{FRAME_S, Segmenter, VadConfig};
use serde::Deserialize;

#[derive(Deserialize)]
struct Expected {
    chunks: Vec<Bounds>,
}

#[derive(Deserialize)]
struct Bounds {
    start: f64,
    end: f64,
    samples: usize,
}

fn read_wav(bytes: &[u8]) -> Vec<f32> {
    assert!(
        bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        "not a WAV file"
    );
    let mut pos = 12;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &bytes[pos + 8..(pos + 8 + len).min(bytes.len())];
        if id == b"fmt " {
            let channels = u16::from_le_bytes(body[2..4].try_into().unwrap());
            let rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            let bits = u16::from_le_bytes(body[14..16].try_into().unwrap());
            assert_eq!(
                (channels, rate, bits),
                (1, 16_000, 16),
                "need 16 kHz mono 16-bit PCM"
            );
        } else if id == b"data" {
            return body
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0)
                .collect();
        }
        pos += 8 + len + (len & 1);
    }
    panic!("WAV has no data chunk");
}

#[test]
fn chunk_boundaries_match_python() {
    let (Ok(wav), Ok(json)) = (
        std::env::var("HARK_PARITY_WAV"),
        std::env::var("HARK_PARITY_JSON"),
    ) else {
        eprintln!("HARK_PARITY_WAV / HARK_PARITY_JSON not set; skipping");
        return;
    };
    let audio = read_wav(&std::fs::read(wav).expect("read wav"));
    let expected: Expected =
        serde_json::from_slice(&std::fs::read(json).expect("read json")).expect("parse json");

    let mut seg = Segmenter::new(&VadConfig::default());
    let mut chunks: Vec<_> = audio.chunks(1024).flat_map(|b| seg.push(b)).collect();
    chunks.extend(seg.flush());

    assert_eq!(chunks.len(), expected.chunks.len(), "chunk count differs");
    for (i, (got, want)) in chunks.iter().zip(&expected.chunks).enumerate() {
        assert!(
            (got.start - want.start).abs() <= FRAME_S,
            "chunk {i} start {} vs {}",
            got.start,
            want.start
        );
        assert!(
            (got.end - want.end).abs() <= FRAME_S,
            "chunk {i} end {} vs {}",
            got.end,
            want.end
        );
        assert_eq!(got.samples.len(), want.samples, "chunk {i} sample count");
    }
    eprintln!("parity: {} chunks matched", chunks.len());
}
