#!/usr/bin/env python3
"""Print the chunk boundaries the Python chunker finds in a 16 kHz mono 16-bit WAV, as JSON.

Used by crates/hark-core/tests/parity_vad.rs to check the Rust chunker against hark/vad.py.
Usage: python3 scripts/vad_boundaries.py in.wav [out.json]
"""

import json
import sys
import wave
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from hark.vad import Segmenter  # noqa: E402


def read_wav(path: str) -> np.ndarray:
    with wave.open(path, "rb") as w:
        if (w.getframerate(), w.getnchannels(), w.getsampwidth()) != (16000, 1, 2):
            sys.exit("need a 16 kHz mono 16-bit WAV")
        return np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").astype(np.float32) / 32768.0


def boundaries(audio: np.ndarray) -> list[dict]:
    seg = Segmenter()
    chunks = []
    for i in range(0, len(audio), 1024):
        chunks += seg.feed(audio[i:i + 1024])
    tail = seg.flush()
    if tail is not None:
        chunks.append(tail)
    return [{"start": c.start, "end": c.end, "samples": len(c.audio)} for c in chunks]


def main() -> None:
    out = json.dumps({"chunks": boundaries(read_wav(sys.argv[1]))}, indent=1)
    if len(sys.argv) > 2:
        Path(sys.argv[2]).write_text(out + "\n")
    else:
        print(out)


if __name__ == "__main__":
    main()
