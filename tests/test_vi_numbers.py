import pytest

from donglaog2p.vi import numbers as nw

CARDINALS = {
    0: "không", 5: "năm", 10: "mười", 11: "mười một", 15: "mười lăm", 21: "hai mươi mốt", 25: "hai mươi lăm",
    100: "một trăm", 101: "một trăm lẻ một", 105: "một trăm lẻ năm", 110: "một trăm mười", 1000: "một nghìn",
    1005: "một nghìn không trăm lẻ năm", 1050: "một nghìn không trăm năm mươi", 100_000: "một trăm nghìn",
    1_000_000: "một triệu", 1_001_000: "một triệu không trăm lẻ một nghìn", 2_500_000: "hai triệu năm trăm nghìn",
    1_000_000_000: "một tỷ", 1_000_000_005: "một tỷ không trăm lẻ năm",
    12_345_678_901: "mười hai tỷ ba trăm bốn mươi lăm triệu sáu trăm bảy mươi tám nghìn chín trăm lẻ một",
}


@pytest.mark.parametrize("n,words", CARDINALS.items())
def test_cardinal(n, words):
    assert nw.cardinal(n) == words


def test_southern_style():
    assert nw.cardinal(1005, nw.SOUTH) == "một ngàn không trăm linh năm"


def test_negative_and_digits():
    assert nw.cardinal(-5) == "âm năm"
    assert nw.digits("0912") == "không chín một hai"


def test_decimals_and_ordinals():
    assert nw.decimal("3", "5") == "ba phẩy năm"
    assert nw.decimal("0", "05") == "không phẩy không năm"
    assert nw.decimal("0", "25") == "không phẩy hai mươi lăm"
    assert nw.decimal("3", "14159") == "ba phẩy một bốn một năm chín"
    assert nw.ordinal(1) == "nhất" and nw.ordinal(4) == "tư" and nw.ordinal(7) == "bảy"
