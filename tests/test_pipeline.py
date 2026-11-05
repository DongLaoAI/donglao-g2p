import re

import pytest

from donglaog2p import G2P, check

SENTENCES = [
    "Xin chào, bạn khỏe không?",
    "Mã OTP của bạn là 123456, hiệu lực đến 10:30.",
    "Hello world, this is a test.",
    "Tôi muốn go to the market vào ngày 31/12/2025.",
    "I live in Hanoi but I read the record yesterday.",
    "Giá 100.000đ, gọi 0912 345 678.",
    "toi co 3 con meo",
    "I can do it",
    "iPhone 15 Pro Max giá 25.990.000đ",
    "Samsung Galaxy S24 có RAM 8GB, pin 5000mAh, chạy 60km/h trong 2,5 giờ.",
    "Từ 10-20 triệu, giảm 15% còn 1/2 giá; thứ 4 ngày 5/10.",
    "email: support@example.com, web: https://www.example.com/path?x=1",
    "Tp.HCM, UBND, Dr. Smith vs. Mr. Brown",
    "Bản tin 20H: Quốc hội họp ❷ lần²",
    "Hà_Nội ​và Sài Gòn ★ © 2025",
    "I paid $20 on 10/31/2025 at 3:30 pm for the 2nd time. Call 555-123-4567.",
    "Chào!!! Bạn?? ok...",
    "?!", "...", "", "   ",
    "mã otp và ekyc, SMS, API, IVR, eKYC",
    "Café Zürich và naïve.",
    "<en>Hello 123</en> <spell>OTP</spell> <sub alias=\"ô tê pê\">OTP</sub> <phoneme ph=\"k a ˧\">ca</phoneme>",
]


def test_vietnamese_sentence(g2p):
    assert g2p.phonemize("Xin chào, bạn khỏe không?").to_string() == (
        "s i n ˧ | tɕ aː w ˨˩ , ɓ aː n ˨˩ˀ | x w ɛ ˧˩˧ | x o ŋ ˧ ?")


def test_english_sentence(g2p):
    assert g2p.phonemize("Hello world, this is a test.").to_string() == (
        "h ə ˈ l oʊ | ˈ w ɝ l d , ˈ ð ɪ s | ˈ ɪ z | ə | ˈ t ɛ s t .")


def test_code_switching_keeps_each_language(g2p):
    result = g2p.phonemize("Tôi muốn go to the market vào ngày 31/12/2025.")
    assert [t.lang for t in result.tokens][:7] == ["vi", "vi", "en", "en", "en", "en", "vi"]
    assert "ngày ba mươi mốt tháng mười hai năm hai nghìn không trăm hai mươi lăm" in result.normalized()


def test_acronyms_and_numbers(g2p):
    result = g2p.phonemize("Mã OTP của bạn là 123456, hiệu lực đến 10:30.")
    assert result.normalized().startswith("Mã O T P của bạn là một trăm hai mươi ba nghìn bốn trăm năm mươi sáu")
    assert result.normalized().endswith("mười giờ ba mươi phút")
    assert [t.source for t in result.tokens if t.kind == "spell"] == ["spell"] * 3


def test_lowercase_acronyms_that_are_never_words_are_spelled(g2p):
    result = g2p.phonemize("mã otp và ekyc")
    assert [t.text for t in result.tokens if t.kind == "spell"] == list("otp") + list("ekyc")
    assert not result.guessed()


def test_heteronyms_follow_the_context(g2p):
    def live(text):
        return next(t.phones for t in g2p.phonemize(text).tokens if t.text == "live")

    assert live("I live in Hanoi") == ("ˈ", "l", "ɪ", "v")
    assert live("a live show") == ("ˈ", "l", "aɪ", "v")


def test_toneless_vietnamese_stays_vietnamese_and_numbers_read_in_vietnamese(g2p):
    result = g2p.phonemize("toi co 3 con meo")
    assert {t.lang for t in result.tokens} == {"vi"}
    assert result.normalized() == "toi co ba con meo"


@pytest.mark.parametrize("text", SENTENCES)
def test_invariants(g2p, text):
    result = g2p.phonemize(text)
    stream = result.phones(syllable_marks=True, lang_marks=True)
    assert not check(stream), check(stream)  # only tokens of the closed vocabulary
    assert not re.search(r"\d", result.to_string())  # a tone can never be mistaken for a number
    assert not re.search(r"\d", result.normalized())  # every number was said
    assert result.phones() == g2p.phonemize(text).phones()  # deterministic
    for token in result.tokens:
        assert token.span is None or 0 <= token.span[0] <= token.span[1] <= len(result.text)
    plain = result.phones()
    for i, token in enumerate(plain):  # punctuation never touches a word boundary
        if token == "|":
            assert 0 < i < len(plain) - 1 and plain[i - 1] not in ",.?!" and plain[i + 1] not in ",.?!"


def test_empty_and_punctuation_only(g2p):
    assert g2p.phonemize("").to_string() == "" and g2p.phonemize("   ").to_string() == ""
    assert g2p.phonemize("?!").to_string() == "?"
    assert g2p.phonemize("...").to_string() == "."
    assert g2p.phonemize("Chào!!! Bạn?? ok...").to_string().count("!") == 1


def test_unreadable_characters_are_reported_not_hidden(g2p):
    result = g2p.phonemize("ok 😀 test ✓")
    assert result.dropped == ("😀", "✓")
    assert result.normalized() == "ok test"


def test_numeric_symbols_do_not_crash(g2p):
    result = g2p.phonemize("❷ Du lịch lần²")
    assert "❷" in result.dropped and "²" in result.dropped


def test_underscore_joins_words_and_hidden_characters_are_ignored(g2p):
    assert g2p.phonemize("Hà_Nội").to_string() == g2p.phonemize("Hà Nội").to_string()
    assert g2p.phonemize("Hà​ Nội").dropped == ()


def test_explicit_tags(g2p):
    result = g2p.phonemize('<spell>OTP</spell> <phoneme ph="k a ˧">ca</phoneme>')
    assert result.tokens[-1].source == "explicit" and result.tokens[-1].phones == ("k", "a", "˧")
    assert [t.lang for t in g2p.phonemize("<en>go</en> to <vi>go</vi>").tokens] == ["en", "en", "vi"]


def test_marks(g2p):
    result = g2p.phonemize("Mã call me")
    assert result.to_string(lang_marks=True).startswith("<vi> m aː")
    assert "<en>" in result.to_string(lang_marks=True)
    assert "·" in g2p.phonemize("hello").to_string(syllable_marks=True)
    assert "|" not in g2p.phonemize("hello world").to_string(word_marks=False)


def test_batch_matches_single(g2p):
    batch = g2p.phonemize_batch(SENTENCES)
    assert [r.to_string() for r in batch] == [g2p.phonemize(t).to_string() for t in SENTENCES]


def test_spans_refer_to_the_nfc_text(g2p):
    decomposed = "Việt Nam"  # e + circumflex + dot below
    result = g2p.phonemize(decomposed)
    assert result.text == "Việt Nam"
    assert result.tokens[0].phones == g2p.phonemize("Việt").tokens[0].phones


def test_the_version_is_stable_and_tied_to_the_configuration():
    assert G2P(en_model=None).version == G2P(en_model=None).version
    assert G2P(en_model=None).version != G2P(en_model=None, default_lang="en").version
    assert G2P(en_model=None).version != G2P(en_model=None, numbers="south").version


def test_options_are_validated():
    with pytest.raises(ValueError):
        G2P(en_model=None, default_lang="fr")
    with pytest.raises(ValueError):
        G2P(en_model=None, numbers="west")


def test_south_numbers_and_glottal_onset():
    south = G2P(en_model=None, numbers="south")
    assert south.phonemize("1005").normalized() == "một ngàn không trăm linh năm"
    assert G2P(en_model=None, glottal_onset=True).phonemize("anh").to_string().startswith("ʔ")


def test_a_table_directory_overrides_bundled_entries(tmp_path):
    (tmp_path / "vi").mkdir()
    (tmp_path / "vi" / "abbreviations.tsv").write_text("UBND\tuỷ ban\n", encoding="utf-8")
    assert G2P(en_model=None, tables_dir=str(tmp_path)).phonemize("UBND").normalized() == "uỷ ban"
    assert G2P(en_model=None).phonemize("UBND").normalized() == "ủy ban nhân dân"


def test_guessed_words_are_listed(g2p):
    result = g2p.phonemize("hello xyzzyq skyphone")
    assert {t.text: t.source for t in result.guessed()} == {"xyzzyq": "fallback", "skyphone": "segment"}
