"""The three supported features and the explicit/automatic language contract."""
import inspect
import json
from pathlib import Path
import unicodedata

import pytest

import donglaog2p
from donglaog2p import G2P
from donglaog2p.notation import check

READINGS = json.loads((Path(__file__).parent / "fixtures/readings.json").read_text(encoding="utf-8"))


@pytest.mark.parametrize("reading", READINGS, ids=lambda row: row["text"][:40])
def test_automatic_readings_match_the_previous_implementation(g2p, reading):
    assert g2p.normalize(reading["text"]) == reading["normalized"]
    assert g2p.phones(reading["text"]) == reading["phones"]


@pytest.mark.parametrize("language", [None, "vi", "en"])
def test_phones_normalizes_by_default_and_can_reuse_normalized_text(language):
    g = G2P(language=language)
    texts = [row["text"] for row in READINGS]
    assert g.phones(g.normalize(texts), normalized=True) == g.phones(texts)
    assert g.phones(g.normalize(texts[0]), normalized=True) == g.phones(texts[0])


@pytest.mark.parametrize("language,number", [("vi", "một trăm hai mươi ba"), ("en", "one hundred twenty three")])
def test_an_explicit_language_fixes_number_reading(language, number):
    g = G2P(language=language)
    assert g.normalize("hello 123") == "hello " + number
    assert g.normalize("xin chào 123") == "xin chào " + number


def test_none_detects_languages_within_and_between_sentences(g2p):
    assert g2p.normalize("Hello 123") == "<en>Hello one hundred twenty three</en>"
    assert g2p.normalize("Tôi muốn go home") == "Tôi muốn <en>go home</en>"
    assert g2p.normalize("Xin chào. Hello world.") == "Xin chào. <en>Hello world.</en>"


def test_an_explicit_language_also_applies_to_normalized_input():
    g = G2P(language="en")
    assert g.phones("<vi>hello</vi>", normalized=True) == "həlˈoʊ"


@pytest.mark.parametrize("language", ["fr", "", "auto", "EN", 3, [], False])
def test_unknown_languages_are_rejected(language):
    with pytest.raises(ValueError, match="language must"):
        G2P(language=language)


@pytest.mark.parametrize("method", ["phones", "normalize"])
def test_lists_and_tuples_keep_order_and_empty_inputs(g2p, method):
    call = getattr(g2p, method)
    texts = ("Xin chào", "", "Hello world")
    assert call(texts) == [call(t) for t in texts]
    assert call([]) == []
    assert call("") == ""


@pytest.mark.parametrize("value", [None, 12, b"hello", {"text": "hello"}, ["hello", 3]])
@pytest.mark.parametrize("method", ["phones", "normalize"])
def test_invalid_text_inputs_fail_clearly(g2p, method, value):
    with pytest.raises(TypeError, match="text must"):
        getattr(g2p, method)(value)


def test_unicode_punctuation_and_closed_phonemes(g2p):
    for row in READINGS:
        written = g2p.phones(row["text"])
        assert written == " ".join(written.split())
        assert check(written) == []
    assert g2p.phones(unicodedata.normalize("NFD", "Việt Nam")) == g2p.phones("Việt Nam")
    assert g2p.phones(", " * 5000) == ","
    assert g2p.phones("! " * 5000) == "."


def test_cached_heteronyms_still_follow_context():
    g = G2P(language="en")
    for _ in range(3):
        assert "lɪv" in g.phones("I live here").split()
        assert "laɪv" in g.phones("a live show").split()


def test_public_api_is_limited_to_the_supported_features():
    assert donglaog2p.__all__ == ["G2P"]
    assert set(inspect.signature(G2P).parameters) == {"language", "lexicon", "compact"}
    assert {name for name, value in inspect.getmembers(G2P) if not name.startswith("_") and callable(value)} == {"normalize", "phones"}
    with pytest.raises(TypeError):
        G2P(user_lexicon={})
    with pytest.raises(TypeError):
        G2P(native=True)
