import pytest

from donglaog2p.en import arpabet, heteronyms
from donglaog2p.en import numbers as nw
from donglaog2p.en.lexicon import Lexicon
from donglaog2p.en.verbalize import EnVerbalizer
from donglaog2p.segment import Tagger
from donglaog2p.tables import Tables
from donglaog2p.words import Context

LEX = Lexicon()


def test_arpabet_to_ipa_with_stress_at_syllable_start():
    assert [list(s) for s in arpabet.to_syllables("HH AH0 L OW1")] == [["h", "ə"], ["ˈ", "l", "oʊ"]]
    assert [list(s) for s in arpabet.to_syllables("F AE1 M AH0 L IY0")] == [["ˈ", "f", "æ"], ["m", "ə"], ["l", "i"]]
    assert [list(s) for s in arpabet.to_syllables("ER0 B AE2 N")] == [["ɚ"], ["ˌ", "b", "æ", "n"]]


def test_maximal_onset_syllabification():
    # "s t r" is a legal onset, "k t" is not
    assert [list(s) for s in arpabet.to_syllables("AH0 S T R EH1 T")][1][:3] == ["ˈ", "s", "t"]
    assert [list(s) for s in arpabet.to_syllables("AE1 K T ER0")] == [["ˈ", "æ", "k"], ["t", "ɚ"]]


def test_every_symbol_maps_into_the_vocabulary():
    from donglaog2p import phoneset

    for symbol in arpabet.SYMBOLS:
        for stress in (0, 1, 2):
            assert arpabet.ipa(symbol, stress) in phoneset.VOCAB


def test_demote_primary_stress():
    assert arpabet.demote_primary("K L AW1 D S ER1 V AH0 S") == "K L AW2 D S ER2 V AH0 S"


def test_dictionary_entry_wins_over_inflection():
    assert LEX.lookup("hello") == ("HH AH0 L OW1", "lexicon")
    assert LEX.lookup("dogs")[1] == "lexicon"


@pytest.mark.parametrize("word,pron", [
    ("walking", "W AO1 K IH0 NG"), ("walked", "W AO1 K T"), ("dogs", "D AO1 G Z"), ("wishes", "W IH1 SH IH0 Z"),
    ("tried", "T R AY1 D"), ("stopped", "S T AA1 P T"), ("wanted", "W AA1 N T IH0 D"), ("happily", "HH AE1 P AH0 L IY0"),
    ("john's", "JH AA1 N Z"), ("running", "R AH1 N IH0 NG"),
])
def test_inflection_is_derived_from_the_stem(word, pron):
    # take the word out of the dictionary so that only the stem plus a regular suffix can explain it
    lexicon = Lexicon()
    lexicon.entries.pop(word, None)
    assert lexicon.lookup(word) == (pron, "inflection")


def test_compound_splitting_needs_real_words():
    assert LEX.segment("finetune").startswith("F AY1 N")
    assert LEX.segment("xyzzyq") is None
    assert LEX.segment("vpbank") is None  # "vp" is not a word of three letters


def test_known():
    assert LEX.known("hello") and LEX.known("walking")
    assert not LEX.known("xyzzyq")


def test_heteronyms_by_context():
    assert heteronyms.choose("live", "i", None, False, False) == 1  # verb, L IH1 V
    assert heteronyms.choose("live", "a", "show", False, False) == 0  # adjective, L AY1 V
    assert heteronyms.choose("read", "have", None, False, False) == 0  # past, R EH1 D
    assert heteronyms.choose("read", "to", None, False, False) == 1  # present, R IY1 D
    assert heteronyms.choose("record", "the", None, False, False) == 1  # noun, stress on the first syllable
    assert heteronyms.choose("record", "to", None, False, False) == 0  # verb
    assert heteronyms.choose("polish", None, "people", False, False) == 1
    assert heteronyms.choose("polish", "the", None, False, True) == 1  # capitalised mid-sentence: the nationality
    assert heteronyms.choose("polish", "please", None, False, False) == 0
    assert heteronyms.choose("hello", None, None, False, False) is None


def test_heteronym_indexes_exist_in_the_dictionary():
    # every index the rules can return must point at a real CMUdict variant
    for word in ("live", "lives", "close", "read", "lead", "wound", "tear", "bass", "bow", "sow", "minute", "polish", "resume",
                 "invalid", "content", "record", "present", "object", "project", "contract", "permit", "subject", "produce",
                 "refuse", "desert", "abuse", "excuse", "use", "estimate", "moderate", "separate", "wind"):
        variants = LEX.variants(word)
        for cues in ((None, None, False, False), ("to", None, False, False), ("the", None, False, False), (None, "show", True, True)):
            index = heteronyms.choose(word, *cues)
            assert 0 <= index < len(variants), (word, cues, index, len(variants))


NUMBERS = {0: "zero", 13: "thirteen", 21: "twenty one", 100: "one hundred", 101: "one hundred one", 1234: "one thousand two hundred thirty four",
           1_000_000: "one million", 2_500_000_000: "two billion five hundred million"}


@pytest.mark.parametrize("n,words", NUMBERS.items())
def test_cardinal(n, words):
    assert nw.cardinal(n) == words


def test_ordinals_years_fractions():
    assert [nw.ordinal(n) for n in (1, 2, 3, 5, 8, 9, 12, 20, 21, 100)] == [
        "first", "second", "third", "fifth", "eighth", "ninth", "twelfth", "twentieth", "twenty first", "one hundredth"]
    assert nw.year(1999) == "nineteen ninety nine"
    assert nw.year(2005) == "two thousand five"
    assert nw.year(1905) == "nineteen oh five"
    assert nw.year(1900) == "nineteen hundred"
    assert nw.year(2025) == "twenty twenty five"
    assert nw.fraction(1, 2) == "one half" and nw.fraction(3, 4) == "three quarters" and nw.fraction(5, 8) == "five eighths"


E = EnVerbalizer(Tables())
ETAGGER = Tagger(units=E.unit_names, abbreviations=list(E.abbreviations))


def read(text, prev=None):
    out = []
    for seg in ETAGGER.tag(text).segments:
        if seg.kind not in ("word", "punct"):
            out.append(" ".join(w.text for w in E.verbalize(seg, Context("en", prev=prev, known_en=LEX.known))))
    return " ".join(out)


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
    assert read(text) == words


def test_year_after_a_cue_and_slash_date_after_a_cue():
    assert read("2025", prev="in") == "twenty twenty five"
    assert read("2025") == "two thousand twenty five"
    assert read("10/31", prev="on") == "october thirty first"
    assert read("3/4") == "three quarters"


def test_email_url_pieces():
    assert read("support@example.com") == "support at example dot com"
    assert read("https://www.example.com/path?x=1") == "www dot example dot com slash path"


@pytest.mark.parametrize("sentence,word,expected", [
    ("a convert", "convert", "ˈ k ɑ n v ɚ t"), ("to convert files", "convert", "k ə n ˈ v ɝ t"),
    ("an increase in prices", "increase", "ˈ ɪ n ˌ k ɹ i s"), ("prices will increase", "increase", "ˌ ɪ n ˈ k ɹ i s"),
    ("the conflict ended", "conflict", "ˈ k ɑ n f l ɪ k t"), ("they conflict with it", "conflict", "k ə n ˈ f l ɪ k t"),
    ("a good protest", "protest", "ˈ p ɹ oʊ ˌ t ɛ s t"), ("to protest it", "protest", "p ɹ ə ˈ t ɛ s t"),
    ("an appropriate answer", "appropriate", "ə ˈ p ɹ oʊ p ɹ i ə t"), ("to appropriate funds", "appropriate", "ə ˈ p ɹ oʊ p ɹ i ˌ eɪ t"),
    ("update the file", "update", "ə p ˈ d eɪ t"), ("the update is out", "update", "ˈ ʌ p ˌ d eɪ t"),
])
def test_new_noun_verb_pairs_are_read_by_context(sentence, word, expected):
    from donglaog2p import G2P

    result = G2P(en_model=None, native=False).phonemize(sentence)
    token = next(t for t in result.tokens if t.text == word)
    assert " ".join(token.phones) == expected
