"""Maths expressions and chemical formulas."""
import pytest

from donglaog2p import G2P

g2p = G2P()


@pytest.mark.parametrize("text, spoken", [
    ("x² - 4x + 4 = 0", "ích bình phương trừ bốn ích cộng bốn bằng không"),
    ("a³ + b³", "a lập phương cộng bê lập phương"),
    ("√16 = 4", "căn bậc hai mười sáu bằng bốn"),
    ("a ≤ b", "a nhỏ hơn hoặc bằng bê"),
    ("|x| < 5", "giá trị tuyệt đối của ích nhỏ hơn năm"),
    ("5! = 120", "năm giai thừa bằng một trăm hai mươi"),
    ("5-3=2", "năm trừ ba bằng hai"),
    ("3/4 + 1 = x", "ba phần tư cộng một bằng ích"),
    ("10⁶ đồng", "mười mũ sáu đồng"),
    ("log₂8 = 3", "log cơ số hai của tám bằng ba"),
    ("m/s²", "mét trên giây bình phương"),
    ("H2O", "hát hai ô"),
    ("H₂O", "hát hai ô"),
    ("C6H12O6", "xê sáu hát mười hai ô sáu"),
    ("Ca(OH)2", "xê a, ô hát, hai"),
    ("SO4²⁻", "ét ô bốn hai trừ"),
    ("Na+", "nờ a cộng"),
    ("2H2 + O2 → 2H2O", "hai hát hai cộng ô hai đến hai hát hai ô"),
    ("pH = 7", "phê hát bằng bảy"),
])
def test_formula_is_read(text, spoken):
    assert g2p.normalize(text) == spoken


@pytest.mark.parametrize("text", [
    "Tỷ số 3-1", "xe VF8 và PS5", "chuẩn IP68", "H1N1 và U23", "vitamin B12", "hội chợ B2B (P2P)", "Kênh VTVCab K+",
    "Vui quá, chín! Đặt ngay 789bet!", "Ghi bàn: Mina (82')", "mua 900g+ tặng 20k+", "Bột 200 g (khoảng 1 chén)",
    "diện tích 50m2", "thể tích 3m³", "C++ và A+", "2H30 chiều",
])
def test_ordinary_text_is_not_a_formula(text):
    spoken = g2p.normalize(text)
    for formula_only in ("giai thừa", "ích", "ét ô", "hát hai", "phẩy của", "mờ lập phương"):
        assert f" {formula_only} " not in f" {spoken} ", spoken


def test_english_sentence_gets_english_names():
    assert "to the power two" in g2p.normalize("Let x^2 + 1 = 0 and solve.")


def test_normalized_text_gives_the_same_phones():
    text = "H2SO4 + 2NaOH → Na2SO4 + 2H2O"
    assert g2p.phones(g2p.normalize(text), normalized=True) == g2p.phones(text)
