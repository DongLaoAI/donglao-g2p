# Known limitations

- Supported languages are Vietnamese and English. Automatic recognition is rule-based, including for mixed text; an ambiguous word
  may follow its neighbors. Select `language="vi"` or `"en"` when every word should use that language.
- Automatic mode favors Vietnamese for numeric-only or otherwise ambiguous input. Set the language explicitly for numeric English data.
- Vietnamese uses Hanoi pronunciation. Accents are not restored: accent-free Vietnamese loses its original tones.
- Unknown English words use dictionary inflection or compound rules, then the neural model (built in, `rust/data/en/oov.bin`; on 5,936 held-out CMUdict words: 65.5% exact, 70.4% without stress, 7.1% phone error, stress right for 93% of the words whose
  sounds are right; about 3 ms for each new unknown word, then remembered), then learned letter-to-sound rules (`rust/data/en/lts.tsv`, about 28% of unseen CMUdict words exactly right, 17% phone
  error), then letter names for words with no vowel letter. Which stage ran is not reported. Use `lexicon` for names that need a specific
  reading.
- English heteronyms such as `live`, `read` and `record` use neighboring-word cues, rather than a trained language model.
- `½`, `¼` and `¾` are not read. A space-grouped number (`100 000`) is treated as two numbers. `4K` may be read as a thousand.
- Ambiguous formats such as `St.`, `Jan. 5` and `9 a.m.` without minutes still need refinement. All-caps English words may be spelled as acronyms.
- Vietnamese readings of document/house-number slashes and `24/7` are conventions ("trên"). Review these for your domain.
- Unsupported scripts and symbols may be skipped. The library does not provide a diagnostic report or an exception for every skipped character.
- The `normalized=True` option expects the output of this library's `normalize` with the same language and lexicon. Keep its language
  and spelling markers when saving it. Manual input markup and pronunciation tags are not a separate supported feature.
- There has been no listening evaluation or evaluation against a comprehensive gold phoneme dataset. Tests cover rules, vocabulary,
  regressions and consistency of the two public operations.

See the [user guide](../README.md) for language selection and lexicon examples.
- Abbreviations whose meaning depends on the sentence are mostly not expanded: `HS`, `DN`, `BTC`, `TTO`, `CĐ`, `ĐK` (student or file, enterprise or code...). `TS`, `BS`, `GS`, `PGS` are titles only when a capitalised name follows. A legal
  document code such as `NĐ-CP` or `TT-BTC` is spelled letter by letter. A sports score (`4-2`) is read as a range ("bốn đến hai").
- A number grouped with spaces (`13 000`) is read as two numbers; a Vietnamese loanword whose spelling the syllable rules cannot parse (`micrô`,
  `crôm`) is read in English.
- The corrections above come from one developer's reading of unambiguous cases, not from a second native speaker; the 19,221-line comparison with
  `raw_text_tts` measures agreement with a reference of unknown quality.
- A score is recognised only after a cue (`thắng`, `thua`, `hòa`, `vs`, `tỷ số`); `4-2` without one is read as a range. `ngày 8-4` is a date only after
  "ngày". Without a cue, English text reads `3-1` as "three to one".
- The first sight of each unknown English word costs about 2-3 ms (the model); after that it is remembered. A text that is mostly unknown words
  (names, brands) therefore reads about 8 times slower on its first pass than one the dictionary covers.

## Formulas

- Chemical formulas are spelled symbol by symbol; substance names are not produced.
- Without digits only common compounds (`NaCl`, `NaOH` ...) are recognised, to leave ordinary words alone.
- LaTeX (`\frac{a}{b}`), matrices and limits with bounds are not parsed.
- Readings follow common Vietnamese school usage and have not been checked by listening.
