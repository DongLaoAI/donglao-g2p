"""The Rust first half: same `normalize` as the Python code, or a clean hand-back to it."""
import random
import shutil
import subprocess
import sys
import threading
from pathlib import Path

import pytest

from donglaog2p import G2P, native
from donglaog2p.en.lexicon import Lexicon
from test_pipeline import SENTENCES

BUILD = native.BUILD_DIR
pytestmark = pytest.mark.skipif(
    native.find_cargo() is None or native.usable(BUILD, Lexicon(), False) is not None,
    reason="no Rust build matching the sources (python -m donglaog2p.native build)",
)

EXTRA = [
    "Giá 1.500.000đ, gọi 0903 123 456 lúc 9h30 ngày 5/11/2024.", "Meet me at 5 pm on Jan 3rd, 2024 for $1,250.50.",
    "Tôi dùng iPhone 15 Pro Max và Wi-Fi của FPT.", "Visit https://example.com/a?b=1 or mail me@example.org now.",
    "<en>hello</en> xin chào <spell>ABC</spell>", "<EN>Hello</EN> world", "", "   ", "Ａｂｃ ５",
]


@pytest.fixture(scope="module", params=[{}, {"default_lang": "en"}, {"numbers": "south"}], ids=["vi", "en", "south"])
def pair(request):
    rust = G2P(en_model=None, native=True, **request.param)
    assert rust._rs is not None, rust.native_status
    return rust, G2P(en_model=None, native=False, **request.param)


def test_sentences_and_examples(pair):
    rust, python = pair
    for text in list(SENTENCES) + EXTRA:
        assert rust.normalize(text) == python.normalize(text), text
        assert rust.phones(text) == python.phones(text), text


def test_fuzz(pair):
    rust, python = pair
    rng = random.Random(7)
    pieces = ["a", "B", "7", " ", ".", ",", "/", "đ", "ế", "$", "%", ":", "-", "<en>", "</en>", "<", "k", "pm", "19", "0", "\n", "ố"]
    for _ in range(3000):
        text = "".join(rng.choice(pieces) for _ in range(rng.randint(0, 24)))
        assert rust.normalize(text) == python.normalize(text), repr(text)


def test_handed_back_cases_still_agree(pair):
    rust, python = pair
    for text in ["Привет мир", "Hello <sub>x</sub> there", "a <phoneme ph=\"a\">b</phoneme>", "😀 ok", "x" * 50_000]:
        assert rust.normalize(text) == python.normalize(text), text[:40]


def test_unpaired_surrogate_goes_to_python(pair):
    rust, _ = pair
    assert rust._rs.normalize("a\ud800b") is None


def test_threads_agree(pair):
    rust, python = pair
    texts = SENTENCES * 20
    want = [python.normalize(t) for t in texts]
    got, errors = {}, []

    def work(k):
        try:
            got[k] = [rust.normalize(t) for t in texts]
        except Exception as error:  # pragma: no cover
            errors.append(error)

    threads = [threading.Thread(target=work, args=(k,)) for k in range(6)]
    [t.start() for t in threads]
    [t.join() for t in threads]
    assert not errors and all(v == want for v in got.values())


def test_user_lexicon_turns_rust_off(tmp_path):
    lexicon = tmp_path / "u.tsv"
    lexicon.write_text("skyphone\tany\talias\tsky phone\n", encoding="utf-8")
    g = G2P(en_model=None, native=True, user_lexicon=str(lexicon))
    assert g._rs is None and g._native is not None and "normalize in Python" in g.native_status
    assert g.normalize("dùng SkyPhone") == G2P(en_model=None, native=False, user_lexicon=str(lexicon)).normalize("dùng SkyPhone")


def test_stale_build_is_refused(tmp_path):
    for name in (native.LIBRARY, native.DICTIONARY):
        shutil.copy2(BUILD / name, tmp_path / name)
    (tmp_path / native.FINGERPRINT).write_text("old\nold")
    assert "stale" in native.usable(tmp_path, Lexicon(), False)
    assert "no build" in native.usable(tmp_path / "missing", Lexicon(), False)


def test_patterns_file_is_current():
    root = Path(__file__).parent.parent
    done = subprocess.run([sys.executable, str(root / "scripts" / "gen_rust_patterns.py"), "--check"], capture_output=True, text=True)
    assert done.returncode == 0, done.stdout + done.stderr


def test_batches_agree_with_one_by_one_on_any_number_of_threads(pair):
    rust, python = pair
    texts = list(SENTENCES) * 8 + EXTRA + ["Привет мир", "a <sub alias='x'>y</sub>", "a\ud800b", "😀"]
    want = [python.normalize(t) for t in texts]
    for workers in (None, 1, 2, 5, 0):
        assert rust.normalize(texts, workers=workers) == want, workers
    assert rust.phones(texts) == [python.phones(t) for t in texts]
    assert rust.phones(texts, workers=2) == [python.phones(t) for t in texts]


def test_batch_edge_cases(pair):
    rust, python = pair
    assert rust.normalize([]) == [] and rust.phones([]) == []
    assert rust.normalize([""]) == python.normalize([""])
    assert rust._rs.normalize_many(["a\ud800b", "xin chào"])[0] is None
    assert rust._rs.normalize_many(["xin chào"] * 100, threads=8) == [python.normalize("xin chào")] * 100
