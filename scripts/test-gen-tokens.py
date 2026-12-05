#!/usr/bin/env python3
"""Tests for scripts/gen-tokens.py."""
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("gen", Path(__file__).with_name("gen-tokens.py"))
gen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gen)


class Generator(unittest.TestCase):
    def test_colours(self):
        self.assertEqual(gen.rgba("#FF5A5F"), ("FF5A5F", "FF"))
        self.assertEqual(gen.rgba("#08080866"), ("080808", "66"))
        with self.assertRaises(ValueError):
            gen.rgba("red")

    def test_names(self):
        self.assertEqual(gen.screaming("chipTextSubdued"), "CHIP_TEXT_SUBDUED")
        self.assertEqual(gen.dash("pillKeyHint"), "pill-key-hint")

    def test_outputs_are_current(self):
        for path, text in gen.outputs().items():
            self.assertEqual(path.read_text(), text, f"{path} is stale: run scripts/gen-tokens.py")

    def test_every_output_mentions_live_red(self):
        out = gen.outputs()
        self.assertIn("0xFF5A5FFF", out[gen.RUST])
        self.assertIn("#FF5A5F", out[gen.SLINT])
        self.assertIn("Color(0xFFFF5A5F)", out[gen.DART])


if __name__ == "__main__":
    unittest.main()
