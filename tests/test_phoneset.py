"""The output notation."""
import pytest

from donglaog2p.notation import VOCAB, check, tokenize


def test_vocabulary_is_unique_and_the_only_digits_are_tones():
    assert len(set(VOCAB)) == len(VOCAB)
    assert sorted(t for t in VOCAB if t in "0123456789") == list("12345")
    assert not [t for t in VOCAB if t.isupper() or (t.isspace() and t != " ")]


def test_tokenize_takes_the_longest_symbol():
    assert tokenize("tʃaɪ") == ["tʃ", "aɪ"]
    assert tokenize("xin caːw2") == ["x", "i", "n", " ", "c", "aː", "w", "2"]
    assert tokenize("hˈoʊmwɝːk") == ["h", "ˈoʊ", "m", "w", "ɝː", "k"]
    assert tokenize("tɛst.") == ["t", "ɛ", "s", "t", "."]  # punctuation is written against the word


def test_tokenize_refuses_a_character_outside_the_notation():
    with pytest.raises(ValueError):
        tokenize("a7b!")


def test_only_the_symbols_the_library_writes_are_symbols():
    assert check("ɑ") == ["ɑ"] and check("ɑː") == []  # only the long form is written; ɔ is a Vietnamese vowel too
    assert check("u ɑ") == ["ɑ"]
    assert check(" ") == [] and check("ˈaɪ.,") == []
