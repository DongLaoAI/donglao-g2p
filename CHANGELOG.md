# Changelog

## 0.0.3 — 2026-12-30

- Eight non-verbal sounds, each one symbol: `[cười]` ⓪, `[hắt hơi]` ①, `[hắng giọng]` ②, `[ngân nga]` ③, `[ợ]` ④,
  `[ho]` ⑤, `[rên]` ⑥, `[thở dài]` ⑦. `[laugh]`, `[sneeze]`, `[throat clearing]`, `[hum]`, `[burp]`, `[cough]`, `[moan]`,
  `[sigh]` are accepted and normalized to the form above. They are appended to `VOCAB` (89 → 97 symbols; earlier ids are unchanged) and listed in
  `notation.NONVERBAL`.

## 0.0.2 — 2026-12-29

- `0.0.1` on PyPI was published from an older commit with a different output notation; use `0.0.2` or later.
- Long runs of symbols no longer take quadratic time (16,000 characters of `x^` took 48 s) or gigabytes of memory; a formula is
  read as one span up to 512 bytes. Readings are unchanged on 40,029 corpus sentences.
- `G2P` instances can be pickled.
- `<en>`, `<vi>` and `<spell>` tags in raw text are ignored instead of being read aloud as "nhỏ hơn en lớn hơn"; single
  letters inside `<en>` are read as English letter names.
- English phrases whose words also spell Vietnamese syllables (`world cup`, `man city`, `living room`, ... in
  `rust/data/en/phrases.tsv`) are read in English inside Vietnamese text.
- `G2P(compact=True)`: one char per phoneme (about 11% shorter); `notation.expand` reverses it and
  `notation.COMPACT_VOCAB` lists the chars. The default output is unchanged.
- **Shorter output notation, for TTS training** (incompatible with the earlier notation; readings themselves are unchanged):
  the level tone is not written (`sin`, not `sin0`); English primary stress is part of the vowel (`həlˈoʊ`, not `həˈloʊ`) and
  secondary stress is not written; punctuation is attached to the word before it.
  `VOCAB` changes accordingly, and lexicon values must use the new notation.
- Maths and chemistry are read instead of losing symbols (`rust/src/core/formula.rs`): superscripts and subscripts, roots,
  relations, set and calculus signs, `|x|`, `n!`, `f'(x)`, `m/s²`; molecular formulas, coefficients, brackets, hydrates and
  ions (`2H2 + O2 → 2H2O` is no longer read as hours). Letters in formulas use school names (`x` "ích", `b` "bê").
  A span is claimed only on clear evidence, so scores, model names and product codes keep their readings.
- **The whole core is Rust.** Scanner, language detection, Vietnamese and English verbalizers, syllables, the English dictionary,
  letter-to-sound rules and the neural model for unknown words (now run in Rust, f16 weights packed in `oov.bin`) live in `rust/src/core/`.
  `src/donglaog2p/` is a thin Python layer: `G2P`, argument validation, and `donglaog2p.notation` (`VOCAB`, `tokenize`, `check`).
  Output is identical to the previous Python implementation on 310,000 sentences from the project's corpora (normalize and phones), measured before the shorter notation above.
  Built with maturin; the wheel has no Python dependencies. Entries below that mention the pure-Python fallback, `DONGLAOG2P_PURE`,
  NumPy, the `oov` extra, registered extra languages or `scripts/build_native.py` describe the earlier layout and no longer apply.

- Focus the package on Vietnamese/English TTS normalization, text-to-phoneme conversion and `lexicon={word: phonemes}`.
- `G2P(language=None)` detects Vietnamese/English automatically; `"vi"` and `"en"` explicitly select the reading language.
- `phones(text)` normalizes automatically. `phones(normalized_text, normalized=True)` reuses output from `normalize`.
- Both operations accept a string or a sequence of strings and preserve input order.
- Move language rules and data into `languages/en/` and `languages/vi/`; share scanning, normalization and pronunciation coordination
  through `core/`. Register backend factories in the language layer to add languages.
- Read English words the dictionary does not cover with letter-to-sound rules learned from CMUdict (`scripts/train_lts.py`, no model or
  extra dependency) instead of spelling them letter by letter.
- Optional neural model for those words (`pip install "donglaog2p[oov]"`, NumPy only; `scripts/train_oov.py` trains it with PyTorch).
  The rules remain the fallback when NumPy or the weights are absent.
- The neural model is trained and shipped (`data/oov.npz`, 4.2 MB, 2.27M parameters): on 5,936 CMUdict words held out of training, 65.5% exact
  (letter-to-sound rules: 28%), phone error 7.1% (17%). Inference uses einsum instead of BLAS (the products are tiny and BLAS kept dozens of cores
  spinning): 3.1 ms per word instead of 8.4 with identical output.
- Fixes from comparing with another G2P (differences read by hand, no second native-speaker check; native equals Python on 310,000 sentences):
  - `80/147` (a numerator of 10+ over 100+) is "tám mươi trên một trăm bốn mươi bảy", not a fraction; `3/4` stays "ba phần tư".
  - `Q3/2023` is "quý ba năm …" (also "Quý 2/2024"); `Q3` alone is left alone (it is often quận 3).
  - English-style grouping in Vietnamese text: `2,270 đồng`, `18,000 USD`, `14,652` read as thousands (a three-digit tail ending in 0, or after
    a two-digit head). `2,588 triệu năm` and `0,63` stay decimals.
  - ALL-CAPS English function words and their neighbours (`THE END`, `YOU can`, `WON the game`) are read as words, not spelled; `WHO`
    beside Vietnamese words, `PVC`, `SEO`, `CPU` stay acronyms. `LED` (and `led`) is a word.
  - Vietnamese-only abbreviations (`ĐT`, `SĐT`, `ĐC`) now count as Vietnamese evidence for the sentence (`Hotline: 0903… ĐT: …` is no longer
    read in English); `ĐC:` is "địa chỉ".
- Rules found by reading the text of the TTS corpora (310,000 sentences of five datasets; outputs identical on the three spoken-form sets
  except glued typos, 1.3% of the raw web text changed, native equals Python on all of them):
  - Bare domains: `quocluat.vn`, `dantri.com.vn`, `Hotels.com`, `24h.com.vn` are read "… chấm …" (they were read "quocluat. việt nam"); the `.vn`
    is spelled, names that are neither a word nor a syllable run of five letters or more are read as words (`shopee`), not spelled, and the
    pieces of a URL path are Vietnamese first (`van-ban`).
  - `20x30cm`, `4 x 15 m` ("hai mươi nhân ba mươi xen ti mét"), ratios `16:9` / `1:1` ("trên"), `12 - 15/7` and `15-21/3` (days of one month),
    `5-1/2 inch` (a whole number and a fraction), and `a - b` between two values of the same kind (`50% - 70%`, `100.000đ - 200.000đ`,
    `20USD - 30USD`, `25/08 - 01/06`) is a range ("đến" / "to"), not a pause.
  - Accent-free `tuan`, `luat`, `huan`, `xuat` (tuân, luật, huân, xuất) are syllables; accent-free runs are cut into the most frequent syllables
    (`languages/vi/data/syllable_freq.tsv`, counts only, mined by `scripts/mine_syllable_freq.py` from two Vietnamese corpora): `muathuoctot` is
    `mua thuoc tot`, `banggiachudautu` is `bang gia chu dau tu`.
- `do` and `so` (Vietnamese words that are also English) are English when an English run stands on both sides of them (`she saves money so
  she can go`, `many people do not know`): 186 and 147 of 100,000 code-switch sentences had them read as Vietnamese, now 36 and 53
  (the rest are real Vietnamese conjunctions or short runs). Marked `between` in `vi/data/lid_words.tsv`; Python and `engine.rs` agree.
- `data/oov_cache.tsv`: the model's predictions for 15k unknown words common in the corpora (`scripts/build_oov_cache.py`; keyed to the
  weights' digest, ignored if they change; output identical). English book text on first sight: 3,050 -> 5,400 sentences per second
  per process on text from the corpora that built it, +10% on unrelated web text, none on Vietnamese.
- English words are not respelled in Vietnamese: `Covid` stays an English word ("Covid mười chín", it was "cô vít"), and English-origin digital units
  are said in English (`8GB` "tám gigabytes", `5000mAh`, `100 Mbps`, `3,2 GHz`; the row `unit<TAB>plural<TAB>en<TAB>singular` in `vi/data/units.tsv`).
  Everyday SI units (km, kg, cm, °C, W, V, A) and long-standing Vietnamese spellings (axit, canxi, vacxin, tivi) keep their Vietnamese reading.
- Scores, dates and names (found by comparing with another tool on `raw_text_tts`):
  - `Thua 0-2`, `thắng X 4-2`, `tỷ số 4-1` are read as scores ("bốn hai"), not as a range with "đến"; a range stays a range (`5-7%`, `18-25 tuổi`,
    `thắng 4-5 trận`). `ngày 8-4` is day and month ("tám tháng tư"). On those lines the matching rate rose from 35% to 90% or more of the cases.
  - A name written as words run together that the dictionary lacks is read piece by piece: `ChatGPT` is `Chat` and the letters `G P T`
    (it was read as one made-up word), `ZaloPay` is `Zalo` `Pay`.
  - `phones(list)` predicts the unknown words of the whole list in one go (words of one length are decoded together, about twice as fast as
    one at a time): a 40,000-sentence Vietnamese-English sample reads 2,800 sentences per second on first sight, 17,700 once the words are
    remembered. Results are identical to calling `phones` text by text. BLAS was tried for larger batches and rejected: it was faster but kept
    dozens of cores spinning.
- Memory: the English dictionary holds one string per word (about 30% less).
- Optional native core (`rust/`, `python scripts/build_native.py`, needs cargo). `Tagger.tag` and the control flow of `normalize`, language
  assignment (Viterbi), punctuation and phoneme joining run in Rust; every linguistic rule (dictionaries, syllables, number words, the OOV
  model) stays in Python, which the engine asks once per spelling and remembers. The result is identical to the Python code (zero
  differences on about 700,000 comparisons of `phones` and `normalize`: FineWeb text, 300,000 random Unicode strings, mutated sentences, all
  three language modes, with and without `lexicon`). About 5x faster on one core (Vietnamese 17k to 92k sentences/s, English 10k to 51k).
  Without the build, or with `DONGLAOG2P_PURE=1`, the package runs on Python alone. A registered extra language, or any failure inside the
  engine, also runs in Python. The pattern list is shared: `core/data/segment_patterns.tsv`, written by `scripts/gen_segment_patterns.py`.
- Accuracy fixes found by reading about 200,000 sentences of web and news text (ZeroSpeech text, kept outside the repository; measured on 116,000
  other sentences that were not used to write the rules):
  - Vietnamese words with ă â ê ô ơ ư đ (`nitơ`, `ôxy`, `môtô`, `magiê`, `Lênin`, `Kông`, `Đắk`, `Lắk`) were assigned English and read in
    English: 371 cases down to 86. A lone `ở`, `à`, `ạ` after an English word was read as English: 53 down to 0.
  - A run of syllables written as one token keeps each syllable's vowel and tone marks (`nitơ` is `ni tơ`, not `ni to`); `k` outside its place
    (`Đắk`, `Kông`) is read as `c`.
  - `5-2018` after or without "tháng" is month and year (was "năm đến hai nghìn..."): 14 down to 0.
  - Roman numerals after `phụ lục`, `cấp`, `hạng`, `loại`: 221 down to 172 spelled (the rest are names and products such as `Henry V`, `Mark IV`).
  - Abbreviations: `HCM`, `CLB`, `GD&ĐT`, `GD-ĐT`, `GDĐT`, `VĐV`, `CĐV`, `VĐQG`, `ĐTQG`, `ĐHQG`, `HĐQT`, `SVĐ`, `NĐT`, `CĐT`, `KĐT`, `ĐBSCL`, `TSCĐ`,
    `TTg`: 309 spelled `HCM/CLB/GD` down to 12.
  - On the 19,221 lines of `raw_text_tts`: lines matching the reference reading 90.1% to 92.2%, tone marks 99.973% to 99.995%.
- Second pass over about 9.69 million sentences of the ZeroSpeech text (1,770 shards; 30 shards, its validation split and `raw_text_tts` were kept
  out to measure on): `TS`, `BS`, `GS`, `PGS` before a capitalised name are read as titles (`PGS.TS Bùi Hiền`; `BS-678T` and a lowercase word after them
  are left alone); a list marker such as `1/ Điểm` is a pause, not "một trên"; unaccented Vietnamese loanwords (`Campuchia`, `natri`, `balo`, `latinh`,
  `oliu`, `virut`, `siro`, ... 40 words) are read in Vietnamese instead of English; `z` is read as `d` and the typo `ngh` before a back vowel as
  `ng` when the token would otherwise be spelled (`bazơ`, `nghành`); more abbreviations (`CNTT`, `TMĐT`, `BVĐK`, `XKLĐ`, `TGĐ`, `CSĐT`, `HĐLĐ`, `VNĐ`, `PV`).
  Spelled or English-read occurrences over the whole set: `TS` 6,970 to 1,535, `BS` 4,394 to 1,763, `CNTT` 3,601 to 51, `Campuchia` 4,185 to 0.
  On `raw_text_tts`: lines matching the reference reading 92.2% to 92.8% (this set was only used to measure).
- Fix: a race in the compiled engine's helper that could, very rarely, hand one thread another thread's segments.
- Speed: plain words skip the ordered scanner (about 18% faster, identical output).
- Validate and copy lexicon mappings. Overrides match whole tokens case-insensitively, including codes and punctuation within a key.
- Remove the duplicate Rust implementation, optional models/training, accent restoration, HTTP server, CLI, workers, diagnostics,
  symbol-ID helpers, file-based/alias lexicons and legacy constructor options. The runtime has no external dependencies.
- The public API is now `G2P(language=None, lexicon=None)`, `normalize(text)` and `phones(text, normalized=False)`.
  Legacy options and methods are not retained as compatibility aliases.
