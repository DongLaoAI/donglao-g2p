"""Vietnamese syllables to phonemes, through the public API."""
import pytest

from donglaog2p import G2P
from donglaog2p.notation import check, tokenize

VI = G2P(language="vi")


def phonemize(word):
    return tokenize(VI.phones(word))


NGANG, HUYEN, SAC, HOI, NGA, NANG = "", "2", "1", "3", "4", "5"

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
    ("trăm", ["c", "a", "m", NGANG]),
    ("yêu", ["iə", "w", NGANG]),
    ("ơi", ["əː", "j", NGANG]),
    ("oanh", ["w", "ɛ", "ɲ", NGANG]),
    ("đoạn", ["ɗ", "w", "aː", "n", NANG]),
    ("rồi", ["z", "o", "j", HUYEN]),
]


@pytest.mark.parametrize("word,expected", CASES)
def test_phonemize(word, expected):
    assert phonemize(word) == [s for s in expected if s]  # the level tone (NGANG) is not written


def test_tone_mark_position_does_not_matter():
    assert phonemize("hòa") == phonemize("hoà")
    assert phonemize("quý") == phonemize("qúy")


def test_legacy_eth_is_d_stroke():
    assert phonemize("ðiện") == phonemize("điện")


def test_unmarked_stop_final_syllable_is_sac():
    assert phonemize("đat")[-1] == SAC


def test_only_a_bare_o_horn_is_long_and_only_oi_keeps_the_schwa():
    assert phonemize("ở") == ["ɤː", "3"]
    assert phonemize("cơm") == ["k", "ɤ", "m"]
    assert phonemize("ơi") == ["əː", "j"]
    assert phonemize("mới") == ["m", "əː", "j", "1"]
    assert phonemize("huơ")[1:3] == ["w", "ɤ"]


def test_every_symbol_is_in_the_vocabulary():
    for word, _ in CASES:
        assert not check("".join(phonemize(word))), word


@pytest.mark.parametrize("word", ["xin", "chào", "nguyen", "tien", "viet", "ke", "ghe", "nghe", "a", "Việt", "THÀNH"])
def test_a_vietnamese_syllable_is_read_as_one_word(word):
    assert " " not in VI.phones(word)


def test_split_toneless_runs():
    assert VI.phones("thongbao") == VI.phones("thong bao")
    assert VI.phones("hanoi") == VI.phones("ha noi")
    assert VI.phones("xinchao") == VI.phones("xin chao")
