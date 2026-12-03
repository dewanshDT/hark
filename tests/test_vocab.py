"""Replacements: case-insensitive, whole words only, longest phrase first; config parsing of [vocabulary]."""

from hark import config
from hark.vocab import Replacer


def test_whole_word_case_insensitive():
    r = Replacer({"Divange": "Dewansh"})
    assert r("hello guys my name is divange.") == "hello guys my name is Dewansh."
    assert r("Divanged is not a word") == "Divanged is not a word"


def test_longest_phrase_wins():
    r = Replacer({"one sign": "Moonshine", "one": "1"})
    assert r("re earning One sign base model and one more") == "re earning Moonshine base model and 1 more"


def test_regex_characters_are_literal():
    r = Replacer({"c++": "C plus plus", "a.b": "ab"})
    assert r("I write c++ daily, axb stays") == "I write C plus plus daily, axb stays"


def test_empty_is_identity():
    assert Replacer({})("anything") == "anything"


def test_config_reads_vocabulary(tmp_path):
    p = tmp_path / "config.toml"
    p.write_text('[vocabulary]\nwords = ["Dewansh", " ", "Hark"]\n[vocabulary.replace]\n"Divange" = "Dewansh"\n')
    cfg = config.load(p)
    assert cfg.words == ["Dewansh", "Hark"]
    assert cfg.replace == {"Divange": "Dewansh"}


def test_default_config_parses(tmp_path):
    cfg = config.load(tmp_path / "new.toml")
    assert cfg.words == config.DEFAULT_WORDS and cfg.replace == config.DEFAULT_REPLACE
