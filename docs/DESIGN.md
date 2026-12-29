# Structure

The public API is `G2P(language=None, lexicon=None, compact=False)`, `normalize(text)` and `phones(text, normalized=False)`.
Both calls accept a string or a sequence of strings. `phones` normalizes its input by default.
A fixed language bypasses automatic detection and applies to every pronunciation; `None` detects Vietnamese/English by sentence.

```text
src/donglaog2p/            the Python layer
  __init__.py              public G2P import and package version
  g2p.py                   argument validation; calls _native.Core
  notation.py              VOCAB, COMPACT_VOCAB, tokenize, check, expand (from the native module)
rust/
  Cargo.toml               feature "python" builds the extension module (maturin); cargo test needs no Python
  data/                    tables compiled into the library (core/, vi/, en/)
  src/lib.rs, python.rs    crate root; the pyo3 shell (the only code that knows Python)
  src/core/
    tagger.rs              ordered scanner for numbers, dates, money, units and words (patterns in data/core/segment_patterns.tsv)
    normalizer.rs          language assignment, codec for normalize output, context, pronunciation order, lexicon priority
    verbalize.rs           Vietnamese and English wording of every segment kind
    numbers.rs             number words and numeric parsing
    vi.rs                  Hanoi syllable rules, letters, tone marks, splitting of accent-free runs
    english.rs             CMU dictionary, inflection, compounds, letter-to-sound rules, heteronyms, weak forms
    oov.rs                 neural model for unknown English words (oov.bin: f16 weights)
    heteronym_data.rs      context cue tables for heteronyms
    phonemes.rs            the output notation and lexicon validation
    text.rs, tables.rs     Unicode helpers; table loading
tests/                     Python API tests;  rust/tests/  scanner and pipeline tests
```

## Processing

`normalize` scans the input, assigns a language, and expands non-word segments with the language's verbalizer. It keeps language
and spelling decisions as markers in the result. `phones(..., normalized=True)` reads these decisions directly; its input must be
text returned by `normalize` with the same configuration. `phones(text)` uses the normalized words in memory and does not serialize
and parse them again.

A lexicon is validated at initialization (`phonemes.rs`). Keys match whole tokens without case sensitivity and may contain punctuation
(e.g. `e-KYC`). They have priority during scanning and pronunciation, so built-in abbreviation and acronym rules cannot consume an
override first. No file-based lexicon or alias expansion is exposed.

The Rust core releases the GIL while it works. Heteronyms keep their context, and language resolution carries a previous-language value
and a forward-only cursor, avoiding repeated scans of long neutral runs. No multiprocessing or background service is needed.

## Changing behaviour

- A reading rule: edit the verbalizer or backend in `rust/src/core/`, add a test in `tests/` through `G2P`, rebuild with
  `maturin develop --release`.
- A table (abbreviations, units, acronyms, scanner patterns, letters): edit `rust/data/` and rebuild.
- A new notation symbol: add it to `phonemes.rs` and extend `tests/test_phoneset.py`.
- Two languages are built in. Another language needs its own syllable/verbalizer module and a branch in `normalizer.rs`; the detector
  (`Detector` in `normalizer.rs`) recognizes only Vietnamese and English evidence.
- Record the source and license of any new dictionary in `NOTICE`.
