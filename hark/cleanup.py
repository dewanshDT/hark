"""Live cleanup: a local LLM tidies each segment (punctuation, filler, spoken self-corrections, known names).

Runs on its own thread after the transcriber, so capture and transcription never wait on the LLM. The engine's
text is kept; the result goes in the segment's `clean` field. Two backends, both local only:

    llama   in-process llama-cpp-python with a GGUF (a path, or "org/repo/file.gguf" downloaded on first use)
    server  an OpenAI-compatible server (llama.cpp server, Ollama, LM Studio, mlx_lm.server) on a loopback or
            private address; public hosts are refused
"""

from __future__ import annotations

import ipaddress
import json
import os
import queue
import re
import socket
import threading
import time
import urllib.parse
import urllib.request
from collections import deque
from typing import Callable

SYSTEM = """You clean up raw speech-to-text output from dictation. Rewrite the CURRENT segment with:
- correct punctuation and capitalization
- filler words removed (um, uh, er, like, you know, I mean) when they carry no meaning
- spoken self-corrections applied: keep only the corrected version ("Tuesday, no, Wednesday" -> "Wednesday")
- repeated words removed ("the the" -> "the")
- a misheard word fixed ONLY when it matches a vocabulary term or is plainly not a real word in context
  (e.g. "cooper net is" -> "Kubernetes" when Kubernetes is in the vocabulary)
Leave names and unusual words you don't recognize exactly as they are. Never swap a real word for a different word
just because it seems to fit better. Do NOT rephrase, summarize, answer, explain or add anything. Keep the speaker's
words and order.
If the segment is already clean, return it unchanged.
Reply with the cleaned segment only, nothing else."""

# Small models follow examples far better than rules. Kept apart from the bench samples on purpose.
EXAMPLES = [
    ("Vocabulary: Priya, Kubernetes",
     "uh so priyah said the cooper net is cluster is down again",
     "So Priya said the Kubernetes cluster is down again."),
    ("", "i'll call you at um six no actually seven tonight", "I'll call you at seven tonight."),
    ("", "like i was saying we we need more time for testing you know",
     "As I was saying, we need more time for testing."),
    ("", "The package arrived this morning and everything was intact.",
     "The package arrived this morning and everything was intact."),
]

MIN_RATIO, MAX_RATIO = 0.5, 1.5  # cleaned length / raw length outside this → keep the raw text
LONG_WORDS, LONG_MIN_WORDS = 12, 0.7  # a long segment may lose filler, not whole clauses
FILLER = {"um", "umm", "uh", "uhh", "er", "erm", "ah", "hmm", "like", "so", "basically", "actually", "mean",
          "know", "you", "no", "wait", "sorry", "okay", "ok", "well", "right"}
_THINK = re.compile(r"<think>.*?</think>", re.DOTALL)


def build_messages(text: str, context: list[str], words: list[str]) -> list[dict]:
    msgs = [{"role": "system", "content": SYSTEM}]
    for vocab, raw, clean in EXAMPLES:
        msgs += [{"role": "user", "content": (vocab + "\n\n" if vocab else "") + "CURRENT segment:\n" + raw},
                 {"role": "assistant", "content": clean}]
    parts = []
    if words:
        parts.append("Vocabulary: " + ", ".join(words))
    if context:
        parts.append("Previous segments (context only, do not repeat):\n" + "\n".join(context))
    parts.append("CURRENT segment:\n" + text)
    return msgs + [{"role": "user", "content": "\n\n".join(parts)}]


def for_model(messages: list[dict], model: str) -> list[dict]:
    """Hybrid Qwen3 models think before answering unless told not to; thinking costs seconds per segment."""
    m = model.lower()
    if "qwen3" in m and "instruct" not in m:
        messages = messages[:-1] + [{**messages[-1], "content": messages[-1]["content"] + " /no_think"}]
    return messages


def tidy_reply(reply: str) -> str:
    reply = _THINK.sub("", reply).strip()
    for prefix in ("Cleaned segment:", "CURRENT segment:", "Cleaned:"):
        if reply.lower().startswith(prefix.lower()):
            reply = reply[len(prefix):].strip()
    if len(reply) >= 2 and reply[0] == reply[-1] == '"':
        reply = reply[1:-1].strip()
    return reply


def accept(raw: str, clean: str) -> bool:
    """Reject rewrites that grew or shrank too much: the model summarised, answered, dropped a clause or rambled."""
    if not clean:
        return False
    ratio = len(clean) / max(1, len(raw))
    if not MIN_RATIO <= ratio <= MAX_RATIO:
        return False
    words = re.findall(r"[\w']+", raw.lower())
    content = [w for i, w in enumerate(words) if w not in FILLER and (i == 0 or w != words[i - 1])]
    return len(words) < LONG_WORDS or len(clean.split()) >= LONG_MIN_WORDS * len(content)


def check_local_url(url: str) -> None:
    """Raise ValueError unless every address the host resolves to is loopback or private (brief: no cloud)."""
    parts = urllib.parse.urlsplit(url)
    if parts.scheme not in ("http", "https") or not parts.hostname:
        raise ValueError(f"cleanup url must be http(s)://host[:port]/..., got {url!r}")
    try:
        infos = socket.getaddrinfo(parts.hostname, parts.port or 80, proto=socket.IPPROTO_TCP)
    except socket.gaierror as e:
        raise ValueError(f"cannot resolve {parts.hostname}: {e}") from None
    for info in infos:
        addr = ipaddress.ip_address(info[4][0].split("%")[0])
        if not (addr.is_loopback or addr.is_private or addr.is_link_local):
            raise ValueError(f"refusing cleanup server {parts.hostname} ({addr}): not a local or private address")


class Backend:
    def load(self) -> None: ...
    def chat(self, messages: list[dict]) -> str: raise NotImplementedError
    def close(self) -> None: ...


def resolve_gguf(model: str) -> str:
    """A local GGUF path for model (a path, or org/repo/file.gguf). The Hugging Face cache is checked first, so a
    model that has been downloaded once loads without touching the network (Llama.from_pretrained always calls the
    Hub API)."""
    path = os.path.expanduser(model)
    if os.path.exists(path):
        return path
    if model.startswith(("/", "~", ".")):
        raise FileNotFoundError(f"cleanup model not found: {path}")
    repo, _, filename = model.rpartition("/")
    if not repo or "/" not in repo or not filename.endswith(".gguf"):
        raise ValueError(f"cleanup model must be a GGUF path or org/repo/file.gguf, got {model!r}")
    from huggingface_hub import hf_hub_download, try_to_load_from_cache
    cached = try_to_load_from_cache(repo, filename)
    if isinstance(cached, str):
        return cached
    return hf_hub_download(repo, filename)  # first use only


class LlamaBackend(Backend):
    def __init__(self, model: str, threads: int = 0):
        self.model, self.threads = model, threads
        self.llm = None

    def load(self) -> None:
        from llama_cpp import Llama  # optional extra: pip install -e '.[cleanup]'
        kw = dict(n_ctx=2048, verbose=False, n_threads=self.threads or min(4, os.cpu_count() or 4))
        self.llm = Llama(model_path=resolve_gguf(self.model), **kw)

    def chat(self, messages: list[dict]) -> str:
        out = self.llm.create_chat_completion(messages=for_model(messages, self.model), temperature=0.0, max_tokens=256)
        return out["choices"][0]["message"]["content"] or ""

    def close(self) -> None:
        if self.llm is not None:
            self.llm.close()
            self.llm = None


class ServerBackend(Backend):
    def __init__(self, url: str, model: str):
        self.url, self.model = url.rstrip("/"), model
        # Never route through an HTTP proxy: the server must be reached directly on the local network.
        self._opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def load(self) -> None:
        check_local_url(self.url)

    def chat(self, messages: list[dict]) -> str:
        body = {"messages": for_model(messages, self.model), "temperature": 0.0, "max_tokens": 256, "stream": False}
        if self.model:
            body["model"] = self.model
        req = urllib.request.Request(self.url + "/chat/completions", data=json.dumps(body).encode(),
                                     headers={"Content-Type": "application/json"})
        with self._opener.open(req, timeout=60) as r:
            return json.loads(r.read())["choices"][0]["message"]["content"] or ""


def create_backend(cfg) -> Backend | None:
    if cfg.cleanup_backend == "off":
        return None
    if cfg.cleanup_backend == "llama":
        if not cfg.cleanup_model:
            raise ValueError("[cleanup] backend = \"llama\" needs model = a GGUF path or org/repo/file.gguf")
        return LlamaBackend(cfg.cleanup_model, cfg.threads)
    if cfg.cleanup_backend == "server":
        if not cfg.cleanup_url:
            raise ValueError("[cleanup] backend = \"server\" needs url, e.g. http://127.0.0.1:8080/v1")
        return ServerBackend(cfg.cleanup_url, cfg.cleanup_model)
    raise ValueError(f"unknown [cleanup] backend {cfg.cleanup_backend!r} (off | llama | server)")


class Cleaner:
    """Background worker. Jobs run in order, so a session's finish runs after all its segments are cleaned."""

    def __init__(self, backend: Backend, words: list[str], metrics, on_event: Callable[[str, object], None]):
        self.backend, self.words, self.metrics, self.on_event = backend, words, metrics, on_event
        self.jobs: queue.Queue = queue.Queue()
        self.failed = False  # the backend could not load; segments are left as they are
        self.stopping = False  # on quit, skip the cleanup backlog (raw text is kept) but still close sessions
        self._context: deque[str] = deque(maxlen=2)
        self._lock = threading.Lock()
        self._thread = threading.Thread(target=self._run, name="hark-cleanup", daemon=True)
        self._thread.start()

    def submit(self, session, index: int, seg: dict) -> None:
        with self._lock:
            self.metrics.clean_pending += 1
        self.jobs.put(("clean", session, index, seg))

    def after(self, fn: Callable[[], None]) -> None:
        """Run fn on the cleanup thread once everything queued before it is done."""
        self.jobs.put(("call", fn))

    def reset_context(self) -> None:
        self.jobs.put(("reset",))

    def shutdown(self) -> None:
        self.stopping = True
        self.jobs.put(("quit",))
        self._thread.join(timeout=30)

    def _run(self) -> None:
        self.on_event("cleanup_loading", None)
        try:
            t = time.perf_counter()
            self.backend.load()
            self.on_event("cleanup_ready", time.perf_counter() - t)
        except Exception as e:
            self.failed = True
            self.on_event("cleanup_error", f"{type(e).__name__}: {e}")
        while True:
            job = self.jobs.get()
            if job[0] == "quit":
                self.backend.close()
                return
            if job[0] == "call":
                job[1]()
            elif job[0] == "reset":
                self._context.clear()
            else:
                try:
                    self._clean(*job[1:])
                finally:
                    with self._lock:
                        self.metrics.clean_pending -= 1

    def _clean(self, session, index: int, seg: dict) -> None:
        if self.failed or self.stopping:
            return
        raw = seg["text"]
        t = time.perf_counter()
        try:
            clean = tidy_reply(self.backend.chat(build_messages(raw, list(self._context), self.words)))
        except Exception as e:
            clean = ""
            self.on_event("cleanup_error", f"{type(e).__name__}: {e}")
        took = time.perf_counter() - t
        self.metrics.last_clean_s = took
        fields = {"clean_s": round(took, 3)}
        if accept(raw, clean):
            fields["clean"] = clean
            self._context.append(clean)
        else:
            fields["clean_rejected"] = clean
            self.metrics.clean_rejected += 1
            self._context.append(raw)
        session.update_segment(index, fields)
        self.on_event("cleaned", {"session": session.id, "index": index, **seg, **fields})
