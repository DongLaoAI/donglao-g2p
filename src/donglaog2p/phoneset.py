"""Closed phoneme inventory shared by the Vietnamese and English front-ends.

Every phoneme is one string token and a result is a list of such tokens plus the structural tokens below, so a TTS vocabulary is
`VOCAB` and nothing else can appear in the stream: no ASCII letters, no digits. Vietnamese tones are six dedicated tokens (Chao
tone letters), never digits, so a literal number can never be mistaken for a tone.
"""
from __future__ import annotations

from typing import Iterable, List, Sequence

# Vietnamese (Hanoi) -----------------------------------------------------------------------------------------------------
VI_ONSETS = ("ɓ", "ɗ", "m", "f", "v", "t", "tʰ", "z", "n", "s", "l", "tɕ", "ɲ", "k", "x", "ɣ", "ŋ", "h", "p", "ʔ")
VI_GLIDES = ("w", "j")
VI_NUCLEI = ("i", "e", "ɛ", "ɯ", "əː", "ə", "a", "aː", "ɔ", "o", "u", "iə", "ɯə", "uə")
VI_CODAS = ("p", "t", "k", "c", "m", "n", "ŋ", "ɲ")
# ngang, huyền, sắc, hỏi, ngã, nặng
VI_TONES = ("˧", "˨˩", "˧˥", "˧˩˧", "˧ˀ˥", "˨˩ˀ")

# English (General American) ---------------------------------------------------------------------------------------------
EN_VOWELS = ("ɑ", "æ", "ʌ", "ə", "ɔ", "aʊ", "ɛ", "ɝ", "ɚ", "eɪ", "ɪ", "i", "oʊ", "ɔɪ", "ʊ", "u", "aɪ")
EN_CONSONANTS = (
    "b", "tʃ", "d", "ð", "f", "ɡ", "h", "dʒ", "k", "l", "m", "n", "ŋ", "p", "ɹ", "s", "ʃ", "t", "θ", "v", "w", "j", "z", "ʒ",
)
STRESS_PRIMARY = "ˈ"
STRESS_SECONDARY = "ˌ"
STRESS = (STRESS_PRIMARY, STRESS_SECONDARY)

# Structure --------------------------------------------------------------------------------------------------------------
WORD_BOUNDARY = "|"
SYLLABLE_BOUNDARY = "·"
PUNCTUATION = (",", ".", "?", "!")
LANG_TAGS = ("<vi>", "<en>")
STRUCTURE = (WORD_BOUNDARY, SYLLABLE_BOUNDARY) + PUNCTUATION + LANG_TAGS


def _unique(groups: Iterable[Sequence[str]]) -> tuple:
    seen, out = set(), []
    for group in groups:
        for token in group:
            if token not in seen:
                seen.add(token)
                out.append(token)
    return tuple(out)


VOCAB = _unique(
    (VI_ONSETS, VI_GLIDES, VI_NUCLEI, VI_CODAS, VI_TONES, EN_VOWELS, EN_CONSONANTS, STRESS, STRUCTURE)
)
TOKEN_TO_ID = {token: i for i, token in enumerate(VOCAB)}
_VOCAB_SET = frozenset(VOCAB)


def check(tokens: Iterable[str]) -> List[str]:
    """The tokens that are not in the closed vocabulary (empty when the stream is clean)."""
    return [t for t in tokens if t not in _VOCAB_SET]


def encode(tokens: Iterable[str]) -> List[int]:
    """Token ids for a phoneme stream; raises on anything outside `VOCAB`."""
    tokens = list(tokens)
    unknown = check(tokens)
    if unknown:
        raise ValueError(f"tokens outside the phoneme vocabulary: {sorted(set(unknown))}")
    return [TOKEN_TO_ID[t] for t in tokens]


def decode(ids: Iterable[int]) -> List[str]:
    return [VOCAB[i] for i in ids]
