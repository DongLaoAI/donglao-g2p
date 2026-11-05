"""Vietnamese orthography helpers: tone extraction, legacy-encoding repair, accent folding."""
from __future__ import annotations

import unicodedata
from functools import lru_cache
from typing import Tuple

# Combining marks that carry the tone; every other mark (breve, circumflex, horn) is part of the vowel letter.
TONE_MARKS = {"\u0300": 2, "\u0301": 3, "\u0309": 4, "\u0303": 5, "\u0323": 6}  # huyền sắc hỏi ngã nặng; 1 = ngang
VOWELS = frozenset("aăâeêioôơuưy")
# Letters that only exist in Vietnamese (a tone mark alone also occurs in French, Spanish...).
VN_ONLY_LETTERS = frozenset("ăâêôơưđ")

_LEGACY = str.maketrans({"ð": "đ", "Ð": "Đ"})  # eth typed for d-stroke in old encodings


@lru_cache(maxsize=1 << 18)
def clean(word: str) -> str:
    """NFC, lower case, legacy letters repaired."""
    return unicodedata.normalize("NFC", word.translate(_LEGACY)).lower()


@lru_cache(maxsize=1 << 18)
def split_tone(word: str) -> Tuple[str, int]:
    """`(letters without the tone mark, tone number)`, wherever the mark was written (`hòa` = `hoà`, `quý` = `qúy`)."""
    tone, letters = 1, []
    for ch in unicodedata.normalize("NFD", clean(word)):
        if ch in TONE_MARKS:
            tone = TONE_MARKS[ch]
        else:
            letters.append(ch)
    return unicodedata.normalize("NFC", "".join(letters)), tone


@lru_cache(maxsize=1 << 18)
def has_vn_marks(word: str) -> bool:
    """True if the word has a Vietnamese-only letter or a Vietnamese tone mark."""
    word = clean(word)
    if any(ch in VN_ONLY_LETTERS for ch in word):
        return True
    return any(ch in TONE_MARKS for ch in unicodedata.normalize("NFD", word))


@lru_cache(maxsize=1 << 18)
def strip_accents(word: str) -> str:
    """ASCII fold: `Việt` -> `viet`, `đ` -> `d`, `café` -> `cafe`."""
    out = []
    for ch in unicodedata.normalize("NFD", clean(word)):
        if not unicodedata.combining(ch):
            out.append(ch)
    return "".join(out).replace("đ", "d")
