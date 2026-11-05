"""Vietnamese number words: cardinals, digit strings, decimals, ordinals.

`zero_tens` ("lẻ" in the north, "linh" in the south) and `thousand` ("nghìn" / "ngàn") are the only regional switches.
After "mươi" the digits 1 and 5 are "mốt" and "lăm"; 4 stays "bốn" ("tư" is optional and avoided).
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import List

ONES = ("không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín")


@dataclass(frozen=True)
class NumberStyle:
    zero_tens: str = "lẻ"
    thousand: str = "nghìn"


NORTH = NumberStyle()
SOUTH = NumberStyle(zero_tens="linh", thousand="ngàn")


def _tens_ones(n: int) -> str:
    """0 < n < 100 as words, including the 10-99 forms."""
    if n < 10:
        return ONES[n]
    tens, ones = divmod(n, 10)
    head = "mười" if tens == 1 else f"{ONES[tens]} mươi"
    if ones == 0:
        return head
    if ones == 5:
        return f"{head} lăm"
    if ones == 1 and tens > 1:
        return f"{head} mốt"
    return f"{head} {ONES[ones]}"


def _group(n: int, leading: bool, style: NumberStyle) -> str:
    """A group of three digits, 0 < n < 1000. Inside a longer number the hundreds are said even when zero ("không trăm lẻ năm")."""
    hundreds, rest = divmod(n, 100)
    parts: List[str] = []
    if hundreds:
        parts.append(f"{ONES[hundreds]} trăm")
    elif not leading:
        parts.append("không trăm")
    if rest == 0:
        pass
    elif rest < 10:
        parts.append(f"{style.zero_tens} {ONES[rest]}" if (hundreds or not leading) else ONES[rest])
    else:
        parts.append(_tens_ones(rest))
    return " ".join(parts)


def _below_billion(n: int, leading: bool, style: NumberStyle) -> str:
    parts: List[str] = []
    millions, rest = divmod(n, 1_000_000)
    thousands, units = divmod(rest, 1000)
    for value, name in ((millions, "triệu"), (thousands, style.thousand), (units, "")):
        if value:
            words = _group(value, leading and not parts, style)
            parts.append(f"{words} {name}".strip())
    return " ".join(parts)


def cardinal(n: int, style: NumberStyle = NORTH) -> str:
    if n < 0:
        return f"âm {cardinal(-n, style)}"
    if n == 0:
        return ONES[0]
    if n >= 1_000_000_000:
        high, low = divmod(n, 1_000_000_000)
        words = f"{cardinal(high, style)} tỷ"
        return f"{words} {_below_billion(low, False, style)}" if low else words
    return _below_billion(n, True, style)


def digits(text: str) -> str:
    """Digit by digit ("0912" -> "không chín một hai"); anything that is not a digit is skipped."""
    return " ".join(ONES[int(c)] for c in text if c.isdecimal())


def fraction_digits(frac: str) -> str:
    """The part after the decimal mark: up to two digits are read as a number ("25" -> "hai mươi lăm", "05" -> "không năm"),
    longer ones digit by digit."""
    if len(frac) <= 2 and not frac.startswith("0"):
        return cardinal(int(frac))
    return digits(frac)


def decimal(integer: str, frac: str, mark: str = "phẩy", style: NumberStyle = NORTH) -> str:
    words = cardinal(int(integer or "0"), style)
    return f"{words} {mark} {fraction_digits(frac)}" if frac else words


def ordinal(n: int, style: NumberStyle = NORTH) -> str:
    """After "thứ": 1 -> nhất, 4 -> tư, everything else is the cardinal."""
    if n == 1:
        return "nhất"
    if n == 4:
        return "tư"
    return cardinal(n, style)
