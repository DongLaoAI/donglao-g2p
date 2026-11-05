import pytest


def languages(g2p, text):
    words = [s.text for s in g2p.tagger.tag(text).segments if s.kind == "word"]
    return dict(zip(words, g2p.lid.assign(words))), g2p.lid.assign(words)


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
    assert languages(g2p, text)[1] == expected


def test_words_that_are_both_stay_vietnamese_without_english_evidence(g2p):
    # "con", "can", "nguyen", "van" are English dictionary words too, but nothing says English
    assert languages(g2p, "Con can")[1] == ["vi", "vi"]
    assert languages(g2p, "Nguyen Van A")[1] == ["vi", "vi", "vi"]


def test_foreign_accent_on_an_english_word(g2p):
    assert languages(g2p, "Café Zürich")[1] == ["en", "en"]


def test_forced_language_wins(g2p):
    assert g2p.lid.assign(["hello", "world"], ["vi", "vi"]) == ["vi", "vi"]
    assert g2p.lid.assign(["hello"], ["vi"]) == ["vi"]
    assert g2p.lid.assign(["xin"], ["en"]) == ["en"]


def test_default_language_decides_pure_ambiguity():
    from donglaog2p import G2P

    english_first = G2P(en_model=None, default_lang="en")
    assert english_first.lid.assign(["con", "can"]) == ["en", "en"]
