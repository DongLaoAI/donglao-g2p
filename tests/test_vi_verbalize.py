import pytest

from donglaog2p.segment import Tagger
from donglaog2p.tables import Tables
from donglaog2p.vi.verbalize import ViVerbalizer
from donglaog2p.words import Context

V = ViVerbalizer(Tables())
TAGGER = Tagger(units=V.unit_names, abbreviations=list(V.abbreviations))


def read(text, prev=None):
    out = []
    for seg in TAGGER.tag(text).segments:
        if seg.kind not in ("word", "punct"):
            out.append(" ".join(w.text for w in V.verbalize(seg, Context("vi", prev=prev))))
    return " ".join(out)


CASES = {
    "4.200,5": "bốn nghìn hai trăm phẩy năm",
    "1.000.000": "một triệu",
    "3,5": "ba phẩy năm",
    "0912 345 678": "không chín một hai ba bốn năm sáu bảy tám",
    "+84 28 3822 1234": "cộng tám bốn hai tám ba tám hai hai một hai ba bốn",
    "31/12/2025": "ngày ba mươi mốt tháng mười hai năm hai nghìn không trăm hai mươi lăm",
    "5/2026": "tháng năm năm hai nghìn không trăm hai mươi sáu",
    "10:30": "mười giờ ba mươi phút",
    "9h05": "chín giờ không năm phút",
    "10h": "mười giờ",
    "3:15:20 pm": "ba giờ mười lăm phút hai mươi giây chiều",
    "100.000đ": "một trăm nghìn đồng",
    "5tr": "năm triệu",
    "20k": "hai mươi nghìn",
    "2 tỷ đồng": "hai tỷ đồng",
    "1,5 triệu đồng": "một phẩy năm triệu đồng",
    "50%": "năm mươi phần trăm",
    "12,5%": "mười hai phẩy năm phần trăm",
    "5km": "năm ki lô mét",
    "36°C": "ba mươi sáu độ xê",
    "60 km/h": "sáu mươi ki lô mét trên giờ",
    "16 GB": "mười sáu gi ga bai",
    "10-20": "mười đến hai mươi",
    "1/2": "một phần hai",
    "3/4": "ba phần tư",
    "192.168.1.1": "một chín hai chấm một sáu tám chấm một chấm một",
    "1.2.3": "một chấm hai chấm ba",
    "1st": "thứ nhất",
    "-5": "âm năm",
    "0,05": "không phẩy không năm",
}


@pytest.mark.parametrize("text,words", CASES.items())
def test_verbalize(text, words):
    assert read(text) == words


def test_cue_words_change_the_reading():
    assert read("5/10", prev="ngày") == "năm tháng mười"
    assert read("4", prev="tháng") == "tư" and read("12", prev="tháng") == "mười hai"
    assert read("1", prev="thứ") == "nhất" and read("4", prev="thứ") == "tư"


def test_identifiers_are_read_digit_by_digit():
    assert read("0123456789") == "không một hai ba bốn năm sáu bảy tám chín"
    assert read("1234567890123") == "một hai ba bốn năm sáu bảy tám chín không một hai ba"


def test_money_with_symbols():
    assert read("$1,234.50") == "một nghìn hai trăm ba mươi bốn chấm năm mươi đô la"
    assert read("€5") == "năm ơ rô"


def test_email_and_url_pieces():
    assert read("a.b@example.com").endswith("a còng example chấm com")
    assert read("https://www.thongbao.vn/a") == "www chấm thong bao chấm vn gạch chéo a"


def test_invalid_date_falls_back_to_dotted():
    assert read("2.0.14") == "hai chấm không chấm mười bốn"
