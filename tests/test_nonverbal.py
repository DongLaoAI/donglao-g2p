import pytest

from donglaog2p import G2P
from donglaog2p.notation import COMPACT_VOCAB, NONVERBAL, VOCAB, expand, tokenize

CODES = "⓪①②③④⑤⑥⑦"
OLD = ["laugh", "sneeze", "throat clearing", "hum", "burp", "cough", "moan", "sigh"]


def test_tags_are_the_last_symbols():
    assert "".join(NONVERBAL.values()) == CODES
    assert "".join(VOCAB[-8:]) == "".join(COMPACT_VOCAB[-8:]) == CODES
    assert VOCAB[88] == ","  # ids of the earlier symbols are unchanged
    assert len(VOCAB) == 97


@pytest.mark.parametrize("tag,old", zip(NONVERBAL, OLD))
def test_tag_is_one_symbol_in_both_forms(tag, old):
    g = G2P()
    code = NONVERBAL[tag]
    for written in (tag, tag.upper(), f"[{old}]"):
        text = f"Chào {written} bạn."
        assert g.phones(text) == f"caːw2 {code} ɓaːn5."
        assert g.normalize(text) == f"Chào {tag} bạn."
        assert g.phones(g.normalize(text), normalized=True) == g.phones(text)


@pytest.mark.parametrize("compact", [False, True])
def test_tags_at_edges_and_in_english(compact):
    g = G2P(compact=compact)
    text = "[ho]French, [rên] and bilingual [thở dài]."
    out = g.phones(text)
    assert [c for c in out if c in CODES] == ["⑤", "⑥", "⑦"]
    assert out.startswith("⑤ ") and out.endswith(" ⑦.")
    assert g.phones(g.normalize(text), normalized=True) == out
    tokenize(expand(out) if compact else out)


def test_tag_stays_outside_language_markers():
    assert G2P().normalize("Tôi go [cười] to the market.").count("[cười]") == 1
    g = G2P()
    text = "Xem world [ho] cup"
    assert g.phones(g.normalize(text), normalized=True) == g.phones(text)


def test_unknown_brackets_are_ordinary_text():
    g = G2P()
    assert "nhỏ hơn" in g.normalize("a <<cười>> [vỗ tay] b")
    assert not set(g.phones("xem [1] và [note]")) & set(CODES)


def test_other_brackets_are_left_alone_when_reading_normalized_text():
    g = G2P()
    assert g.phones("[a, b]", normalized=True) == g.phones("a, b", normalized=True)
    assert g.phones("[ Cười ]", normalized=True) == "⓪"
