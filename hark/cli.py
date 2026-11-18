"""hark: local speech-to-text in the terminal.

  hark                     open the TUI (press r to record)
  hark --file talk.wav     open the TUI with a WAV standing in for the mic (no mic needed)
  hark devices             list input devices
  hark transcribe FILE     headless: run FILE through the full pipeline and print the transcript
  hark bench FILES...      compare engines (speed, memory, WER when .txt references exist)
  hark sessions            list saved sessions
  hark config              print the config path (it is created with defaults on first run)
"""

from __future__ import annotations

import argparse
import sys
import threading
import time
from pathlib import Path

from . import config as config_mod
from . import engines


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(prog="hark", description="Local edge speech-to-text TUI.")
    p.add_argument("--config", type=Path, help="config file (default ~/.config/hark/config.toml)")
    p.add_argument("--engine", choices=list(engines.ENGINES), help="override the configured engine")
    p.add_argument("--device", help="input device index or name substring")
    p.add_argument("--file", help="use a WAV file as the input instead of a microphone")
    p.add_argument("--speed", type=float, default=1.0, help="playback speed for --file (default 1 = real time)")
    sub = p.add_subparsers(dest="cmd")
    sub.add_parser("devices", help="list input devices")
    t = sub.add_parser("transcribe", help="run a WAV through the pipeline headless")
    t.add_argument("wav")
    t.add_argument("--realtime", action="store_true", help="feed at real-time pace, as a mic would")
    b = sub.add_parser("bench", help="compare engines on WAV files")
    b.add_argument("inputs", nargs="+")
    b.add_argument("--engines", default=",".join(engines.ENGINES))
    b.add_argument("--json", help="also write results to this file")
    sub.add_parser("sessions", help="list saved sessions")
    sub.add_parser("config", help="print config path")
    args = p.parse_args(argv)

    cfg = config_mod.load(args.config)
    if args.engine:
        cfg.engine = args.engine
    if args.device is not None:
        cfg.device = args.device

    if args.cmd == "devices":
        from .audio import list_input_devices
        try:
            devices = list_input_devices()
        except RuntimeError as e:
            print(e, file=sys.stderr)
            return 1
        for d in devices:
            print(f"{d['index']:>3}  {d['name']}  ({d['rate']} Hz){'  [default]' if d['default'] else ''}")
        if not devices:
            print("no input devices found")
        return 0
    if args.cmd == "config":
        print(cfg.path)
        return 0
    if args.cmd == "sessions":
        from datetime import datetime

        from .storage import list_sessions
        for m in list_sessions(cfg.data_dir):
            when = datetime.fromtimestamp(m["started"]).strftime("%Y-%m-%d %H:%M")
            print(f"{m['id']}  {when}  {m.get('audio_s', 0):7.1f}s  {m.get('engine', ''):15}  {m['preview'][:60]}")
        return 0
    if args.cmd == "bench":
        from . import bench
        bench.run([e.strip() for e in args.engines.split(",") if e.strip()], args.inputs, cfg.threads, args.json)
        return 0
    if args.cmd == "transcribe":
        return transcribe_headless(cfg, args.wav, realtime=args.realtime)

    # Textual swaps stderr for an object whose fileno() is -1; the tracker (started by tqdm's lock during model
    # downloads) passes stderr's fd to its child, so it must be running before the TUI takes over.
    from multiprocessing import resource_tracker
    resource_tracker.ensure_running()

    from .tui import HarkApp
    HarkApp(cfg, file=args.file, file_speed=args.speed).run()
    return 0


def transcribe_headless(cfg, wav: str, realtime: bool) -> int:
    """The same Recorder the TUI uses, driven from the command line. Prints segments as they arrive."""
    from .audio import FileSource
    from .pipeline import Recorder, rss_mb

    done = threading.Event()
    ready = threading.Event()
    errors: list[str] = []

    def on_event(kind, payload):
        if kind == "segment":
            print(f"[{payload['start']:7.2f}-{payload['end']:7.2f}] (engine {payload['proc_s']:.2f}s, "
                  f"latency {payload['latency_s']:.2f}s) {payload['text']}",
                  flush=True)
        elif kind == "engine_ready":
            ready.set()
        elif kind == "engine_error":
            errors.append(payload)
            print(f"error: {payload}", file=sys.stderr)
            ready.set()
        elif kind == "session_closed":
            print(f"saved: {payload.dir}", file=sys.stderr)
            done.set()

    source = FileSource(wav, speed=1.0 if realtime else 0)
    rec = Recorder(cfg, source, on_event)
    rec.set_engine(cfg.engine)
    ready.wait()
    if errors:
        return 1
    t0 = time.perf_counter()
    rec.start()
    done.wait()
    wall = time.perf_counter() - t0
    m = rec.metrics
    mem, _ = rss_mb()
    print(f"\nengine {cfg.engine}  audio {m.captured_s:.1f}s  speech {m.speech_s:.1f}s  chunks {m.chunks_done}  "
          f"engine time {m.proc_s:.1f}s  RTF {m.rtf:.3f} ({1 / m.rtf if m.rtf else 0:.1f}x realtime)  "
          f"wall {wall:.1f}s  last latency {m.last_latency_s:.2f}s  rss {mem:.0f} MB", file=sys.stderr)
    rec.transcriber.shutdown()
    return 0


if __name__ == "__main__":
    sys.exit(main())
