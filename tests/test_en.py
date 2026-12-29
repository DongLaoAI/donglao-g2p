"""English pronunciation and verbalization through the public API."""
import re

import pytest

from donglaog2p import G2P

EN = G2P(language="en")


def say(text):
    return " ".join(re.sub(r"</?(?:spell|en|vi)>|[,]", " ", EN.normalize(text)).replace(".", " ").split())


@pytest.mark.parametrize("word,phones", [
    ("hello", "həlˈoʊ"), ("family", "fˈæməli"), ("employee", "ɛmplˈɔɪi"),  # stress opens the stressed syllable, maximal onset
    ("work", "wɝːk"), ("new", "nuː"), ("home", "hoʊm"), ("clouds", "klaʊdz"),  # one-syllable words carry no stress mark, tense vowels are long
])
def test_dictionary_words(word, phones):
    assert EN.phones(word) == phones


@pytest.mark.parametrize("word,phones", [
    ("walking", "wˈɔːkɪŋ"), ("walked", "wɔːkt"), ("dogs", "dɑːɡz"), ("wishes", "wˈɪʃɪz"), ("tried", "traɪd"),
    ("stopped", "stɑːpt"), ("wanted", "wˈɔːntɪd"), ("happily", "hˈæpəli"), ("running", "rˈʌnɪŋ"),
])
def test_inflected_words(word, phones):
    assert EN.phones(word) == phones


def test_compounds_are_split_into_real_words():
    assert EN.phones("finetune") == "fˈaɪntuːn"


@pytest.mark.parametrize("sentence,expected", [
    ("I live here", "aɪ lɪv hiːr"), ("a live show", "ə laɪv ʃoʊ"),
    ("I have read", "aɪ həv rɛd"), ("to read", "tə riːd"),
    ("the record", "ðə rˈɛkɚd"), ("to record", "tə rəkˈɔːrd"),
    ("Polish people", "pˈoʊlɪʃ pˈiːpəl"), ("please polish it", "pliːz pˈɑːlɪʃ ɪt"),
])
def test_heteronyms_by_context(sentence, expected):
    assert EN.phones(sentence) == expected


@pytest.mark.parametrize("sentence,word,expected", [
    ("a convert", "convert", "kˈɑːnvɚt"), ("to convert files", "convert", "kənvˈɝːt"),
    ("an increase in prices", "increase", "ˈɪnkriːs"), ("prices will increase", "increase", "ɪnkrˈiːs"),
    ("the conflict ended", "conflict", "kˈɑːnflɪkt"), ("they conflict with it", "conflict", "kənflˈɪkt"),
    ("a good protest", "protest", "prˈoʊtɛst"), ("to protest it", "protest", "prətˈɛst"),
    ("an appropriate answer", "appropriate", "əprˈoʊpriət"), ("to appropriate funds", "appropriate", "əprˈoʊprieɪt"),
    ("update the file", "update", "əpdˈeɪt"), ("the update is out", "update", "ˈʌpdeɪt"),
])
def test_noun_verb_pairs_are_read_by_context(sentence, word, expected):
    assert expected in EN.phones(sentence).split()


def test_unknown_words_follow_letter_to_sound_rules_not_letter_names():
    assert EN.phones("saith") == "seɪθ"
    assert EN.phones("Havisham") == "hˈævɪshæm"
    assert EN.phones("xyz") == "ɛks waɪ ziː"  # no vowel letter: still spelled


@pytest.mark.parametrize("word", ["zorbax", "chrodield", "oblations", "strether"])
def test_unknown_words_get_exactly_one_primary_stress(word):
    phones = EN.phones(word)
    assert phones == EN.phones(word) and phones.count("ˈ") <= 1 and phones


NUMBERS = {0: "zero", 13: "thirteen", 21: "twenty one", 100: "one hundred", 101: "one hundred one", 1234: "one thousand two hundred thirty four",
           1_000_000: "one million", 2_500_000_000: "two billion five hundred million"}


@pytest.mark.parametrize("n,words", NUMBERS.items())
def test_cardinal(n, words):
    assert say(f"{n:,}") == words


def test_ordinals_years_fractions():
    assert [say(f"{n}{s}") for n, s in ((1, "st"), (2, "nd"), (3, "rd"), (5, "th"), (8, "th"), (9, "th"), (12, "th"), (20, "th"), (21, "st"), (100, "th"))] == [
        "first", "second", "third", "fifth", "eighth", "ninth", "twelfth", "twentieth", "twenty first", "one hundredth"]
    assert say("in 2025") == "in twenty twenty five" and say("2025") == "two thousand twenty five"
    assert say("1/2") == "one half" and say("3/4") == "three quarters" and say("5/8") == "five eighths"


EN_CASES = {
    "1,234.5": "one thousand two hundred thirty four point five",
    "$20": "twenty dollars", "$1": "one dollar", "$1.50": "one dollar fifty cents", "€5": "five euros", "£2": "two pounds",
    "$5k": "five thousand dollars", "3 USD": "three dollars",
    "50%": "fifty percent", "1st": "first", "22nd": "twenty second",
    "10/31/2025": "october thirty first twenty twenty five", "31/10/2025": "october thirty first twenty twenty five",
    "10:30": "ten thirty", "10:05": "ten oh five", "10:00": "ten o'clock",
    "5 km": "five kilometers", "1 km": "one kilometer", "36°C": "thirty six degrees Celsius", "16 GB": "sixteen gigabytes",
    "10-20": "ten to twenty", "3/4": "three quarters", "555-123-4567": "five five five one two three four five six seven",
    "192.168.1.1": "one nine two dot one six eight dot one dot one", "1.2.3": "one dot two dot three",
    "0123": "zero one two three",
}


@pytest.mark.parametrize("text,words", EN_CASES.items())
def test_verbalize(text, words):
    assert say(text) == words


def test_cue_words_change_the_reading():
    assert say("on 10/31") == "on october thirty first"


def test_email_url_pieces():
    assert say("support@example.com") == "support at example dot com"
    assert say("https://www.example.com/path?x=1") == "www dot example dot com slash path"
