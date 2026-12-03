"""Compare cleanup models on dictation-style samples: speed per segment, memory, and word error against a hand-made
clean version. Half the samples need fixing (filler, self-corrections, vocabulary mishearings); the other half are
already clean and must come back unchanged, which catches models that rephrase.

    hark bench-cleanup                               the default candidates (downloaded on first use)
    hark bench-cleanup --models path/a.gguf,org/repo/b.gguf
    hark bench-cleanup --url http://127.0.0.1:11434/v1 --models qwen3:1.7b,gemma3:1b
"""

from __future__ import annotations

import json
import resource
import subprocess
import sys
import time

from .bench import normalize, word_errors

CANDIDATES = [
    "unsloth/Qwen3-0.6B-GGUF/Qwen3-0.6B-Q4_K_M.gguf",
    "unsloth/gemma-3-1b-it-GGUF/gemma-3-1b-it-Q4_K_M.gguf",
    "bartowski/Llama-3.2-1B-Instruct-GGUF/Llama-3.2-1B-Instruct-Q4_K_M.gguf",
    "unsloth/Qwen3-1.7B-GGUF/Qwen3-1.7B-Q4_K_M.gguf",
    "bartowski/Llama-3.2-3B-Instruct-GGUF/Llama-3.2-3B-Instruct-Q4_K_M.gguf",
    "unsloth/Qwen3-4B-Instruct-2507-GGUF/Qwen3-4B-Instruct-2507-Q4_K_M.gguf",
    "unsloth/gemma-3-4b-it-GGUF/gemma-3-4b-it-Q4_K_M.gguf",
]

WORDS = ["Dewansh", "Hark", "Storm", "Moonshine", "Wispr Flow", "Whistle"]

# (raw engine-style text, what a careful human would write)
FIX = [
    ("um so hi my name is devansh and i'm testing hark", "So hi, my name is Dewansh and I'm testing Hark."),
    ("let's meet on tuesday no wait wednesday at three", "Let's meet on Wednesday at three."),
    ("uh i think the mool shah base model is like pretty good", "I think the Moonshine base model is pretty good."),
    ("can you uh send me the the report by friday", "Can you send me the report by Friday?"),
    ("we need to fix the storm sink bug before the release you know", "We need to fix the Storm sync bug before the release."),
    ("so basically i mean the latency is about two hundred milliseconds", "So basically the latency is about two hundred milliseconds."),
    ("the meeting is at four sorry five pm in the main room", "The meeting is at five pm in the main room."),
    ("whisper flow does this kind of cleanup automatically", "Wispr Flow does this kind of cleanup automatically."),
]
KEEP = [
    "The weather was cold, so we stayed inside and read for most of the afternoon.",
    "Please add milk, eggs and bread to the shopping list.",
    "I don't think that's the right approach, but let's try it anyway.",
    "The train leaves at seven fifteen from platform two.",
    "She said the results would be ready by the end of the week.",
    "Our team shipped three features this sprint and fixed a dozen bugs.",
]
SAMPLES = FIX + [(s, s) for s in KEEP]


def run_one(model: str, url: str, threads: int) -> dict:
    """Runs in a child process so each model's memory is measured on its own."""
    from . import cleanup

    backend = cleanup.ServerBackend(url, model) if url else cleanup.LlamaBackend(model, threads)
    t = time.perf_counter()
    backend.load()
    load_s = time.perf_counter() - t
    backend.chat(cleanup.build_messages("warm up", [], WORDS))
    rows = []
    for raw, want in SAMPLES:
        t = time.perf_counter()
        out = cleanup.tidy_reply(backend.chat(cleanup.build_messages(raw, [], WORDS)))
        took = time.perf_counter() - t
        ok = cleanup.accept(raw, out)
        got = out if ok else raw
        rows.append({"raw": raw, "want": want, "out": out, "accepted": ok, "s": round(took, 3),
                     "errors": word_errors(normalize(want), normalize(got)), "words": len(normalize(want)),
                     "exact": got.strip() == want.strip()})
    backend.close()
    peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / (2**20 if sys.platform == "darwin" else 2**10)
    return {"model": model, "load_s": round(load_s, 1), "peak_mb": round(peak), "rows": rows}


def summarize(r: dict) -> dict:
    rows, nfix = r["rows"], len(FIX)
    times = [x["s"] for x in rows]

    def wer(sub):
        return 100 * sum(x["errors"] for x in sub) / max(1, sum(x["words"] for x in sub))

    raw_wer = 100 * sum(word_errors(normalize(w), normalize(raw)) for raw, w in FIX) / sum(
        len(normalize(w)) for _, w in FIX)
    return {"model": r["model"], "mean_s": sum(times) / len(times), "max_s": max(times), "load_s": r["load_s"],
            "peak_mb": r["peak_mb"], "fix_wer": wer(rows[:nfix]), "raw_wer": raw_wer, "keep_wer": wer(rows[nfix:]),
            "rejected": sum(not x["accepted"] for x in rows), "exact": sum(x["exact"] for x in rows)}


def measure(model: str, url: str, threads: int) -> dict:
    """run_one in a child process. Raises RuntimeError with the child's last error line."""
    p = subprocess.run([sys.executable, "-c", "import json,sys; from hark.bench_cleanup import run_one; "
                        "print(json.dumps(run_one(sys.argv[1], sys.argv[2], int(sys.argv[3]))))",
                        model, url, str(threads)], capture_output=True, text=True)
    if p.returncode != 0:
        raise RuntimeError(p.stderr.strip().splitlines()[-1] if p.stderr.strip() else f"exit {p.returncode}")
    return json.loads(p.stdout.strip().splitlines()[-1])


def run(models: list[str], url: str, threads: int, json_out: str | None, verbose: bool) -> None:
    results = []
    for model in models:
        print(f"… {model}", file=sys.stderr, flush=True)
        try:
            r = measure(model, url, threads)
        except RuntimeError as e:
            print(f"  failed: {e}", file=sys.stderr)
            continue
        results.append(r)
        if verbose:
            for x in r["rows"]:
                mark = "=" if x["exact"] else ("✗" if not x["accepted"] else "~")
                print(f"  {mark} {x['s']:5.2f}s  {x['raw']!r}\n           → {x['out']!r}", file=sys.stderr)
    if not results:
        return
    n = len(SAMPLES)
    print(f"\n{len(FIX)} segments to fix + {len(KEEP)} already clean. WER is against the hand-cleaned text "
          f"(case/punctuation ignored); 'fix' starts at {summarize(results[0])['raw_wer']:.0f}% with no cleanup.\n")
    print(f"{'model':<44} {'mean s':>7} {'max s':>6} {'load s':>6} {'peak MB':>8} {'fix WER':>8} {'keep WER':>9} "
          f"{'rejected':>9} {'exact':>6}")
    for r in results:
        s = summarize(r)
        name = s["model"].rsplit("/", 1)[-1].removesuffix(".gguf")
        print(f"{name:<44} {s['mean_s']:7.2f} {s['max_s']:6.2f} {s['load_s']:6.1f} {s['peak_mb']:8d} "
              f"{s['fix_wer']:7.1f}% {s['keep_wer']:8.1f}% {s['rejected']:>5}/{n:<3} {s['exact']:>3}/{n}")
    if json_out:
        with open(json_out, "w") as f:
            json.dump(results, f, indent=1)
