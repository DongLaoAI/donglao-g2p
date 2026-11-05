"""The bundled English dictionary (CMUdict) with regular inflection and compound splitting.

A lookup returns an ARPAbet string and where it came from (`lexicon`, `inflection`, `segment`). Words that are not covered are the
caller's job (learned model, then spelling).
"""
from __future__ import annotations

import re
from functools import lru_cache
from pathlib import Path
from typing import Dict, List, Optional, Tuple

from ..tables import DATA_DIR
from . import arpabet

_VARIANT = re.compile(r"\(\d+\)$")
_SIBILANT = {"S", "Z", "SH", "ZH", "CH", "JH"}
_VOICELESS = {"P", "T", "K", "F", "TH"}
# Short words allowed as parts of a compound; anything else must be at least three letters.
_SHORT_PIECES = frozenset("a i an as at be by do go he if in is it me my no of on or so to up us we".split())


def _last_symbol(pron: str) -> str:
    return arpabet.parse(pron)[-1][0]


def _suffix_s(pron: str) -> str:
    last = _last_symbol(pron)
    return " IH0 Z" if last in _SIBILANT else " S" if last in _VOICELESS else " Z"


def _suffix_ed(pron: str) -> str:
    last = _last_symbol(pron)
    return " IH0 D" if last in ("T", "D") else " T" if last in _VOICELESS | {"S", "SH", "CH"} else " D"


_SUFFIXES = (  # (spelling suffix, phone suffix builder)
    ("'s", _suffix_s), ("ing", lambda p: " IH0 NG"), ("ed", _suffix_ed), ("es", _suffix_s), ("s", _suffix_s),
    ("ly", lambda p: " L IY0"), ("est", lambda p: " IH0 S T"), ("er", lambda p: " ER0"),
)


def _stems(word: str, suffix: str) -> List[str]:
    """Spelling candidates for the stem of `word` once `suffix` is removed (undoubling, dropped e, y/i)."""
    base = word[: -len(suffix)]
    out = [base]
    if suffix in ("ing", "ed", "er", "est", "es"):
        out.append(base + "e")
        if len(base) > 2 and base[-1] == base[-2]:
            out.append(base[:-1])
    if suffix in ("ed", "es", "s") and base.endswith("i"):
        out.append(base[:-1] + "y")
    if suffix == "ly" and base.endswith("i"):
        out.append(base[:-1] + "y")
    if suffix == "s" and word.endswith("ies"):
        out.append(word[:-3] + "y")
    return out


class Lexicon:
    def __init__(self, path: Optional[Path] = None) -> None:
        self.path = path or DATA_DIR / "en" / "cmudict.dict"
        self.entries: Dict[str, List[str]] = {}
        for line in self.path.read_text(encoding="utf-8", errors="ignore").splitlines():
            line = line.split("#", 1)[0].strip()
            if not line:
                continue
            word, _, pron = line.partition(" ")
            self.entries.setdefault(_VARIANT.sub("", word), []).append(pron.strip())

    def __contains__(self, word: str) -> bool:
        return word in self.entries

    def __len__(self) -> int:
        return len(self.entries)

    def variants(self, word: str) -> List[str]:
        return self.entries.get(word, [])

    def lookup(self, word: str, variant: int = 0) -> Optional[Tuple[str, str]]:
        """`(ARPAbet, source)` for a word the dictionary covers directly or by one regular suffix, else None."""
        prons = self.entries.get(word)
        if prons:
            return prons[min(variant, len(prons) - 1)], "lexicon"
        return self.inflected(word)

    def inflected(self, word: str) -> Optional[Tuple[str, str]]:
        if word.endswith("ily") and len(word) > 4:  # happy -> happily: the final /i/ of the stem becomes /ə/
            prons = self.entries.get(word[:-3] + "y")
            if prons and prons[0].endswith(" IY0"):
                return prons[0][:-len(" IY0")] + " AH0 L IY0", "inflection"
        for suffix, build in _SUFFIXES:
            if len(word) > len(suffix) + 1 and word.endswith(suffix):
                for stem in _stems(word, suffix):
                    prons = self.entries.get(stem)
                    if prons and len(stem) >= 2:
                        return prons[0] + build(prons[0]), "inflection"
        return None

    def known(self, word: str) -> bool:
        """Is this an English word as far as the dictionary can tell (including regular inflections)?"""
        return word in self.entries or self.inflected(word) is not None

    def segment(self, word: str) -> Optional[str]:
        """A compound read as dictionary words: at most three pieces, each a word of three letters or more (or a short function
        word). Fewest pieces first, then the most letters in the longest pieces ("fine tune", not "fin etune")."""
        return _segment(self, word)


@lru_cache(maxsize=20_000)
def _segment(lexicon: "Lexicon", word: str) -> Optional[str]:
    n = len(word)
    best: List[Optional[Tuple[int, int, Tuple[int, ...]]]] = [None] * (n + 1)
    best[0] = (0, 0, ())
    for i in range(n):
        if best[i] is None:
            continue
        pieces, neg_squares, lengths = best[i]
        for j in range(i + 1, n + 1):
            piece = word[i:j]
            if piece not in lexicon.entries or (len(piece) < 3 and piece not in _SHORT_PIECES):
                continue
            cand = (pieces + 1, neg_squares - (j - i) ** 2, lengths + (j - i,))
            if cand[0] <= 3 and (best[j] is None or cand[:2] < best[j][:2]):
                best[j] = cand
    if best[n] is None or best[n][0] < 2:
        return None
    parts, pos = [], 0
    for index, length in enumerate(best[n][2]):
        pron = lexicon.entries[word[pos:pos + length]][0]
        parts.append(pron if index == 0 else arpabet.demote_primary(pron))
        pos += length
    return " ".join(parts)
