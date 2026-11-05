# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project follows [Semantic Versioning](https://semver.org/).

## [0.0.1] - unreleased

First public release.

### Added
- Vietnamese and English G2P with language detection per word, number/date/money/unit/URL verbalisers for both languages.
- Two independent halves, `normalize` and `convert`, and parallel lists with `workers=`.
- Optional Rust core for both halves, `normalize` and `convert` (binary dictionary for `convert`), for one text or a whole list in one
  call on native threads; identical output to the Python code, which is the reference and the fallback.
- Optional accent restoration for toneless Vietnamese (`restore_accents=`; train your own model, none is shipped).
- User lexicon, table overrides, explicit `<en>`, `<vi>`, `<spell>`, `<sub>`, `<phoneme>` tags.
- Command line: `python -m donglaog2p`.

### Known limits
- One Vietnamese dialect (Hanoi); the English out-of-dictionary model is not shipped untrained; see README.
