"""Vocabulary: words to bias engines toward, and heard → meant replacements applied to every engine's output."""

from __future__ import annotations

import re


class Replacer:
    def __init__(self, replace: dict[str, str]):
        self._map = {k.lower(): v for k, v in replace.items() if k.strip()}
        if self._map:
            # Longest first so "re earning one sign" wins over "one".
            alts = sorted((re.escape(k) for k in self._map), key=len, reverse=True)
            self._re = re.compile(r"(?<!\w)(" + "|".join(alts) + r")(?!\w)", re.IGNORECASE)
        else:
            self._re = None

    def __call__(self, text: str) -> str:
        if not self._re:
            return text
        return self._re.sub(lambda m: self._map[m.group(0).lower()], text)
