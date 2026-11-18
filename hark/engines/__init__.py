"""Transcription engines.

Every engine takes one chunk of 16 kHz mono float32 audio and returns text.
Engines are imported lazily so a missing backend only matters when it's chosen.
"""

from __future__ import annotations

import importlib

from .base import Engine

# name -> (module, class, default kwargs)
ENGINES: dict[str, tuple[str, str, dict]] = {
    "whistle": ("hark.engines.whistle", "WhistleEngine", {}),
    "moonshine-tiny": ("hark.engines.moonshine", "MoonshineEngine", {"arch": "tiny"}),
    "moonshine-base": ("hark.engines.moonshine", "MoonshineEngine", {"arch": "base"}),
    "whisper-tiny": ("hark.engines.whispercpp", "WhisperCppEngine", {"model": "tiny.en"}),
    "whisper-base": ("hark.engines.whispercpp", "WhisperCppEngine", {"model": "base.en"}),
}


def create(name: str, threads: int = 0, language: str = "en", words: list[str] | None = None) -> Engine:
    if name not in ENGINES:
        raise ValueError(f"unknown engine {name!r}; choose one of: {', '.join(ENGINES)}")
    module, cls, kwargs = ENGINES[name]
    engine_cls = getattr(importlib.import_module(module), cls)
    return engine_cls(name=name, threads=threads, language=language, words=words, **kwargs)
