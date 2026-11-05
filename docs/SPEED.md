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

## Batches and native threads

`normalize(list)` hands the whole list to the Rust core in one call (`dgn_normalize_batch`): one `ctypes` call instead of one per text, and
`workers=n` means `n` native threads instead of processes (the core does not hold the GIL, nothing is forked or pickled, so it also
works where `fork` does not). 20,000 Vietnamese web lines, texts per second, same session, shared machine:

| | before | after |
|---|---|---|
| `normalize`, one text per call | ~72,000 | |
| `normalize(list)`, 1 thread | | ~85,000 |
| `normalize(list, workers=4)` | | ~210,000 |
| `normalize(list, workers=0)` (48 threads) | | ~266,000 |
| `phones(list)`, one process | ~37,000 | ~45,000 |
| `phones(list, workers=0)` | ~153,000 | ~183,000 |

`phones` is now limited by the second half: one `ctypes` call per text into the C core and the Python glue around it. Output was checked
identical to the Python code on 6,000 Vietnamese, 6,000 English and the 8,741 mixed texts, for 1, 2, 4, 5 and every thread.
