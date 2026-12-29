import pytest

import re

import pytest

from donglaog2p import G2P

VI = G2P(language="vi")


def say(text):
    return " ".join(re.sub(r"</?(?:spell|en|vi)>|[.,]", " ", VI.normalize(text)).split())

CARDINALS = {
    0: "không", 5: "năm", 10: "mười", 11: "mười một", 15: "mười lăm", 21: "hai mươi mốt", 25: "hai mươi lăm",
    100: "một trăm", 101: "một trăm lẻ một", 105: "một trăm lẻ năm", 110: "một trăm mười", 1000: "một nghìn",
    1005: "một nghìn không trăm lẻ năm", 1050: "một nghìn không trăm năm mươi", 100_000: "một trăm nghìn",
    1_000_000: "một triệu", 1_001_000: "một triệu không trăm lẻ một nghìn", 2_500_000: "hai triệu năm trăm nghìn",
    1_000_000_000: "một tỷ", 1_000_000_005: "một tỷ không trăm lẻ năm",
    12_345_678_901: "mười hai tỷ ba trăm bốn mươi lăm triệu sáu trăm bảy mươi tám nghìn chín trăm lẻ một",
}


def written(n):
    return f"{n:,}".replace(",", ".")


@pytest.mark.parametrize("n,words", [(n, w) for n, w in CARDINALS.items() if n < 10**9])
def test_cardinal(n, words):
    assert say(written(n)) == words


def test_negative_and_digits():
    assert say("-5") == "âm năm"
    assert say("0912") == "không chín một hai"


def test_decimals_and_ordinals():
    assert say("3,5") == "ba phẩy năm"
    assert say("0,05") == "không phẩy không năm"
    assert say("0,25") == "không phẩy hai mươi lăm"
    assert say("3,14159") == "ba phẩy một bốn một năm chín"
    assert say("thứ 1") == "thứ nhất" and say("thứ 4") == "thứ tư" and say("thứ 7") == "thứ bảy"
