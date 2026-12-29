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
SKIP_DIRS = {"__pycache__", ".pytest_cache", ".git", "target", ".venv", "build", "output"}
TEXT_SUFFIXES = {".py", ".md", ".txt", ".tsv", ".toml", ".cfg", ".yaml", ".yml", ".json", ".sh", ".c", ".h", ".rs", ".lock", ""}


def _project_files():
    for path in ROOT.rglob("*"):
        parts = set(path.relative_to(ROOT).parts)
        if path.is_file() and not SKIP_DIRS & parts:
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
    actual = hashlib.sha256((ROOT / "rust" / "data" / "en" / "cmudict.dict").read_bytes()).hexdigest()
    assert actual == recorded
    big = [p for p in _project_files() if p.stat().st_size > 5_000_000 and p.suffix not in {".so", ".pyd", ".dylib"}]
    assert not big, f"unexpected large files (a binary lexicon?): {big}"


def test_nothing_in_the_package_imports_a_g2p_dependency():
    imports = set()
    for path in (ROOT / "src" / "donglaog2p").rglob("*.py"):
        imports.update(re.findall(r"^\s*(?:from|import)\s+([\w.]+)", path.read_text(encoding="utf-8"), re.MULTILINE))
    top = {name.split(".")[0] for name in imports}
    allowed = {"collections", "typing"}
    assert top <= allowed | {""}, sorted(top - allowed)
