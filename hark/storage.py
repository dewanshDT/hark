"""Sessions on disk, one directory each:

    <data_dir>/sessions/<YYYYmmdd-HHMMSS>/
        meta.json         engine, device, times, metrics
        transcript.jsonl  one line per chunk: start, end, text, proc_s (+ raw, clean when post-processed)
        transcript.txt    plain text (cleaned where available), rewritten as segments arrive
        audio.wav         captured audio (if keep_audio)
"""

from __future__ import annotations

import json
import threading
import time
from datetime import datetime
from pathlib import Path

from .audio import WavWriter


class Session:
    def __init__(self, root: Path, meta: dict):
        self.dir = root
        self.meta = meta
        self._audio: WavWriter | None = None
        self._segments: list[dict] = []
        self._lock = threading.Lock()  # segments are added by the transcriber and updated by the cleaner

    @property
    def id(self) -> str:
        return self.meta["id"]

    @classmethod
    def create(cls, data_dir: Path, engine: str, source: str, keep_audio: bool) -> "Session":
        sessions = data_dir / "sessions"
        sid = datetime.now().strftime("%Y%m%d-%H%M%S")
        root = sessions / sid
        n = 1
        while root.exists():
            n += 1
            root = sessions / f"{sid}-{n}"
        root.mkdir(parents=True)
        s = cls(root, {"id": root.name, "started": time.time(), "ended": None, "engine": engine,
                       "source": source, "audio_s": 0.0, "speech_s": 0.0, "chunks": 0, "words": 0, "proc_s": 0.0})
        if keep_audio:
            s._audio = WavWriter(root / "audio.wav")
        s.save_meta()
        return s

    def write_audio(self, block) -> None:
        if self._audio is not None:
            self._audio.write(block)

    def add_segment(self, seg: dict) -> int:
        """Append a segment; returns its index for update_segment."""
        with self._lock:
            self._segments.append(seg)
            with open(self.dir / "transcript.jsonl", "a") as f:
                f.write(json.dumps(seg) + "\n")
            if seg["text"]:
                with open(self.dir / "transcript.txt", "a") as f:
                    f.write(seg["text"] + "\n")
            self.meta["chunks"] += 1
            self.meta["words"] += len(seg["text"].split())
            self.meta["speech_s"] += seg["end"] - seg["start"]
            self.meta["proc_s"] += seg["proc_s"]
            return len(self._segments) - 1

    def update_segment(self, index: int, fields: dict) -> None:
        """Add fields (e.g. clean) to a stored segment and rewrite the transcript files."""
        with self._lock:
            self._segments[index].update(fields)
            self._rewrite(self.dir / "transcript.jsonl", "".join(json.dumps(s) + "\n" for s in self._segments))
            self._rewrite(self.dir / "transcript.txt",
                          "".join(display_text(s) + "\n" for s in self._segments if display_text(s)))

    @staticmethod
    def _rewrite(path: Path, content: str) -> None:
        tmp = path.with_suffix(path.suffix + ".tmp")
        tmp.write_text(content)
        tmp.replace(path)

    def save_meta(self) -> None:
        tmp = self.dir / "meta.json.tmp"
        tmp.write_text(json.dumps(self.meta, indent=2))
        tmp.replace(self.dir / "meta.json")

    def close(self) -> None:
        if self._audio is not None:
            self._audio.close()
            self._audio = None
        self.meta["ended"] = time.time()
        self.save_meta()


def display_text(seg: dict) -> str:
    """The best text for a segment: the cleaned text when cleanup produced one, otherwise the engine's text."""
    return seg.get("clean") or seg["text"]


def list_sessions(data_dir: Path) -> list[dict]:
    out = []
    for meta in sorted((data_dir / "sessions").glob("*/meta.json"), reverse=True):
        try:
            m = json.loads(meta.read_text())
        except (OSError, json.JSONDecodeError):
            continue
        txt = meta.parent / "transcript.txt"
        m["preview"] = txt.read_text()[:120].replace("\n", " ") if txt.exists() else ""
        m["dir"] = str(meta.parent)
        out.append(m)
    return out


def load_segments(session_dir: str | Path) -> list[dict]:
    path = Path(session_dir) / "transcript.jsonl"
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
