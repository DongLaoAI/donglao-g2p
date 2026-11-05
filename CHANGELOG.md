# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project follows [Semantic Versioning](https://semver.org/).

## [0.0.1] - unreleased

First public release.

### Added
- Vietnamese and English G2P with language detection per word, number/date/money/unit/URL verbalisers for both languages.
- Two independent halves, `normalize` and `convert`, and parallel lists with `workers=`.
- Optional C core with a memory-mapped binary dictionary for `convert`, and an optional Rust core for `normalize`
  (identical output to the Python code, about 3 times faster `phones` on one process).
- Optional accent restoration for toneless Vietnamese (`restore_accents=`; train your own model, none is shipped).
- User lexicon, table overrides, explicit `<en>`, `<vi>`, `<spell>`, `<sub>`, `<phoneme>` tags.
- Command line: `python -m donglaog2p`.

### Changed
- `normalize(list)` runs a whole list in one Rust call on native threads (`workers=` = threads, no fork, no GIL); `phones(list)` reads the
  first halves in one call. Single-process `phones` 37k to 45k texts/s, `workers=0` 153k to 183k on the same machine and data.

### Known limits
- One Vietnamese dialect (Hanoi); the English out-of-dictionary model is not shipped untrained; see README.
