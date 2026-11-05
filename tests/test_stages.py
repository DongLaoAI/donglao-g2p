"""The two halves (normalize, convert), lists over several processes, and the caches."""
import pytest

from donglaog2p import G2P, check
from test_pipeline import SENTENCES


@pytest.fixture(scope="module")
def vi_first():
    return G2P(en_model=None)


def test_normalize_says_everything_and_tags_the_other_language(vi_first):
    assert vi_first.normalize("Tôi muốn go to the market vào ngày 31/12/2025.") == (
        "Tôi muốn <en>go to the market</en> vào ngày ba mươi mốt tháng mười hai năm hai nghìn không trăm hai mươi lăm.")
    assert vi_first.normalize("Mã OTP của bạn là 123456.") == (
        "Mã <spell>OTP</spell> của bạn là một trăm hai mươi ba nghìn bốn trăm năm mươi sáu.")
    assert vi_first.normalize("Hello world, this is a test.") == "<en>Hello world, this is a test.</en>"
    assert vi_first.normalize("") == "" and vi_first.normalize("?!") == "?"


def test_the_default_language_is_the_unmarked_one():
    assert G2P(en_model=None, default_lang="en").normalize("Xin chào, hello world.") == "<vi>Xin chào,</vi> hello world."


def test_normalized_text_has_no_digits_and_keeps_explicit_phonemes(vi_first):
    out = vi_first.normalize("I paid $20 at 3:30 pm.")
    assert out == "<en>I paid twenty dollars at three thirty <spell>pm</spell>.</en>"
    assert vi_first.normalize('<phoneme ph="k a ˧">ca</phoneme> và <spell>xyz</spell>') == (
        '<phoneme ph="k a ˧">ca</phoneme> và <spell>xyz</spell>')


def test_user_lexicon_phonemes_survive_the_round_trip(tmp_path):
    path = tmp_path / "u.tsv"
    path.write_text("skyphone\ten\tipa\ts k aɪ · f oʊ n\n", encoding="utf-8")
    g = G2P(en_model=None, user_lexicon=path)
    assert g.normalize("Gọi SkyPhone nhé") == 'Gọi <en><phoneme ph="s k aɪ · f oʊ n" src="user">SkyPhone</phoneme></en> nhé'
    assert g.convert(g.normalize("Gọi SkyPhone nhé")) == g.phones("Gọi SkyPhone nhé")
    assert [t.source for t in g.phonemize("SkyPhone").tokens] == ["user"]


@pytest.mark.parametrize("default_lang", ["vi", "en"])
@pytest.mark.parametrize("text", SENTENCES)
def test_convert_of_normalize_is_phones(default_lang, text):
    g = G2P(en_model=None, default_lang=default_lang)
    marks = dict(syllable_marks=True, lang_marks=True)
    assert g.convert(g.normalize(text), **marks) == g.phonemize(text).to_string(**marks)


def test_convert_reads_what_it_is_given_and_detects_nothing(vi_first):
    assert vi_first.convert("xin chào <en>hello</en>") == "s i n ˧ | tɕ aː w ˨˩ | h ə ˈ l oʊ"
    assert vi_first.convert("hello") == vi_first.convert("<vi>hello</vi>")  # untagged is the default language, here Vietnamese
    assert vi_first.convert("<en>hello</en>") != vi_first.convert("hello")


def test_convert_never_lets_a_digit_or_a_symbol_through(vi_first):
    result = vi_first.convert("xin chào 123 @ <en>hello</en>, 5")
    assert "@" not in result and not any(c.isdecimal() for c in result)
    assert not check(result.split())


def test_convert_rejects_a_phoneme_tag_outside_the_vocabulary(vi_first):
    with pytest.raises(ValueError):
        vi_first.convert('<phoneme ph="k a 7">x</phoneme>')


def test_lists_in_lists_out(vi_first):
    texts = ["xin chào", "<en>hello</en>"]
    assert vi_first.convert(texts) == [vi_first.convert(t) for t in texts]
    assert vi_first.normalize(["Hello", "Xin chào"]) == ["<en>Hello</en>", "Xin chào"]
    assert vi_first.phones([]) == []


def test_several_processes_give_the_same_answer_in_the_same_order(vi_first):
    texts = (SENTENCES * 120)[:2600]  # enough for a real pool
    serial = [vi_first.phones(t) for t in texts]
    assert vi_first.phones(texts, workers=3) == serial
    assert vi_first.normalize(texts, workers=2) == [vi_first.normalize(t) for t in texts]
    assert vi_first.convert(vi_first.normalize(texts), workers=2) == serial
    marked = vi_first.phones(texts[:30], workers=2, syllable_marks=True)
    assert marked == [vi_first.phones(t, syllable_marks=True) for t in texts[:30]]


def test_phonemize_batch_in_parallel_returns_full_results(vi_first):
    texts = (SENTENCES * 120)[:2200]
    parallel = vi_first.phonemize_batch(texts, workers=2)
    assert [r.tokens for r in parallel] == [vi_first.phonemize(t).tokens for t in texts]


def test_workers_zero_means_every_core_and_small_lists_stay_here(vi_first):
    assert vi_first.phones(SENTENCES, workers=0) == [vi_first.phones(t) for t in SENTENCES]


def test_the_cache_does_not_confuse_heteronyms(vi_first):
    for _ in range(3):  # the second and third time come from the cache
        assert vi_first.phones("I live in Hanoi") != vi_first.phones("a live show")
        assert "l ɪ v" in vi_first.phones("I live in Hanoi") and "l aɪ v" in vi_first.phones("a live show")


def test_the_cache_does_not_leak_between_instances_with_different_settings():
    assert G2P(en_model=None).phones("anh") != G2P(en_model=None, glottal_onset=True).phones("anh")


def test_the_memos_are_bounded(monkeypatch):
    import donglaog2p.pipeline as pipeline

    monkeypatch.setattr(pipeline, "_CACHE_LIMIT", 50)
    g = G2P(en_model=None)
    for i in range(400):  # 400 distinct made-up words, Vietnamese-shaped and English-shaped
        g.phones(f"ba{'n' * (i % 7)}{chr(97 + i % 26)}{chr(97 + (i // 26) % 26)} quz{chr(97 + i % 26)}x{i % 9 * 'e'}")
    assert len(g._vi_cache) <= 50 and len(g._en_cache) <= 50 and len(g._syllable_cache) <= 50
    assert g.phones("xin chào") == "s i n ˧ | tɕ aː w ˨˩"  # still right after being emptied
