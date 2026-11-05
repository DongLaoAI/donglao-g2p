"""Language of each word of a mixed Vietnamese/English sentence.

Every word gets a cost for being Vietnamese and for being English, from evidence about the word itself; a Viterbi pass then picks
the cheapest language sequence, paying a fixed price for each switch, so an ambiguous word follows its neighbours.

Evidence:
  * a Vietnamese-only letter or tone mark on something that parses as a syllable: Vietnamese
  * an accent-free token that is a valid Vietnamese syllable, or a dictionary word, or both
  * a token that is neither a syllable nor a dictionary word (a name, a brand): English, to be read by the OOV path
  * a single letter says nothing
  * a sentence with no Vietnamese-only token and mostly dictionary words is English by default
"""
from __future__ import annotations

from typing import Dict, List, Optional, Sequence, Tuple

from .en.lexicon import Lexicon
from .vi import orthography as orth
from .vi.syllable import is_syllable

VI, EN = 0, 1
_LANGS = ("vi", "en")
_FORCED = 50.0
_TIE_BIAS = 0.05


class LanguageID:
    def __init__(self, lexicon: Lexicon, function_words: frozenset, default_lang: str = "vi", switch_cost: float = 2.0) -> None:
        self.lexicon = lexicon
        self.function_words = function_words
        self.default_lang = default_lang
        self.switch_cost = switch_cost
        self._evidence_cache: Dict[str, Tuple[float, float, bool]] = {}
        self._scored_cache: Dict[str, Tuple[float, float, bool, bool, bool]] = {}

    def evidence(self, token: str) -> Tuple[float, float, bool]:
        """`(cost as Vietnamese, cost as English, English signal)`, memoised per spelling (a language has few distinct words)."""
        cached = self._evidence_cache.get(token)
        if cached is None:
            cached = self._evidence(token)
            if len(self._evidence_cache) < 1_000_000:
                self._evidence_cache[token] = cached
        return cached

    def _evidence(self, token: str) -> Tuple[float, float, bool]:
        """The signal is true when the token points to English by more than dictionary membership: it is not a Vietnamese
        syllable, or it is a function word ("the", "can")."""
        low = orth.clean(token)
        if len(low) == 1:
            return 1.0, 1.0, False
        folded = orth.strip_accents(low)
        syllable = is_syllable(low)
        known = self.lexicon.known(folded)
        if orth.has_vn_marks(low):
            if syllable:
                return 0.0, 8.0, False
            return (5.0, 0.5, True) if known else (1.0, 5.0, False)  # café: an English word with a foreign accent
        if not low.isascii():  # é, ü, ñ: foreign, not Vietnamese
            return 6.0, (0.5 if known else 1.0), known
        function = low in self.function_words
        if syllable and known:
            return 1.0, (0.7 if function else 1.0), function
        if syllable:
            return 0.3, 3.5, False
        if known:
            return 6.0, 0.3, True
        return 7.0, 1.0, False

    def _scored(self, token: str) -> Tuple[float, float, bool, bool, bool]:
        """`(vi cost, en cost, English signal, definitely Vietnamese, more than one letter)` with the tie bias already added,
        memoised per spelling."""
        cached = self._scored_cache.get(token)
        if cached is None:
            vi, en, signal = self.evidence(token)
            if self.default_lang == "vi":  # only breaks ties: an ambiguous word is Vietnamese unless its neighbours say otherwise
                en_b, vi_b = en + _TIE_BIAS, vi
            else:
                en_b, vi_b = en, vi + _TIE_BIAS
            cached = (vi_b, en_b, signal, vi <= 0.3 and en >= 3.5, len(orth.clean(token)) > 1)
            if len(self._scored_cache) < 1_000_000:
                self._scored_cache[token] = cached
        return cached

    def assign(self, tokens: Sequence[str], forced: Optional[Sequence[Optional[str]]] = None) -> List[str]:
        n = len(tokens)
        if n == 0:
            return []
        scored = self._scored_cache
        rows = [scored.get(t) or self._scored(t) for t in tokens]
        vi_costs = [r[0] for r in rows]
        en_costs = [r[1] for r in rows]
        counted = signal_count = definite_vi = 0
        for row in rows:
            if row[4]:  # a single letter says nothing
                counted += 1
                signal_count += row[2]
                definite_vi += row[3]
        if forced is not None and any(forced):
            for i, force in enumerate(forced):
                if force == "vi":
                    en_costs[i] += _FORCED
                elif force == "en":
                    vi_costs[i] += _FORCED
        english_default = definite_vi == 0 and counted > 0 and signal_count / counted >= 0.7
        start = [0.0, 0.5] if self.default_lang == "vi" else [0.5, 0.0]
        if english_default:
            start = [1.5, 0.0]
        # Exact shortcuts: if every word is at least as cheap in one language, one run of that language is the cheapest path
        # whenever its start cost and the price of a switch cannot make up the difference (no search needed).
        gap = [v - e for v, e in zip(vi_costs, en_costs)]
        if max(gap) <= 0 and start[VI] <= start[EN] and (start[VI] < start[EN] or min(gap) < 0):
            return ["vi"] * n
        if min(gap) >= 0 and start[EN] - start[VI] < sum(gap) and self.switch_cost > max(0.0, start[EN] - start[VI]):
            return ["en"] * n
        # Viterbi over the two languages
        score = [start[VI] + vi_costs[0], start[EN] + en_costs[0]]
        back: List[Tuple[int, int]] = []
        for i in range(1, n):
            vi_stay, vi_switch = score[VI], score[EN] + self.switch_cost
            en_stay, en_switch = score[EN], score[VI] + self.switch_cost
            back.append((VI if vi_stay <= vi_switch else EN, EN if en_stay <= en_switch else VI))
            score = [min(vi_stay, vi_switch) + vi_costs[i], min(en_stay, en_switch) + en_costs[i]]
        state = VI if score[VI] <= score[EN] else EN
        path = [state]
        for pointers in reversed(back):
            state = pointers[state]
            path.append(state)
        return [_LANGS[s] for s in reversed(path)]
