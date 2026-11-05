# Speed

Measured here with `scripts/benchmark.py` (`--no-native` for the Python rows), texts per second; the machine was shared with
other jobs (load average about 7 of 48 cores) and each figure is the median of five runs; on one process the runs agreed within
about 2% for `normalize` and `phones` and within about 20% for the native `convert` (82,000-100,000), in parallel within about 5%.
20,000 Vietnamese web lines (26 words on average) and 5,000 LibriTTS transcripts (17.5 words):

| 1 process | Vietnamese lines | English transcripts |
|---|---|---|
| `normalize` (Python) | ~13,000 | ~20,000 |
| `convert`, native core | ~85,000-90,000 (2.2 million words/s) | ~100,000 (1.8 million words/s) |
| `convert`, Python | ~20,000 (520,000 words/s) | ~20,000 (340,000 words/s) |
| `phones` (both halves), native core | ~10,700 (280,000 words/s) | ~16,000 (280,000 words/s) |
| `phones` (both halves), Python | ~9,800 (255,000 words/s) | ~13,000 (230,000 words/s) |

`convert` is about 4-5 times faster with the core; `phones` only 10-20% faster, because the first half takes roughly 85% of
the time. With `workers=0` (48 cores), `phones` on the 20,000 Vietnamese lines runs at ~117,000 texts/s (3.0 million words/s)
with the core and ~104,000 without. On 5,000 English transcripts (about 100 texts per core) process start-up and run-to-run
noise dominate and the two modes were between ~65,000 and ~86,000: use longer lists for `workers`.

The single-process figure is about three times the first version (2.8k Vietnamese and 3.8k English texts per second on the same
corpora). What made the difference, in order: memoising the Unicode work and the language
evidence per spelling, reading each word once per spelling (heteronyms excepted), a tagger that tries only the patterns that
can start with the character at hand, tuples instead of frozen dataclasses, and exact shortcuts in language detection.
Each change was checked to leave the output identical (see `docs/DESIGN.md`). The first half is also available in Rust (see the Rust core section).
`python scripts/benchmark.py` measures your own text.


## With the Rust first half

20,000 Vietnamese web lines, one process: `phones` about 30,000 texts/s with the Rust core against about 10,900 without; with `workers=0` (48 cores) about 153,000 texts/s. FineWeb sentences (60,000) behave the same. Output is identical either way (checked on 133,411 texts).

## The Rust core

20,000 Vietnamese web lines (26 words), texts per second, same session, shared machine (load about 6 of 48 cores):

| | Python only | Rust core |
|---|---|---|
| `normalize(list)`, 1 thread | ~14,000 | ~75,000-85,000 |
| `normalize(list, workers=4)` | | ~210,000 |
| `normalize(list, workers=0)` (48 threads) | | ~220,000-270,000 |
| `phones(list)`, one process | ~10,900 | ~43,000 |
| `phones(list, workers=0)` (48 processes) | ~105,000 | ~280,000 |
| `phones(text)` one by one | | ~30,000 |

A list is read in one native call (no `ctypes` call per text). `phones` is limited by the Python work left per text (decoding, and the words
the core hands back): the Rust call alone does about 58,000 texts/s on one thread and 335,000 on 48 threads. `workers=` for `phones` uses
processes for that reason; for `normalize` and `convert` it uses native threads. Output was identical to the Python code on 200,223 texts.
