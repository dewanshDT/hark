"""`hark setup`: bring an existing config.toml up to date, then pick the cleanup model by measuring it on this machine.

What you set is never overwritten. Missing sections are appended from the defaults, an empty `words` list gets the
default vocabulary, and default replacements are added only for words you haven't mapped. Cleanup is turned on only
for a model that cleans a dictation segment in about a second here and leaves already-clean text alone (D24);
otherwise it stays off and the numbers are shown.
"""

from __future__ import annotations

import re
import shutil
import sys
import tomllib
from pathlib import Path

from . import config as config_mod

MAX_MEAN_S = 1.25  # "about a second": Qwen3-4B measured 1.05 s on omarchy, where gemma-3-1b rewrote clean text
MAX_KEEP_WER = 3.0
CANDIDATES = [config_mod.DEFAULT_CLEANUP_MODEL, config_mod.FAST_CLEANUP_MODEL]

_HEADER = re.compile(r"^\s*\[([^\[\]]+)\]\s*(#.*)?$")


def _sections(lines: list[str]) -> dict[str, tuple[int, int]]:
    """Table name -> (header line index, index one past its last line)."""
    found, name, start = {}, None, 0
    for i, line in enumerate(lines):
        m = _HEADER.match(line)
        if m:
            if name is not None:
                found[name] = (start, i)
            name, start = m.group(1).strip(), i
    if name is not None:
        found[name] = (start, len(lines))
    return found


def _default_blocks() -> dict[str, str]:
    lines = config_mod.default_toml().splitlines()
    return {name: "\n".join(lines[a:b]).rstrip() for name, (a, b) in _sections(lines).items()}


def _set_key(lines: list[str], section: str, key: str, value_line: str) -> None:
    """Replace `key = ...` (single line) in `section`, keeping a trailing comment, or insert it under the header."""
    a, b = _sections(lines)[section]
    pat = re.compile(rf"^(\s*{re.escape(key)}\s*=\s*)(\"[^\"]*\"|\[[^\]\n]*\]|[^#\s]+)(.*)$")
    for i in range(a + 1, b):
        m = pat.match(lines[i])
        if m:
            lines[i] = m.group(1) + value_line + m.group(3)
            return
    lines.insert(a + 1, f"{key} = {value_line}")


def update_text(text: str) -> tuple[str, list[str]]:
    """Returns the updated config text and a line per change. Raises ValueError if the result wouldn't parse."""
    raw = tomllib.loads(text)
    lines = text.splitlines()
    changes = []
    blocks = _default_blocks()
    have = _sections(lines)

    vocab = raw.get("vocabulary", {})
    if "vocabulary" in have and not [w for w in vocab.get("words", []) if str(w).strip()]:
        words = "[" + ", ".join(config_mod.toml_str(w) for w in config_mod.DEFAULT_WORDS) + "]"
        _set_key(lines, "vocabulary", "words", words)
        changes.append(f"[vocabulary] words = {words}")

    have = _sections(lines)
    if "vocabulary.replace" in have:
        mapped = {k.lower() for k in vocab.get("replace", {})}
        a, _ = have["vocabulary.replace"]
        missing = [(h, m) for h, m in config_mod.DEFAULT_REPLACE.items() if h.lower() not in mapped]
        lines[a + 1:a + 1] = [f"{config_mod.toml_str(h)} = {config_mod.toml_str(m)}" for h, m in missing]
        changes += [f"[vocabulary.replace] {h} → {m}" for h, m in missing]

    have = _sections(lines)
    for name, block in blocks.items():
        if name not in have:
            lines += ["", block]
            changes.append(f"added [{name}]")

    out = "\n".join(lines).rstrip() + "\n"
    tomllib.loads(out)
    return out, changes


def set_cleanup(text: str, backend: str, model: str) -> str:
    lines = text.splitlines()
    _set_key(lines, "cleanup", "backend", config_mod.toml_str(backend))
    _set_key(lines, "cleanup", "model", config_mod.toml_str(model))
    out = "\n".join(lines).rstrip() + "\n"
    tomllib.loads(out)
    return out


def choose_cleanup(measure, threads: int, log=print) -> tuple[str | None, list[dict]]:
    """Measures CANDIDATES in order and returns the first fast enough, or None. `measure` is bench_cleanup.measure."""
    from .bench_cleanup import summarize

    tried = []
    for model in CANDIDATES:
        name = model.rsplit("/", 1)[-1].removesuffix(".gguf")
        log(f"… measuring {name} (downloads on first use)")
        try:
            s = summarize(measure(model, "", threads))
        except RuntimeError as e:
            log(f"  failed: {e}")
            continue
        tried.append(s)
        log(f"  {s['mean_s']:.2f} s per segment (max {s['max_s']:.2f}), fix WER {s['fix_wer']:.1f}%, "
            f"keep WER {s['keep_wer']:.1f}%, peak {s['peak_mb']} MB")
        if s["mean_s"] > MAX_MEAN_S:
            log(f"  too slow (over {MAX_MEAN_S} s per segment)")
        elif s["keep_wer"] > MAX_KEEP_WER:
            log(f"  changes text that was already clean (keep WER over {MAX_KEEP_WER:.0f}%)")
        else:
            return model, tried
    return None, tried


def run(path: Path, bench: bool, dry_run: bool, threads: int, log=print) -> int:
    before = path.read_text()
    try:
        text, changes = update_text(before)
    except (tomllib.TOMLDecodeError, ValueError) as e:
        log(f"can't update {path}: {e}")
        return 2
    cleanup = tomllib.loads(text).get("cleanup", {})
    backend = str(cleanup.get("backend", "off")).strip().lower() or "off"
    model = str(cleanup.get("model", "")).strip()

    if not bench:
        log("cleanup: skipped (--no-bench)")
    elif backend == "server" or (backend == "llama" and model and model not in CANDIDATES):
        log(f"cleanup: left as you set it ({backend} {model})")
    else:
        try:
            import llama_cpp  # noqa: F401
        except ImportError:
            log("cleanup: llama-cpp-python isn't installed, so it stays as is. "
                "Install it with: pip install -e '.[cleanup]', then run hark setup again")
        else:
            from .bench_cleanup import measure
            chosen, tried = choose_cleanup(measure, threads, log)
            if chosen:
                text = set_cleanup(text, "llama", chosen)
                changes.append(f"[cleanup] backend = \"llama\", model = {chosen.rsplit('/', 1)[-1]}")
            elif tried:
                text = set_cleanup(text, "off", model)
                changes.append(f"[cleanup] backend = \"off\": no model was both fast and careful enough here")
            else:
                log("cleanup: every model failed to load, so it stays as is")

    if text == before:
        log(f"{path}: already up to date")
        return 0
    for c in changes:
        log(f"  {c}")
    if dry_run:
        log(f"{path}: not written (--dry-run)")
        return 0
    shutil.copyfile(path, path.with_name(path.name + ".bak"))
    path.write_text(text)
    log(f"{path}: updated (previous version in {path.name}.bak)")
    return 0


def main(path: Path, bench: bool, dry_run: bool, threads: int) -> int:
    return run(path, bench, dry_run, threads, log=lambda m: print(m, file=sys.stderr, flush=True))
