from __future__ import annotations

import os

# cactus-compute sends anonymous usage pings by default. Hark never allows that.
os.environ["CACTUS_TELEMETRY"] = "0"
os.environ["DO_NOT_TRACK"] = "1"

import numpy as np

from .base import Engine


class WhistleEngine(Engine):
    """Cactus Whistle (16.9 MB, en/de/fr/es/it/nl/pl). Uses the Whistle class directly, which never calls telemetry.

    On x86 the Cactus engine runs on one core whatever `threads` is set to (measured 2026-11-18).
    """

    def load(self) -> None:
        from cactus import Whistle, set_threads

        if self.threads:
            set_threads(self.threads)
        # The weights loader asks the HF Hub for the pinned revision on every load. Try the local cache
        # first so a normal launch makes no network request; only go online for the first download.
        # huggingface_hub reads HF_HUB_OFFLINE once at import, so flip its constant rather than the env var.
        from huggingface_hub import constants

        previous = constants.HF_HUB_OFFLINE
        constants.HF_HUB_OFFLINE = True
        try:
            self._model = Whistle()
        except Exception:
            constants.HF_HUB_OFFLINE = previous
            self._model = Whistle()
        finally:
            constants.HF_HUB_OFFLINE = previous

    def transcribe(self, audio: np.ndarray) -> str:
        result = self._model.transcribe(audio.astype(np.float32, copy=False), language=self.language or None,
                                       keywords=self.words or None)
        return result.get("text", "").strip()
