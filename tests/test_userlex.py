import pytest

from donglaog2p import G2P, check
from donglaog2p.userlex import UserLexicon


@pytest.fixture
def lexicon_file(tmp_path):
    path = tmp_path / "user.tsv"
    path.write_text(
        "# brands\n"
        "skyphone\ten\tipa\ts k aɪ · f oʊ n\n"
        "northwind\tany\talias\tnorth wind\n"
        "zns\tany\tspell\n"
        "kaiser\ten\tarpa\tK AY1 Z ER0\n",
        encoding="utf-8",
    )
    return path


def test_loading_and_case_insensitive_lookup(lexicon_file):
    lexicon = UserLexicon(lexicon_file)
    assert len(lexicon) == 4
    assert lexicon.get("SkyPhone").kind == "ipa"
    assert lexicon.get("nothing") is None


@pytest.mark.parametrize("row,message", [
    ("w\ten\tarpa\tNOT ARPA", "ARPAbet"),
    ("w\ten\tipa\tw 9 d", "vocabulary"),
    ("w\tfr\tspell", "lang"),
    ("w\ten\talias", "alias"),
    ("w\ten", "expected"),
])
def test_bad_entries_are_rejected_loudly(tmp_path, row, message):
    path = tmp_path / "bad.tsv"
    path.write_text(row + "\n", encoding="utf-8")
    with pytest.raises(ValueError, match=message):
        UserLexicon(path)


def test_ipa_entry_overrides_everything(lexicon_file):
    result = G2P(en_model=None, user_lexicon=lexicon_file).phonemize("SkyPhone")
    assert result.to_string() == "s k aɪ f oʊ n"
    assert result.sources() == {"user": 1}
    assert result.to_string(syllable_marks=True) == "s k aɪ · f oʊ n"


def test_alias_is_read_in_its_own_language_inside_a_vietnamese_sentence(lexicon_file):
    result = G2P(en_model=None, user_lexicon=lexicon_file).phonemize("Gọi northwind nhé")
    assert result.normalized() == "Gọi north wind nhé"
    assert [t.lang for t in result.tokens] == ["vi", "en", "en", "vi"]


def test_spell_entry_follows_the_surrounding_language(lexicon_file):
    g = G2P(en_model=None, user_lexicon=lexicon_file)
    assert [t.lang for t in g.phonemize("Mã zns của bạn").tokens][1:4] == ["vi", "vi", "vi"]
    assert len(g.phonemize("the zns").tokens) == 4  # the, then z n s spelled


def test_arpa_entry_and_vocabulary(lexicon_file):
    result = G2P(en_model=None, user_lexicon=lexicon_file).phonemize("kaiser")
    assert result.to_string() == "ˈ k aɪ z ɚ"
    assert result.to_string(syllable_marks=True) == "ˈ k aɪ · z ɚ"
    assert not check(result.phones())
    assert result.tokens[0].source == "user"


def test_the_version_changes_with_the_user_lexicon(tmp_path, lexicon_file):
    assert G2P(en_model=None).version != G2P(en_model=None, user_lexicon=lexicon_file).version
    other = tmp_path / "other.tsv"
    other.write_text("kaiser\ten\tarpa\tK AY1 S ER0\n", encoding="utf-8")
    assert G2P(en_model=None, user_lexicon=other).version != G2P(en_model=None, user_lexicon=lexicon_file).version
