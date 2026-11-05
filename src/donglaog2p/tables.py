"""Editable data tables (abbreviations, units, letter names, acronym policy) loaded from TSV files.

The bundled tables live in `donglaog2p/data`; a directory passed as `extra_dir` is read after them and overrides entries with the
same key, so a deployment adds or fixes entries without touching the package. A line is `key<TAB>value[<TAB>more]`; blank lines
and lines starting with `#` are ignored.
"""
from __future__ import annotations

from pathlib import Path
from typing import Dict, List, Optional

DATA_DIR = Path(__file__).parent / "data"


def read_tsv(path: Path) -> List[List[str]]:
    rows: List[List[str]] = []
    if not path.exists():
        return rows
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        rows.append([cell.strip() for cell in line.split("\t")])
    return rows


class Tables:
    def __init__(self, extra_dir: Optional[str] = None) -> None:
        self._dirs = [DATA_DIR] + ([Path(extra_dir)] if extra_dir else [])

    def rows(self, name: str) -> List[List[str]]:
        """All rows of `name` (e.g. "vi/units.tsv") from the bundled directory then the extra one."""
        out: List[List[str]] = []
        for directory in self._dirs:
            out.extend(read_tsv(directory / name))
        return out

    def mapping(self, name: str, *, lower: bool = True) -> Dict[str, List[str]]:
        """`key -> remaining cells`; later files win."""
        table: Dict[str, List[str]] = {}
        for row in self.rows(name):
            if len(row) >= 2:
                table[row[0].lower() if lower else row[0]] = row[1:]
        return table

    def fingerprint(self) -> str:
        """A short hash over every table file, for the version string."""
        import hashlib

        digest = hashlib.sha256()
        for directory in self._dirs:
            for path in sorted(directory.rglob("*.tsv")):
                digest.update(str(path.relative_to(directory)).encode())
                digest.update(path.read_bytes())
        return digest.hexdigest()[:12]
