"""The rules added for production text: each one with the sentence that showed it was missing."""
import pytest

from donglaog2p import G2P


@pytest.fixture(scope="module")
def vi():
    return G2P()


@pytest.fixture(scope="module")
def en():
    return G2P(language="en")


@pytest.mark.parametrize("text,expected", [
    # a code is read digit by digit; other numbers are not
    ("Mã OTP của bạn là 482910.", "Mã <spell>OTP</spell> của bạn là bốn tám hai chín một không."),
    ("Mật khẩu là 123456.", "Mật khẩu là một hai ba bốn năm sáu."),
    ("Mã 1234 hết hạn.", "Mã một hai ba bốn hết hạn."),
    ("Sinh năm 1990 tại Hà Nội.", "Sinh năm một nghìn chín trăm chín mươi tại Hà Nội."),
    # the slash
    ("Hết hạn 31/12.", "Hết hạn ngày ba mươi mốt tháng mười hai."),
    ("Ngày 5/10 nhé.", "Ngày năm tháng mười nhé."),
    ("Còn 1/2 chai và 3/4 ly.", "Còn một phần hai chai và ba phần tư ly."),
    ("Phục vụ 24/7.", "Phục vụ hai mươi bốn trên bảy."),
    ("Số 123/4A Nguyễn Trãi.", "Số một trăm hai mươi ba trên bốn <spell>A</spell> Nguyễn Trãi."),
    ("Nghị định 91/2020/NĐ-CP.", "Nghị định chín mươi mốt trên hai nghìn không trăm hai mươi trên <spell>NĐ</spell> <spell>CP</spell>."),
    # floors and flats are not amperes, K is thousands, ranges say "đến"
    ("Tầng 12A.", "Tầng mười hai <spell>A</spell>."),
    ("Nguồn 220V 5A.", "Nguồn hai trăm hai mươi vôn năm am pe."),
    ("Có 1.2K lượt, 500K đơn.", "Có một phẩy hai nghìn lượt, năm trăm nghìn đơn."),
    ("Từ 8h-17h hàng ngày.", "Từ tám giờ đến mười bảy giờ hàng ngày."),
    ("Mở 8h-17h.", "Mở từ tám giờ đến mười bảy giờ."),
    ("Tấm 3x4.", "Tấm ba nhân bốn."),
    ("Nhiệt độ −5°C đến 35°C, giảm -10%.", "Nhiệt độ âm năm độ xê đến ba mươi lăm độ xê, giảm âm mười phần trăm."),
    ("Phiên bản v2.0.1.", "Phiên bản phiên bản hai chấm không chấm một."),
    ("Thập niên 1990s.", "Thập niên thập niên chín mươi."),
    # Roman numerals after a word that says so, otherwise acronyms
    ("Thế kỷ XXI, quý II, chương IV.", "Thế kỷ hai mươi mốt, quý hai, chương bốn."),
    ("Quý I năm nay.", "Quý một năm nay."),
    ("Cổ phiếu XXI tăng.", "Cổ phiếu <spell>XXI</spell> tăng."),
    # slang and loanwords
    ("Nó ko đi, đc không?", "Nó không đi, được không?"),
    ("Mua tivi, axit, canxi, 5 kg.", "Mua ti vi, a xít, can xi, năm ki lô gam."),
])
def test_vietnamese_rules(vi, text, expected):
    assert vi.normalize(text) == expected


@pytest.mark.parametrize("text,expected", [
    ("Your code is 482910.", "Your code is four eight two nine one zero."),
    ("The year 2025 and 1990s.", "The year twenty twenty five and nineteen nineties."),
    ("In the '80s and 2000s.", "In the eighties and two thousands."),
    ("Call 1-800-555-0199.", "Call one eight zero zero five five five zero one nine nine."),
    ("Use v2.0.1 now.", "Use version two point zero point one now."),
    ("It is 12 x 3 and 1920x1080.", "It is twelve times three and one thousand nine hundred twenty by one thousand eighty."),
    ("Open 9:00-17:00.", "Open nine o'clock to seventeen o'clock."),
    ("It was −5°C and down −12%.", "It was minus five degrees Celsius and down minus twelve percent."),
    ("Louis XIV, Chapter IV, World War II.", "Louis the fourteenth, Chapter four, World War two."),
    ("Part I of the book.", "Part I of the book."),
    ("See Fig. 2 on pp. 45-67.", "See figure two on pages forty five to sixty seven."),
    ("It cost 5 kg vs 3 km.", "It cost five kilograms versus three kilometers."),
    ("Mustian KM and Alfano CM.", "Mustian KM and Alfano CM."),  # author initials, not kilometers
])
def test_english_rules(en, text, expected):
    assert en.normalize(text) == expected


def test_numbers_and_codes_follow_the_language_of_the_sentence(vi, en):
    assert vi.normalize("Hotline 1900 6868 hoặc gọi 0909 123 456.").count("<en>") == 1  # only the word Hotline is English
    assert "một chín không không" in vi.normalize("Hotline 1900 6868 hoặc gọi 0909 123 456.")
    assert "mười lăm" in vi.normalize("iPhone 15 Pro Max giá rẻ.")  # not "fifteen": the sentence is Vietnamese
    assert en.normalize("Buy 2 phones now").endswith("two phones now")  # an English sentence keeps English numbers
    assert vi.normalize("I have 2 phones.") == "<en>I have two phones.</en>"


def test_a_sentence_is_detected_on_its_own(vi):
    out = vi.normalize("Tôi đã xong. How do I start investing? Cảm ơn.")
    assert "<en>How do I start investing?</en>" in out


def test_function_words_have_weak_forms_except_at_the_end_of_a_phrase(en):
    assert en.phones("I want to go to the store.") == "aɪ wɑːnt tə ɡoʊ tə ðə stɔːr."
    assert en.phones("I want to.") == "aɪ wɑːnt tuː."
    assert en.phones("What do you want to do?") == "wʌt duː juː wɑːnt tə duː."
    assert en.phones("a cup of tea and some of them") == "ə kʌp əv tiː ənd səm əv ðɛm"  # the last word of the text is strong
    assert en.phones("Salt, or pepper, from us.").split(", ")[0] == "sɔːlt"  # a word before a comma is strong too


def test_british_spellings_read_like_the_american_ones(en):
    for british, american in (("colourful", "colorful"), ("organised", "organized"), ("analyse", "analyze"), ("leukaemia", "leukemia")):
        assert en.phones(british) == en.phones(american), british


def test_lookalike_letters_are_folded(vi):
    assert vi.phones("ᴄó ᴠà ṉɡười") == vi.phones("có và người")
    assert vi.phones("К сожалению") == ""  # Russian is not touched
    assert vi.phones("cαo") == vi.phones("cao")  # a Greek letter inside a Latin word


def test_punctuation_is_written_as_a_comma_or_a_full_stop(vi):
    assert vi.phones("Chào, bạn?") == "caːw2, ɓaːn5."
    assert vi.phones("a; b: c!") == "aː. ɓe. se."
    assert vi.phones("...") == "." and vi.phones("") == ""
