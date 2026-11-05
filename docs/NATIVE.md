# Native cores (C and Rust)

Both cores are optional: every answer is the same without them, only slower. A wheel from PyPI already contains them (Linux); from a
source checkout, `python -m donglaog2p.native build` builds them (the Rust core needs `cargo`, `--no-rust` skips it).

## Rust core (first half)

Besides `dgn_normalize` (one text), `dgn_normalize_batch` reads a whole list in one call on `threads` native threads and returns a `Batch`
read with `dgn_batch_*` (see `rust/src/lib.rs`); `G2P.normalize(list, workers=n)` uses it. The engine is shared read-only between threads.


`normalize` (tagger, language detection, verbalisers) exists in Rust too (`rust/`, crate `dgnorm`). `python -m donglaog2p.native build`
builds it as well when `cargo` is installed (`--no-rust` skips it); the library goes to `_native_build/libdgnorm.so` with a
fingerprint of the Rust sources, `rust/patterns.tsv` and the Python files they mirror. `G2P(native="auto")` uses it when the
fingerprint matches and there is no user lexicon and no accent restoration; `G2P.native_status` says what is in use. Texts with
characters it does not read exactly as Python does (other scripts, decomposed accents, some symbols), `<sub>`/`<phoneme>` tags, or
anything unexpected are handed back to the Python code, so the output is the same either way (about 10% of the mixed test set,
0.3-0.6% of FineWeb sentences). Measured here (shared machine): `phones` 20-40k Vietnamese web lines about 30,000 texts/s per
process (Python 10,900), about 150,000 texts/s with `workers=0`.


## C core (second half)

The second half (`convert`) also exists in C: a small shared library that maps a binary dictionary into memory and does the
scanning, the lookups and the assembly of the phoneme stream. Build it once (about a second):

```bash
python -m donglaog2p.native build          # writes _native_build/libdgcore.so and dict.bin (4.4 MB)
python -m donglaog2p.native info           # "usable", or why not
```

`G2P(native="auto")` (the default) uses the build when there is one that matches this checkout (the dictionary stores a
fingerprint of CMUdict and of the rules it was computed from, so a stale build is refused, never used wrongly); otherwise the
Python code runs and gives the same answers, only slower. `native=True` insists and raises if there is no usable build,
`native=False` (or `--native off`) never uses it, a path names another build directory. `glottal_onset=True` needs
`build --glottal`. `G2P.native_status` says what is in use.

What it does and does not decide. The core reads every word that is a plain dictionary entry (English words that are not
heteronyms) or a spelling of a Vietnamese syllable, and assembles the stream: separators, language marks, collapsed
punctuation. It **hands back** the rest, as placeholders plus the position and the neighbouring English words, and the Python code
that `convert` would have run reads them: heteronyms, words outside the dictionary (inflections, compounds, the learned model,
letter names), spelled words, digits, explicit phonemes. Text it does not scan (characters other than ASCII, Latin letters and the
ellipsis; decomposed accents) is refused whole and read in Python. On web text about 1.4% of the words, and on LibriTTS about 1.8%,
are handed back. The binary dictionary has two sorted indexes searched by binary search (English words, Vietnamese syllable
spellings), computed by the Python functions that read words, so the two paths cannot disagree; the format is in
`src/donglaog2p/dictbuild.py` and the C interface in `src/donglaog2p/csrc/dgcore.h`. The core is safe to call from several threads
at once (no state between calls, buffers per thread); the processes of `workers=` inherit the mapping.

The first half is the Rust core above; without it, `normalize` is Python and limits `phones` (see the speed table).

