"""Words with more than one pronunciation, chosen from the neighbouring words.

CMUdict lists the variants of such a word as `word`, `word(2)`... and its order is not by frequency, so `choose` picks the variant
index from simple cues: the previous and next word (only when they are English), whether the word opens the sentence and
whether it is capitalised mid-sentence. It is a rule table, not a tagger: each entry says which cues select which sense, and
what to read when no cue fires. Variant indexes are 0-based positions in CMUdict's list for the word.

    choose("live", prev="i", ...)      -> 1   (L IH1 V, the verb)
    choose("live", prev="a", nxt="show") -> 0 (L AY1 V, the adjective)
"""
from __future__ import annotations

from typing import Callable, Dict, FrozenSet, Optional, Tuple

_VERB_PREV: FrozenSet[str] = frozenset(
    "to will would can could should must may might shall i you we they don't doesn't didn't won't can't cannot please "
    "let's not never always also then".split()
)
_NOUN_PREV: FrozenSet[str] = frozenset(
    "the a an this that these those my your his her its our their no any some each every another one new good great first "
    "last next public private major main final key big small long short real own same such of".split()
)
_BE: FrozenSet[str] = frozenset("am is are was were be been being feel feels felt seem seems seemed very so quite really pretty".split())

# word -> (noun/first-sense index, verb/second-sense index, default sense, sense when the word opens the sentence)
_NOUN_VERB: Dict[str, Tuple[int, int, str, str]] = {
    "record": (1, 0, "noun", "verb"), "records": (1, 0, "noun", "verb"), "present": (0, 1, "noun", "verb"),
    "object": (0, 1, "noun", "verb"), "objects": (0, 1, "noun", "verb"), "project": (0, 1, "noun", "verb"),
    "projects": (0, 1, "noun", "verb"), "contract": (0, 1, "noun", "verb"), "permit": (1, 0, "noun", "verb"),
    "subject": (1, 0, "noun", "verb"), "produce": (1, 0, "verb", "verb"), "refuse": (1, 0, "verb", "verb"),
    "desert": (0, 1, "noun", "verb"), "abuse": (0, 1, "noun", "verb"), "excuse": (0, 1, "noun", "verb"),
    "use": (0, 1, "verb", "verb"), "estimate": (0, 1, "noun", "verb"), "moderate": (0, 1, "noun", "verb"),
    "separate": (2, 0, "noun", "verb"), "wind": (1, 0, "noun", "verb"),
}

# Noun/verb (and adjective/verb) pairs whose variants were found in CMUdict by stress position: the variant with the primary
# stress on the first syllable (or, for -ate words, ending in a schwa) is the noun or adjective, the other the verb. The default
# sense when no cue fires is a judgement per word, "verb" where the verb is the usual use (convert, reject, update...); at the
# start of a sentence it is the verb (an imperative). Words whose US noun and verb readings do not differ by stress (address,
# impact, recall...) are deliberately not listed.
_NOUN_VERB.update({
    "conduct": (0, 1, "noun", "verb"),
    "conflict": (0, 1, "noun", "verb"),
    "convert": (0, 1, "verb", "verb"),
    "convict": (0, 1, "noun", "verb"),
    "decrease": (1, 0, "noun", "verb"),
    "import": (1, 0, "noun", "verb"),
    "increase": (1, 0, "noun", "verb"),
    "insult": (1, 0, "noun", "verb"),
    "protest": (0, 1, "noun", "verb"),
    "rebel": (0, 1, "noun", "verb"),
    "reject": (1, 0, "verb", "verb"),
    "survey": (1, 0, "noun", "verb"),
    "suspect": (1, 0, "noun", "verb"),
    "transfer": (1, 0, "verb", "verb"),
    "transport": (1, 0, "verb", "verb"),
    "contrast": (0, 1, "noun", "verb"),
    "contest": (0, 1, "noun", "verb"),
    "discount": (1, 0, "noun", "verb"),
    "escort": (1, 0, "noun", "verb"),
    "extract": (0, 1, "verb", "verb"),
    "perfect": (1, 0, "noun", "verb"),
    "torment": (0, 1, "noun", "verb"),
    "attribute": (0, 1, "noun", "verb"),
    "combine": (0, 1, "verb", "verb"),
    "compound": (0, 1, "noun", "verb"),
    "console": (0, 1, "noun", "verb"),
    "pervert": (0, 1, "noun", "verb"),
    "upgrade": (1, 0, "verb", "verb"),
    "update": (1, 0, "verb", "verb"),
    "graduate": (0, 1, "noun", "verb"),
    "advocate": (0, 1, "noun", "verb"),
    "appropriate": (0, 1, "noun", "verb"),
    "deliberate": (0, 1, "noun", "verb"),
    "duplicate": (0, 1, "noun", "verb"),
    "elaborate": (0, 1, "noun", "verb"),
    "delegate": (1, 0, "noun", "verb"),
    "approximate": (0, 1, "noun", "verb"),
    "associate": (0, 1, "noun", "verb"),
    "coordinate": (0, 1, "noun", "verb"),
    "subordinate": (1, 0, "noun", "verb"),
    "aggregate": (0, 2, "noun", "verb"),
    "alternate": (0, 1, "noun", "verb"),
    "intimate": (0, 1, "noun", "verb"),
    "articulate": (1, 0, "noun", "verb"),
    "animate": (0, 1, "noun", "verb"),
})

_LIVE_ADJ_NEXT = frozenset(
    "music show shows stream streaming broadcast performance concert event audience video chat tv television radio band album "
    "action wire bait cell animals demo coverage feed session podcast recording ammunition round rounds".split()
)
_LIVE_ADJ_PREV = frozenset("a an the is are was were be being going go goes went stay stays".split())
_CLOSE_VERB_NEXT = frozenset("the a an it this that your my his her our their down up out off".split())
_PAST_PREV = frozenset("have has had was were been being i've you've we've they've already just previously recently".split())
_PAST_NEXT = frozenset("yesterday ago earlier".split())
_PRESENT_PREV = frozenset("to will would can could should must may might please don't".split())
_LEAD_METAL_NEXT = frozenset(
    "pipe pipes paint poisoning acid shot weights weight based free exposure levels level bullets glass crystal battery "
    "batteries sheet solder".split()
)
_WOUND_WIND_NEXT = frozenset("up around through down back its their his her along across tightly itself".split())
_TEAR_NOUN_PREV = frozenset("a the my your his her one every each single".split())
_TEAR_VERB_NEXT = frozenset("down up apart off out into through open".split())
_BASS_FISH_NEXT = frozenset("fishing fish lake river caught rod".split())
_BASS_FISH_PREV = frozenset("sea striped largemouth smallmouth".split())
_BOW_RIBBON_NEXT = frozenset("tie and string legged hunting".split())
_BOW_RIBBON_PREV = frozenset("long cross rain violin hair".split())
_MINUTE_TINY_NEXT = frozenset("detail details differences difference amount amounts changes particles adjustments".split())
_POLISH_NEXT = frozenset("people language government president army nationals citizens border city cuisine sausage vodka".split())
_RESUME_CV_PREV = frozenset("a my your his her the our their send submit update attach write upload".split())
_LIFE_VERB_PREV = frozenset("he she it who that which this one everyone someone nobody".split())

Cues = Tuple[Optional[str], Optional[str], bool, bool]  # (prev, next, first, capitalised)


def _noun_or_verb(entry: Tuple[int, int, str, str], prev: Optional[str], first: bool) -> int:
    noun, verb, default, opening = entry
    if prev in _VERB_PREV:
        return verb
    if prev in _NOUN_PREV:
        return noun
    sense = opening if first else default
    return noun if sense == "noun" else verb


def _live(prev, nxt, first, cap) -> int:
    if prev in _VERB_PREV:
        return 1
    return 0 if prev in _LIVE_ADJ_PREV or nxt in _LIVE_ADJ_NEXT else 1


def _lives(prev, nxt, first, cap) -> int:
    return 0 if prev in _LIFE_VERB_PREV else 1


def _close(prev, nxt, first, cap) -> int:
    return 1 if prev in _VERB_PREV or nxt in _CLOSE_VERB_NEXT else 0


def _read(prev, nxt, first, cap) -> int:
    if prev in _PAST_PREV or nxt in _PAST_NEXT:
        return 0
    return 1


def _lead(prev, nxt, first, cap) -> int:
    return 0 if nxt in _LEAD_METAL_NEXT else 1


def _wound(prev, nxt, first, cap) -> int:
    return 0 if nxt in _WOUND_WIND_NEXT else 1


def _tear(prev, nxt, first, cap) -> int:
    return 1 if prev in _TEAR_NOUN_PREV and nxt not in _TEAR_VERB_NEXT else 0


def _bass(prev, nxt, first, cap) -> int:
    return 0 if nxt in _BASS_FISH_NEXT or prev in _BASS_FISH_PREV else 1


def _bow(prev, nxt, first, cap) -> int:
    return 1 if nxt in _BOW_RIBBON_NEXT or prev in _BOW_RIBBON_PREV else 0


def _sow(prev, nxt, first, cap) -> int:
    return 1


def _minute(prev, nxt, first, cap) -> int:
    return 1 if nxt in _MINUTE_TINY_NEXT else 0


def _polish(prev, nxt, first, cap) -> int:
    return 1 if (cap and not first) or nxt in _POLISH_NEXT else 0


def _resume(prev, nxt, first, cap) -> int:
    return 2 if prev in _RESUME_CV_PREV else 0


def _invalid(prev, nxt, first, cap) -> int:
    return 2


def _content(prev, nxt, first, cap) -> int:
    return 1 if prev in _BE else 0


_SPECIAL: Dict[str, Callable[..., int]] = {
    "live": _live, "lives": _lives, "close": _close, "read": _read, "lead": _lead, "wound": _wound, "tear": _tear,
    "bass": _bass, "bow": _bow, "sow": _sow, "minute": _minute, "polish": _polish, "resume": _resume, "invalid": _invalid,
    "content": _content, "contents": _content,
}


def is_heteronym(word: str) -> bool:
    return word in _NOUN_VERB or word in _SPECIAL


def choose(word: str, prev: Optional[str], nxt: Optional[str], first: bool, capitalised: bool) -> Optional[int]:
    """The 0-based variant to read, or None when `word` is not in the table."""
    if word in _SPECIAL:
        return _SPECIAL[word](prev, nxt, first, capitalised)
    entry = _NOUN_VERB.get(word)
    if entry is None:
        return None
    return _noun_or_verb(entry, prev, first)
