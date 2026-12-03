"""hark: local speech-to-text in the terminal.

  hark                     open the TUI (press r to record)
  hark --file talk.wav     open the TUI with a WAV standing in for the mic (no mic needed)
  hark devices             list input devices
  hark transcribe FILE     headless: run FILE through the full pipeline and print the transcript
  hark bench FILES...      compare engines (speed, memory, WER when .txt references exist)
  hark bench-cleanup       compare local LLMs for [cleanup] on dictation-style samples
  hark sessions            list saved sessions
  hark config              print the config path (it is created with defaults on first run)
  hark setup               add new defaults to an existing config and pick the cleanup model for this machine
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
    bc = sub.add_parser("bench-cleanup", help="compare cleanup LLMs (speed, memory, accuracy)")
    bc.add_argument("--models", help="comma-separated GGUF paths / org/repo/file.gguf, or server model names")
    bc.add_argument("--url", default="", help="OpenAI-compatible local server instead of in-process llama.cpp")
    bc.add_argument("--json", help="also write results to this file")
    bc.add_argument("-v", "--verbose", action="store_true", help="print every model output")
    sub.add_parser("sessions", help="list saved sessions")
    sub.add_parser("config", help="print config path")
    su = sub.add_parser("setup", help="update the config with new defaults and measure cleanup on this machine")
    su.add_argument("--no-bench", action="store_true", help="only update the config; leave [cleanup] as it is")
    su.add_argument("--dry-run", action="store_true", help="show the changes without writing them")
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
    if args.cmd == "setup":
        from . import setup
        return setup.main(cfg.path, bench=not args.no_bench, dry_run=args.dry_run, threads=cfg.threads)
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
    if args.cmd == "bench-cleanup":
        from . import bench_cleanup
        models = [m.strip() for m in args.models.split(",") if m.strip()] if args.models else bench_cleanup.CANDIDATES
        if args.url and not args.models:
            print("--url needs --models (the server's model names)", file=sys.stderr)
            return 2
        bench_cleanup.run(models, args.url, cfg.threads, args.json, args.verbose)
        return 0
    if args.cmd == "transcribe":
        return transcribe_headless(cfg, args.wav, realtime=args.realtime)

    # Textual swaps stderr for an object whose fileno() is -1; the tracker (started by tqdm's lock during model
    # downloads) passes stderr's fd to its child, so it must be running before the TUI takes over.
    from multiprocessing import resource_tracker
    resource_tracker.ensure_running()

    from .tui import HarkApp
    try:
        app = HarkApp(cfg, file=args.file, file_speed=args.speed)
    except ValueError as e:
        print(f"config error ({cfg.path}): {e}", file=sys.stderr)
        return 2
    app.run()
    return 0


def transcribe_headless(cfg, wav: str, realtime: bool) -> int:
    """The same Recorder the TUI uses, driven from the command line. Prints segments as they arrive."""
    from .audio import FileSource
    from .pipeline import Recorder, rss_mb

    done = threading.Event()
    ready = threading.Event()
    errors: list[str] = []
    cleans: list[float] = []

    def on_event(kind, payload):
        if kind == "segment":
            print(f"[{payload['start']:7.2f}-{payload['end']:7.2f}] (engine {payload['proc_s']:.2f}s, "
                  f"latency {payload['latency_s']:.2f}s) {payload['text']}",
                  flush=True)
        elif kind == "cleaned":
            if "clean" in payload:
                cleans.append(payload["clean_s"])
                print(f"  clean ({payload['clean_s']:.2f}s): {payload['clean']}", flush=True)
            else:
                print(f"  clean rejected ({payload['clean_s']:.2f}s), kept raw: {payload['clean_rejected']!r}",
                      flush=True)
        elif kind == "cleanup_ready":
            print(f"cleanup model ready in {payload:.1f}s", file=sys.stderr)
        elif kind == "cleanup_error":
            print(f"cleanup error: {payload}", file=sys.stderr)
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
    try:
        rec = Recorder(cfg, source, on_event)
    except ValueError as e:
        print(f"config error: {e}", file=sys.stderr)
        return 2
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
    if cleans:
        print(f"cleanup {cfg.cleanup_backend}:{cfg.cleanup_model}  {len(cleans)} cleaned, {m.clean_rejected} rejected  "
              f"mean {sum(cleans) / len(cleans):.2f}s  max {max(cleans):.2f}s", file=sys.stderr)
    rec.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
