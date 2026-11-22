"""The recording pipeline, wired as three threads so transcription never blocks capture:

    source thread ──blocks──▶ dsp thread (WAV + VAD/segmenter) ──chunks──▶ transcriber thread (engine)

Recorder owns state (idle / recording / paused) and the session. Transcriber owns the engine. Every
engine call, including loading, happens on the transcriber thread.
"""

from __future__ import annotations

import os
import queue
import resource
import sys
import threading
import time
from dataclasses import dataclass
from typing import Callable

from . import cleanup, engines
from .audio import SAMPLE_RATE
from .config import Config
from .storage import Session
from .vad import Chunk, Segmenter
from .vocab import Replacer

Event = Callable[[str, object], None]  # (kind, payload), called from worker threads


def rss_mb() -> tuple[float, bool]:
    """(MB, is_peak). Current RSS on Linux; macOS without psutil only offers the peak."""
    try:
        with open("/proc/self/statm") as f:
            return int(f.read().split()[1]) * os.sysconf("SC_PAGE_SIZE") / 2**20, False
    except OSError:
        peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
        return peak / (2**20 if sys.platform == "darwin" else 2**10), True


@dataclass
class Metrics:
    captured_s: float = 0.0     # audio captured this session
    speech_s: float = 0.0       # audio sent to the engine this session
    chunks_done: int = 0
    pending: int = 0            # chunks queued or being transcribed
    proc_s: float = 0.0         # engine time this session
    last_rtf: float = 0.0
    last_latency_s: float = 0.0  # end of speech chunk → text ready
    level_db: float = -100.0
    load_s: float = 0.0
    clean_pending: int = 0      # segments waiting for the cleanup LLM
    last_clean_s: float = 0.0
    clean_rejected: int = 0     # cleanups discarded by the length guard (raw text kept)

    @property
    def rtf(self) -> float:
        return self.proc_s / self.speech_s if self.speech_s else 0.0


class Transcriber:
    def __init__(self, cfg: Config, metrics: Metrics, on_event: Event, cleaner: cleanup.Cleaner | None = None):
        self.cfg = cfg
        self.cleaner = cleaner
        self.metrics = metrics
        self.on_event = on_event
        self.engine: engines.Engine | None = None
        self.engine_name = ""
        self.replace = Replacer(cfg.replace)
        self.ready = threading.Event()
        self.jobs: queue.Queue = queue.Queue()
        self._lock = threading.Lock()
        self._thread = threading.Thread(target=self._run, name="hark-transcriber", daemon=True)
        self._thread.start()

    def load(self, name: str) -> None:
        self.jobs.put(("load", name))

    def submit(self, chunk: Chunk, session: Session) -> None:
        with self._lock:
            self.metrics.pending += 1
        self.jobs.put(("chunk", chunk, session, time.monotonic()))

    def finish(self, session: Session, done: Callable[[], None] | None = None) -> None:
        self.jobs.put(("finish", session, done))

    def shutdown(self) -> None:
        self.jobs.put(("quit",))
        self._thread.join(timeout=30)

    def _run(self) -> None:
        while True:
            job = self.jobs.get()
            kind = job[0]
            if kind == "quit":
                if self.engine:
                    self.engine.close()
                return
            if kind == "load":
                self._load(job[1])
            elif kind == "chunk":
                self._transcribe(*job[1:])
            elif kind == "finish":
                self._finish(*job[1:])

    def _finish(self, session: Session, done: Callable[[], None] | None) -> None:
        session.meta["audio_s"] = self.metrics.captured_s
        session.meta["rtf"] = self.metrics.rtf
        session.meta["peak_rss_mb"] = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / (
            2**20 if sys.platform == "darwin" else 2**10)

        def close() -> None:
            session.close()
            self.on_event("session_closed", session)
            if done:
                done()

        if self.cleaner:
            self.cleaner.after(close)  # once this session's cleanups are written
            self.cleaner.reset_context()
        else:
            close()

    def _load(self, name: str) -> None:
        self.ready.clear()
        self.on_event("engine_loading", name)
        try:
            if self.engine:
                self.engine.close()
                self.engine = None
            engine = engines.create(name, threads=self.cfg.threads, language=self.cfg.language, words=self.cfg.words)
            t = time.perf_counter()
            engine.load()
            self.metrics.load_s = time.perf_counter() - t
            self.engine, self.engine_name = engine, name
            self.ready.set()
            self.on_event("engine_ready", name)
        except Exception as e:  # missing package, download failure, bad model...
            self.engine_name = ""
            self.on_event("engine_error", f"{name}: {type(e).__name__}: {e}")

    def _transcribe(self, chunk: Chunk, session: Session, queued_at: float) -> None:
        try:
            if self.engine is None:
                self.on_event("engine_error", "no engine loaded; chunk dropped")
                return
            t = time.perf_counter()
            try:
                text = self.engine.transcribe(chunk.audio)
            except Exception as e:
                self.on_event("engine_error", f"transcribe failed: {type(e).__name__}: {e}")
                return
            proc = time.perf_counter() - t
            raw, text = text, self.replace(text)
            m = self.metrics
            m.proc_s += proc
            m.speech_s += chunk.duration
            m.chunks_done += 1
            m.last_rtf = proc / chunk.duration
            m.last_latency_s = time.monotonic() - queued_at
            seg = {"start": round(chunk.start, 2), "end": round(chunk.end, 2), "text": text,
                   "proc_s": round(proc, 3), "latency_s": round(m.last_latency_s, 3), "engine": self.engine_name}
            if text != raw:
                seg["raw"] = raw
            index = session.add_segment(seg)
            session.meta["engine"] = self.engine_name
            session.save_meta()
            cleaning = bool(self.cleaner and not self.cleaner.failed and text.strip())
            self.on_event("segment", {"session": session.id, "index": index, "cleaning": cleaning, **seg})
            if cleaning:
                self.cleaner.submit(session, index, seg)
        finally:
            with self._lock:
                self.metrics.pending -= 1


class Recorder:
    """Explicit start/pause/resume/stop. The mic stream is open only while recording."""

    def __init__(self, cfg: Config, source, on_event: Event):
        self.cfg = cfg
        self.source = source
        self.on_event = on_event
        self.metrics = Metrics()
        backend = cleanup.create_backend(cfg)  # raises on a bad [cleanup] section, before anything starts
        self.cleaner = cleanup.Cleaner(backend, cfg.words, self.metrics, on_event) if backend else None
        self.transcriber = Transcriber(cfg, self.metrics, on_event, self.cleaner)
        self.state = "idle"
        self.session: Session | None = None
        self._lock = threading.RLock()
        self._blocks: queue.Queue = queue.Queue()
        self._dsp: threading.Thread | None = None
        self._segmenter: Segmenter | None = None

    # -- controls ---------------------------------------------------------------------------------

    def start(self) -> None:
        with self._lock:
            if self.state == "paused":
                return self.resume()
            if self.state != "idle":
                return
            for k in ("captured_s", "speech_s", "chunks_done", "proc_s", "last_rtf", "last_latency_s"):
                setattr(self.metrics, k, 0)
            self.session = Session.create(self.cfg.data_dir, self.transcriber.engine_name or self.cfg.engine,
                                          self.source.label, self.cfg.keep_audio)
            self._segmenter = Segmenter(**self.cfg.vad)
            self._blocks = queue.Queue()
            self._dsp = threading.Thread(target=self._dsp_loop, args=(self._blocks, self._segmenter, self.session),
                                         name="hark-dsp", daemon=True)
            self._dsp.start()
            self.source.start(self._blocks.put, on_end=self._source_ended)
            self._set_state("recording")

    def pause(self) -> None:
        with self._lock:
            if self.state != "recording":
                return
            self.source.stop()
            self._blocks.put("flush")  # transcribe the half-finished utterance now
            self._set_state("paused")

    def resume(self) -> None:
        with self._lock:
            if self.state != "paused":
                return
            self.source.start(self._blocks.put, on_end=self._source_ended)
            self._set_state("recording")

    def toggle_pause(self) -> None:
        with self._lock:
            (self.pause if self.state == "recording" else self.resume)()

    def stop(self, done: Callable[[], None] | None = None) -> None:
        """Stop capture now. Already-queued chunks still get transcribed, then the session is closed."""
        with self._lock:
            if self.state == "idle":
                if done:
                    done()
                return
            self.source.stop()
            self._blocks.put(("end", done))
            self._set_state("idle")

    def set_engine(self, name: str) -> None:
        self.transcriber.load(name)

    def shutdown(self) -> None:
        finished = threading.Event()
        self.stop(done=finished.set)
        finished.wait(timeout=120)
        self.close()

    def close(self) -> None:
        self.transcriber.shutdown()
        if self.cleaner:
            self.cleaner.shutdown()

    # -- internals --------------------------------------------------------------------------------

    def _source_ended(self) -> None:
        # Called from the file source's thread when the input runs out.
        threading.Thread(target=self.stop, daemon=True).start()

    def _set_state(self, state: str) -> None:
        self.state = state
        self.on_event("state", state)

    def _dsp_loop(self, blocks: queue.Queue, seg: Segmenter, session: Session) -> None:
        while True:
            item = blocks.get()
            if isinstance(item, tuple) and item[0] == "end":
                chunk = seg.flush()
                if chunk is not None:
                    self.transcriber.submit(chunk, session)
                self.transcriber.finish(session, item[1])
                return
            if isinstance(item, str) and item == "flush":
                chunk = seg.flush()
                if chunk is not None:
                    self.transcriber.submit(chunk, session)
                continue
            session.write_audio(item)
            self.metrics.captured_s += len(item) / SAMPLE_RATE
            for chunk in seg.feed(item):
                self.transcriber.submit(chunk, session)
            self.metrics.level_db = seg.level_db
