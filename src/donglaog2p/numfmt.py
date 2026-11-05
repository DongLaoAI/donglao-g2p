"""Reading a written number: which mark is the decimal one, which separator groups thousands."""
from __future__ import annotations

import re
from dataclasses import dataclass

_GROUP3 = re.compile(r"^\d{1,3}(?:[.,]\d{3})+$")


@dataclass(frozen=True)
class Num:
    negative: bool
    integer: str  # digits only, separators removed
    frac: str  # digits after the decimal mark, "" if none
    mark: str  # the decimal mark as written ("," or "."), "" if none
    grouped: bool  # the integer part carried thousands separators


def parse_number(text: str, lang: str) -> Num:
    """`1.000.000` and `4.200,5` are Vietnamese, `1,234,567` and `4,200.5` English. A lone separator followed by exactly three
    digits is grouping in the language that uses that mark for it (`.` in Vietnamese, `,` in English) and a decimal mark otherwise."""
    text = text.strip()
    negative = bool(text) and text[0] in "-−"
    if negative:
        text = text[1:]
    has_comma, has_dot = "," in text, "." in text
    if has_comma and has_dot:
        last = max(text.rfind(","), text.rfind("."))
        integer = re.sub(r"[.,]", "", text[:last])
        return Num(negative, integer, text[last + 1:], text[last], True)
    if has_comma or has_dot:
        sep = "," if has_comma else "."
        parts = text.split(sep)
        if len(parts) > 2:
            return Num(negative, "".join(parts), "", "", bool(_GROUP3.match(text)))
        head, tail = parts
        group_mark = "." if lang == "vi" else ","
        if sep == group_mark and len(tail) == 3 and 1 <= len(head) <= 3 and not head.startswith("0"):
            return Num(negative, head + tail, "", "", True)
        return Num(negative, head, tail, sep, False)
    return Num(negative, text, "", "", False)


def looks_grouped(text: str) -> bool:
    """`1.000.000` / `1,234,567`: every separator groups three digits."""
    return bool(_GROUP3.match(text)) and len(set(re.findall(r"[.,]", text))) == 1
