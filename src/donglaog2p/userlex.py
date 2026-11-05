"""User lexicon: pronunciations (or rewrites) that override everything else, for brands, names and in-house terms.

A TSV file, one entry per line, `#` starts a comment:

    word<TAB>lang<TAB>kind<TAB>value

    lang   vi | en | any        the language the entry reads in ("any": the language of the surrounding words)
    kind   arpa   value is ARPAbet with stress digits       HH AH0 L OW1
           ipa    value is vocabulary tokens, "·" between syllables    w ɝ l d · f oʊ n
           spell  value is ignored: read letter by letter
           alias  value is text to read instead, which goes through the whole pipeline again

Lookup is case-insensitive. The first column may contain digits or punctuation ("4G", "e-KYC"): an entry is tried on the whole
token as the tagger cut it, before any other rule.
"""
from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Iterable, Optional, Union

from . import phoneset
from .en import arpabet
from .tables import read_tsv

KINDS = ("arpa", "ipa", "spell", "alias")


@dataclass(frozen=True)
class UserEntry:
    lang: str
    kind: str
    value: str


class UserLexicon:
    def __init__(self, paths: Union[None, str, Path, Iterable[Union[str, Path]]] = None) -> None:
        self.entries: Dict[str, UserEntry] = {}
        self.files = []
        if paths is None:
            return
        if isinstance(paths, (str, Path)):
            paths = [paths]
        for path in paths:
            self.files.append(Path(path))
            for row in read_tsv(Path(path)):
                self._add(row, path)

    def _add(self, row, path) -> None:
        if len(row) < 3:
            raise ValueError(f"{path}: expected word<TAB>lang<TAB>kind[<TAB>value], got {row}")
        word, lang, kind = row[0], row[1], row[2]
        value = row[3] if len(row) > 3 else ""
        if lang not in ("vi", "en", "any") or kind not in KINDS:
            raise ValueError(f"{path}: bad lang/kind in {row}")
        if kind == "arpa" and not arpabet.is_valid(value):
            raise ValueError(f"{path}: {word}: not valid ARPAbet: {value!r}")
        if kind == "ipa":
            bad = phoneset.check(t for t in value.split() if t != phoneset.SYLLABLE_BOUNDARY)
            if bad or not value.split():
                raise ValueError(f"{path}: {word}: tokens outside the phoneme vocabulary: {bad}")
        if kind == "alias" and not value:
            raise ValueError(f"{path}: {word}: alias needs a value")
        self.entries[word.lower()] = UserEntry(lang, kind, value)

    def get(self, word: str) -> Optional[UserEntry]:
        return self.entries.get(word.lower())

    def __len__(self) -> int:
        return len(self.entries)
