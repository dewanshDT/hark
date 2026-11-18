from __future__ import annotations

import numpy as np

SAMPLE_RATE = 16000


class Engine:
    """Base class: load() once, then transcribe() one chunk at a time from a single worker thread."""

    def __init__(self, name: str, threads: int = 0, language: str = "en", words: list[str] | None = None):
        self.name = name
        self.threads = threads
        self.language = language
        self.words = list(words or [])  # vocabulary to bias toward, where the backend supports it

    def load(self) -> None:
        """Download (first run only) and load the model. May be slow."""
        raise NotImplementedError

    def transcribe(self, audio: np.ndarray) -> str:
        """audio: 16 kHz mono float32 in [-1, 1]. Returns plain text, '' for none."""
        raise NotImplementedError

    def close(self) -> None:
        pass
