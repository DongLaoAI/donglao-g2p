import pytest

from donglaog2p import G2P


@pytest.mark.parametrize("language", [None, "vi", "en"])
def test_lexicon_overrides_words_names_codes_and_spelling(language):
    g = G2P(language, lexicon={"Zalo": "za lo", "hello": "ka", "OTP": "ɔ", "4G": "ɓon1", "e-KYC": "ka", "Dr.": "ka"})
    for word, expected in [("zalo", "za lo"), ("ZALO", "za lo"), ("hello", "ka"), ("OTP", "ɔ"), ("4G", "ɓon1"), ("e-KYC", "ka"), ("Dr.", "ka")]:
        assert g.phones(word) == expected
        assert g.phones(g.normalize(word), normalized=True) == expected
    assert "ka" not in g.phones("helloworld")


def test_lexicon_is_copied_and_isolated_between_instances():
    entries = {"skyphone": "skˈaɪfoʊn"}
    g = G2P(lexicon=entries)
    entries["skyphone"] = "ka"
    assert g.phones("SkyPhone") == "skˈaɪfoʊn"
    assert G2P(lexicon={"skyphone": "ka"}).phones("SkyPhone") == "ka"


@pytest.mark.parametrize("lexicon", ["brands.tsv", ["brands.tsv"], [{"zalo": "za lo"}], 5])
def test_only_mapping_lexicons_are_supported(lexicon):
    with pytest.raises(TypeError, match="lexicon must be a mapping"):
        G2P(lexicon=lexicon)


@pytest.mark.parametrize("word,value", [("", "ka"), ("two words", "ka"), ("<en>", "ka"), (".", "ka"), (3, "ka"), ("x", 5), ("x", ""), ("x", "K AY1 Z ER0"), ("x", "ka7"), ("x", "ka0b"), ("x", "kk")])
def test_bad_lexicon_entries_fail_at_initialization(word, value):
    with pytest.raises(ValueError):
        G2P(lexicon={word: value})
