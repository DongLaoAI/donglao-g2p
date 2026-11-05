# Design

## Pipeline

```
text
 ├─ first half: normalize(text) -> tagged text                       (the heavy half)
 │   └─ Unicode NFC                                                  pipeline.py
 │   └─ Tagger: typed segments + explicit tags + characters not read  segment.py
 │   └─ user-lexicon aliases expanded into their own segments        pipeline._expand_aliases
 │   └─ language of every `word` segment (Viterbi, exact shortcuts)  lid.py
 │   └─ language of the other segments from their neighbours         pipeline._languages
 │   └─ verbalisation: segment -> Words, per language                vi/verbalize.py, en/verbalize.py
 │   └─ serialisation: words -> text, other-language runs tagged     pipeline._serialize
 │
 └─ second half: convert(tagged text) -> phonemes                    (the fast half: lookups only)
     └─ one scanner pass: tags, words, punctuation, digits           pipeline._parse
     └─ per Word: phonemes                                           pipeline._read_all
           Vietnamese: syllable rules (+ toneless run splitting, then letter names)   vi/syllable.py
           English:    heteronym -> dictionary -> inflection -> compound -> model -> letter names
           spelled:    letter names in the language around
           explicit / user phonemes: as given
     └─ G2PResult (tokens with language, source, span; dropped characters; version)   schema.py
```

`phonemize(text)` runs both halves without the text in between (so tokens keep spans into the original text); `convert(normalize(x))`
gives the same phonemes. Lists go through `workers` processes (fork: the dictionary and caches are inherited, not pickled).

The order is a contract. The tagger scans one ordered alternation (the first pattern that matches at a position wins): URL before
e-mail, phone before date, date before time, money before magnitude before number, code before number... Changing the order
changes readings; `tests/test_segment.py` pins each case.

## Decisions

**Rules for Vietnamese, data for the exceptions.** Vietnamese spelling is regular, so a syllable is analysed
(`onset + [w] + nucleus + (off-glide | coda) + tone`), not looked up. `parse` has strict rimes (with the diacritics) and lenient ones
(`tien`, `nguyen`) so accent-free text is recognised. Tone mark position never matters (`hòa` = `hoà`). The table of rimes, the
codas each nucleus allows, and the spelling rules for `c/k`, `g/gh`, `ng/ngh`, `gi`, `qu` are in `vi/syllable.py`. Every word in
the bundled tables (letter names, abbreviations, units) is required by a test to parse, which keeps data and rules consistent.

**A closed vocabulary instead of a notation.** `phoneset.VOCAB` is the only thing that can come out. Tokens, not strings: tones are
tokens (no digits), `tʰ`, `tɕ`, `aː`, `oʊ` are single tokens. `check`, `encode`, `decode` are the interface to a TTS vocabulary.

**English from a real lexicon.** CMUdict (ARPAbet with stress) is mapped to IPA and syllabified by maximal onset so stress marks
sit at the start of the syllable. CMUdict lists the variants of a heteronym in an order that is not by frequency, so
`en/heteronyms.py` chooses the variant index from cues (previous/next English word, sentence-initial, capitalised). A test checks
that every index the rules can return exists in the dictionary.

**Language detection as a path, not a vote.** Each word has a cost as Vietnamese and as English from evidence about the word: a
Vietnamese-only letter on a valid syllable, an accent-free valid syllable, a dictionary word, an English function word, neither
(a name or brand: English, to be read by the fallback). Viterbi then pays `switch_cost` per language switch, so ambiguous words
(`to`, `can`, `go`, `con`) follow their neighbours. English evidence must be more than dictionary membership (many Vietnamese
syllables are also English words), otherwise `Nguyen Van A` turns English. A sentence with no Vietnamese-only word and mostly
English signals is English by default. Numbers, dates and the like take the language of the previous word in the sentence, else
the next, else the default; no sentence-wide flag decides how numbers are read.

**Verbalisation per language, parsing shared.** `numfmt.parse_number` decides which mark is decimal and which groups thousands
(`1.000.000` and `4.200,5` in Vietnamese, `1,234,567` and `4,200.5` in English; a lone separator followed by three digits is
grouping in the language that uses it for grouping). Each verbaliser then builds words: Vietnamese `lẻ`/`linh`, `nghìn`/`ngàn`,
`mốt`, `lăm`, `tháng tư`, `phẩy`; English years in pairs, ordinals, dollars and cents, `m/d/y`.

**Nothing is hidden.** Unread characters go to `dropped`; each token has `source` and `span`; `guessed()` lists what was not looked
up; `version` hashes everything that changes the output. Letter-by-letter reading is `spell` when asked for (acronyms, letters)
and `fallback` when nothing else could read the word.

## Extending

| To add | Where |
|---|---|
| an abbreviation, unit, acronym policy | the TSV in `donglaog2p/data` (or a `tables_dir` override) |
| a brand or name | a user-lexicon file |
| a semiotic class (e.g. "plate numbers") | a pattern in `segment._PATTERNS` (mind the order), a `_kind` method in both verbalisers, a test per language |
| a heteronym | `_NOUN_VERB` or a rule function in `en/heteronyms.py`; the index test then checks it |
| a Vietnamese dialect | a `Dialect` in `vi/syllable.py` (onsets, codas, tones) and a way to select it in `G2P`; review by a native speaker |
| English OOV quality | train `en/train_g2p.py` longer or larger; the dev word/phoneme error rate is printed |

## Speed

Where the time went in the first version (profile of 4,500 real lines): language detection 41% (Unicode normalisation repeated for
every word), the tagger 23% (one long alternation tried at every word), reading words 22% (no cache, and a quadratic scan for
"is this the first word"). What changed, with the measured effect in `README.md`:

- **Memoise per spelling.** `orthography.clean/split_tone/strip_accents/has_vn_marks` (`lru_cache`), the language evidence of a
  word and its pre-biased scores, the Vietnamese syllable and word readings, the English reading of every word that is not a
  heteronym. A language has few distinct words; text is long. Memos are bounded (`_CACHE_LIMIT`, emptied when full) and
  per process. Heteronyms are read from context every time; the model setter empties the English memo.
- **Dispatch the tagger by first character.** Each pattern declares whether it can start with a letter, a digit or something else;
  there is one scanner per class, the same ordered alternation restricted to its patterns, so priority is unchanged and a plain
  word is not tried against phone and date patterns. A single space is skipped without a regex.
- **Tuples, not frozen dataclasses**, for `Segment`, `Word`, `Token` (a frozen dataclass sets each field through
  `object.__setattr__`).
- **Exact shortcuts in language detection.** If every word is at least as cheap in one language and neither the start cost nor
  the price of a switch can make up the difference, one run of that language is the cheapest path: no search. The conditions are
  strict, so a tie goes to the full search.
- **Linear time.** "First word of a sentence" is a flag, not a scan of the words before.
- **Two halves.** `convert` skips pattern matching and detection entirely.

Every change was checked to leave the output identical, against the code before it, not just by the unit tests: the phoneme
string, normalised text, token sources and unread characters of 8,741 real and mixed texts; the tagger on 68,741 inputs
(8,741 real plus 60,000 random strings built from numbers, dates, units, symbols, tags, invisible and numeric characters);
language detection on 24,000 sentences under both default languages and three switch costs, with random forced languages;
`convert(normalize(x))` against `phones(x)` under both default languages. The one deliberate behaviour change made alongside
(`3:30 pm.` keeps its full stop) is the only difference not covered by those comparisons and has its own test.

## Native core

An optional Rust library (`rust/`, loaded with `ctypes`) reads both halves; the Python code is the reference and the fallback. See
[NATIVE.md](NATIVE.md) for what it decides, what it hands back, the dictionary format and the safety notes. The design rules: the
dictionary is computed by the Python functions that read words (so the core cannot disagree about a word it hits); everything that needs
context or Python state is handed back with its position and neighbours; any text with characters the core does not read exactly as Python
does is refused whole; stale builds are refused by fingerprint; and every change is checked byte for byte against Python, not only by unit
tests.

Not done, and why. **A fast lane for plain sentences** in Python: a guess, not measured, of at most about 1.4 times, and a
second implementation of the tagger to keep identical.

## Accent restoration

`restore.py`: a syllable bigram model over accented syllables. For a toneless spelling the candidates are the accented forms seen
in training (up to 12, most frequent first); a Viterbi search over the run maximises the interpolated log probability
(`weight * P(word | previous) + (1 - weight) * P(word)`, add-0.1 unigram). It runs after language detection and before
verbalisation, on runs of consecutive Vietnamese `word` segments, so numbers, English words and punctuation are not touched, and
only words whose restored form differs from the cleaned original are replaced. The model is a gzip TSV that can be diffed; the
trainer holds out every 20th line, reports accuracy on it and writes the file it measured. Tuning (`min_bigram` 1, 2, 3 and the
weight) used a different 1-in-20 split, so the figure in the README is not tuned on its own test set.

## Tests

`tests/` pins behaviour at each level (tagger, syllable rules, numbers, verbalisers, language detection, user lexicon, model,
pipeline) and the invariants over a mixed set of sentences: closed vocabulary, no digits, deterministic, spans in range,
punctuation never beside `|`. `test_no_trace.py` guards the provenance: no reference to an excluded package anywhere in the project
and the only bundled lexicon is the CMUdict file recorded in `NOTICE`.

`tests/test_native.py` and `tests/test_rust.py` pin the Rust core against the Python path. `tests/test_stages.py` pins the two halves, the round trip, the processes and the memos. `scripts/benchmark.py` times each half and
the whole on any text file. `scripts/robustness.py` runs the front-end over any text file and reports crashes, vocabulary and digit violations, sources
(looked up versus guessed), characters not read and speed. On 20,000 lines of Vietnamese web text and 5,000 LibriTTS transcripts
it found and led to the fixes for: letter case in times (`20H`), numeric symbols that are not decimal digits (`²`, `❷`), `_` as a
word joiner, and zero-width characters.

## Not done

A native first half (see above), Vietnamese word segmentation (so `|` is a whitespace boundary; it needs a word list or a segmented corpus, neither of which is here), a southern dialect, a trained English model
(the script exists, training is yours to run), evaluation against a gold phoneme set or by listening.
