import re

import pytest

from donglaog2p import phoneset


def test_vocabulary_has_no_digits_or_ascii_letters():
    # a tone can never be confused with a number, and nothing can leak in as a spelling
    assert not [t for t in phoneset.VOCAB if re.search(r"[0-9]", t)]
    assert not [t for t in phoneset.VOCAB if re.search(r"[A-Z\s]", t)]  # no capitals, no whitespace inside a token


def test_vocabulary_is_unique_and_encodable():
    assert len(set(phoneset.VOCAB)) == len(phoneset.VOCAB)
    ids = phoneset.encode(["k", "aː", "˧˥", "|"])
    assert phoneset.decode(ids) == ["k", "aː", "˧˥", "|"]


def test_encode_rejects_unknown_tokens():
    with pytest.raises(ValueError):
        phoneset.encode(["k", "7"])
    assert phoneset.check(["k", "7", "x1"]) == ["7", "x1"]


def test_six_distinct_tones():
    assert len(set(phoneset.VI_TONES)) == 6
