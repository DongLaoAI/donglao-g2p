import pytest

from donglaog2p.vi import syllable as S

NGANG, HUYEN, SAC, HOI, NGA, NANG = "˧", "˨˩", "˧˥", "˧˩˧", "˧ˀ˥", "˨˩ˀ"

CASES = [
    ("không", ["x", "o", "ŋ", NGANG]),
    ("một", ["m", "o", "t", NANG]),
    ("mười", ["m", "ɯə", "j", HUYEN]),
    ("giáo", ["z", "aː", "w", SAC]),
    ("giữa", ["z", "ɯə", NGA]),
    ("giêng", ["z", "iə", "ŋ", NGANG]),
    ("gì", ["z", "i", HUYEN]),
    ("giê", ["z", "e", NGANG]),
    ("quá", ["k", "w", "aː", SAC]),
    ("quyền", ["k", "w", "iə", "n", HUYEN]),
    ("quý", ["k", "w", "i", SAC]),
    ("anh", ["ɛ", "ɲ", NGANG]),
    ("ách", ["ɛ", "c", SAC]),
    ("hoặc", ["h", "w", "a", "k", NANG]),
    ("người", ["ŋ", "ɯə", "j", HUYEN]),
    ("ngày", ["ŋ", "a", "j", HUYEN]),
    ("bảy", ["ɓ", "a", "j", HOI]),
    ("việt", ["v", "iə", "t", NANG]),
    ("khuya", ["x", "w", "iə", NGANG]),
    ("trăm", ["tɕ", "a", "m", NGANG]),
    ("yêu", ["iə", "w", NGANG]),
    ("ơi", ["əː", "j", NGANG]),
    ("oanh", ["w", "ɛ", "ɲ", NGANG]),
    ("đoạn", ["ɗ", "w", "aː", "n", NANG]),
    ("rồi", ["z", "o", "j", HUYEN]),
]


@pytest.mark.parametrize("word,expected", CASES)
def test_phonemize(word, expected):
    assert S.phonemize(word) == expected


def test_tone_mark_position_does_not_matter():
    assert S.phonemize("hòa") == S.phonemize("hoà")
    assert S.phonemize("quý") == S.phonemize("qúy")


def test_legacy_eth_is_d_stroke():
    assert S.phonemize("ðiện") == S.phonemize("điện")


def test_unmarked_stop_final_syllable_is_sac():
    assert S.phonemize("đat")[-1] == SAC


def test_glottal_onset_option():
    assert S.phonemize("anh", glottal_onset=True)[0] == "ʔ"
    assert S.phonemize("hoa", glottal_onset=True)[0] == "h"


@pytest.mark.parametrize("word", ["market", "samsung", "fan", "wifi", "zoom", "city", "phone", "ce", "ge", "hello", "123", ""])
def test_not_a_vietnamese_syllable(word):
    assert not S.is_syllable(word)


@pytest.mark.parametrize("word", ["xin", "chào", "nguyen", "tien", "viet", "ke", "ghe", "nghe", "a", "Việt", "THÀNH"])
def test_is_a_vietnamese_syllable(word):
    assert S.is_syllable(word)


def test_stop_codas_only_take_sac_or_nang():
    assert S.is_syllable("một") and S.is_syllable("mốt")
    assert not S.is_syllable("mòt")  # huyền on a p/t/c/ch syllable does not exist


def test_split_toneless_runs():
    assert S.split_syllables("thongbao") == ("thong", "bao")
    assert S.split_syllables("hanoi") == ("ha", "noi")
    assert S.split_syllables("xinchao") == ("xin", "chao")
    assert S.split_syllables("tphcm") is None


def test_every_token_is_in_the_vocabulary():
    from donglaog2p import phoneset

    for word, _ in CASES:
        assert not phoneset.check(S.phonemize(word)), word


def test_every_word_in_the_bundled_vietnamese_tables_can_be_read():
    # keeps the data (letter names, abbreviations, units) and the syllable rules consistent
    from donglaog2p.tables import Tables

    tables, unreadable = Tables(), []
    for name, lower in (("vi/letters.tsv", True), ("vi/abbreviations.tsv", True), ("vi/units.tsv", False)):
        for key, (value, *_rest) in tables.mapping(name, lower=lower).items():
            unreadable += [(name, key, w) for w in value.split() if S.phonemize(w) is None]
    assert not unreadable, unreadable
