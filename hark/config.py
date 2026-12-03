"""Config file: ~/.config/hark/config.toml (or $HARK_CONFIG). Written with defaults on first run."""

from __future__ import annotations

import os
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

DEFAULT_TOML = """\
# Hark configuration. Delete a line to fall back to its default.

[engine]
# whistle | moonshine-tiny | moonshine-base | whisper-tiny | whisper-base   (`hark bench` compares them)
name = "{engine}"
threads = 0          # 0 = automatic
language = "en"

[audio]
device = ""          # "" = system default input. Otherwise an index or part of the name (see `hark devices`).

[vad]
threshold_db = 9     # how far above the background noise counts as speech. Raise it in a noisy room.
floor_db = -55       # never treat anything quieter than this as speech
min_speech_ms = 200  # ignore blips shorter than this
silence_ms = 600     # this much quiet ends a chunk
max_chunk_s = 15     # split long monologues at about this length
preroll_ms = 300     # keep this much audio from just before speech starts

[storage]
dir = ""             # "" = ~/.local/share/hark
keep_audio = true    # save each session's audio (audio.wav) next to its transcript, to re-run other engines later

[vocabulary]
# Names and jargon to expect. Engines that support it are biased toward these spellings.
words = {words}

[vocabulary.replace]
# Heard = meant, fixed in every engine's output. Case-insensitive, whole words only.
{replace}

[cleanup]
# A local LLM tidies each segment after the engine: punctuation, filler words, "Tuesday, no, Wednesday",
# misheard vocabulary words. The engine's text is always kept next to the cleaned one. Off by default.
backend = "off"      # off | llama (in-process, pip install -e '.[cleanup]') | server (OpenAI-compatible, local only)
model = ""           # llama: GGUF path or org/repo/file.gguf, e.g. "{cleanup_model}"
url = ""             # server: e.g. "http://127.0.0.1:11434/v1" (Ollama) or "http://127.0.0.1:8080/v1" (llama.cpp)
"""

DEFAULT_ENGINE = "moonshine-base"
DEFAULT_CLEANUP_MODEL = "unsloth/Qwen3-4B-Instruct-2507-GGUF/Qwen3-4B-Instruct-2507-Q4_K_M.gguf"
FAST_CLEANUP_MODEL = "unsloth/gemma-3-1b-it-GGUF/gemma-3-1b-it-Q4_K_M.gguf"
DEFAULT_WORDS = ["Dewansh", "Storm", "Hark", "Moonshine", "Wispr Flow"]
DEFAULT_REPLACE = {"Divange": "Dewansh", "Devansh": "Dewansh", "Mool Shah": "Moonshine"}


def toml_str(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def default_toml() -> str:
    return DEFAULT_TOML.format(
        engine=DEFAULT_ENGINE, cleanup_model=DEFAULT_CLEANUP_MODEL,
        words="[" + ", ".join(toml_str(w) for w in DEFAULT_WORDS) + "]",
        replace="\n".join(f"{toml_str(k)} = {toml_str(v)}" for k, v in DEFAULT_REPLACE.items()))


def config_path() -> Path:
    if os.environ.get("HARK_CONFIG"):
        return Path(os.environ["HARK_CONFIG"]).expanduser()
    base = Path(os.environ.get("XDG_CONFIG_HOME", "~/.config")).expanduser()
    return base / "hark" / "config.toml"


@dataclass
class Config:
    engine: str = DEFAULT_ENGINE
    threads: int = 0
    language: str = "en"
    device: str = ""
    vad: dict = field(default_factory=lambda: {
        "threshold_db": 9.0, "floor_db": -55.0, "min_speech_ms": 200, "silence_ms": 600,
        "max_chunk_s": 15.0, "preroll_ms": 300,
    })
    data_dir: Path = Path("~/.local/share/hark").expanduser()
    keep_audio: bool = True
    words: list[str] = field(default_factory=list)
    replace: dict[str, str] = field(default_factory=dict)
    cleanup_backend: str = "off"
    cleanup_model: str = ""
    cleanup_url: str = ""
    path: Path | None = None


def load(path: Path | None = None) -> Config:
    path = path or config_path()
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(default_toml())
    raw = tomllib.loads(path.read_text())
    cfg = Config(path=path)
    eng, audio, storage = raw.get("engine", {}), raw.get("audio", {}), raw.get("storage", {})
    cfg.engine = eng.get("name", cfg.engine)
    cfg.threads = int(eng.get("threads", cfg.threads))
    cfg.language = eng.get("language", cfg.language)
    cfg.device = str(audio.get("device", cfg.device))
    cfg.vad.update({k: v for k, v in raw.get("vad", {}).items() if k in cfg.vad})
    if storage.get("dir"):
        cfg.data_dir = Path(storage["dir"]).expanduser()
    elif os.environ.get("XDG_DATA_HOME"):
        cfg.data_dir = Path(os.environ["XDG_DATA_HOME"]) / "hark"
    cfg.keep_audio = bool(storage.get("keep_audio", cfg.keep_audio))
    vocab = raw.get("vocabulary", {})
    cfg.words = [str(w).strip() for w in vocab.get("words", []) if str(w).strip()]
    cfg.replace = {str(k): str(v) for k, v in vocab.get("replace", {}).items()}
    clean = raw.get("cleanup", {})
    cfg.cleanup_backend = str(clean.get("backend", cfg.cleanup_backend)).strip().lower() or "off"
    cfg.cleanup_model = str(clean.get("model", cfg.cleanup_model)).strip()
    cfg.cleanup_url = str(clean.get("url", cfg.cleanup_url)).strip()
    if cfg.cleanup_backend == "llama" and not cfg.cleanup_model:
        cfg.cleanup_model = DEFAULT_CLEANUP_MODEL
    return cfg
