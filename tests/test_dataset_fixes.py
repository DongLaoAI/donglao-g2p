"""Rules found by reading the text of the TTS corpora (web text with digits, domains, sizes, ranges). Readings are unambiguous Vietnamese
written by the developer; they have not been checked by a second native speaker."""
import re

import pytest

from donglaog2p import G2P
from conftest import words_with_language


@pytest.fixture(scope="module")
def g2p():
    return G2P()


def clean(text: str) -> str:
    return re.sub(r"</?(?:spell|en|vi)>", "", text)


@pytest.mark.parametrize("text,expected", [
    ("xem tại quocluat.vn để biết", "xem tại quoc luat chấm <spell>vn</spell> để biết"),
    ("báo dantri.com.vn hôm nay", "báo dan tri chấm com chấm <spell>vn</spell> hôm nay"),
    ("đặt phòng qua Hotels.com bằng thẻ", "đặt phòng qua Hotels chấm com bằng thẻ"),
    ("trang quocluat.vn/van-ban mới", "trang quoc luat chấm <spell>vn</spell> gạch chéo van gạch ngang ban mới"),
    ("mua ở shopee.vn nhé", "mua ở shopee chấm <spell>vn</spell> nhé"),
    ("vào 24h.com.vn xem", "vào hai mươi bốn <spell>h</spell> chấm com chấm <spell>vn</spell> xem"),
])
def test_bare_domains_are_read_with_chấm(g2p, text, expected):
    assert re.sub(r"</?en>", "", g2p.normalize(text)) == expected


def test_a_word_before_a_dot_is_not_a_domain(g2p):
    assert "chấm" not in g2p.normalize("Nhà cung cấp.com không phải tên miền")
    assert "chấm" not in g2p.normalize("Hôm nay xong rồi. Net ở đâu?")


@pytest.mark.parametrize("text,expected", [
    ("diễn ra từ ngày 12 - 15/7 tại", "diễn ra từ ngày mười hai đến mười lăm tháng bảy tại"),
    ("vòng đấu từ ngày 15-21/3 của", "vòng đấu từ ngày mười lăm đến hai mươi mốt tháng ba của"),
    ("hạn nhập học 25/08- 01/06 hàng năm", "hạn nhập học ngày hai mươi lăm tháng tám đến ngày một tháng sáu hàng năm"),
    ("công thức 5-1/2 inch", "công thức năm và một phần hai inch"),
    ("máy biến áp 1000-22/0.4 loại", "máy biến áp một nghìn đến hai mươi hai trên không chấm bốn loại"),
])
def test_day_ranges_and_mixed_numbers(g2p, text, expected):
    assert clean(g2p.normalize(text)) == expected


@pytest.mark.parametrize("text,expected", [
    ("kích thước 4x15cm và 20 x 30 cm", "kích thước bốn nhân mười lăm xen ti mét và hai mươi nhân ba mươi xen ti mét"),
    ("nhà 5x20m đẹp", "nhà năm nhân hai mươi mét đẹp"),
    ("tỉ lệ 16:9 và 1:1", "tỉ lệ mười sáu trên chín và một trên một"),
    ("lúc 14:45 và 8:30", "lúc mười bốn giờ bốn mươi lăm phút và tám giờ ba mươi phút"),  # a time still reads as a time
    ("giảm 50% - 70% hôm nay", "giảm năm mươi phần trăm đến bảy mươi phần trăm hôm nay"),
    ("giá 100.000đ - 200.000đ mỗi", "giá một trăm nghìn đồng đến hai trăm nghìn đồng mỗi"),
    ("nặng 5kg-10kg", "nặng năm ki lô gam đến mười ki lô gam"),
    ("hai bên - 5 người", "hai bên, năm người"),  # a dash between a word and a number stays a pause
])
def test_sizes_ratios_and_ranges_with_units(g2p, text, expected):
    assert clean(g2p.normalize(text)) == expected


def test_english_reads_the_same_patterns_in_english():
    en = G2P(language="en")
    assert clean(en.normalize("size 4x15cm")) == "size four by fifteen centimeters"
    assert clean(en.normalize("ratio 16:9")) == "ratio sixteen to nine"
    assert clean(en.normalize("see example.com/page now")) == "see example dot com slash page now"
    assert clean(en.normalize("30% - 50%")) == "thirty percent to fifty percent"


@pytest.mark.parametrize("run,expected", [
    ("muathuoctot", ("mua", "thuoc", "tot")),
    ("banggiachudautu", ("bang", "gia", "chu", "dau", "tu")),
    ("thegioididong", ("the", "gioi", "di", "dong")),
    ("quocluat", ("quoc", "luat")),
    ("thongbao", ("thong", "bao")),
    ("hanoi", ("ha", "noi")),
])
def test_accent_free_runs_are_cut_into_the_most_frequent_syllables(run, expected):
    vi = G2P(language="vi")
    assert vi.phones(run) == vi.phones(" ".join(expected))


@pytest.mark.parametrize("word", ["tuan", "luat", "huan", "xuat", "khuat", "nhuan"])
def test_accent_free_uan_uat_are_syllables(word):
    phones = G2P(language="vi").phones(word)
    assert " " not in phones and "w" in phones  # one syllable with a /w/ glide
    assert G2P(language="vi").phones("quan") == "kwaːn"  # qu keeps its own /w/


def test_a_name_with_ang_after_u_is_not_a_syllable():
    assert " " in G2P(language="vi").phones("huang")  # read as two syllables: hu ang


@pytest.mark.parametrize("text,english", [
    ("Cô chạy but chooses a steady pace so that her body adapts với thời tiết", "but chooses a steady pace so that her body adapts"),
    ("Cô tiết kiệm. She saves money so she can go nơi xa", "She saves money so she can go"),
    ("Many people do not know that he likes it nhưng không sao", "Many people do not know that he likes it"),
])
def test_do_and_so_between_english_words_are_english(g2p, text, english):
    assert f"<en>{english}</en>" in g2p.normalize(text)


@pytest.mark.parametrize("text", ["Việc này do nhiều người làm", "Facebook do Mark Zuckerberg sáng lập", "Samsung Galaxy do Hàn Quốc sản xuất",
                                  "so với năm ngoái, doanh thu tăng"])
def test_do_and_so_stay_vietnamese_in_vietnamese_sentences(g2p, text):
    assert not re.search(r"<en>[^<]*\b(?:do|so)\b[^<]*</en>", g2p.normalize(text).replace("Mark Zuckerberg", "")), g2p.normalize(text)


@pytest.mark.parametrize("text,expected", [
    ("RAM 8GB và 1 GB", "RAM tám gigabytes và một gigabyte"),
    ("pin 5000mAh, mạng 100 Mbps", "pin năm nghìn milliamp hours mạng một trăm megabits per second"),
    ("chip 3,2 GHz", "chip ba phẩy hai gigahertz"),
    ("dịch Covid-19", "dịch Covid mười chín"),
])
def test_english_units_and_words_are_not_respelled_in_vietnamese(g2p, text, expected):
    out = clean(g2p.normalize(text)).replace(",", "")
    assert out == expected
    assert all(lang == "en" for word, lang in words_with_language(g2p, text) if word.lower() in ("gigabytes", "gigabyte", "covid", "gigahertz"))


def test_everyday_si_units_keep_their_vietnamese_names(g2p):
    assert clean(g2p.normalize("nặng 5kg, dài 3 km, rộng 20 cm")) == "nặng năm ki lô gam, dài ba ki lô mét, rộng hai mươi xen ti mét"


@pytest.mark.parametrize("text,expected", [
    ("Hotline 80/147 phường 5", "tám mươi trên một trăm bốn mươi bảy"),
    ("Tỷ lệ 3/4 học sinh", "ba phần tư"),
    ("Doanh thu Q3/2023 tăng", "quý ba năm hai nghìn không trăm hai mươi ba"),
    ("Quý 2/2024 tăng", "Quý hai năm hai nghìn không trăm hai mươi bốn"),
    ("Giá 2,270 đồng", "hai nghìn hai trăm bảy mươi đồng"),
    ("hơn 18,000 USD", "mười tám nghìn đô la mỹ"),
    ("là 0,63 và 1,5 kg", "không phẩy sáu mươi ba và một phẩy năm"),
    ("đo 2,588 đến 1,806 triệu", "hai phẩy năm tám tám đến một phẩy tám không sáu"),
    ("Phim THE END rất hay", "THE END"),
    ("Màn hình LED rất đẹp", "LED"),
    ("Địa chỉ ĐT: 028 3822 1234 liên hệ", "điện thoại không hai tám"),
    ("ĐC: Tầng 4, số 35A", "địa chỉ Tầng bốn"),
    ("Tôi đc đi chơi", "được đi chơi"),
])
def test_review_fixes(g2p, text, expected):
    assert expected in clean(g2p.normalize(text)).replace(".", "")


def test_caps_words_are_not_spelled(g2p):
    out = g2p.normalize("Phim THE END rất hay và Màn hình LED")
    assert "<spell>THE" not in out and "<spell>LED" not in out
    assert "<spell>CPU</spell>" in g2p.normalize("Công ty ABC và CPU")
