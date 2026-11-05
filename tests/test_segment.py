import pytest

from donglaog2p.segment import Tagger

T = Tagger(units=["km", "kg", "m", "g", "l", "GB", "km/h", "°C", "A", "V"], abbreviations=["tp.hcm", "ubnd", "dr.", "tnhh"])


def kinds(text):
    return [(s.kind, s.text) for s in T.tag(text).segments]


CASES = [
    ("4.200,5", [("number", "4.200,5")]),
    ("0912 345 678", [("phone", "0912 345 678")]),
    ("+84 28 3822 1234", [("phone", "+84 28 3822 1234")]),
    ("1900 1234", [("phone", "1900 1234")]),
    ("31/12/2025", [("date", "31/12/2025")]),
    ("2025-10-31", [("date", "2025-10-31")]),
    ("5/2026", [("monthyear", "5/2026")]),
    ("3/4", [("slash", "3/4")]),
    ("10:30", [("time", "10:30")]),
    ("9h15", [("time", "9h15")]),
    ("100.000đ", [("money", "100.000đ")]),
    ("$1,234.50", [("money", "$1,234.50")]),
    ("2 tỷ đồng", [("money", "2 tỷ đồng")]),
    ("20k", [("magnitude", "20k")]),
    ("50%", [("percent", "50%")]),
    ("5km", [("measure", "5km")]),
    ("3,5 m", [("measure", "3,5 m")]),
    ("60 km/h", [("measure", "60 km/h")]),
    ("1st", [("ordinal", "1st")]),
    ("10-20", [("range", "10-20")]),
    ("192.168.1.1", [("ip", "192.168.1.1")]),
    ("1.2.3", [("dotted", "1.2.3")]),
    ("SP500", [("code", "SP500")]),
    ("A4", [("code", "A4")]),
    ("4G", [("code", "4G")]),
    ("TP.HCM", [("abbrev", "TP.HCM")]),
    ("OTP", [("acronym", "OTP")]),
    ("a.b@example.com", [("email", "a.b@example.com")]),
]


@pytest.mark.parametrize("text,expected", CASES)
def test_kind(text, expected):
    assert kinds(text) == expected


def test_trailing_full_stop_does_not_block_a_date():
    assert kinds("vào 31/12/2025.") == [("word", "vào"), ("date", "31/12/2025"), ("punct", ".")]


def test_url_does_not_swallow_the_sentence_end():
    assert kinds("xem https://example.com/a.")[1] == ("url", "https://example.com/a")


def test_address_prefix_and_unit_case():
    assert kinds("Q.1") == [("addr", "Q."), ("number", "1")]
    assert kinds("3 A")[-1] == ("word", "A")  # a capital A after a space is a letter, not amperes
    assert kinds("220V") == [("measure", "220V")]


def test_negative_number_and_minus_sign():
    assert kinds("-5") == [("number", "-5")]


def test_explicit_tags():
    tagged = T.tag('<en>Hello 123</en> <spell>OTP</spell> <sub alias="ô tê pê">OTP</sub> <phoneme ph="k a ˧">ca</phoneme>')
    assert [(s.kind, s.lang) for s in tagged.segments[:2]] == [("word", "en"), ("number", "en")]
    assert tagged.segments[2].kind == "spell"
    assert [s.text for s in tagged.segments[3:6]] == ["ô", "tê", "pê"]
    assert tagged.segments[-1].kind == "phones" and tagged.segments[-1].data["phones"] == ("k", "a", "˧")


def test_phoneme_tag_rejects_tokens_outside_the_vocabulary():
    with pytest.raises(ValueError):
        T.tag('<phoneme ph="k a 7">x</phoneme>')


def test_unreadable_characters_are_reported():
    tagged = T.tag("ok 😀 ✓ test")
    assert tagged.dropped == ("😀", "✓")
    assert [s.text for s in tagged.segments] == ["ok", "test"]


def test_spans_point_into_the_text():
    text = "Gọi 0912 345 678 lúc 10:30."
    for seg in T.tag(text).segments:
        assert text[seg.start:seg.end] == seg.text


def test_a_sentence_final_full_stop_after_pm_is_kept():
    assert kinds("at 3:30 pm.") == [("word", "at"), ("time", "3:30 pm"), ("punct", ".")]
    assert kinds("at 3:30 p.m. ok")[1] == ("time", "3:30 p.m.")
    assert kinds("10:30pm")[0] == ("time", "10:30pm")
