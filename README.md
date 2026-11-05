<p align="center">
  <img src="assets/logo.svg" alt="donglaog2p" width="520">
</p>

<p align="center">
  <a href="https://github.com/DongLaoAI/donglaog2p/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/DongLaoAI/donglaog2p/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://pypi.org/project/donglaog2p/"><img alt="PyPI" src="https://img.shields.io/pypi/v/donglaog2p"></a>
  <img alt="Python" src="https://img.shields.io/pypi/pyversions/donglaog2p">
  <a href="LICENSE"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue"></a>
</p>

<p align="center"><b>English</b> · <a href="README.vi.md">Tiếng Việt</a></p>

**donglaog2p** turns Vietnamese, English and mixed text into phonemes, as the front-end of a text-to-speech (TTS) model. It says numbers,
dates, money, units, phone numbers, URLs and acronyms in the language around them, decides the language of every word, and returns
phoneme tokens from a closed vocabulary.

| | |
|---|---|
| **Bilingual** | Vietnamese, English and code-switched sentences in one call |
| **Two independent halves** | `normalize` (patterns, language detection, numbers in words) and `convert` (lookups only) can run apart |
| **Fast** | optional **Rust** (first half) and **C** (second half) cores: about 45,000 texts/s on one core, about 180,000 texts/s on 48 cores |
| **Same answer everywhere** | the cores give byte-identical output to the Python code, which is the reference and the fallback |
| **Predictable** | closed vocabulary, never a digit, per-token source and span, deterministic, a `version` string for your data |
| **No required dependencies** | PyTorch only for the optional English out-of-dictionary model |

## Install

```bash
pip install donglaog2p            # Linux wheels contain the Rust and C cores
pip install "donglaog2p[model]"   # + PyTorch, only to train or use the English OOV model
```

With [uv](https://docs.astral.sh/uv/):

```bash
uv add donglaog2p                        # in a project (use "donglaog2p[model]" for the English OOV model)
uv pip install donglaog2p                # into the current environment
uvx donglaog2p "Xin chào, hello 123"     # run the command line without installing
```

Python 3.10+. Other platforms, or a source install with no compiler, use the pure-Python code: same output, slower.

From a source checkout (a C compiler `cc` and, for the Rust core, `cargo` are optional):

```bash
git clone https://github.com/DongLaoAI/donglaog2p && cd donglaog2p
pip install -e .[test]                   # or: uv sync
python -m donglaog2p.native build        # or: uv run python -m donglaog2p.native build
python -m donglaog2p.native info         # which cores are usable, or why not
```

An editable install (`pip install -e .`, `uv sync`) does not build the cores by itself: run the `native build` step once. A wheel or
`pip install .` builds them for you when `cc` is available (and `cargo` for the Rust core).

## Quick start

```python
from donglaog2p import G2P

g2p = G2P()

r = g2p.phonemize("Mã OTP của bạn là 123456, hiệu lực đến 10:30.")
r.to_string()     # "m aː ˧ˀ˥ | ɔ ˧ | t e ˧ | p e ˧ | k uə ˧˩˧ | ɓ aː n ˨˩ˀ | ..."   `|` between words
r.normalized()    # "Mã O T P của bạn là một trăm hai mươi ba nghìn bốn trăm năm mươi sáu hiệu lực đến mười giờ ba mươi phút"
r.guessed()       # tokens whose phonemes were not looked up: candidates for your lexicon
r.version         # "0.0.1+<hash>": store it next to the data you generate

g2p.phones("Xin chào")                      # "s i n ˧ | tɕ aː w ˨˩"
g2p.phones(texts)                           # many texts, one process
g2p.phones(texts, workers=0)                # many texts, every core
g2p.normalize(texts, workers=0)             # first half on native threads: ~270,000 texts/s, no processes

tagged = g2p.normalize("Tôi muốn go to the market lúc 3:30 pm.")
# "Tôi muốn <en>go to the market</en> lúc ba giờ ba mươi phút chiều."
g2p.convert(tagged)                         # the second half only; convert(normalize(x)) == phones(x)
```

Command line:

```bash
python -m donglaog2p "Tôi muốn go to the market lúc 3:30 pm." --lang-marks
python -m donglaog2p --normalize "Giá 100.000đ ngày 5/10"           # first half only
python -m donglaog2p --convert "xin chào <en>hello</en>"            # second half only
python -m donglaog2p --explain "Gọi 0912 345 678"                   # token, language, source, phonemes
cat lines.txt | python -m donglaog2p --workers 0 > phones.txt       # many lines, every core
```

## How it works

```
text -> NFC -> tagger -> language detection -> verbalisers -> normalised text   (normalize: Rust or Python)
                                                                   |
                          phoneme stream <- lookups only <---------+            (convert: C or Python)
```

- **`normalize`**: finds numbers, dates, times, money, units, phone numbers, URLs, abbreviations and acronyms, decides the language of
  every word, and writes everything in words. Words of the non-default language are wrapped in `<en>...</en>`, spelled words in
  `<spell>OTP</spell>`, hand-given phonemes in `<phoneme ph="...">word</phoneme>`.
- **`convert`**: reads that text word by word with lookups only (Vietnamese syllable rules, the English dictionary, your lexicon). It
  detects nothing, so untagged text is read in `default_lang`.
- **Native cores** ([docs/NATIVE.md](docs/NATIVE.md)). The Rust core runs `normalize` (a whole list in one call, on native threads: no GIL, no
  `fork`) and the C core runs `convert` over a memory-mapped binary dictionary. Text they do not read exactly as Python does (other scripts, decomposed accents, `<sub>`/`<phoneme>` tags, a user
  lexicon, accent restoration) goes to the Python code, so the answer never changes. A stale build is detected by fingerprint and
  ignored. `G2P.native_status` shows what is in use; `native=False` turns them off.

## What the output guarantees

- **A closed vocabulary.** Every phoneme is a token of `donglaog2p.VOCAB`; `check(tokens)` lists anything else (always empty).
- **No digits, ever.** Numbers are said before the phonemes, and the six Vietnamese tones are dedicated tokens
  (`˧ ˨˩ ˧˥ ˧˩˧ ˧ˀ˥ ˨˩ˀ`), so a tone is never mistaken for a number.
- **Structure.** `|` separates the words of the input, `·` separates syllables when asked, punctuation is `, . ? !`.
  English stress is `ˈ ˌ` at the start of the syllable.
- **Provenance.** Each token has a `source` (`user`, `lexicon`, `inflection`, `segment`, `model`, `rule`, `spell`, `fallback`,
  `explicit`) and a `span` into `result.text`. Characters no rule reads are returned in `result.dropped`: nothing disappears silently.
- **Deterministic.** Same input and configuration, same output, also across processes.

## Tags in the input

```
<en>go to the market</en>   <vi>go</vi>       force the language of the enclosed words
<spell>OTP</spell>                              letter by letter
<sub alias="ô tê pê">OTP</sub>                  read the alias
<phoneme ph="k a ˧">ca</phoneme>                phoneme tokens by hand (checked against the vocabulary)
```

## User lexicon

For brands, names and in-house terms; it overrides everything. One entry per line, `word<TAB>lang<TAB>kind<TAB>value`:

```
skyphone	en	ipa	s k aɪ · f oʊ n       # vocabulary tokens, "·" between syllables
kaiser	en	arpa	K AY1 Z ER0            # ARPAbet with stress
northwind	any	alias	north wind         # read this instead; goes through language detection again
zns	any	spell                          # letter by letter, in the language around it
```

`lang` is `vi`, `en` or `any` (the language of the neighbouring words). A bad entry raises at load time. The package ships no brand entries.
`G2P(user_lexicon="brands.tsv")`. Abbreviations, units, letter names and the acronym policy are TSV tables in `src/donglaog2p/data`; pass
`tables_dir=` with files of the same relative path to add or override entries.

## Options

| `G2P(...)` | |
|---|---|
| `default_lang="vi"` | language when the text does not say (`"en"` for English-first text) |
| `numbers="north"` | `"south"`: "linh" and "ngàn" instead of "lẻ" and "nghìn" |
| `native="auto"` | `True` insists on the native cores, `False` never uses them, a path names another build |
| `glottal_onset=False` | emit `ʔ` before vowel-initial Vietnamese syllables (needs `build --glottal`) |
| `switch_cost=2.0` | price of a language switch in detection (higher: longer runs) |
| `restore_accents=False` | restore accents of toneless Vietnamese; you must train a model ([docs](docs/ACCENT_RESTORATION.md)) |
| `user_lexicon`, `tables_dir`, `en_model`, `model_device` | see above and below |

`phones`, `normalize`, `convert` and `phonemize_batch` take `workers=None` (this process), `0` (every core) or `n`; a process is worth about
250 texts, so short lists use fewer. `workers` needs the `fork` start method (Linux, and macOS if configured for it).

**English words the dictionary cannot read** go through: user lexicon, CMU dictionary, regular inflection (`-s -ed -ing -ly -er -est`),
compounds, a learned model, letter names. The model is not shipped; until you train one the last two steps are the letter-name
fallback, flagged `fallback`. To train (about 5.6M parameters; needs PyTorch):
`python -m donglaog2p.en.train_g2p --out src/donglaog2p/data/en/g2p.pt --steps 12000 --device cuda`.

## Speed

Vietnamese web lines (26 words), texts per second, one process; measured on a shared machine, see [docs/SPEED.md](docs/SPEED.md):

| `phones` | Python only | Rust + C cores |
|---|---|---|
| one process | ~10,900 | ~45,000 |
| `workers=0` on 48 cores | ~105,000 | ~180,000 |

Measure your own text with `python scripts/benchmark.py --file corpus.txt`; check what could go wrong on it with `scripts/robustness.py`.

## Known limits

- One Vietnamese dialect (Hanoi: `r`, `d`, `gi` are `z`; `tr`, `ch` are `tɕ`); a southern table needs a native speaker's review.
- Toneless Vietnamese ("toi muon mua ve") is read, but every syllable is level unless you use `restore_accents` with a model.
- Language detection is rule-based and was checked on hand-picked sentences and on FineWeb samples, not on a labelled set; use `<en>`/`<vi>`
  when it matters.
- About 80 English heteronyms (`live`, `read`, `record`...) are chosen by neighbouring-word cues, not by a tagger.
- English names missing from the dictionary are read letter by letter until you train the model.
- Found on FineWeb samples and not fixed yet: some readings of `½`, `80s`, `24/7`, `100 000` and `4K`; letters that have no letter name
  (Greek, Cyrillic, small-caps lookalikes) are silent; numbers between two languages take the previous word's language; ALL-CAPS English
  words (`FOR`) are spelled as acronyms.
- Nothing here was judged by listening: checks are tests, invariants over real text and the robustness script.

## More

[docs/DESIGN.md](docs/DESIGN.md) (pipeline, decisions, testing) · [docs/NATIVE.md](docs/NATIVE.md) (C and Rust cores) ·
[docs/SPEED.md](docs/SPEED.md) · [docs/ACCENT_RESTORATION.md](docs/ACCENT_RESTORATION.md) · [CONTRIBUTING.md](CONTRIBUTING.md) ·
[CHANGELOG.md](CHANGELOG.md)

## License

Apache License 2.0, see [LICENSE](LICENSE). The English dictionary is the CMU Pronouncing Dictionary (BSD-style licence), see [NOTICE](NOTICE).
