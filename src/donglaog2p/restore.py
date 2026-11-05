"""Vietnamese accent restoration: toneless syllables (`toi muon mua ve`) back to accented ones (`tôi muốn mua vé`).

A syllable without marks can be many words (`ma` is ma, má, mà, mả, mã, mạ). The model is a syllable bigram language model
trained on accented text (`scripts/train_restore.py`): for every toneless spelling it knows the accented spellings that were seen
and how often, and a Viterbi search over a run of syllables picks the sequence the language model likes best. A syllable that
already carries a Vietnamese mark is kept as it is and anchors its neighbours.

The model file is plain gzip TSV (`U<TAB>syllable<TAB>count`, `B<TAB>previous<TAB>syllable<TAB>count`), so it can be read and
diffed. `G2P(restore_accents=True)` applies it to the words the language detector calls Vietnamese.
"""
from __future__ import annotations

import gzip
import math
import re
from collections import Counter, defaultdict
from pathlib import Path
from typing import Dict, Iterable, List, Optional, Sequence, Tuple

from .tables import DATA_DIR
from .vi import orthography as orth
from .vi.syllable import is_syllable

DEFAULT_MODEL = DATA_DIR / "vi" / "restore.tsv.gz"
_WORD = re.compile(r"[^\W\d_]+")
MAX_CANDIDATES = 12
BIGRAM_WEIGHT = 0.7  # chosen on a development split, not on the test lines


def skeleton(word: str) -> str:
    return orth.strip_accents(word)


def syllables_of(text: str) -> List[str]:
    """The lower-case Vietnamese syllables of a text (anything else, numbers and foreign words included, breaks the run: None)."""
    return [m.group().lower() for m in _WORD.finditer(text)]


def train(lines: Iterable[str], min_bigram: int = 1) -> Tuple[Counter, Counter]:
    """Unigram and bigram counts of Vietnamese syllables. A run of syllables ends at anything that is not one."""
    unigrams: Counter = Counter()
    bigrams: Counter = Counter()
    for line in lines:
        previous: Optional[str] = None
        for match in re.finditer(r"\S+", orth.clean(line)):
            token = match.group()
            word = token.strip(".,;:!?…\"'“”‘’()[]{}-–—")
            if word and _WORD.fullmatch(word) and is_syllable(word):
                unigrams[word] += 1
                if previous is not None:
                    bigrams[(previous, word)] += 1
                previous = word if word == token else None
            else:
                previous = None
    if min_bigram > 1:
        bigrams = Counter({k: v for k, v in bigrams.items() if v >= min_bigram})
    return unigrams, bigrams


def save(path: Path, unigrams: Counter, bigrams: Counter) -> None:
    with gzip.open(path, "wt", encoding="utf-8") as f:
        for word, count in sorted(unigrams.items()):
            f.write(f"U\t{word}\t{count}\n")
        for (a, b), count in sorted(bigrams.items()):
            f.write(f"B\t{a}\t{b}\t{count}\n")


class AccentRestorer:
    def __init__(self, path: Optional[Path] = None, bigram_weight: float = BIGRAM_WEIGHT) -> None:
        self.path = Path(path or DEFAULT_MODEL)
        if not self.path.exists():
            raise FileNotFoundError(
                f"no accent-restoration model at {self.path}: the package does not ship one. Train it with scripts/train_restore.py "
                "on a Vietnamese corpus you may use, then pass restore_accents=<path to the model>."
            )
        self.weight = bigram_weight
        self.unigram: Dict[str, int] = {}
        self.bigram: Dict[str, Dict[str, int]] = defaultdict(dict)
        with gzip.open(self.path, "rt", encoding="utf-8") as f:
            for line in f:
                parts = line.rstrip("\n").split("\t")
                if parts[0] == "U":
                    self.unigram[parts[1]] = int(parts[2])
                elif parts[0] == "B":
                    self.bigram[parts[1]][parts[2]] = int(parts[3])
        self.total = sum(self.unigram.values())
        self.vocabulary = len(self.unigram)
        by_skeleton: Dict[str, List[Tuple[str, int]]] = defaultdict(list)
        for word, count in self.unigram.items():
            by_skeleton[skeleton(word)].append((word, count))
        self.candidates: Dict[str, List[str]] = {
            key: [w for w, _ in sorted(items, key=lambda kv: (-kv[1], kv[0]))[:MAX_CANDIDATES]] for key, items in by_skeleton.items()
        }
        self._left_total = {a: sum(row.values()) for a, row in self.bigram.items()}

    def _logp(self, previous: Optional[str], word: str) -> float:
        unigram = (self.unigram.get(word, 0) + 0.1) / (self.total + 0.1 * (self.vocabulary + 1))
        if previous is None or previous not in self.bigram:
            return math.log(unigram)
        count = self.bigram[previous].get(word, 0)
        return math.log(self.weight * count / self._left_total[previous] + (1 - self.weight) * unigram)

    def _options(self, word: str) -> List[str]:
        low = orth.clean(word)
        if orth.has_vn_marks(low) or not low.isascii() or not is_syllable(low):
            return [low]  # already marked, or not a Vietnamese syllable: keep
        found = self.candidates.get(low)
        if not found:
            return [low]
        return found if low in found else found + [low]

    def restore(self, words: Sequence[str]) -> List[str]:
        """The accented spelling of each word of one run (lower case); words that cannot be restored come back cleaned only."""
        n = len(words)
        if n == 0:
            return []
        options = [self._options(w) for w in words]
        best: List[Dict[str, float]] = []
        back: List[Dict[str, Optional[str]]] = []
        first = {c: self._logp(None, c) for c in options[0]}
        best.append(first)
        back.append({c: None for c in options[0]})
        for i in range(1, n):
            scores, pointers = {}, {}
            for c in options[i]:
                top, arg = -1e18, None
                for p, s in best[i - 1].items():
                    value = s + self._logp(p, c)
                    if value > top:
                        top, arg = value, p
                scores[c], pointers[c] = top, arg
            best.append(scores)
            back.append(pointers)
        word = max(best[-1], key=best[-1].get)
        out = [word]
        for i in range(n - 1, 0, -1):
            word = back[i][word]
            out.append(word)
        return out[::-1]

    def restore_text(self, text: str) -> str:
        """A whole text: runs of words are restored, everything else is copied (the case of each word is kept)."""
        pieces, run = [], []

        def flush() -> None:
            if run:
                for (start, end, original), new in zip(run, self.restore([r[2] for r in run])):
                    pieces.append((start, end, match_case(original, new)))
                run.clear()

        last_end = 0
        for m in _WORD.finditer(text):
            if run and text[last_end:m.start()].strip(" ") != "":
                flush()
            run.append((m.start(), m.end(), m.group()))
            last_end = m.end()
        flush()
        out, cursor = [], 0
        for start, end, new in pieces:
            out.append(text[cursor:start])
            out.append(new)
            cursor = end
        out.append(text[cursor:])
        return "".join(out)


def match_case(original: str, restored: str) -> str:
    """Give `restored` the capitalisation of `original`: ALL CAPS, Title, or lower."""
    if len(original) > 1 and original.isupper():
        return restored.upper()
    if original[:1].isupper():
        return restored[:1].upper() + restored[1:]
    return restored
