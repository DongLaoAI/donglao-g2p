"""ARPAbet (as in CMUdict) -> IPA tokens, with English syllabification so that stress marks sit at the start of the syllable.

`"HH AH0 L OW1"` becomes `[["h", "ə"], ["ˈ", "l", "oʊ"]]`: one list per syllable, stress mark first.
"""
from __future__ import annotations

from functools import lru_cache
from typing import List, Sequence, Tuple

from .. import phoneset

VOWELS = frozenset({"AA", "AE", "AH", "AO", "AW", "AY", "EH", "ER", "EY", "IH", "IY", "OW", "OY", "UH", "UW"})
_IPA = {
    "AA": "ɑ", "AE": "æ", "AH": "ʌ", "AO": "ɔ", "AW": "aʊ", "AY": "aɪ", "EH": "ɛ", "ER": "ɝ", "EY": "eɪ", "IH": "ɪ",
    "IY": "i", "OW": "oʊ", "OY": "ɔɪ", "UH": "ʊ", "UW": "u", "B": "b", "CH": "tʃ", "D": "d", "DH": "ð", "F": "f", "G": "ɡ",
    "HH": "h", "JH": "dʒ", "K": "k", "L": "l", "M": "m", "N": "n", "NG": "ŋ", "P": "p", "R": "ɹ", "S": "s", "SH": "ʃ",
    "T": "t", "TH": "θ", "V": "v", "W": "w", "Y": "j", "Z": "z", "ZH": "ʒ",
}
SYMBOLS = frozenset(_IPA)

_ONSET2 = {
    ("P", "L"), ("P", "R"), ("B", "L"), ("B", "R"), ("T", "R"), ("T", "W"), ("D", "R"), ("D", "W"), ("K", "L"), ("K", "R"),
    ("K", "W"), ("G", "L"), ("G", "R"), ("G", "W"), ("F", "L"), ("F", "R"), ("TH", "R"), ("TH", "W"), ("SH", "R"),
    ("S", "P"), ("S", "T"), ("S", "K"), ("S", "M"), ("S", "N"), ("S", "F"), ("S", "L"), ("S", "W"),
} | {(c, "Y") for c in ("P", "B", "T", "D", "K", "G", "F", "V", "M", "N", "L", "HH", "S", "TH", "Z")}
_ONSET3 = {
    ("S", "P", "L"), ("S", "P", "R"), ("S", "P", "Y"), ("S", "T", "R"), ("S", "T", "Y"), ("S", "K", "R"), ("S", "K", "W"),
    ("S", "K", "L"), ("S", "K", "Y"),
}

Phone = Tuple[str, int]  # (ARPAbet symbol without the stress digit, stress 0/1/2; -1 for consonants)


def parse(pron: str) -> List[Phone]:
    out: List[Phone] = []
    for symbol in pron.split():
        if symbol[-1].isdecimal():
            out.append((symbol[:-1], int(symbol[-1])))
        else:
            out.append((symbol, -1))
    return out


def is_valid(pron: str) -> bool:
    symbols = [p for p, _ in parse(pron)]
    return bool(symbols) and all(s in SYMBOLS for s in symbols)


def ipa(symbol: str, stress: int) -> str:
    if symbol == "AH" and stress == 0:
        return "ə"
    if symbol == "ER" and stress == 0:
        return "ɚ"
    return _IPA[symbol]


def _legal_onset(cluster: Sequence[str]) -> bool:
    if len(cluster) == 1:
        return cluster[0] != "NG"
    return tuple(cluster) in (_ONSET2 if len(cluster) == 2 else _ONSET3)


def _split(phones: List[Phone]) -> List[List[Phone]]:
    """Maximal-onset syllabification: between two vowels the longest legal onset goes with the second one."""
    nuclei = [i for i, (p, _) in enumerate(phones) if p in VOWELS]
    if len(nuclei) <= 1:
        return [phones]
    starts = [0]
    for left, right in zip(nuclei, nuclei[1:]):
        cluster = [p for p, _ in phones[left + 1:right]]
        take = 0
        for size in range(min(3, len(cluster)), 0, -1):
            if _legal_onset(cluster[-size:]):
                take = size
                break
        starts.append(right - take)
    starts.append(len(phones))
    return [phones[a:b] for a, b in zip(starts, starts[1:])]


@lru_cache(maxsize=200_000)
def to_syllables(pron: str) -> Tuple[Tuple[str, ...], ...]:
    out: List[Tuple[str, ...]] = []
    for syllable in _split(parse(pron)):
        stress = next((s for p, s in syllable if p in VOWELS), 0)
        tokens: List[str] = []
        if stress == 1:
            tokens.append(phoneset.STRESS_PRIMARY)
        elif stress == 2:
            tokens.append(phoneset.STRESS_SECONDARY)
        tokens.extend(ipa(p, s) for p, s in syllable)
        out.append(tuple(tokens))
    return tuple(out)


def demote_primary(pron: str) -> str:
    """Primary stress becomes secondary (the later parts of a compound)."""
    return " ".join(s[:-1] + "2" if s.endswith("1") else s for s in pron.split())


def spell_letter(letter: str) -> str:
    return _LETTERS[letter.lower()]


_LETTERS = {
    "a": "EY1", "b": "B IY1", "c": "S IY1", "d": "D IY1", "e": "IY1", "f": "EH1 F", "g": "JH IY1", "h": "EY1 CH", "i": "AY1",
    "j": "JH EY1", "k": "K EY1", "l": "EH1 L", "m": "EH1 M", "n": "EH1 N", "o": "OW1", "p": "P IY1", "q": "K Y UW1",
    "r": "AA1 R", "s": "EH1 S", "t": "T IY1", "u": "Y UW1", "v": "V IY1", "w": "D AH1 B AH0 L Y UW0", "x": "EH1 K S",
    "y": "W AY1", "z": "Z IY1",
}
