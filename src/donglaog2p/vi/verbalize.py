"""Vietnamese verbalisation: a typed segment -> the words a Vietnamese speaker would say.

Every method takes the segment and a `Context` and returns `Word`s. Numbers read the Vietnamese way (`.` groups thousands,
`,` is the decimal mark, "phẩy"); dates are day-month-year; "tháng 4" is "tháng tư".
"""
from __future__ import annotations

import re
from typing import Dict, List, Optional, Sequence, Tuple

from .. import numfmt
from ..segment import Segment
from ..tables import Tables
from ..words import Context, Word
from . import numbers as nw
from .syllable import split_syllables

_CURRENCY = {
    "$": "đô la", "usd": "đô la mỹ", "đô la": "đô la", "đô": "đô la", "dollar": "đô la", "dollars": "đô la",
    "€": "ơ rô", "eur": "ơ rô", "euro": "ơ rô", "euros": "ơ rô", "£": "bảng anh", "¥": "yên",
    "₫": "đồng", "đ": "đồng", "vnđ": "đồng", "vnd": "đồng", "đồng": "đồng",
}
_MAGNITUDE = {
    "k": "nghìn", "nghìn": "nghìn", "ngàn": "nghìn", "thousand": "nghìn", "tr": "triệu", "triệu": "triệu", "m": "triệu",
    "million": "triệu", "tỷ": "tỷ", "tỉ": "tỷ", "b": "tỷ", "bn": "tỷ", "billion": "tỷ", "trillion": "nghìn tỷ",
}
_SYMBOLS = {
    "+": "cộng", "=": "bằng", "×": "nhân", "*": "nhân", "÷": "chia", "/": "trên", "&": "và", "@": "a còng", "#": "thăng",
    "~": "khoảng", "^": "mũ", "<": "nhỏ hơn", ">": "lớn hơn", "%": "phần trăm", "°": "độ",
}
_URL_NAMES = {".": "chấm", "/": "gạch chéo", "-": "gạch ngang", "_": "gạch dưới", "@": "a còng", "=": "bằng", "&": "và"}
_ADDRESS = {"q": "quận", "p": "phường", "đ": "đường"}
_NUM = re.compile(r"\d+(?:[.,]\d+)*")


def words(text: str, lang: str = "vi") -> List[Word]:
    return [Word(w, lang) for w in text.split()]


class ViVerbalizer:
    def __init__(self, tables: Tables, style: nw.NumberStyle = nw.NORTH) -> None:
        self.style = style
        self.abbreviations: Dict[str, str] = {k: v[0] for k, v in tables.mapping("vi/abbreviations.tsv").items()}
        self.units: Dict[str, str] = {k: v[0] for k, v in tables.mapping("vi/units.tsv").items()}
        self.unit_names: List[str] = [row[0] for row in tables.rows("vi/units.tsv") if len(row) >= 2]
        self.letters: Dict[str, str] = {k: v[0] for k, v in tables.mapping("vi/letters.tsv").items()}

    # -- entry point ---------------------------------------------------------------------------------------------------
    def verbalize(self, seg: Segment, ctx: Context) -> List[Word]:
        handler = getattr(self, f"_{seg.kind}", None)
        if handler is None:
            return []
        return handler(seg.text, ctx)

    # -- numbers -------------------------------------------------------------------------------------------------------
    def number_words(self, text: str, ctx: Optional[Context] = None) -> str:
        """A written number as Vietnamese words, with the cue words in `ctx.prev` ("thứ", "tháng") taken into account."""
        n = numfmt.parse_number(text, "vi")
        sign = "âm " if n.negative else ""
        if not n.frac and not n.grouped and (len(n.integer) > 1 and n.integer[0] == "0" or len(n.integer) >= 10):
            return sign + nw.digits(n.integer)  # an identifier, not a quantity
        if len(n.integer) > 18:
            return sign + nw.digits(n.integer)
        prev = ctx.prev if ctx else None
        if not n.frac:
            value = int(n.integer or "0")
            if prev == "thứ":
                return sign + nw.ordinal(value, self.style)
            if prev == "tháng" and 1 <= value <= 12:
                return self._month(value)
            return sign + nw.cardinal(value, self.style)
        mark = "phẩy" if n.mark == "," else "chấm"
        return sign + nw.decimal(n.integer, n.frac, mark, self.style)

    def _month(self, month: int) -> str:
        return {1: "một", 4: "tư"}.get(month) or nw.cardinal(month, self.style)

    def _number(self, text: str, ctx: Context) -> List[Word]:
        return words(self.number_words(text, ctx))

    def _percent(self, text: str, ctx: Context) -> List[Word]:
        return words(f"{self.number_words(_NUM.search(text).group(0))} phần trăm")

    def _magnitude(self, text: str, ctx: Context) -> List[Word]:
        number = _NUM.search(text).group(0)
        suffix = text[len(number):].strip().lower()
        return words(f"{self.number_words(number)} {_MAGNITUDE[suffix]}")

    def _range(self, text: str, ctx: Context) -> List[Word]:
        low, high = _NUM.findall(text)
        return words(f"{self.number_words(low)} đến {self.number_words(high)}")

    def _ordinal(self, text: str, ctx: Context) -> List[Word]:
        value = int(re.match(r"\d+", text).group(0))
        return words(f"thứ {nw.ordinal(value, self.style)}")

    def _dotted(self, text: str, ctx: Context) -> List[Word]:
        if numfmt.looks_grouped(text):
            return self._number(text, ctx)
        parts = text.split(".")
        spoken = [nw.digits(p) if p.startswith("0") and len(p) > 1 or len(p) > 3 else nw.cardinal(int(p), self.style) for p in parts]
        return words(" chấm ".join(spoken))

    def _ip(self, text: str, ctx: Context) -> List[Word]:
        return words(" chấm ".join(nw.digits(octet) for octet in text.split(".")))

    def _slash(self, text: str, ctx: Context) -> List[Word]:
        top, bottom = (int(x) for x in text.split("/"))
        if ctx.prev in ("ngày", "hôm", "từ", "đến") and 1 <= top <= 31 and 1 <= bottom <= 12:
            lead = "" if ctx.prev == "ngày" else "ngày "
            return words(f"{lead}{nw.cardinal(top, self.style)} tháng {self._month(bottom)}")
        denominator = "tư" if bottom == 4 else nw.cardinal(bottom, self.style)
        return words(f"{nw.cardinal(top, self.style)} phần {denominator}")

    def _measure(self, text: str, ctx: Context) -> List[Word]:
        number = _NUM.match(text).group(0)
        unit = text[len(number):].strip()
        spoken = self.units.get(unit.lower()) or self.units.get(unit, unit)
        return words(f"{self.number_words(number)} {spoken}")

    def _money(self, text: str, ctx: Context) -> List[Word]:
        amount = _NUM.search(text)
        rest = (text[:amount.start()] + " " + text[amount.end():]).lower()
        currency = magnitude = ""
        if "đô la" in rest:
            currency, rest = _CURRENCY["đô la"], rest.replace("đô la", " ")
        for token in re.findall(r"[^\W\d_]+|[$€£¥₫]", rest):
            if token in _CURRENCY and not currency:
                currency = _CURRENCY[token]
            elif token in _MAGNITUDE and not magnitude:
                magnitude = _MAGNITUDE[token]
        return words(" ".join(x for x in (self.number_words(amount.group(0)), magnitude, currency) if x))

    # -- dates and times -----------------------------------------------------------------------------------------------
    def _date(self, text: str, ctx: Context) -> List[Word]:
        parts = re.split(r"[/.-]", text)
        if len(parts[0]) == 4:
            year, month, day = (int(p) for p in parts)
        else:
            day, month, year = (int(p) for p in parts)
        if not (1 <= day <= 31 and 1 <= month <= 12):
            return self._dotted(text.replace("/", ".").replace("-", "."), ctx)
        lead = "" if ctx.prev == "ngày" else "ngày "
        return words(f"{lead}{nw.cardinal(day, self.style)} tháng {self._month(month)} năm {nw.cardinal(year, self.style)}")

    def _monthyear(self, text: str, ctx: Context) -> List[Word]:
        month, year = (int(p) for p in text.split("/"))
        lead = "" if ctx.prev == "tháng" else "tháng "
        return words(f"{lead}{self._month(month)} năm {nw.cardinal(year, self.style)}")

    def _time(self, text: str, ctx: Context) -> List[Word]:
        match = re.match(r"(\d{1,2})(?:h|:)(\d{2})?(?::(\d{2}))?\s?([AaPp])?", text, re.IGNORECASE)
        hour, minute, second = int(match.group(1)), match.group(2), match.group(3)
        meridiem = (match.group(4) or "").lower()
        if hour > 24 or (minute and int(minute) > 59) or (second and int(second) > 59):
            return words(" hai chấm ".join(nw.cardinal(int(p), self.style) for p in re.findall(r"\d+", text)))
        out = [f"{nw.cardinal(hour, self.style)} giờ"]
        for value, unit in ((minute, "phút"), (second, "giây")):
            if value and int(value) > 0:
                spoken = nw.cardinal(int(value), self.style)
                out.append(f"không {spoken} {unit}" if int(value) < 10 else f"{spoken} {unit}")
        if meridiem == "a":
            out.append("sáng")
        elif meridiem == "p":
            out.append("tối" if 6 <= hour < 12 else "chiều")
        return words(" ".join(out))

    # -- identifiers ---------------------------------------------------------------------------------------------------
    def _phone(self, text: str, ctx: Context) -> List[Word]:
        spoken = ("cộng " if text.lstrip().startswith("+") else "") + nw.digits(text)
        return words(spoken)

    def _addr(self, text: str, ctx: Context) -> List[Word]:
        return words(_ADDRESS[text[0].lower()])

    def _code(self, text: str, ctx: Context) -> List[Word]:
        out: List[Word] = []
        for run in re.findall(r"[^\W\d_]+|\d+", text):
            if run.isdecimal():
                out.extend(words(nw.digits(run) if len(run) > 4 or run.startswith("0") and len(run) > 1
                                 else nw.cardinal(int(run), self.style)))
            elif len(run) == 1 or run.isupper():
                out.append(Word(run, ctx.lang, "spell"))
            else:
                out.append(Word(run, ctx.lang))
        return out

    def _piece(self, piece: str, ctx: Context) -> List[Word]:
        """A run of letters or digits taken from a URL or e-mail: a word if it is one, otherwise spelled."""
        if piece.isdecimal():
            return words(nw.digits(piece) if len(piece) > 4 or piece.startswith("0") and len(piece) > 1
                         else nw.cardinal(int(piece), self.style))
        lower = piece.lower()
        if len(piece) >= 3 and ctx.known_en(lower):
            return [Word(piece, "en")]
        syllables = split_syllables(lower) if len(piece) >= 3 else None
        if syllables:
            return [Word(s, "vi") for s in syllables]
        return [Word(piece, "vi", "spell")]

    def _address_like(self, text: str, ctx: Context) -> List[Word]:
        out: List[Word] = []
        for piece in re.findall(r"[^\W_]+|[./\-_@=&]", text):
            if piece in _URL_NAMES:
                out.extend(words(_URL_NAMES[piece]))
            else:
                out.extend(self._piece(piece, ctx))
        return out

    def _email(self, text: str, ctx: Context) -> List[Word]:
        return self._address_like(text, ctx)

    def _url(self, text: str, ctx: Context) -> List[Word]:
        text = re.sub(r"^https?://", "", text)
        text = re.sub(r"[?#].*$", "", text)  # the query string is not read
        out: List[Word] = []
        if text.lower().startswith("www."):
            out.append(Word("www", "vi", "spell"))
            text = text[3:]
        return out + self._address_like(text.rstrip("/"), ctx)

    # -- letters and symbols -------------------------------------------------------------------------------------------
    def _spell(self, text: str, ctx: Context) -> List[Word]:
        return [Word(text, "vi", "spell")]

    def _symbol(self, text: str, ctx: Context) -> List[Word]:
        name = _SYMBOLS.get(text)
        return words(name) if name else []

    def spell_letter(self, letter: str) -> Optional[str]:
        """The Vietnamese name of a letter or digit, e.g. `w` -> "vê kép"."""
        if letter.isdecimal():
            return nw.ONES[int(letter)]
        return self.letters.get(letter.lower())
