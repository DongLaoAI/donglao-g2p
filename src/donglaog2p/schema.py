"""Result types: what the front-end returns, with enough provenance to debug a reading.

`Token.source` says where the phonemes came from, so a reviewer can list exactly the words that were guessed:

    user       the user lexicon (always wins)
    lexicon    the bundled dictionary
    inflection the dictionary entry of a stem plus a regular suffix
    segment    a compound read piece by piece from the dictionary
    model      the learned grapheme-to-phoneme model
    rule       the Vietnamese syllable rules
    spell      letter names, on purpose (acronyms, letters, "p m")
    fallback   letter names because nothing else could read the word (no dictionary entry, no model)
    explicit   phonemes written in the input with <phoneme>
    punct      a punctuation mark
"""
from __future__ import annotations

from collections import Counter
from dataclasses import dataclass
from typing import Dict, List, NamedTuple, Optional, Tuple

from . import phoneset

Span = Tuple[int, int]


class Token(NamedTuple):
    text: str
    lang: str  # "vi" | "en" | "sym"
    kind: str  # "word" | "spell" | "punct"
    syllables: Tuple[Tuple[str, ...], ...]
    source: str
    span: Optional[Span] = None  # offsets in the original input of the text this token was read from

    @property
    def phones(self) -> Tuple[str, ...]:
        return tuple(p for syllable in self.syllables for p in syllable)


@dataclass(frozen=True)
class G2PResult:
    text: str  # the input after Unicode NFC; token spans are offsets into it
    tokens: Tuple[Token, ...]
    version: str  # identifies the dictionary, tables, user lexicon and model that produced this: store it with the data
    dropped: Tuple[str, ...] = ()  # characters no rule could read: nothing disappears silently

    def phones(self, *, syllable_marks: bool = False, word_marks: bool = True, lang_marks: bool = False) -> List[str]:
        """The phoneme stream. `|` separates input words (whitespace in the text, not linguistic words: Vietnamese is not
        segmented); `·` separates syllables inside a token when `syllable_marks` is on. Punctuation is never next to a `|`."""
        out: List[str] = []
        previous: Optional[Token] = None
        for token in self.tokens:
            if token.kind == "punct":
                out.extend(token.phones)
                previous = token
                continue
            if previous is not None and previous.kind != "punct" and word_marks:
                out.append(phoneset.WORD_BOUNDARY)
            if lang_marks and (previous is None or previous.lang != token.lang) and token.lang in ("vi", "en"):
                out.append(f"<{token.lang}>")
            for i, syllable in enumerate(token.syllables):
                if i and syllable_marks:
                    out.append(phoneset.SYLLABLE_BOUNDARY)
                out.extend(syllable)
            previous = token
        return out

    def to_string(self, **kwargs) -> str:
        return " ".join(self.phones(**kwargs))

    def normalized(self) -> str:
        """The words as they were read, after number/date/abbreviation expansion."""
        return " ".join(t.text for t in self.tokens if t.kind != "punct")

    def sources(self) -> Dict[str, int]:
        return dict(Counter(t.source for t in self.tokens if t.kind != "punct"))

    def guessed(self) -> List[Token]:
        """Tokens whose phonemes were not looked up: candidates for the user lexicon."""
        return [t for t in self.tokens if t.source in ("model", "fallback", "segment")]
