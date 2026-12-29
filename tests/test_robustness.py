"""Whatever the input, the core returns text in the notation and never raises (the Rust core must not panic on odd characters)."""
import time
import pickle
import random

import pytest

from donglaog2p import G2P
from donglaog2p.notation import check

POOL = list("abcxyzABCXYZ éèêàâăđơưôõạậẹịụỵ ÀÉ ΣΩБЖ日本語 0123456789 ٣ ② ² ½ ₫$€£%°/-.,:;!?()[]\"'’“”_@#&*+=~|\\<>  \t\n­​"
            "̣́﻿ 😀") + ["www.", "http://a.b/c", "a@b.co", "1.500.000đ", "12tr", "24/7", "3:30 pm", "v1.2", "TP.HCM", "Dr.", "St.", "ko", "đc",
                         "o'clock", "Q.1", "Đ. 5", "<en>", "</en>", "<spell>", "99999999999999999999999999999999999999999"]


@pytest.mark.parametrize("language", [None, "vi", "en"])
def test_random_text_never_breaks_the_core(language):
    g2p, rng = G2P(language), random.Random(11)
    texts = ["".join(rng.choice(POOL) for _ in range(rng.randint(0, 40))) for _ in range(3000)]
    for text, phones in zip(texts, g2p.phones(texts)):
        assert not check(phones), (text, phones)
    normalized = g2p.normalize(texts)
    assert len(normalized) == len(texts)
    for text, value in zip(texts[:500], normalized[:500]):
        assert not check(g2p.phones(value, normalized=True)), (text, value)


def test_very_long_text_is_read():
    assert G2P().phones("xin chào, " * 20000).count("sin ") == 20000


@pytest.mark.parametrize("piece", ["x^", "\u221a", "(", "1+", "$", "\U0001f600", "\u0301", "_", "-"])
def test_long_runs_of_symbols_do_not_take_quadratic_time(piece):
    g = G2P()
    start = time.perf_counter()
    g.phones((piece * 16000)[:16000])
    assert time.perf_counter() - start < 10  # each took under 1 s when written; quadratic scanning took over 40 s


def test_an_instance_can_be_pickled():
    g = G2P("vi", lexicon={"zalo": "za lo"}, compact=True)
    copy = pickle.loads(pickle.dumps(g))
    assert copy.phones("D\u00f9ng Zalo") == g.phones("D\u00f9ng Zalo")


@pytest.mark.parametrize("tagged, plain", [
    ("t\u00f4i d\u00f9ng <en>keo nano</en> nh\u00e9", "t\u00f4i d\u00f9ng keo nano nh\u00e9"),
    ("phi\u00ean b\u1ea3n i <EN>o s</EN> m\u1edbi", "phi\u00ean b\u1ea3n i o s m\u1edbi"),
    ("<en>calci, magne</en>.", "calci, magne."),
    ("m\u00e3 <spell>OTP</spell> <vi>nh\u00e9</vi>", "m\u00e3 OTP nh\u00e9"),
])
def test_language_tags_in_raw_text_are_not_read(tagged, plain):
    g = G2P()
    assert g.phones(tagged) == g.phones(plain)
    assert g.normalize(tagged) == g.normalize(plain)


def test_other_angle_brackets_are_still_read():
    assert G2P("vi").normalize("x < 5") != G2P("vi").normalize("x 5")
