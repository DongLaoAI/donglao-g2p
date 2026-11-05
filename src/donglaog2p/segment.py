"""Text -> typed segments (the "tagger" half of normalisation). Verbalisation is language specific and lives in `vi/` and `en/`.

Segments are produced left to right by one ordered alternation: the first pattern that matches at a position wins, so the order
below is the contract (a URL before an e-mail, a phone number before a date, a date before a plain number...). Characters that
no pattern reads are returned in `Tagged.dropped`: nothing disappears silently.

Explicit tags, handled before the scan:
    <en>..</en> <vi>..</vi>        force the language of the enclosed words
    <spell>..</spell>              read letter by letter
    <sub alias="..">..</sub>       read the alias instead of the text
    <phoneme ph="..">..</phoneme>  phoneme tokens given by hand, space separated
"""
from __future__ import annotations

import re
import unicodedata
from typing import Dict, List, NamedTuple, Optional, Tuple

from . import phoneset

LETTER = r"[^\W\d_]"
NOT_LETTER_AFTER = rf"(?!{LETTER})"
NUM = r"\d+(?:[.,]\d+)*"
CURRENCY_SYMBOLS = "$€£¥₫"
MAGNITUDE = r"(?:tỷ|tỉ|triệu|nghìn|ngàn|trillion|billion|million|thousand|bn|tr|[kKMB])"
CURRENCY_WORD = (
    r"(?:VNĐ|VND|vnđ|vnd|USD|usd|EUR|eur|đồng|đô la|đô|dollars?|euros?|đ|₫|[$€£¥])"
)

# (kind, pattern, first-character classes); the order is the priority. Classes: L letter, D decimal digit, O anything else,
# "@" for the abbreviation table (derived from its keys). The scanner for a position only tries the patterns whose class matches.
_PATTERNS: List[Tuple[str, str, str]] = [
    ("url", r"(?:https?://|www\.)[^\s<>\"]+", "L"),
    ("email", r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+", "LDO"),
    ("phone", r"(?:\+|(?<!\d)00)84[\s.-]?\(?\d{1,3}\)?(?:[\s.-]?\d{3,4}){2}(?!\d)", "OD"),
    ("phone", r"(?<![\w.,/])0\d{2,3}[\s.-]?\d{3,4}[\s.-]?\d{3,4}(?![\w])", "D"),
    ("phone", r"\(0\d{1,3}\)\s?\d{3,4}[\s.-]?\d{3,4}", "O"),
    ("phone", r"(?<![\w.,/])1[89]00[\s.-]?\d{4,6}(?![\w])", "D"),
    ("phone", r"\(\d{3}\)\s?\d{3}[-.\s]\d{4}", "O"),
    ("phone", r"(?<![\w.,/])\d{3}[-.]\d{3}[-.]\d{4}(?![\w])", "D"),
    ("ip", r"(?<![\d.])\d{1,3}(?:\.\d{1,3}){3}(?![\d.]?\d)", "D"),
    ("date", r"(?<![\d/.-])\d{4}-\d{2}-\d{2}(?![\d/-]|\.\d)", "D"),
    ("date", r"(?<![\d/.-])\d{1,2}[/.-]\d{1,2}[/.-]\d{2,4}(?![\d/-]|\.\d)", "D"),
    ("monthyear", r"(?<![\d/.-])(?:0?[1-9]|1[0-2])/\d{4}(?![\d/-]|\.\d)", "D"),
    ("time", rf"(?<![\d:])\d{{1,2}}:\d{{2}}(?::\d{{2}})?(?:\s?(?:[AaPp]\.[Mm]\.|[AaPp][Mm]){NOT_LETTER_AFTER})?(?![\d:])", "D"),
    ("time", rf"(?<![\w.,])\d{{1,2}}h(?:\d{{2}})?{NOT_LETTER_AFTER}", "D"),
    ("money", rf"[{CURRENCY_SYMBOLS}]\s?{NUM}(?:\s?{MAGNITUDE}{NOT_LETTER_AFTER})?", "O"),
    ("money", rf"{NUM}\s?(?:{MAGNITUDE}\s?)?{CURRENCY_WORD}{NOT_LETTER_AFTER}", "D"),
    ("magnitude", rf"(?<![\w.,]){NUM}\s?(?:k|K|tr){NOT_LETTER_AFTER}", "D"),
    ("percent", rf"{NUM}\s?%", "D"),
    ("measure", "@MEASURE@", "D"),
    ("ordinal", rf"(?<![\w.,])\d+(?:st|nd|rd|th){NOT_LETTER_AFTER}", "D"),
    ("code", rf"(?<![\w.])(?=[^\W\d_]*\d)(?=\d*{LETTER})[^\W_]+(?![\w])", "LD"),
    ("dotted", r"(?<![\w.])\d+(?:\.\d+){2,}(?![\w.]?\d)", "D"),
    ("range", rf"(?<![\w.,]){NUM}\s?[–—-]\s?{NUM}(?![\w.,]?\d)", "D"),
    ("slash", r"(?<![\w./])\d{1,4}/\d{1,4}(?![\w./]?\d)", "D"),
    ("number", rf"(?:(?<![\w)\]])[-−](?=\d))?{NUM}", "DO"),
    ("addr", r"(?<!\w)[QPĐ]\.\s?(?=\d)", "L"),
    ("abbrev", "@ABBREV@", "@"),
    ("word", rf"{LETTER}+(?:['’]{LETTER}+)*", "L"),
    ("punct", r"[.,!?;:…]+|[–—-]|[\"'“”‘’«»()\[\]{}_]", "O"),
    ("symbol", r"[+=×÷*/&@#~^<>%°|\\]", "O"),
]

_TAG = re.compile(
    r"<(?P<name>en|vi|spell|sub|phoneme)(?P<attrs>(?:\s+\w+=\"[^\"]*\")*)\s*>(?P<inner>.*?)</(?P=name)\s*>",
    re.IGNORECASE | re.DOTALL,
)
_ATTR = re.compile(r"(\w+)=\"([^\"]*)\"")


class Segment(NamedTuple):
    kind: str
    text: str
    start: int
    end: int
    lang: Optional[str] = None  # forced by an explicit tag
    data: Optional[Dict[str, object]] = None  # {"phones": (...)} for kind "phones"


class Tagged(NamedTuple):
    segments: Tuple[Segment, ...]
    dropped: Tuple[str, ...]


_SKIP = re.compile(r"[\s\u00ad\u200b-\u200f\u2028-\u202f\u2060-\u2064\ufeff]+")  # whitespace and invisible format characters


_INVISIBLE = frozenset(chr(i) for i in [0xAD, *range(0x200B, 0x2010), *range(0x2028, 0x2030), *range(0x2060, 0x2065), 0xFEFF])


def _char_class(c: str) -> str:
    """The class of a first character, as the regex engine means digit and word character: D digit, L letter, O other."""
    if c.isdecimal():
        return "D"
    return "L" if c.isalnum() else "O"


class Tagger:
    """Builds the scanners once. `units` are the measurement units to recognise, `abbreviations` the multi-character
    abbreviations (some end in a full stop) that must be matched as a whole.

    There is one scanner per first-character class (letter, digit, other): each is the same ordered alternation restricted to
    the patterns that can start with such a character, so a plain word is not tried against the phone and date patterns."""

    def __init__(self, units: List[str], abbreviations: List[str]) -> None:
        multi = sorted((u for u in units if len(u) > 1), key=len, reverse=True)
        lower = [u for u in units if len(u) == 1 and u.islower()]
        upper = [u for u in units if len(u) == 1 and not u.islower()]
        parts = []
        if multi:
            parts.append(rf"\s?(?:{'|'.join(re.escape(u) for u in multi)})")
        if lower:  # "3,5 m", but case matters: "4G" is not 4 grams
            parts.append(rf"\s?(?-i:{'|'.join(re.escape(u) for u in lower)})")
        if upper:  # "220V": no space, or "3 A" would swallow a letter
            parts.append(rf"(?-i:{'|'.join(re.escape(u) for u in upper)})")
        measure = rf"(?<![\w.,]){NUM}(?:{'|'.join(parts)}){NOT_LETTER_AFTER}" if parts else r"(?!)"
        abbrev_keys = sorted(abbreviations, key=len, reverse=True)
        abbrev = rf"(?<!\w)(?:{'|'.join(re.escape(a) for a in abbrev_keys)})(?!\w)" if abbrev_keys else r"(?!)"
        abbrev_classes = "".join(sorted({_char_class(k[0]) for k in abbreviations if k})) or "L"
        by_class: Dict[str, List[str]] = {"L": [], "D": [], "O": []}
        self._kinds: Dict[str, str] = {}
        for i, (kind, pattern, starts) in enumerate(_PATTERNS):
            pattern = {"@MEASURE@": measure, "@ABBREV@": abbrev}.get(pattern, pattern)
            name = f"{kind}{i}"
            self._kinds[name] = kind
            for cls in (abbrev_classes if starts == "@" else starts):
                by_class[cls].append(f"(?P<{name}>{pattern})")
        self._scan = {cls: re.compile("|".join(pieces), re.IGNORECASE) for cls, pieces in by_class.items()}
        self._abbrev_keys = frozenset(abbreviations)

    def tag(self, text: str, default_lang: Optional[str] = None) -> Tagged:
        segments: List[Segment] = []
        dropped: List[str] = []
        self._tag_range(text, 0, len(text), default_lang, segments, dropped)
        return Tagged(tuple(segments), tuple(dict.fromkeys(dropped)))

    def _tag_range(self, text: str, start: int, end: int, lang: Optional[str], out: List[Segment], dropped: List[str]) -> None:
        pos = start
        for m in _TAG.finditer(text, start, end):
            self._scan_plain(text, pos, m.start(), lang, out, dropped)
            self._tag_explicit(text, m, lang, out, dropped)
            pos = m.end()
        self._scan_plain(text, pos, end, lang, out, dropped)

    def _tag_explicit(self, text: str, m: re.Match, lang: Optional[str], out: List[Segment], dropped: List[str]) -> None:
        name = m.group("name").lower()
        attrs = dict(_ATTR.findall(m.group("attrs") or ""))
        inner_start, inner_end = m.start("inner"), m.end("inner")
        if name in ("en", "vi"):
            self._tag_range(text, inner_start, inner_end, name, out, dropped)
        elif name == "spell":
            out.append(Segment("spell", m.group("inner"), m.start(), m.end(), lang))
        elif name == "sub":
            alias = attrs.get("alias", m.group("inner"))
            inner: List[Segment] = []
            self._tag_range(alias, 0, len(alias), lang, inner, dropped)
            out.extend(Segment(s.kind, s.text, m.start(), m.end(), s.lang, s.data) for s in inner)
        else:
            tokens = tuple(attrs.get("ph", "").split())
            bad = phoneset.check(tokens)
            if bad or not tokens:
                raise ValueError(f"<phoneme> needs ph tokens from the phoneme vocabulary, got {attrs.get('ph')!r} ({bad})")
            out.append(Segment("phones", m.group("inner"), m.start(), m.end(), lang, {"phones": tokens}))

    def _scan_plain(self, text: str, start: int, end: int, lang: Optional[str], out: List[Segment], dropped: List[str]) -> None:
        pos = start
        scans, kinds, abbrev_keys, skip = self._scan, self._kinds, self._abbrev_keys, _SKIP.match
        while pos < end:
            c = text[pos]
            if c == " ":
                pos += 1
                continue
            if c in _INVISIBLE or c.isspace():
                pos = skip(text, pos, end).end()
                continue
            m = scans["D" if c.isdecimal() else "L" if c.isalnum() else "O"].match(text, pos, end)
            if m is None:
                if unicodedata.category(c) != "Cf":  # any other invisible format character is not text either
                    dropped.append(c)
                pos += 1
                continue
            kind = kinds[m.lastgroup]
            token = m.group(0)
            if kind == "url":
                token = token.rstrip(".,;:!?)]}\"'")
            span_end = pos + len(token)
            if kind == "word":
                if token in abbrev_keys:
                    kind = "abbrev"
                elif not token.isalpha():
                    # \w also matches numeric symbols such as ² and ❷: they are not letters, report them and read the rest
                    letters = "".join(ch for ch in token if ch.isalpha() or ch in "'’")
                    if letters != token:
                        dropped.extend(ch for ch in token if not (ch.isalpha() or ch in "'’"))
                        token = letters
                        if not token:
                            pos = span_end
                            continue
                    kind = _word_kind(token)
                else:
                    kind = "acronym" if token.isupper() and len(token) >= 2 and token.isascii() else "word"
            out.append(Segment(kind, token, pos, span_end, lang))
            pos = span_end


def _word_kind(token: str) -> str:
    """`acronym` for a run of capitals ("OTP"); lower-case acronyms are recognised later, against the acronym table."""
    if token.isupper() and token.isascii() and sum(c.isalpha() for c in token) >= 2:
        return "acronym"
    return "word"
