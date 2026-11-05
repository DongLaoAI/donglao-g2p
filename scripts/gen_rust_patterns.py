"""Write rust/patterns.tsv from the tagger's pattern table, so the Rust core uses the very same regular expressions.

    python scripts/gen_rust_patterns.py          # rewrite the file
    python scripts/gen_rust_patterns.py --check  # exit 1 if the file is out of date

A line is `kind<TAB>first-character classes<TAB>pattern`; "@MEASURE@" and "@ABBREV@" stand for the two patterns built at start-up
from the unit and abbreviation tables.
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "src"))
from donglaog2p import segment  # noqa: E402

TARGET = ROOT / "rust" / "patterns.tsv"


def render() -> str:
    lines = []
    for kind, pattern, starts in segment._PATTERNS:
        assert "\t" not in pattern and "\n" not in pattern, kind
        lines.append(f"{kind}\t{starts}\t{pattern}")
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    text = render()
    if "--check" in sys.argv:
        sys.exit(0 if TARGET.exists() and TARGET.read_text(encoding="utf-8") == text else 1)
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    TARGET.write_text(text, encoding="utf-8")
    print(f"wrote {TARGET} ({len(text.splitlines())} patterns)")
