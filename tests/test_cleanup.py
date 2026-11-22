"""Cleanup layer without a real LLM: reply tidying, length guard, locality check, worker ordering, storage, config."""

import json
import threading
import time

import pytest

from hark import cleanup, config
from hark.pipeline import Metrics
from hark.storage import Session


def test_tidy_strips_think_and_labels():
    assert cleanup.tidy_reply("<think>\nhmm\n</think>\n\nHello, world.") == "Hello, world."
    assert cleanup.tidy_reply('Cleaned segment: "Hi there."') == "Hi there."


def test_guard_rejects_summaries_and_rambles():
    raw = "so um I think we should uh ship it on Tuesday no Wednesday"
    assert cleanup.accept(raw, "I think we should ship it on Wednesday.")
    assert not cleanup.accept(raw, "Ship Wednesday.")
    assert not cleanup.accept(raw, raw + " Sure! Here is the cleaned text with explanations of every change I made.")
    assert not cleanup.accept(raw, "")
    long = "And Mr. John Collier gives his sitter a cheerful slap on the back. Before he says like a shampooer and a bath."
    assert not cleanup.accept(long, "And Mr. John Collier gives his sitter a cheerful slap on the back.")
    assert cleanup.accept("let's meet on tuesday no wait wednesday at three", "Let's meet on Wednesday at three.")


def test_messages_carry_vocabulary_and_context():
    msgs = cleanup.build_messages("hi devansh", ["Earlier line."], ["Dewansh"])
    user = msgs[-1]["content"]
    assert "Vocabulary: Dewansh" in user and "Earlier line." in user and user.endswith("hi devansh")


@pytest.mark.parametrize("url", ["http://127.0.0.1:8080/v1", "http://localhost:11434/v1", "http://192.168.1.20:1234/v1",
                                 "http://10.0.0.5/v1", "http://[::1]:8080/v1"])
def test_local_urls_allowed(url):
    cleanup.check_local_url(url)


@pytest.mark.parametrize("url", ["http://8.8.8.8/v1", "https://1.1.1.1/v1", "ftp://127.0.0.1/", "127.0.0.1:8080"])
def test_public_or_bad_urls_refused(url):
    with pytest.raises(ValueError):
        cleanup.check_local_url(url)


class FakeBackend(cleanup.Backend):
    def __init__(self, replies):
        self.replies, self.seen = list(replies), []

    def chat(self, messages):
        self.seen.append(messages)
        return self.replies.pop(0)


def run_cleaner(tmp_path, texts, replies):
    events = []
    session = Session.create(tmp_path, "fake", "test", keep_audio=False)
    backend = FakeBackend(replies)
    cl = cleanup.Cleaner(backend, ["Dewansh"], Metrics(), lambda k, p: events.append((k, p)))
    for t in texts:
        seg = {"start": 0.0, "end": 1.0, "text": t, "proc_s": 0.1}
        cl.submit(session, session.add_segment(seg), seg)
    closed = threading.Event()
    cl.after(closed.set)
    assert closed.wait(5)
    cl.shutdown()
    return session, backend, cl, events


def test_cleaner_writes_clean_keeps_raw_and_uses_context(tmp_path):
    session, backend, cl, events = run_cleaner(
        tmp_path, ["um hi my name is devansh", "uh so tuesday no wednesday works"],
        ["Hi, my name is Dewansh.", "So Wednesday works."])
    segs = [json.loads(line) for line in (session.dir / "transcript.jsonl").read_text().splitlines()]
    assert [s["text"] for s in segs] == ["um hi my name is devansh", "uh so tuesday no wednesday works"]
    assert [s["clean"] for s in segs] == ["Hi, my name is Dewansh.", "So Wednesday works."]
    assert (session.dir / "transcript.txt").read_text() == "Hi, my name is Dewansh.\nSo Wednesday works.\n"
    assert "Hi, my name is Dewansh." in backend.seen[1][-1]["content"]  # previous clean segment as context
    assert [k for k, _ in events] == ["cleanup_loading", "cleanup_ready", "cleaned", "cleaned"]
    assert cl.metrics.clean_pending == 0


def test_cleaner_rejects_and_keeps_raw(tmp_path):
    session, _, cl, _ = run_cleaner(tmp_path, ["the quarterly numbers look fine to me overall honestly"], ["OK."])
    seg = json.loads((session.dir / "transcript.jsonl").read_text())
    assert "clean" not in seg and seg["clean_rejected"] == "OK."
    assert cl.metrics.clean_rejected == 1
    assert (session.dir / "transcript.txt").read_text() == seg["text"] + "\n"


def test_cleaner_survives_backend_error(tmp_path):
    class Broken(FakeBackend):
        def chat(self, messages):
            raise ConnectionError("server gone")

    events = []
    session = Session.create(tmp_path, "fake", "test", keep_audio=False)
    cl = cleanup.Cleaner(Broken([]), [], Metrics(), lambda k, p: events.append(k))
    seg = {"start": 0.0, "end": 1.0, "text": "hello there", "proc_s": 0.1}
    cl.submit(session, session.add_segment(seg), seg)
    done = threading.Event()
    cl.after(done.set)
    assert done.wait(5)
    cl.shutdown()
    assert "cleanup_error" in events and "clean" not in json.loads((session.dir / "transcript.jsonl").read_text())


def test_config_cleanup_section(tmp_path):
    p = tmp_path / "c.toml"
    p.write_text('[cleanup]\nbackend = "llama"\n')
    cfg = config.load(p)
    assert cfg.cleanup_backend == "llama" and cfg.cleanup_model == config.DEFAULT_CLEANUP_MODEL
    assert config.load(tmp_path / "new.toml").cleanup_backend == "off"
    assert cleanup.create_backend(config.load(tmp_path / "new.toml")) is None
    p.write_text('[cleanup]\nbackend = "server"\n')
    with pytest.raises(ValueError):
        cleanup.create_backend(config.load(p))


def test_shutdown_skips_backlog_but_closes_session(tmp_path):
    class Slow(FakeBackend):
        def chat(self, messages):
            time.sleep(0.2)
            return "Cleaned."

    session = Session.create(tmp_path, "fake", "test", keep_audio=False)
    cl = cleanup.Cleaner(Slow([]), [], Metrics(), lambda k, p: None)
    for _ in range(50):
        seg = {"start": 0.0, "end": 1.0, "text": "cleaned", "proc_s": 0.1}
        cl.submit(session, session.add_segment(seg), seg)
    cl.after(session.close)
    t = time.monotonic()
    cl.shutdown()
    assert time.monotonic() - t < 2
    assert json.loads((session.dir / "meta.json").read_text())["ended"] is not None


def test_server_backend_against_local_http(monkeypatch):
    from http.server import BaseHTTPRequestHandler, HTTPServer

    got = {}

    class H(BaseHTTPRequestHandler):
        def do_POST(self):
            got["path"] = self.path
            got["body"] = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            out = json.dumps({"choices": [{"message": {"content": "Hello, Dewansh."}}]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(out)))
            self.end_headers()
            self.wfile.write(out)

        def log_message(self, *a):
            pass

    srv = HTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    monkeypatch.setenv("http_proxy", "http://127.0.0.1:9")  # must be ignored
    b = cleanup.ServerBackend(f"http://127.0.0.1:{srv.server_port}/v1/", "qwen3:1.7b")
    b.load()
    assert b.chat(cleanup.build_messages("hello devansh", [], [])) == "Hello, Dewansh."
    srv.shutdown()
    assert got["path"] == "/v1/chat/completions" and got["body"]["model"] == "qwen3:1.7b"
    assert got["body"]["messages"][-1]["content"].endswith("/no_think")
