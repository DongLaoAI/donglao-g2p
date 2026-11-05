"""Vietnamese syllable rules: orthography -> onset, glide, nucleus, off-glide or coda, tone -> phoneme tokens.

Vietnamese spelling is regular enough to read by rule, so every syllable is analysed rather than looked up. The analysis is
Hanoi phonemic (one dialect table, `NORTH`); another dialect is another `Dialect`.

A syllable is `onset + [w] + nucleus + (off-glide | coda) + tone`. `lenient` parsing also accepts the accent-free spellings of
the diphthongs (`tien`, `nguyen`, `viet`), so toneless text can be recognised and read on a best-effort basis.
"""
from __future__ import annotations

from dataclasses import dataclass
from functools import lru_cache
from typing import Dict, List, Optional, Tuple

from . import orthography as orth

ORTH_ONSETS = (
    "ngh", "ng", "nh", "ch", "gh", "gi", "kh", "ph", "qu", "th", "tr",
    "b", "c", "d", "đ", "g", "h", "k", "l", "m", "n", "p", "r", "s", "t", "v", "x",
)
ORTH_CODAS = ("", "c", "ch", "m", "n", "ng", "nh", "p", "t")
FRONT = "iyeê"  # vowel letters that take k / gh / ngh rather than c / g / ng
STOP_CODAS = ("c", "ch", "p", "t")


@dataclass(frozen=True)
class Dialect:
    name: str
    onsets: Dict[str, Tuple[str, ...]]
    codas: Dict[str, str]
    tones: Tuple[str, ...]  # index 0 = tone 1 (ngang) ... index 5 = tone 6 (nặng)


_NORTH_ONSETS = {
    "": (), "b": ("ɓ",), "c": ("k",), "k": ("k",), "ch": ("tɕ",), "tr": ("tɕ",), "d": ("z",), "đ": ("ɗ",), "g": ("ɣ",),
    "gh": ("ɣ",), "gi": ("z",), "h": ("h",), "kh": ("x",), "l": ("l",), "m": ("m",), "n": ("n",), "ng": ("ŋ",),
    "ngh": ("ŋ",), "nh": ("ɲ",), "p": ("p",), "ph": ("f",), "qu": ("k", "w"), "r": ("z",), "s": ("s",), "t": ("t",),
    "th": ("tʰ",), "v": ("v",), "x": ("s",),
}
_NORTH_CODAS = {"": "", "c": "k", "ch": "c", "m": "m", "n": "n", "ng": "ŋ", "nh": "ɲ", "p": "p", "t": "t"}
NORTH = Dialect("north", _NORTH_ONSETS, _NORTH_CODAS, ("˧", "˨˩", "˧˥", "˧˩˧", "˧ˀ˥", "˨˩ˀ"))

# Vowel run -> (glide, nucleus, off-glide) and which codas it takes.
#   "open"   no coda (ends in an off-glide, or ia / ua / ưa)
#   "closed" needs a coda (the short vowels, and iê / uô / ươ)
#   "any"    with or without a coda
_RIMES: Dict[str, Tuple[str, str, str, str]] = {
    "a": ("", "aː", "", "any"), "ă": ("", "a", "", "closed"), "â": ("", "ə", "", "closed"), "e": ("", "ɛ", "", "any"),
    "ê": ("", "e", "", "any"), "i": ("", "i", "", "any"), "y": ("", "i", "", "any"), "o": ("", "ɔ", "", "any"),
    "ô": ("", "o", "", "any"), "ơ": ("", "əː", "", "any"), "u": ("", "u", "", "any"), "ư": ("", "ɯ", "", "any"),
    "oo": ("", "ɔ", "", "closed"),
    "ai": ("", "aː", "j", "open"), "ay": ("", "a", "j", "open"), "ao": ("", "aː", "w", "open"), "au": ("", "a", "w", "open"),
    "âu": ("", "ə", "w", "open"), "ây": ("", "ə", "j", "open"), "eo": ("", "ɛ", "w", "open"), "êu": ("", "e", "w", "open"),
    "iu": ("", "i", "w", "open"), "oi": ("", "ɔ", "j", "open"), "ôi": ("", "o", "j", "open"), "ơi": ("", "əː", "j", "open"),
    "ui": ("", "u", "j", "open"), "ưi": ("", "ɯ", "j", "open"), "ưu": ("", "ɯ", "w", "open"),
    "ia": ("", "iə", "", "open"), "iê": ("", "iə", "", "closed"), "yê": ("", "iə", "", "closed"),
    "ua": ("", "uə", "", "open"), "uô": ("", "uə", "", "closed"), "ưa": ("", "ɯə", "", "open"), "ươ": ("", "ɯə", "", "closed"),
    "iêu": ("", "iə", "w", "open"), "yêu": ("", "iə", "w", "open"), "uôi": ("", "uə", "j", "open"),
    "ươi": ("", "ɯə", "j", "open"), "ươu": ("", "ɯə", "w", "open"),
    "oa": ("w", "aː", "", "any"), "oă": ("w", "a", "", "closed"), "oe": ("w", "ɛ", "", "any"), "uê": ("w", "e", "", "any"),
    "uy": ("w", "i", "", "any"), "uâ": ("w", "ə", "", "closed"), "uơ": ("w", "əː", "", "any"),
    "uyê": ("w", "iə", "", "closed"), "uya": ("w", "iə", "", "open"),
    "oai": ("w", "aː", "j", "open"), "oay": ("w", "a", "j", "open"), "oao": ("w", "aː", "w", "open"),
    "oeo": ("w", "ɛ", "w", "open"), "uây": ("w", "ə", "j", "open"), "uêu": ("w", "e", "w", "open"),
    "uyu": ("w", "i", "w", "open"),
}
# Accent-free spellings of the diphthongs; only used when `lenient`.
_LENIENT_RIMES: Dict[str, Tuple[str, str, str, str]] = {
    "ie": ("", "iə", "", "closed"), "ye": ("", "iə", "", "closed"), "uo": ("", "uə", "", "closed"),
    "ieu": ("", "iə", "w", "open"), "yeu": ("", "iə", "w", "open"), "uoi": ("", "uə", "j", "open"),
    "uye": ("w", "iə", "", "closed"), "uu": ("", "ɯ", "w", "open"),
}
# Nuclei by the codas they allow: a velar coda (c, ng) never follows i / y / ê, a palatal one (ch, nh) only follows these.
_PALATAL_OK = {"a", "ê", "i", "y", "oa", "uê", "uy"}
_VELAR_BAD = {"i", "y", "ê", "uê", "uy", "uyê", "uye"}


@dataclass(frozen=True)
class Parsed:
    onset: str
    glide: str
    nucleus: str
    offglide: str
    coda: str
    ascii_approx: bool  # a lenient (accent-free) rime was used


def _split_onset(base: str) -> Optional[Tuple[str, str]]:
    """`(onset, rest)`; `gi` is a digraph whose `i` is also the nucleus when nothing else follows it."""
    onset = next((o for o in ORTH_ONSETS if base.startswith(o)), "")
    rest = base[len(onset):]
    if onset == "gi":
        if not rest or rest[0] not in orth.VOWELS:
            rest = "i" + rest  # gì, gìn
        elif rest[0] == "ê" and len(rest) > 1:
            rest = "i" + rest  # giêng, giếng: the i belongs to iê (but the letter name giê is gi + ê)
    if not onset and base and base[0] not in orth.VOWELS:
        return None  # f, j, w, z or a stray consonant: not a Vietnamese syllable
    return onset, rest


@lru_cache(maxsize=65536)
def parse(base: str, lenient: bool = True) -> Optional[Parsed]:
    """Analyse a toneless, lower-case syllable, or None if it is not a Vietnamese syllable."""
    if not base or not base.isalpha():
        return None
    split = _split_onset(base)
    if split is None:
        return None
    onset, rest = split
    n = 0
    while n < len(rest) and rest[n] in orth.VOWELS:
        n += 1
    run, coda = rest[:n], rest[n:]
    if not run or coda not in ORTH_CODAS:
        return None
    entry, approx = _RIMES.get(run), False
    if entry is None and lenient:
        entry, approx = _LENIENT_RIMES.get(run), True
    if entry is None:
        return None
    glide, nucleus, offglide, codas = entry
    if onset == "qu" and glide:
        return None  # qu already carries the /w/
    if codas == "open" and coda or codas == "closed" and not coda:
        return None
    if offglide and coda:
        return None
    if onset in ("k", "gh", "ngh") and run[0] not in FRONT:
        return None
    if onset in ("c", "g", "ng") and run[0] in FRONT:
        return None
    if coda in ("ch", "nh"):
        key = run if run in _PALATAL_OK else ("e" if lenient and run == "e" else None)
        if key is None:
            return None
        if run in ("a", "oa"):
            nucleus = "ɛ"  # anh, ach, oanh
        elif key == "e":
            nucleus = "e"  # accent-free benh, ech are bệnh, ếch
    elif coda in ("c", "ng") and run in _VELAR_BAD:
        return None
    return Parsed(onset, glide, nucleus, offglide, coda, approx)


def is_syllable(word: str) -> bool:
    """Could this token be one Vietnamese syllable (accent-free spellings included)?"""
    base, tone = orth.split_tone(word)
    parsed = parse(base)
    if parsed is None:
        return False
    if tone != 1 and parsed.coda in STOP_CODAS and tone not in (3, 6):
        return False  # a syllable closed by p t c ch carries only sắc or nặng
    return True


def phonemize(word: str, dialect: Dialect = NORTH, *, glottal_onset: bool = False) -> Optional[List[str]]:
    """Phoneme tokens of one syllable (tone token last), or None if it does not parse."""
    base, tone = orth.split_tone(word)
    parsed = parse(base)
    if parsed is None:
        return None
    if tone == 1 and parsed.coda in STOP_CODAS:
        tone = 3  # a stop-final syllable cannot be level: an unmarked one is read as sắc
    out: List[str] = list(dialect.onsets[parsed.onset])
    if glottal_onset and not out and not parsed.glide:
        out.append("ʔ")
    if parsed.glide:
        out.append(parsed.glide)
    out.append(parsed.nucleus)
    if parsed.offglide:
        out.append(parsed.offglide)
    elif parsed.coda:
        out.append(dialect.codas[parsed.coda])
    out.append(dialect.tones[tone - 1])
    return out


@lru_cache(maxsize=4096)
def split_syllables(word: str) -> Optional[Tuple[str, ...]]:
    """Cut an accent-free run such as `thongbao` into syllables, or None.

    Fewest syllables first, then fewest vowel-initial syllables after the first (`ha|noi`, not `han|oi`), then longest first."""
    text = orth.strip_accents(word)
    n = len(text)
    best: List[Optional[Tuple[tuple, Tuple[int, ...]]]] = [None] * (n + 1)
    best[0] = ((0, 0, ()), ())
    for i in range(n):
        if best[i] is None:
            continue
        (count, vowel_initial, neg), lengths = best[i]
        for j in range(i + 1, min(n, i + 7) + 1):
            if not is_syllable(text[i:j]):
                continue
            inner_vowel = int(i > 0 and text[i] in orth.VOWELS)
            cost = (count + 1, vowel_initial + inner_vowel, neg + (i - j,))
            if best[j] is None or cost < best[j][0]:
                best[j] = (cost, lengths + (j - i,))
    if best[n] is None:
        return None
    out, pos = [], 0
    for length in best[n][1]:
        out.append(text[pos:pos + length])
        pos += length
    return tuple(out)
