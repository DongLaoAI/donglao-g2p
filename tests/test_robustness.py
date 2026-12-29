"""Whatever the input, the core returns text in the notation and never raises (the Rust core must not panic on odd characters)."""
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
