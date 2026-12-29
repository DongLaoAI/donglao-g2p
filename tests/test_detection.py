import pytest

from conftest import words_with_language


@pytest.mark.parametrize("text,expected", [
    ("xin chào các bạn", ["vi"] * 4),
    ("hello world", ["en"] * 2),
    ("I can do it", ["en"] * 4),
    ("this is a test", ["en"] * 4),
    ("toi muon mua ve may bay", ["vi"] * 6),  # accent-free Vietnamese stays Vietnamese
    ("ban co the nhan tin cho toi", ["vi"] * 7),
    ("Tôi muốn go to the market", ["vi", "vi", "en", "en", "en", "en"]),
    ("Let's go ăn phở", ["en", "en", "vi", "vi"]),
    ("ok, go thôi", ["en", "en", "vi"]),
    ("Click the button để tiếp tục", ["en", "en", "en", "vi", "vi", "vi"]),
    ("Chuyển khoản qua internet banking", ["vi", "vi", "vi", "en", "en"]),
    ("Samsung Galaxy rất đẹp", ["en", "en", "vi", "vi"]),
    ("I love Hà Nội", ["en", "en", "vi", "vi"]),
    ("Mua cái túi to", ["vi"] * 4),
])
def test_assignment(g2p, text, expected):
    assert [lang for _, lang in words_with_language(g2p, text)] == expected


def test_words_that_are_both_stay_vietnamese_without_english_evidence(g2p):
    # "con", "can", "nguyen", "van" are English dictionary words too, but nothing says English
    assert [l for _, l in words_with_language(g2p, "Con can")] == ["vi", "vi"]
    assert [l for _, l in words_with_language(g2p, "Nguyen Van A")] == ["vi", "vi", "vi"]


def test_foreign_accent_on_an_english_word(g2p):
    assert [l for _, l in words_with_language(g2p, "Café Zürich")] == ["en", "en"]
