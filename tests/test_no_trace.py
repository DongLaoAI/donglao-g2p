"""Guard: the project must not contain, depend on, or derive from a third-party G2P package that was ruled out.

The forbidden names are written in pieces so that this file does not contain them. The bundled dictionary must be exactly the
CMUdict file recorded in NOTICE, so no other lexicon can slip in unnoticed.
"""
import hashlib
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FORBIDDEN = re.compile("|".join([
    "sea" + "[-_ ]?" + "g2p", "pnn" + "bao", "sea" + "_g2p_rs", "vie" + "neu", "SEA" + "P v?[12]",
]), re.IGNORECASE)
SKIP_DIRS = {"__pycache__", ".pytest_cache", ".git", "target", ".venv"}
TEXT_SUFFIXES = {".py", ".md", ".txt", ".tsv", ".toml", ".cfg", ".yaml", ".yml", ".json", ".sh", ".c", ".h", ".rs", ".lock", ""}
GENERATED = "_native_build"  # the compiled core and the binary dictionary: built from the sources here, checked below


def _project_files(include_generated=True):
    for path in ROOT.rglob("*"):
        parts = set(path.relative_to(ROOT).parts)
        if path.is_file() and not SKIP_DIRS & parts and (include_generated or GENERATED not in parts):
            yield path


def test_no_file_name_or_text_mentions_the_excluded_package():
    offenders = []
    for path in _project_files():
        rel = path.relative_to(ROOT)
        if FORBIDDEN.search(str(rel)):
            offenders.append(f"{rel} (name)")
        if path.suffix in TEXT_SUFFIXES and path.stat().st_size < 8_000_000:
            text = path.read_text(encoding="utf-8", errors="ignore")
            if path.name != "cmudict.dict" and FORBIDDEN.search(text):
                offenders.append(str(rel))
    assert not offenders, offenders


def test_the_only_bundled_lexicon_is_cmudict_as_recorded_in_notice():
    notice = (ROOT / "NOTICE").read_text(encoding="utf-8")
    recorded = re.search(r"SHA-256:\s*([0-9a-f]{64})", notice).group(1)
    actual = hashlib.sha256((ROOT / "src" / "donglaog2p" / "data" / "en" / "cmudict.dict").read_bytes()).hexdigest()
    assert actual == recorded
    big = [p for p in _project_files(include_generated=False) if p.stat().st_size > 5_000_000]
    assert not big, f"unexpected large files (a binary lexicon?): {big}"


def test_nothing_in_the_package_imports_a_g2p_dependency():
    imports = set()
    for path in (ROOT / "src" / "donglaog2p").rglob("*.py"):
        imports.update(re.findall(r"^\s*(?:from|import)\s+([\w.]+)", path.read_text(encoding="utf-8"), re.MULTILINE))
    top = {name.split(".")[0] for name in imports}
    allowed = {
        "__future__", "argparse", "collections", "dataclasses", "functools", "hashlib", "json", "math", "multiprocessing", "os",
        "pathlib", "random", "re", "sys", "time", "typing", "unicodedata", "torch", "donglaog2p", "ctypes", "struct", "subprocess", "gzip", "threading", "shutil", "array",
    }
    assert top <= allowed | {""}, sorted(top - allowed)


def test_a_built_native_dictionary_was_computed_from_the_bundled_lexicon():
    """The binary dictionary is generated, so it must carry the fingerprint of CMUdict and of the rules that produced it."""
    from donglaog2p import dictbuild
    from donglaog2p.en.lexicon import Lexicon

    built = ROOT / "src" / "donglaog2p" / GENERATED / "dict.bin"
    if not built.exists():
        return
    stored, glottal = dictbuild.read_fingerprint(built)
    assert stored == dictbuild.fingerprint(Lexicon(), glottal), "stale build: python -m donglaog2p.native build"
