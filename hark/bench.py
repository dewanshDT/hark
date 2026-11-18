"""`hark bench`: run engines over WAV files and report speed, memory and (given references) word error rate.

Each engine runs in its own subprocess so peak memory is per engine.
Inputs: WAV files, directories of WAVs (a sibling .txt is the reference), or a JSON list of {"path", "text"}.
"""

from __future__ import annotations

import json
import re
import resource
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from .audio import SAMPLE_RATE, read_wav


# Spellings that are the same word, so they shouldn't count as errors.
_SAME = {"mr": "mister", "mrs": "missus", "dr": "doctor", "st": "saint", "ok": "okay"}


def normalize(text: str) -> list[str]:
    words = re.sub(r"[^a-z0-9' ]+", " ", text.lower().replace("-", " ")).split()
    words = [_SAME.get(w, w) for w in words]
    return [re.sub(r"is(e|ed|es|ing)$", r"iz\1", w) if len(w) > 5 else w for w in words]  # en-GB -ise -> -ize


def word_errors(ref: list[str], hyp: list[str]) -> int:
    prev = list(range(len(hyp) + 1))
    for i, r in enumerate(ref, 1):
        cur = [i] + [0] * len(hyp)
        for j, h in enumerate(hyp, 1):
            cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (r != h))
        prev = cur
    return prev[-1]


def peak_rss_mb() -> float:
    return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / (1024 * 1024 if sys.platform == "darwin" else 1024)


def load_items(inputs: list[str]) -> list[dict]:
    items = []
    for name in inputs:
        p = Path(name)
        if p.suffix == ".json":
            for row in json.loads(p.read_text()):
                path = Path(row["path"])
                items.append({"path": str(path if path.is_absolute() else p.parent / path.name), "text": row.get("text")})
        elif p.is_dir():
            items += load_items([str(w) for w in sorted(p.glob("*.wav"))])
        else:
            txt = p.with_suffix(".txt")
            items.append({"path": str(p), "text": txt.read_text() if txt.exists() else None})
    return items


def _run_one(engine_name: str, items_file: str, threads: int) -> None:
    """Child process: load one engine, transcribe every item, print one JSON result line."""
    from . import engines

    items = json.loads(Path(items_file).read_text())
    engine = engines.create(engine_name, threads=threads)
    t = time.perf_counter()
    engine.load()
    load_s = time.perf_counter() - t
    engine.transcribe(read_wav(items[0]["path"]))  # warm-up, not timed
    audio_s = proc_s = 0.0
    errors = words = 0
    for item in items:
        audio = read_wav(item["path"])
        t = time.perf_counter()
        hyp = engine.transcribe(audio)
        proc_s += time.perf_counter() - t
        audio_s += len(audio) / SAMPLE_RATE
        if item.get("text"):
            ref = normalize(item["text"])
            errors += word_errors(ref, normalize(hyp))
            words += len(ref)
    print(json.dumps({
        "engine": engine_name, "items": len(items), "load_s": load_s, "audio_s": audio_s, "proc_s": proc_s,
        "rtf": proc_s / audio_s, "wer": errors / words if words else None, "peak_rss_mb": peak_rss_mb(),
    }))


def run(engine_names: list[str], inputs: list[str], threads: int = 0, out: str | None = None) -> list[dict]:
    items = load_items(inputs)
    if not items:
        raise SystemExit("no WAV files found")
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
        json.dump(items, f)
    print(f"{len(items)} files; each engine runs in its own process (first run downloads the model)\n")
    print(f"{'engine':16} {'load s':>7} {'audio s':>8} {'proc s':>7} {'RTF':>6} {'x RT':>6} {'WER':>6} {'peak MB':>8}",
          flush=True)
    results = []
    for name in engine_names:
        proc = subprocess.run([sys.executable, "-m", "hark.bench", name, f.name, str(threads)],
                              capture_output=True, text=True)
        lines = [ln for ln in proc.stdout.splitlines() if ln.startswith("{")]
        if proc.returncode or not lines:
            tail = (proc.stderr.strip().splitlines() or [f"exit {proc.returncode}"])[-1]
            print(f"{name:16} FAILED: {tail}", flush=True)
            continue
        r = json.loads(lines[-1])
        results.append(r)
        wer = f"{r['wer'] * 100:5.1f}%" if r["wer"] is not None else "n/a"
        print(f"{name:16} {r['load_s']:7.2f} {r['audio_s']:8.1f} {r['proc_s']:7.1f} {r['rtf']:6.3f} "
              f"{1 / r['rtf']:6.1f} {wer:>6} {r['peak_rss_mb']:8.0f}", flush=True)
    Path(f.name).unlink(missing_ok=True)
    if out:
        Path(out).write_text(json.dumps(results, indent=2))
    return results


if __name__ == "__main__":
    _run_one(sys.argv[1], sys.argv[2], int(sys.argv[3]))
