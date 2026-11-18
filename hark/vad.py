"""Speech detection and chunking.

An energy VAD with an adaptive noise floor (numpy only, no model): a 30 ms frame is speech when it is
`threshold_db` above the tracked background level and above an absolute floor. The Segmenter turns
speech runs into chunks: it keeps a short pre-roll, closes a chunk after `silence_ms` of quiet, and
force-splits long monologues at the quietest frame near `max_chunk_s`.
"""

from __future__ import annotations

from collections import deque
from dataclasses import dataclass

import numpy as np

from .audio import BLOCK, SAMPLE_RATE

FRAME_S = BLOCK / SAMPLE_RATE


@dataclass
class Chunk:
    audio: np.ndarray
    start: float  # seconds since the session started (capture time)
    end: float

    @property
    def duration(self) -> float:
        return len(self.audio) / SAMPLE_RATE


def frame_db(frame: np.ndarray) -> float:
    return float(10 * np.log10(np.mean(frame.astype(np.float64) ** 2) + 1e-12))


class EnergyVAD:
    def __init__(self, threshold_db: float = 9.0, floor_db: float = -55.0):
        self.threshold_db = threshold_db
        self.floor_db = floor_db
        self.noise_db: float | None = None

    def is_speech(self, db: float) -> bool:
        if self.noise_db is None:
            self.noise_db = db
        speech = db > self.noise_db + self.threshold_db and db > self.floor_db
        # Follow the background quickly downward and slowly upward, and only learn from non-speech,
        # so a long sentence doesn't raise the floor.
        if db < self.noise_db:
            self.noise_db += 0.2 * (db - self.noise_db)
        elif not speech:
            self.noise_db += 0.02 * (db - self.noise_db)
        else:
            self.noise_db += 0.0005 * (db - self.noise_db)
        return speech


class Segmenter:
    def __init__(self, threshold_db=9.0, floor_db=-55.0, min_speech_ms=200, silence_ms=600,
                 max_chunk_s=15.0, preroll_ms=300):
        self.vad = EnergyVAD(threshold_db, floor_db)
        self.min_speech = max(1, round(min_speech_ms / 1000 / FRAME_S))
        self.silence = max(1, round(silence_ms / 1000 / FRAME_S))
        self.max_frames = round(max_chunk_s / FRAME_S)
        self.preroll: deque[np.ndarray] = deque(maxlen=max(1, round(preroll_ms / 1000 / FRAME_S)))
        self.frames: list[np.ndarray] = []
        self.dbs: list[float] = []
        self.in_speech = False
        self.voiced_run = 0
        self.quiet_run = 0
        self.t = 0.0  # stream time of the next frame
        self.chunk_start = 0.0
        self.level_db = -100.0
        self._pending = np.zeros(0, np.float32)

    def feed(self, block: np.ndarray) -> list[Chunk]:
        """Feed any amount of audio; returns the chunks it completed."""
        out: list[Chunk] = []
        data = np.concatenate([self._pending, block]) if len(self._pending) else block
        n = len(data) // BLOCK * BLOCK
        self._pending = data[n:].copy()
        for i in range(0, n, BLOCK):
            chunk = self._frame(data[i:i + BLOCK])
            if chunk is not None:
                out.append(chunk)
        return out

    def _frame(self, frame: np.ndarray) -> Chunk | None:
        db = frame_db(frame)
        self.level_db = db
        speech = self.vad.is_speech(db)
        t = self.t
        self.t += FRAME_S
        if not self.in_speech:
            self.preroll.append(frame)
            self.voiced_run = self.voiced_run + 1 if speech else 0
            if self.voiced_run >= self.min_speech:
                self.in_speech = True
                self.frames = list(self.preroll)
                self.dbs = [db] * len(self.frames)
                self.chunk_start = t + FRAME_S - len(self.frames) * FRAME_S
                self.preroll.clear()
                self.quiet_run = 0
            return None
        self.frames.append(frame)
        self.dbs.append(db)
        self.quiet_run = 0 if speech else self.quiet_run + 1
        if self.quiet_run >= self.silence:
            keep = len(self.frames) - self.quiet_run + min(self.quiet_run, 7)  # leave ~200 ms of tail
            return self._emit(keep, end_speech=True)
        if len(self.frames) >= self.max_frames:
            # Cut at the quietest frame in the last ~2 s, so a split rarely lands mid-word.
            window = min(len(self.frames) // 2, round(2.0 / FRAME_S))
            cut = len(self.frames) - window + int(np.argmin(self.dbs[-window:])) + 1
            return self._emit(cut, end_speech=False)
        return None

    def _emit(self, n: int, end_speech: bool) -> Chunk:
        audio = np.concatenate(self.frames[:n])
        chunk = Chunk(audio, self.chunk_start, self.chunk_start + n * FRAME_S)
        rest, rest_db = self.frames[n:], self.dbs[n:]
        if end_speech:
            self.in_speech = False
            self.voiced_run = 0
            self.frames, self.dbs = [], []
        else:
            self.frames, self.dbs = rest, rest_db
            self.chunk_start = chunk.end
        return chunk

    def flush(self) -> Chunk | None:
        """End of input (stop or pause): emit whatever speech is in progress."""
        self._pending = np.zeros(0, np.float32)
        if not self.in_speech or not self.frames:
            self.in_speech = False
            return None
        n = len(self.frames) - max(0, self.quiet_run - 7)
        return self._emit(n, end_speech=True)
