from __future__ import annotations

import numpy as np

from .base import SAMPLE_RATE, Engine


class MoonshineEngine(Engine):
    """Moonshine (moonshine-voice, ONNX runtime bundled). arch: tiny | base."""

    def __init__(self, arch: str = "tiny", **kwargs):
        super().__init__(**kwargs)
        self.arch = arch

    def load(self) -> None:
        from moonshine_voice import get_model_for_language, string_to_model_arch
        from moonshine_voice.transcriber import Transcriber

        path, arch = get_model_for_language(self.language or "en", string_to_model_arch(self.arch))
        self._model = Transcriber(model_path=path, model_arch=arch)
        if self.words:
            try:
                self._model.set_keyterms(self.words)
            except Exception:  # only streaming archs can be biased; tiny/base rely on replacements
                pass

    def transcribe(self, audio: np.ndarray) -> str:
        transcript = self._model.transcribe_without_streaming(audio.tolist(), sample_rate=SAMPLE_RATE)
        return " ".join(line.text.strip() for line in transcript.lines if line.text.strip())

    def close(self) -> None:
        self._model.close()
