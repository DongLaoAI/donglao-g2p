# Contributing

Keep the package focused on text normalization, phoneme conversion and pronunciation overrides through `lexicon`.
The core is written in Rust (`rust/`); the Python package (`src/donglaog2p/`) only validates arguments and calls it. The runtime has no Python dependencies.

## Set up

```bash
git clone https://github.com/DongLaoAI/donglao-g2p
cd donglao-g2p
python -m pip install maturin pytest      # and a Rust toolchain (cargo)
maturin develop --release                 # builds the Rust core into the checkout
python -m pytest -q
cargo test --release --manifest-path rust/Cargo.toml
python examples/quickstart.py
```

## Make a change

- Put rules in `rust/src/core/` and data tables in `rust/data/<code>/`. Read the [structure guide](docs/DESIGN.md) first.
  Tables (abbreviations, units, acronyms, `segment_patterns.tsv`) need no Rust change: edit and rebuild.
- Add regression tests for changes to pronunciation or normalization. Check both direct `phones(text)` and
  `phones(normalize(text), normalized=True)` under automatic and explicit language selection.
- Preserve input order for sequence calls, context-sensitive English readings, lexicon priority and bounded caches.
- For optimizations or restructuring, compare outputs with the previous implementation as well as running the tests. Report actual
  timings, input size, cache state, machine and run count if claiming a speed improvement.
- Keep the public API small. User-facing examples belong in both READMEs and `examples/`; internals belong in `docs/`.
- Use original work. Do not copy code, dictionaries, notation or test outputs from unrelated G2P projects. Any bundled third-party
  data must have a redistributable license recorded in `NOTICE`; tests verify the CMU dictionary's recorded checksum.

## Package checks

```bash
python -m pytest -q
cargo fmt --manifest-path rust/Cargo.toml --check
cargo clippy --manifest-path rust/Cargo.toml --release --all-targets --features python -- -D warnings
cargo test --release --manifest-path rust/Cargo.toml
maturin build --release --out dist
```

Check that the wheel runs from outside the source checkout (the data is compiled into the extension). Add a concise entry to
[CHANGELOG.md](CHANGELOG.md) when changing behavior or the public API.

## Rust core

`rust/src/core/` is the whole pipeline: `tagger.rs` (the scanner, driven by `rust/data/core/segment_patterns.tsv`), `normalizer.rs`
(language assignment, codec, pronunciation order), `verbalize.rs` (Vietnamese and English wording), `vi.rs` / `english.rs` / `oov.rs`
(syllables, dictionary, letter-to-sound rules, neural model for unknown words), `numbers.rs`, `phonemes.rs` (the notation and lexicon
validation). `rust/src/python.rs` is the only file that knows Python.

- `cargo test` needs no Python: `rust/tests/` holds scanner and pipeline tests; `tests/` holds the Python API tests.
- The shipped data is compiled in. `rust/data/en/oov.bin` is packed from `oov.npz` by `scripts/pack_oov.py`.
- The scripts that trained and mined `lts.tsv`, `oov.npz`, `oov_cache.tsv` and `syllable_freq.tsv` needed the former Python
  implementation and were removed with it; the generated data is kept as it was.
