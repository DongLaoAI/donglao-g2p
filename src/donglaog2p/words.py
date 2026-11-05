"""`Word`: one thing to pronounce, the output of verbalisation and the input of grapheme-to-phoneme conversion."""
from __future__ import annotations

from dataclasses import dataclass
from typing import Callable, NamedTuple, Optional, Tuple

Span = Tuple[int, int]


class Word(NamedTuple):
    text: str
    lang: str  # "vi" | "en"
    mode: str = "word"  # "word" | "spell" | "phones" | "punct"
    span: Optional[Span] = None  # offsets in the input of the segment it came from
    phones: Optional[Tuple[str, ...]] = None  # only for mode == "phones"
    source: str = "explicit"  # for mode == "phones": "explicit" (<phoneme>) or "user" (user lexicon)

    def at(self, span: Optional[Span]) -> "Word":
        return self._replace(span=span)


@dataclass
class Context:
    """What a verbaliser may look at besides the segment: the language it reads in, the neighbouring words (lower case) and
    a predicate for "is this an English word" (used to decide between reading and spelling pieces of URLs and codes)."""

    lang: str
    prev: Optional[str] = None
    nxt: Optional[str] = None
    known_en: Callable[[str], bool] = lambda word: False
