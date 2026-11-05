"""English verbalisation: a typed segment -> the words an English speaker would say.

Numbers read the English way (`,` groups thousands, `.` is the decimal mark, "point"); `m/d/y` dates; years in pairs.
"""
from __future__ import annotations

import re
from typing import Dict, List, Tuple

from .. import numfmt
from ..segment import Segment
from ..tables import Tables
from ..words import Context, Word
from . import numbers as nw

_MONTHS = (
    "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
)
_CURRENCY: Dict[str, Tuple[str, str]] = {  # lower-cased token -> (singular, plural)
    "$": ("dollar", "dollars"), "usd": ("dollar", "dollars"), "dollar": ("dollar", "dollars"), "dollars": ("dollar", "dollars"),
    "€": ("euro", "euros"), "eur": ("euro", "euros"), "euro": ("euro", "euros"), "euros": ("euro", "euros"),
    "£": ("pound", "pounds"), "¥": ("yen", "yen"), "₫": ("dong", "dong"), "đ": ("dong", "dong"), "vnđ": ("dong", "dong"),
    "vnd": ("dong", "dong"), "đồng": ("dong", "dong"),
}
_MINOR = {"dollar": ("cent", "cents"), "euro": ("cent", "cents"), "pound": ("penny", "pence")}
_MAGNITUDE = {
    "k": "thousand", "thousand": "thousand", "m": "million", "million": "million", "tr": "million", "triệu": "million",
    "b": "billion", "bn": "billion", "billion": "billion", "tỷ": "billion", "tỉ": "billion", "trillion": "trillion",
    "nghìn": "thousand", "ngàn": "thousand",
}
_SYMBOLS = {
    "+": "plus", "=": "equals", "×": "times", "*": "times", "÷": "divided by", "/": "slash", "&": "and", "@": "at",
    "#": "number", "~": "about", "^": "caret", "<": "less than", ">": "greater than", "%": "percent", "°": "degrees",
}
_URL_NAMES = {".": "dot", "/": "slash", "-": "dash", "_": "underscore", "@": "at", "=": "equals", "&": "and"}
_NUM = re.compile(r"\d+(?:[.,]\d+)*")
_DATE_PREV = {"on", "from", "until", "by", "since", "before", "after", "dated", "date"}


def words(text: str, lang: str = "en") -> List[Word]:
    return [Word(w, lang) for w in text.split()]


class EnVerbalizer:
    def __init__(self, tables: Tables) -> None:
        self.abbreviations: Dict[str, str] = {k: v[0] for k, v in tables.mapping("en/abbreviations.tsv").items()}
        self.units: Dict[str, Tuple[str, str]] = {
            k: (v[0], v[1] if len(v) > 1 else v[0]) for k, v in tables.mapping("en/units.tsv").items()
        }
        self.unit_names: List[str] = [row[0] for row in tables.rows("en/units.tsv") if len(row) >= 2]

    def verbalize(self, seg: Segment, ctx: Context) -> List[Word]:
        handler = getattr(self, f"_{seg.kind}", None)
        return handler(seg.text, ctx) if handler else []

    # -- numbers -------------------------------------------------------------------------------------------------------
    def number_words(self, text: str) -> Tuple[str, bool]:
        """`(words, is_one)`; `is_one` tells the caller whether a unit after it is singular."""
        n = numfmt.parse_number(text, "en")
        sign = "minus " if n.negative else ""
        if not n.frac and not n.grouped and (len(n.integer) > 1 and n.integer[0] == "0" or len(n.integer) >= 10):
            return sign + nw.digits(n.integer), False
        if len(n.integer) > 18:
            return sign + nw.digits(n.integer), False
        if n.frac:
            return f"{sign}{nw.cardinal(int(n.integer or '0'))} point {nw.digits(n.frac)}", False
        value = int(n.integer or "0")
        return sign + nw.cardinal(value), value == 1 and not n.negative

    def _number(self, text: str, ctx: Context) -> List[Word]:
        n = numfmt.parse_number(text, "en")
        if (ctx.prev in ("in", "since", "year", "of", "by", "until", "from") and not n.frac and not n.grouped
                and len(n.integer) == 4 and 1000 <= int(n.integer) <= 2100 and not n.negative):
            return words(nw.year(int(n.integer)))
        return words(self.number_words(text)[0])

    def _percent(self, text: str, ctx: Context) -> List[Word]:
        return words(f"{self.number_words(_NUM.search(text).group(0))[0]} percent")

    def _magnitude(self, text: str, ctx: Context) -> List[Word]:
        number = _NUM.search(text).group(0)
        suffix = text[len(number):].strip().lower()
        return words(f"{self.number_words(number)[0]} {_MAGNITUDE[suffix]}")

    def _range(self, text: str, ctx: Context) -> List[Word]:
        low, high = _NUM.findall(text)
        return words(f"{self.number_words(low)[0]} to {self.number_words(high)[0]}")

    def _ordinal(self, text: str, ctx: Context) -> List[Word]:
        return words(nw.ordinal(int(re.match(r"\d+", text).group(0))))

    def _dotted(self, text: str, ctx: Context) -> List[Word]:
        if numfmt.looks_grouped(text):
            return self._number(text, ctx)
        spoken = [nw.digits(p) if p.startswith("0") and len(p) > 1 or len(p) > 3 else nw.cardinal(int(p)) for p in text.split(".")]
        return words(" dot ".join(spoken))

    def _ip(self, text: str, ctx: Context) -> List[Word]:
        return words(" dot ".join(nw.digits(octet) for octet in text.split(".")))

    def _slash(self, text: str, ctx: Context) -> List[Word]:
        top, bottom = (int(x) for x in text.split("/"))
        if ctx.prev in _DATE_PREV and 1 <= top <= 12 and 1 <= bottom <= 31:
            return words(f"{_MONTHS[top - 1]} {nw.ordinal(bottom)}")
        if bottom == 0:
            return words(f"{nw.cardinal(top)} slash zero")
        return words(nw.fraction(top, bottom))

    def _measure(self, text: str, ctx: Context) -> List[Word]:
        number = _NUM.match(text).group(0)
        unit = text[len(number):].strip()
        spoken, is_one = self.number_words(number)
        singular, plural = self.units.get(unit.lower()) or self.units.get(unit) or (unit, unit)
        return words(f"{spoken} {singular if is_one else plural}")

    def _money(self, text: str, ctx: Context) -> List[Word]:
        amount = _NUM.search(text)
        rest = (text[:amount.start()] + " " + text[amount.end():]).lower()
        currency = magnitude = ""
        for token in re.findall(r"[^\W\d_]+|[$€£¥₫]", rest):
            if token in _CURRENCY and not currency:
                currency = token
            elif token in _MAGNITUDE and not magnitude:
                magnitude = _MAGNITUDE[token]
        singular, plural = _CURRENCY.get(currency, ("dollar", "dollars"))
        n = numfmt.parse_number(amount.group(0), "en")
        if magnitude:
            return words(f"{self.number_words(amount.group(0))[0]} {magnitude} {plural}")
        if n.frac and singular in _MINOR and len(n.frac) <= 2 and int(n.frac) > 0:
            major = int(n.integer or "0")
            minor = int((n.frac + "0")[:2])
            minor_singular, minor_plural = _MINOR[singular]
            head = f"{nw.cardinal(major)} {singular if major == 1 else plural}"
            return words(f"{head} {nw.cardinal(minor)} {minor_singular if minor == 1 else minor_plural}")
        spoken, is_one = self.number_words(amount.group(0))
        return words(f"{spoken} {singular if is_one else plural}")

    # -- dates and times -----------------------------------------------------------------------------------------------
    def _date(self, text: str, ctx: Context) -> List[Word]:
        parts = re.split(r"[/.-]", text)
        if len(parts[0]) == 4:
            year, month, day = (int(p) for p in parts)
        else:
            first, second, year = (int(p) for p in parts)
            month, day = (second, first) if first > 12 and second <= 12 else (first, second)
        if not (1 <= month <= 12 and 1 <= day <= 31):
            return self._dotted(text.replace("/", ".").replace("-", "."), ctx)
        return words(f"{_MONTHS[month - 1]} {nw.ordinal(day)} {nw.year(year)}")

    def _monthyear(self, text: str, ctx: Context) -> List[Word]:
        month, year = (int(p) for p in text.split("/"))
        return words(f"{_MONTHS[month - 1]} {nw.year(year)}")

    def _time(self, text: str, ctx: Context) -> List[Word]:
        match = re.match(r"(\d{1,2})(?:h|:)(\d{2})?(?::(\d{2}))?\s?([AaPp])?", text, re.IGNORECASE)
        hour, minute, second = int(match.group(1)), match.group(2), match.group(3)
        meridiem = (match.group(4) or "").lower()
        if hour > 24 or (minute and int(minute) > 59) or (second and int(second) > 59):
            return words(" colon ".join(nw.cardinal(int(p)) for p in re.findall(r"\d+", text)))
        out = [nw.cardinal(hour)]
        if minute is None or int(minute) == 0:
            if not meridiem and minute is not None:
                out.append("o'clock")
        else:
            value = int(minute)
            out.append(f"oh {nw.cardinal(value)}" if value < 10 else nw.cardinal(value))
        if second and int(second) > 0:
            out.append(f"and {nw.cardinal(int(second))} seconds")
        spoken = words(" ".join(out))
        if meridiem:
            spoken.append(Word(f"{meridiem}m", "en", "spell"))
        return spoken

    # -- identifiers ---------------------------------------------------------------------------------------------------
    def _phone(self, text: str, ctx: Context) -> List[Word]:
        return words(("plus " if text.lstrip().startswith("+") else "") + nw.digits(text))

    def _code(self, text: str, ctx: Context) -> List[Word]:
        out: List[Word] = []
        for run in re.findall(r"[^\W\d_]+|\d+", text):
            if run.isdecimal():
                out.extend(words(nw.digits(run) if len(run) > 4 or run.startswith("0") and len(run) > 1 else nw.cardinal(int(run))))
            elif len(run) == 1 or run.isupper():
                out.append(Word(run, "en", "spell"))
            else:
                out.append(Word(run, "en"))
        return out

    def _piece(self, piece: str, ctx: Context) -> List[Word]:
        if piece.isdecimal():
            return words(nw.digits(piece) if len(piece) > 4 or piece.startswith("0") and len(piece) > 1 else nw.cardinal(int(piece)))
        if len(piece) >= 3 and ctx.known_en(piece.lower()):
            return [Word(piece, "en")]
        return [Word(piece, "en", "spell")]

    def _address_like(self, text: str, ctx: Context) -> List[Word]:
        out: List[Word] = []
        for piece in re.findall(r"[^\W_]+|[./\-_@=&]", text):
            out.extend(words(_URL_NAMES[piece]) if piece in _URL_NAMES else self._piece(piece, ctx))
        return out

    def _email(self, text: str, ctx: Context) -> List[Word]:
        return self._address_like(text, ctx)

    def _url(self, text: str, ctx: Context) -> List[Word]:
        text = re.sub(r"^https?://", "", text)
        text = re.sub(r"[?#].*$", "", text)
        out: List[Word] = []
        if text.lower().startswith("www."):
            out.append(Word("www", "en", "spell"))
            text = text[3:]
        return out + self._address_like(text.rstrip("/"), ctx)

    def _spell(self, text: str, ctx: Context) -> List[Word]:
        return [Word(text, "en", "spell")]

    def _symbol(self, text: str, ctx: Context) -> List[Word]:
        name = _SYMBOLS.get(text)
        return words(name) if name else []
