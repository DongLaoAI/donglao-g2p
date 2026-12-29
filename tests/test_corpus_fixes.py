"""Behaviour found by reading about 200,000 sentences of web and news text (the readings below are unambiguous Vietnamese; they were
written by the developer and have not been checked by a second native speaker)."""
import pytest

from donglaog2p import G2P
from conftest import words_with_language


@pytest.fixture(scope="module")
def g2p():
    return G2P()


@pytest.mark.parametrize("text,expected", [
    ("từ tháng 5-2018 đến nay", "từ tháng năm năm hai nghìn không trăm mười tám đến nay"),
    ("kết hôn vào 3/2012", "kết hôn vào tháng ba năm hai nghìn không trăm mười hai"),
    ("mức 5-7% và 4-2", "mức năm đến bảy phần trăm và bốn đến hai"),  # a range stays a range
    ("phụ lục II, hạng III, cấp IV, loại I", "phụ lục hai, hạng ba, cấp bốn, loại một"),
    ("Sở GD&ĐT TPHCM và Bộ GD-ĐT", "Sở giáo dục và đào tạo thành phố hồ chí minh và Bộ giáo dục và đào tạo"),
    ("CLB Hà Nội ở Tp HCM", "câu lạc bộ Hà Nội ở thành phố hồ chí minh"),
    ("các VĐV và CĐV của ĐTQG", "các vận động viên và cổ động viên của đội tuyển quốc gia"),
])
def test_normalization(g2p, text, expected):
    import re
    assert re.sub(r"</?(?:spell|en|vi)>", "", g2p.normalize(text)) == expected


@pytest.mark.parametrize("word", ["nitơ", "ôxy", "môtô", "magiê", "Lênin", "Kông", "Đắk", "Lắk"])
def test_vietnamese_loanwords_and_place_names_are_vietnamese(g2p, word):
    assert words_with_language(g2p, f"Họ ở {word} hôm nay")[2] == (word, "vi")


def test_a_lone_vietnamese_letter_stays_vietnamese_between_english_words(g2p):
    languages = dict(words_with_language(g2p, "Ăn pizza ở Pokémon à"))
    assert languages["ở"] == "vi" and languages["à"] == "vi" and languages["Pokémon"] == "en"


def test_a_run_of_syllables_keeps_its_tone_marks(g2p):
    assert g2p.phones("nitơ") == "ni tɤ"
    assert g2p.phones("thôngbáo") == g2p.phones("thông báo")
    assert g2p.phones("Đắk Lắk") == "ɗak1 lak1"


def test_accented_foreign_words_stay_english(g2p):
    assert dict(words_with_language(g2p, "uống café với Napoléon"))["café"] == "en"


@pytest.mark.parametrize("text,expected", [
    ("Campuchia, natri, latinh, balo, oliu, virut, siro", "cam pu chia, na tri, la tinh, ba lô, ô liu, vi rút, si rô"),
    ("Theo TS Kiêm và BS Nguyễn Văn A", "Theo tiến sĩ Kiêm và bác sĩ Nguyễn Văn A"),
    ("PGS.TS Bùi Hiền", "phó giáo sư tiến sĩ Bùi Hiền"),
    ("1/ Điểm tương tác. 2/ Phấn rôm.", "một, Điểm tương tác. hai, Phấn rôm."),
    ("CNTT và TMĐT", "công nghệ thông tin và thương mại điện tử"),
])
def test_more_normalization_from_the_corpus(g2p, text, expected):
    import re
    assert re.sub(r"</?(?:spell|en|vi)>", "", g2p.normalize(text)) == expected


@pytest.mark.parametrize("text", ["Loa TOA BS-678T", "TS kết luận", "3/4 và m/s", "5/2019"])
def test_ambiguous_forms_are_left_alone(g2p, text):
    normalized = g2p.normalize(text)
    assert "tiến sĩ" not in normalized and "bác sĩ" not in normalized and not normalized.startswith(("một,", "ba,"))


def test_unparsable_syllables_are_respelled_before_they_are_spelled(g2p):
    assert g2p.phones("bazơ") == g2p.phones("badơ")
    assert g2p.phones("nghành") == g2p.phones("ngành")


@pytest.mark.parametrize("text,expected", [
    ("Thua 0-2 trước đối thủ", "Thua không hai trước đối thủ"),
    ("thắng Cần Thơ 4-2 hôm qua", "thắng Cần Thơ bốn hai hôm qua"),
    ("với tỷ số 4-1", "với tỷ số bốn một"),
    ("đã mất ngày 23-3 tại đây", "đã mất ngày hai mươi ba tháng ba tại đây"),
    ("ngày 8-4 tại Hà Nội", "ngày tám tháng tư tại Hà Nội"),
    ("mức 5-7%, tuổi 18-25 tuổi, thắng 4-5 trận", "mức năm đến bảy phần trăm, tuổi mười tám đến hai mươi lăm tuổi, thắng bốn đến năm trận"),
    ("giá từ 10-20 triệu, 2-3 ngày", "giá từ mười đến hai mươi triệu, hai đến ba ngày"),
])
def test_scores_dates_and_ranges_written_with_a_hyphen(g2p, text, expected):
    import re
    assert re.sub(r"</?(?:spell|en|vi)>", "", g2p.normalize(text)) == expected


def test_names_written_as_words_run_together_are_read_piece_by_piece(g2p):
    assert g2p.phones("ChatGPT") == "tʃæt dʒiː piː tiː"
    assert g2p.phones("ZaloPay") == g2p.phones("Zalo Pay")
    assert g2p.phones("iPhone") == G2P(language="en").phones("iPhone")  # a known word is not split
