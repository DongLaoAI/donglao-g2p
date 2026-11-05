"""The native (Rust) core and its binary dictionary: same answers as the Python code, whatever the input."""
import random

import pytest

from donglaog2p import G2P, dictbuild, native
from donglaog2p.en.lexicon import Lexicon
from test_pipeline import SENTENCES

pytestmark = pytest.mark.skipif(native.find_cargo() is None, reason="no cargo (Rust toolchain)")

MARKS = [{}, {"syllable_marks": True, "lang_marks": True}, {"word_marks": False}, {"syllable_marks": True, "word_marks": False}]


@pytest.fixture(scope="module")
def build_dir(tmp_path_factory):
    return native.build(tmp_path_factory.mktemp("native"))


@pytest.fixture(scope="module")
def python_g2p():
    return G2P(en_model=None, native=False)


@pytest.fixture(scope="module")
def native_g2p(build_dir):
    g = G2P(en_model=None, native=build_dir)
    assert g._native is not None, g.native_status
    return g


def outcome(function, *args, **kwargs):
    try:
        return function(*args, **kwargs)
    except Exception as error:  # the two paths must also fail the same way
        return f"raised {type(error).__name__}"


def test_status_and_modes(build_dir, native_g2p):
    assert native_g2p.native_status.startswith("native")
    assert G2P(en_model=None, native=False).native_status == "disabled"
    assert G2P(en_model=None, native=None)._native is None


def test_no_build_means_python_unless_it_is_required(tmp_path, monkeypatch):
    g = G2P(en_model=None, native=tmp_path)  # a directory with no build: the Python code runs, same answers
    assert g._native is None and "no build" in g.native_status
    assert g.phones("xin chào") == "s i n ˧ | tɕ aː w ˨˩"
    monkeypatch.setattr(native, "BUILD_DIR", tmp_path)
    assert G2P(en_model=None)._native is None  # "auto" falls back quietly
    with pytest.raises(RuntimeError, match="no build"):
        G2P(en_model=None, native=True)  # "True" insists


def test_a_build_for_other_options_is_stale(build_dir):
    g = G2P(en_model=None, native=build_dir, glottal_onset=True)
    assert g._native is None and "stale" in g.native_status
    assert g.phones("anh").startswith("ʔ")  # and it still reads correctly, in Python


def test_header_fingerprint_matches_this_checkout(build_dir):
    stored, glottal = dictbuild.read_fingerprint(build_dir / native.DICTIONARY)
    assert stored == dictbuild.fingerprint(Lexicon(), False) and glottal is False
    with pytest.raises(ValueError):
        dictbuild.read_fingerprint(build_dir / native.LIBRARY)


@pytest.mark.parametrize("default_lang", ["vi", "en"])
@pytest.mark.parametrize("text", SENTENCES)
def test_convert_equals_python_on_normalised_sentences(build_dir, default_lang, text):
    n, p = G2P(en_model=None, native=build_dir, default_lang=default_lang), G2P(en_model=None, native=False, default_lang=default_lang)
    tagged = p.normalize(text)
    for marks in MARKS:
        assert n.convert(tagged, **marks) == p.convert(tagged, **marks)
    assert n.phones(text) == p.phones(text)


POOL = [
    "xin", "chào", "Việt", "NAM", "Đà", "ĐÀ", "Nẵng", "hello", "World", "I", "live", "read", "lead", "close", "don't", "DON'T",
    "o'clock", "rock’n", "’", "‘", "…", "...", ",", ".", "?", "!", ";", ":", "1", "23", "@", "#", "_", "-", "—", '"',
    "<en>", "</en>", "<vi>", "</vi>", "<EN>", "<spell>OTP</spell>", "<spell>a1</spell>", "<spell></spell>",
    '<phoneme ph="k a ˧">ca</phoneme>', '<phoneme ph="k a 9">x</phoneme>', '<phoneme ph="s k aɪ · f oʊ n" src="user">WF</phoneme>',
    "<phoneme>", "<spell>", "</spell>", "<en", "<", ">", "Café", "naïve", "Zürich", "ệ", "hoà", "hòa", "quý", "qúy",
    "ðiện", "ß", "İ", "日本", "😀", " ", "​", "٣", "²", "the", "a", "to", "market", "xyzzyq", "skyphone", "vietinbank",
    "walking", "dogs", "ngày", "bảy", "khuya", "nguyen", "tien", "uống", "Ư", "ƯƠNG",
]


@pytest.mark.parametrize("default_lang", ["vi", "en"])
def test_convert_equals_python_on_random_tagged_strings(build_dir, default_lang):
    n, p = G2P(en_model=None, native=build_dir, default_lang=default_lang), G2P(en_model=None, native=False, default_lang=default_lang)
    rnd = random.Random(11)
    for _ in range(3000):
        text = "".join(rnd.choice(POOL) + rnd.choice([" ", " ", "", ", "]) for _ in range(rnd.randint(1, 9)))
        marks = rnd.choice(MARKS)
        assert outcome(n.convert, text, **marks) == outcome(p.convert, text, **marks), text


def test_every_dictionary_word_reads_the_same_in_rust_and_python(build_dir, native_g2p, python_g2p):
    words = sorted(Lexicon().entries)
    rnd = random.Random(3)
    sample = rnd.sample(words, 4000) + ["live", "read", "lead", "polish", "record", "present", "the", "a"]
    for word in sample:
        tagged = f"<en>{word}</en>"
        assert native_g2p.convert(tagged, syllable_marks=True) == python_g2p.convert(tagged, syllable_marks=True), word


def test_every_vietnamese_syllable_spelling_reads_the_same(native_g2p, python_g2p):
    surfaces = dictbuild.vietnamese_surfaces()
    assert len(surfaces) > 10_000
    for surface in random.Random(5).sample(surfaces, 4000):
        assert native_g2p.convert(surface) == python_g2p.convert(surface), surface
    for must in ("hòa", "hoà", "quý", "qúy", "giêng", "giếng", "nghiêng", "khuya", "nguyen", "việt"):
        assert must in surfaces


def test_text_outside_the_core_is_refused_and_still_read(native_g2p, python_g2p):
    core = native_g2p._native
    assert core.convert("日本語".encode(), 0, 4) is None  # outside ASCII and Latin letters
    assert core.convert("Việt".encode(), 0, 4) is None  # decomposed accents
    for text in ("日本語 xin chào", "Việt Nam", "ß İ", "a b"):
        assert native_g2p.convert(text) == python_g2p.convert(text)


def test_words_the_core_cannot_decide_come_back_as_misses(native_g2p):
    core = native_g2p._native
    out, misses = core.convert(b"<en>I live in xyzzyq</en>", 0, 4)
    assert [m[0] for m in misses] == [native.MISS_WORD, native.MISS_WORD]  # live (heteronym) and xyzzyq (unknown)
    live = misses[0]
    assert live[8] == 0 and live[4] >= 0 and live[6] >= 0  # not the first word; "I" before it and "in" after it are English
    assert misses[1][6] == -1  # nothing after the last word
    out, misses = core.convert(b"xin <spell>OTP</spell> 12 <phoneme ph=\"k a \xcb\xa7\">ca</phoneme>", 0, 4)
    assert [m[0] for m in misses] == [native.MISS_SPELL, native.MISS_DIGITS, native.MISS_PHONEME]


def test_neighbours_and_sentence_start_reach_the_python_side(native_g2p, python_g2p):
    for text in ("<en>a live show</en>", "<en>I live here.</en>", "<en>Polish people. Please polish it.</en>",
                 "<en>Polish</en> xin <en>polish</en>"):
        assert native_g2p.convert(text) == python_g2p.convert(text), text


def test_long_text_grows_the_buffers(native_g2p, python_g2p):
    text = " ".join(["<en>antidisestablishmentarianism</en> hello, world."] * 3000)
    assert native_g2p.convert(text) == python_g2p.convert(text)


def test_workers_with_the_native_core(native_g2p, python_g2p):
    texts = (SENTENCES * 120)[:2600]
    assert native_g2p.phones(texts, workers=3) == [python_g2p.phones(t) for t in texts]


def test_the_core_survives_hostile_bytes(native_g2p):
    core = native_g2p._native
    rnd = random.Random(1)
    for _ in range(3000):
        data = bytes(rnd.randrange(256) for _ in range(rnd.randint(0, 60)))
        result = core.convert(data, rnd.randint(0, 1), rnd.randint(0, 7))  # must return, never crash
        assert result is None or isinstance(result[0], bytes)
    assert core.convert(b"", 0, 4) == (b"", [])


def test_several_threads_share_one_core(native_g2p, python_g2p):
    """The C call keeps no state between calls and each thread has its own buffers."""
    from concurrent.futures import ThreadPoolExecutor

    texts = [python_g2p.normalize(t) for t in (SENTENCES * 40)]
    expected = [python_g2p.convert(t) for t in texts]
    core = native_g2p._native
    with ThreadPoolExecutor(8) as pool:
        got = list(pool.map(native_g2p.convert, texts))
    assert got == expected
    # raw core calls from threads, large and small inputs interleaved (buffers grow per thread)
    inputs = [b"xin ch\xc3\xa0o", b"<en>hello world</en> " * 400, b"a"]
    with ThreadPoolExecutor(8) as pool:
        results = list(pool.map(lambda data: core.convert(data, 0, 4), inputs * 200))
    assert results[:3] == [core.convert(d, 0, 4) for d in inputs]
    assert all(r == results[i % 3] for i, r in enumerate(results))
