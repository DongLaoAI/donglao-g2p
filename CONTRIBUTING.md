# Contributing

Thank you for helping. Issues and pull requests are welcome at <https://github.com/DongLaoAI/donglaog2p>.

## Set up

```bash
git clone https://github.com/DongLaoAI/donglaog2p && cd donglaog2p
pip install -e .[test]                   # or with uv: uv sync
python -m donglaog2p.native build        # optional: C core, and the Rust core if `cargo` is installed (uv run ... also works)
python -m pytest                         # or: uv run pytest
```

## Ground rules

- **Original work only.** Do not copy code, dictionaries, tests or notation from other G2P projects, and do not paste their output into
  the repository. The test `tests/test_no_trace.py` guards the package contents; describe behaviour you want in your own words.
- **Python is the reference.** The C and Rust cores must give byte-identical results. If you change a Python file that the Rust code mirrors
  (`src/donglaog2p/native.py`, `MIRRORED`), change the Rust code too, regenerate patterns with `python scripts/gen_rust_patterns.py`, rebuild, and
  show that `normalize` still agrees on a large set (`tests/test_rust.py` does a smaller version).
- **Check optimisations against the old output**, not only unit tests.
- **Say what you measured.** Report numbers with the machine and the number of runs; do not estimate.
- **Third-party data** needs a licence we can ship; add it to `NOTICE`.

## Pull requests

Keep them focused, add or update tests, run `python -m pytest`, and add a line to `CHANGELOG.md` under *Unreleased*.
