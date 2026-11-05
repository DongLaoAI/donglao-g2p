# Native core (Rust)

One optional library, `libdgcore.so` (`rust/`, crate `dgcore`), loaded with `ctypes` (`src/donglaog2p/native.py`), plus the binary
dictionary `dict.bin` written by `src/donglaog2p/dictbuild.py`. It reads both halves of the front-end, for one text or for a whole list
in one call on native threads. The Python code is the reference and the fallback: the core must give byte-identical results or hand the
text back.

```bash
python -m donglaog2p.native build          # needs cargo; writes _native_build/libdgcore.so, dict.bin and a fingerprint
python -m donglaog2p.native info           # "usable", or why not
```

A wheel from PyPI (Linux) already contains the build. `G2P(native="auto")` (the default) uses it when it matches this checkout;
`native=True` insists and raises if there is no usable build, `native=False` never uses it, a path names another build directory.
`G2P.native_status` says what is in use. Without `cargo` (or on a platform with no wheel) nothing is native and the Python code runs.

## First half: `normalize`

Ports the tagger, language detection and the verbalisers. The patterns are generated from `segment._PATTERNS`
(`scripts/gen_rust_patterns.py`, `--check` in CI) and run with `fancy-regex`; plain words, punctuation and symbols take hand-written
paths. Python and Rust disagree about Unicode classes, so `text::supported` is an allowlist (ASCII, Latin letters, listed symbols); any
other character, `<sub>`, `<phoneme>`, numbers above 18 digits or a panic make the core refuse the text, and Python reads it. A user
lexicon or accent restoration switches the Rust `normalize` off (the second half still runs natively). Checked byte for byte against
Python on 133,411 texts (sentences, FineWeb, fuzz) under three configurations.

## Second half: `convert`

- **A table, not a port of the rules.** The dictionary is *computed by the Python functions that read words*: every English dictionary
  word that is not a heteronym through `arpabet.to_syllables`, and every spelling of every syllable `vi.syllable.parse` accepts (each tone
  mark on each vowel in turn, lower-case NFC) through `vi.syllable.phonemize`. The Rust code decides nothing about pronunciation, it only
  finds the entry, so it cannot disagree with Python about a word it hits.
- **Hit or hand back.** Anything that needs context, computation or the Python state is left as a placeholder with its position,
  language and neighbouring English words: heteronyms, words outside the dictionary (inflection, compounds, the learned model, letter
  names), `<spell>`, digits, `<phoneme>`. The Python code reads those with the functions `convert` uses and splices the results in
  (on the web text tried, about 1.4% of the words, about a fifth of the texts). If a handed-back word reads as nothing, or the core
  refuses the text, the whole text goes down the Python path.
- **What the scanner promises.** It reproduces the Python scanner for ASCII, Latin letters (U+00C0-U+024F without x and division sign,
  and U+1E00-U+1EFF), the apostrophes, the ellipsis and the tags. Anything else (decomposed accents, non-breaking spaces, other
  scripts, malformed UTF-8) is refused rather than guessed.
- **Dictionary format.** Header with a fingerprint, vocabulary table, two index tables sorted by key bytes (English words, Vietnamese
  syllable spellings) and a blob of keys and records; binary search. The Rust reader loads the file into memory and checks every offset:
  a corrupt file gives "not found", never a panic or an out-of-range read. The fingerprint hashes CMUdict and the source of every module
  whose behaviour the content copies, so editing a rule makes the build stale and `native="auto"` ignores it.

## Lists, threads and processes

`dgn_run_batch` reads `n` texts in one call (`normalize`, `convert` or both) on `threads` native threads: one `ctypes` call, no GIL, no
`fork`, and it works where `fork` does not. `G2P.normalize(list, workers=n)` and `convert(list, workers=n)` use `n` threads. `phones(list,
workers=n)` still leaves Python work per text (the words handed back), which threads would serialise, so it uses `n` processes that each
read their share in one native call. The engine and the dictionary are read-only after opening and every call keeps its own scratch
memory, so the core is safe to call from several threads (a test does).

## Safety

Rust code is memory-safe except at the `ctypes` boundary (the `unsafe extern "C"` functions in `rust/src/lib.rs`, each with a `# Safety`
note). Panics are caught (`catch_unwind`) and become "hand back to Python". Dependencies: `fancy-regex` and `unicode-normalization`.
Checked against the Python path on 200,223 texts (FineWeb Vietnamese and English, mixed sentences; both default languages, southern
numbers, three mark settings), on random tagged strings and on 100,000 random byte strings (it returns, never crashes);
`tests/test_native.py` and `tests/test_rust.py` repeat smaller versions in CI.
