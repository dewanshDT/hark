"""Segmenter behaviour on synthetic audio: noise floor, speech-like bursts, long monologue split, flush."""

import numpy as np

from hark.audio import SAMPLE_RATE
from hark.vad import Segmenter

rng = np.random.default_rng(0)


def noise(s, amp=0.003):
    return rng.normal(0, amp, int(s * SAMPLE_RATE)).astype(np.float32)


def burst(s, amp=0.2):
    t = np.arange(int(s * SAMPLE_RATE)) / SAMPLE_RATE
    return (amp * np.sin(2 * np.pi * 220 * t) * (0.6 + 0.4 * np.sin(2 * np.pi * 3 * t))).astype(np.float32) + noise(s)


def run(audio, **kw):
    seg = Segmenter(**kw)
    chunks = []
    for i in range(0, len(audio), 1024):  # odd block size on purpose
        chunks += seg.feed(audio[i:i + 1024])
    tail = seg.flush()
    return chunks + ([tail] if tail else [])


def test_silence_yields_nothing():
    assert run(noise(5)) == []


def test_two_utterances_two_chunks():
    audio = np.concatenate([noise(1), burst(2), noise(1.5), burst(3), noise(1.5)])
    chunks = run(audio)
    assert len(chunks) == 2
    assert abs(chunks[0].start - 1.0) < 0.4 and abs(chunks[0].end - 3.0) < 0.4
    assert abs(chunks[1].start - 4.5) < 0.4 and abs(chunks[1].duration - 3.0) < 0.6


def test_blip_ignored():
    assert run(np.concatenate([noise(1), burst(0.09), noise(1)])) == []


def test_long_speech_is_split():
    chunks = run(np.concatenate([noise(1), burst(40), noise(1)]), max_chunk_s=15)
    assert len(chunks) == 3
    assert all(c.duration <= 15.1 for c in chunks)
    assert abs(sum(c.duration for c in chunks) - 40) < 1.0  # nothing lost at the cuts


def test_flush_mid_utterance():
    seg = Segmenter()
    seg.feed(np.concatenate([noise(1), burst(2)]))
    tail = seg.flush()
    assert tail is not None and tail.duration > 1.5
