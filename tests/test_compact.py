"""The compact notation: one char per symbol."""
import json
from pathlib import Path

from donglaog2p import G2P
from donglaog2p.notation import COMPACT_VOCAB, VOCAB, expand, tokenize

READINGS = json.loads((Path(__file__).parent / "fixtures/readings.json").read_text(encoding="utf-8"))


def test_every_symbol_has_its_own_char():
    assert len(COMPACT_VOCAB) == len(VOCAB) == len(set(COMPACT_VOCAB))
    assert all(len(c) == 1 for c in COMPACT_VOCAB)


def test_compact_is_one_char_per_symbol_and_reversible():
    plain, short = G2P(), G2P(compact=True)
    for row in READINGS:
        ipa, text = plain.phones(row["text"]), short.phones(row["text"])
        assert set(text) <= set(COMPACT_VOCAB)
        assert expand(text) == ipa
        assert len(text) == len(tokenize(ipa))
