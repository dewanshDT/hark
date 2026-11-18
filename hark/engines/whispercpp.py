from __future__ import annotations

import os

import numpy as np

from .base import Engine


class WhisperCppEngine(Engine):
    """whisper.cpp through pywhispercpp. model: tiny.en | base.en | tiny | base (ggml, fetched from HF on first use)."""

    def __init__(self, model: str = "tiny.en", **kwargs):
        super().__init__(**kwargs)
        self.model = model

    def load(self) -> None:
        from pywhispercpp.model import Model

        self._model = Model(
            self.model,
            n_threads=self.threads or min(4, os.cpu_count() or 4),
            print_progress=False,
            print_realtime=False,
            redirect_whispercpp_logs_to=None,
            language="en" if self.model.endswith(".en") else (self.language or "auto"),
            no_context=True,
            single_segment=False,
            **({"initial_prompt": f"Glossary: {', '.join(self.words)}."} if self.words else {}),
        )

    def transcribe(self, audio: np.ndarray) -> str:
        segments = self._model.transcribe(audio.astype(np.float32, copy=False))
        return " ".join(s.text.strip() for s in segments if s.text.strip())
