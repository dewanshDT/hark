"""hark setup: config updates keep what the user set; cleanup is enabled only for a model fast enough here."""

import sys
import tomllib
import types

from hark import bench_cleanup, config, setup

V1 = """\
[engine]
name = "whistle"   # my pick

[audio]
device = "JBL"
"""

SLICE1 = """\
[engine]
name = "moonshine-base"

[vocabulary]
# Names and jargon to expect.
words = []           # e.g. ["Dewansh"]

[vocabulary.replace]
# Heard = meant
"divange" = "D. Tyagi"

[cleanup]
backend = "off"      # off | llama | server
model = ""
url = ""
"""


def test_v1_config_gains_missing_sections_and_keeps_settings(tmp_path):
    text, changes = setup.update_text(V1)
    assert 'name = "whistle"   # my pick' in text
    raw = tomllib.loads(text)
    assert raw["audio"]["device"] == "JBL"
    assert raw["vocabulary"]["words"] == config.DEFAULT_WORDS
    assert raw["vocabulary"]["replace"] == config.DEFAULT_REPLACE
    assert raw["cleanup"]["backend"] == "off"
    assert "added [cleanup]" in changes and "added [engine]" not in changes


def test_empty_words_filled_and_only_unmapped_replacements_added():
    text, changes = setup.update_text(SLICE1)
    raw = tomllib.loads(text)
    assert raw["vocabulary"]["words"] == config.DEFAULT_WORDS
    assert raw["vocabulary"]["replace"] == {"divange": "D. Tyagi", "Devansh": "Dewansh", "Mool Shah": "Moonshine"}
    assert '# e.g. ["Dewansh"]' in text and "# Heard = meant" in text
    assert not any(c.startswith("added [vocabulary") or c.startswith("added [cleanup") for c in changes)


def test_user_words_are_left_alone():
    text, _ = setup.update_text(SLICE1.replace("words = []", 'words = ["Priya"]'))
    assert tomllib.loads(text)["vocabulary"]["words"] == ["Priya"]


def test_words_key_missing_from_vocabulary_is_inserted_under_header():
    text, _ = setup.update_text(SLICE1.replace("words = []           # e.g. [\"Dewansh\"]\n", ""))
    assert tomllib.loads(text)["vocabulary"]["words"] == config.DEFAULT_WORDS


def test_update_is_idempotent():
    once, _ = setup.update_text(V1)
    twice, changes = setup.update_text(once)
    assert twice == once and changes == []


def test_fresh_default_config_needs_no_update():
    _, changes = setup.update_text(config.default_toml())
    assert changes == []


def test_set_cleanup_keeps_comments():
    text = setup.set_cleanup(SLICE1, "llama", config.FAST_CLEANUP_MODEL)
    assert 'backend = "llama"      # off | llama | server' in text
    assert tomllib.loads(text)["cleanup"]["model"] == config.FAST_CLEANUP_MODEL


def fake_result(model, mean_s, keep_errors=0):
    rows = [{"s": mean_s, "errors": keep_errors if i >= len(bench_cleanup.FIX) else 0, "words": 5, "accepted": True,
             "exact": True} for i in range(len(bench_cleanup.SAMPLES))]
    return {"model": model, "load_s": 1.0, "peak_mb": 900, "rows": rows}


def fake_measure(speeds, calls):
    def measure(model, url, threads):
        calls.append(model)
        return fake_result(model, speeds[model])
    return measure


def test_choose_first_fast_enough():
    calls = []
    speeds = {config.DEFAULT_CLEANUP_MODEL: 0.7, config.FAST_CLEANUP_MODEL: 0.3}
    chosen, _ = setup.choose_cleanup(fake_measure(speeds, calls), 0, log=lambda m: None)
    assert chosen == config.DEFAULT_CLEANUP_MODEL and calls == [config.DEFAULT_CLEANUP_MODEL]


def test_choose_falls_back_then_gives_up():
    calls = []
    speeds = {config.DEFAULT_CLEANUP_MODEL: 3.8, config.FAST_CLEANUP_MODEL: 0.9}
    assert setup.choose_cleanup(fake_measure(speeds, calls), 0, log=lambda m: None)[0] == config.FAST_CLEANUP_MODEL
    speeds[config.FAST_CLEANUP_MODEL] = 1.4
    chosen, tried = setup.choose_cleanup(fake_measure(speeds, []), 0, log=lambda m: None)
    assert chosen is None and len(tried) == 2


def test_about_a_second_is_fast_enough():
    speeds = {config.DEFAULT_CLEANUP_MODEL: 1.05}
    assert setup.choose_cleanup(fake_measure(speeds, []), 0, log=lambda m: None)[0] == config.DEFAULT_CLEANUP_MODEL


def test_fast_model_that_rewrites_clean_text_is_not_chosen():
    def measure(model, url, threads):
        if model == config.DEFAULT_CLEANUP_MODEL:
            return fake_result(model, 3.8)
        return fake_result(model, 0.4, keep_errors=1)
    assert setup.choose_cleanup(measure, 0, log=lambda m: None)[0] is None


def test_choose_skips_a_model_that_fails():
    def measure(model, url, threads):
        if model == config.DEFAULT_CLEANUP_MODEL:
            raise RuntimeError("out of memory")
        return fake_result(model, 0.5)
    assert setup.choose_cleanup(measure, 0, log=lambda m: None)[0] == config.FAST_CLEANUP_MODEL


def with_llama(monkeypatch, speeds):
    monkeypatch.setitem(sys.modules, "llama_cpp", types.ModuleType("llama_cpp"))
    monkeypatch.setattr(bench_cleanup, "measure", fake_measure(speeds, []))


def test_run_enables_cleanup_and_keeps_backup(tmp_path, monkeypatch):
    with_llama(monkeypatch, {config.DEFAULT_CLEANUP_MODEL: 0.6})
    p = tmp_path / "config.toml"
    p.write_text(SLICE1)
    assert setup.run(p, bench=True, dry_run=False, threads=0, log=lambda m: None) == 0
    cfg = config.load(p)
    assert cfg.cleanup_backend == "llama" and cfg.cleanup_model == config.DEFAULT_CLEANUP_MODEL
    assert cfg.words == config.DEFAULT_WORDS
    assert (tmp_path / "config.toml.bak").read_text() == SLICE1


def test_run_turns_slow_cleanup_off(tmp_path, monkeypatch):
    with_llama(monkeypatch, {config.DEFAULT_CLEANUP_MODEL: 3.8, config.FAST_CLEANUP_MODEL: 1.4})
    p = tmp_path / "config.toml"
    p.write_text(SLICE1.replace('backend = "off"', 'backend = "llama"'))
    setup.run(p, bench=True, dry_run=False, threads=0, log=lambda m: None)
    assert config.load(p).cleanup_backend == "off"


def test_run_leaves_server_and_custom_models_alone(tmp_path, monkeypatch):
    with_llama(monkeypatch, {})
    for backend, model in [("server", "qwen3:4b"), ("llama", "/models/mine.gguf")]:
        p = tmp_path / f"{backend}.toml"
        p.write_text(SLICE1.replace('backend = "off"', f'backend = "{backend}"').replace('model = ""', f'model = "{model}"'))
        setup.run(p, bench=True, dry_run=False, threads=0, log=lambda m: None)
        cfg = config.load(p)
        assert (cfg.cleanup_backend, cfg.cleanup_model) == (backend, model)


def test_run_without_llama_cpp_only_updates_config(tmp_path, monkeypatch):
    monkeypatch.setitem(sys.modules, "llama_cpp", None)
    logs = []
    p = tmp_path / "config.toml"
    p.write_text(SLICE1)
    setup.run(p, bench=True, dry_run=False, threads=0, log=logs.append)
    assert config.load(p).cleanup_backend == "off" and config.load(p).words == config.DEFAULT_WORDS
    assert any("pip install -e '.[cleanup]'" in m for m in logs)


def test_dry_run_writes_nothing(tmp_path):
    p = tmp_path / "config.toml"
    p.write_text(V1)
    setup.run(p, bench=False, dry_run=True, threads=0, log=lambda m: None)
    assert p.read_text() == V1 and not (tmp_path / "config.toml.bak").exists()
