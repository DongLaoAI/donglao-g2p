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

**donglaog2p** turns Vietnamese, English and mixed text into phonemes, as the front-end of a text-to-speech model. It reads numbers,
dates, money, units, phone numbers, URLs and acronyms in the language around them, decides the language of every word, and returns
a closed vocabulary of phoneme tokens.

- **Bilingual and mixed text.** Vietnamese, English, and code-switched sentences in one call.
- **Two independent halves.** `normalize` (heavy: patterns, language detection, saying numbers) and `convert` (lookups only),
  so you can normalise once and convert many times, or run them on different machines.
- **Fast.** Optional C and Rust cores, parallel lists with `workers=`: about 30,000 texts/s on one core and about 150,000 texts/s on 48 cores
  for Vietnamese web lines ([docs/SPEED.md](docs/SPEED.md)). Output is identical with and without the cores.
- **Predictable.** Closed vocabulary, no digits ever, per-token provenance, deterministic output, a version string that identifies the data and options.
- **No required dependencies.** PyTorch is needed only for the optional English OOV model.

## Install

```bash
pip install donglaog2p
```

Linux wheels include the C and Rust cores. Other platforms, or a build with no compiler, use the pure-Python code, which gives the same
answers more slowly. From a source checkout: `pip install -e .`, then `python -m donglaog2p.native build` to build the cores
([docs/NATIVE.md](docs/NATIVE.md)). Python 3.10 or newer.

## Quick start

```python
from donglaog2p import G2P

g2p = G2P(user_lexicon="brands.tsv")          # user lexicon optional

# one text, one call: a result with tokens, languages, sources and spans
result = g2p.phonemize("Mã OTP của bạn là 123456, hiệu lực đến 10:30.")
result.to_string()      # "m aː ˧ˀ˥ | ɔ ˧ | t e ˧ | p e ˧ | k uə ˧˩˧ | ..."   phoneme tokens, `|` between words
result.normalized()     # "Mã O T P của bạn là một trăm hai mươi ba nghìn ..."  the words as they were read
result.guessed()        # tokens whose phonemes were not looked up (candidates for the user lexicon)
result.version          # "0.0.1+<hash>": store it next to the data you generate

# many texts: strings in, strings out, over several processes
g2p.phones(texts)                      # one process
g2p.phones(texts, workers=0)           # every core

# or the two halves apart
tagged = g2p.normalize(texts, workers=0)   # "Tôi muốn <en>go to the market</en> vào ngày ba mươi mốt tháng ..."
g2p.convert(tagged, workers=0)             # the phoneme strings; no pattern matching, no language detection
```

```bash
python -m donglaog2p "Tôi muốn go to the market lúc 3:30 pm." --lang-marks
python -m donglaog2p --normalize "Giá 100.000đ ngày 5/10"            # the first half only
python -m donglaog2p --convert "xin chào <en>hello</en>"               # the second half only
python -m donglaog2p --explain "Gọi 0912 345 678"                       # token, language, source, phonemes
cat lines.txt | python -m donglaog2p --workers 0 > phones.txt           # many lines, every core
python scripts/benchmark.py --file corpus.txt --limit 20000             # speed on your text
python scripts/robustness.py --file corpus.txt --limit 20000            # what could go wrong on your text
python -m pytest                                                       # the tests (pip install -e .[test])
```

Requirements: Python 3.10+ and nothing else; `workers=` needs the `fork` start method (Linux, and macOS if configured for it).

## Two halves

`normalize(text)` is the heavy half: it finds numbers, dates, money, units, phone numbers, URLs, abbreviations and acronyms,
decides the language of every word, and says them all in words. Its output is plain text in which the words of the non-default
language are wrapped in `<en>...</en>` (Vietnamese is the unmarked language; with `default_lang="en"` it is `<vi>...</vi>`),
spelled words are `<spell>OTP</spell>` and words with hand-given phonemes are `<phoneme ph="...">word</phoneme>`.

`convert(text)` is the fast half: it reads such text word by word with lookups only (Vietnamese syllable rules, the English
dictionary, the user lexicon). Untagged words are read in `default_lang`; nothing is detected, so text that was not normalised
(or tagged by hand) is read as that language, and digits and symbols in it are spelled or dropped. `convert(normalize(x))`
is meant to be exactly `phones(x)`: a test checks it on a set of mixed sentences with either default language, and it also held
on 8,741 real and mixed sentences (web text, LibriTTS, hand-written cases) when checked once.

## What the output guarantees

- **A closed vocabulary.** Every phoneme is one token of `donglaog2p.VOCAB`; `check(tokens)` lists anything else (always empty).
- **No digits, ever.** Numbers are said before they reach the phonemes, and Vietnamese tones are six dedicated tokens
  (`˧ ˨˩ ˧˥ ˧˩˧ ˧ˀ˥ ˨˩ˀ`: ngang, huyền, sắc, hỏi, ngã, nặng), so a tone can never be mistaken for a number.
- **Structure.** `|` separates the words of the input (whitespace, not linguistic words: Vietnamese is not segmented), `·`
  separates syllables when asked, punctuation is `, . ? !` and never touches a `|`. English stress is `ˈ ˌ` at the start of the syllable.
- **Provenance.** Each token has a `source` (`user`, `lexicon`, `inflection`, `segment`, `model`, `rule`, `spell`, `fallback`,
  `explicit`) and a `span` into `result.text` (the input after Unicode NFC).
- **Nothing disappears silently.** Characters no rule reads are returned in `result.dropped`.
- **Deterministic.** Same input and same configuration, same output (also across processes and with caches warm or cold);
  `version` identifies the dictionary, tables, user lexicon, model and options.

## Input

Plain text. Numbers, dates, times, money, percentages, units, phone numbers, URLs, e-mail, ordinals, fractions, ranges, codes,
abbreviations and acronyms are read in the language of the words around them. Explicit tags win over everything:

```
<en>go to the market</en>   <vi>go</vi>       force the language of the enclosed words
<spell>OTP</spell>                              letter by letter
<sub alias="ô tê pê">OTP</sub>                  read the alias
<phoneme ph="k a ˧">ca</phoneme>                phoneme tokens by hand (validated against the vocabulary)
```

## User lexicon

For brands, names and in-house terms; it overrides everything. One entry per line, `word<TAB>lang<TAB>kind<TAB>value`:

```
skyphone	en	ipa	s k aɪ · f oʊ n       # vocabulary tokens, "·" between syllables
kaiser	en	arpa	K AY1 Z ER0                 # ARPAbet with stress
northwind	any	alias	north wind       # read this instead; goes through language detection again
zns	any	spell                               # letter by letter, in the language around it
```

`lang` is `vi`, `en` or `any` (the language of the neighbouring words). Bad entries raise at load time. How a brand should be read
(Vietnamese or English) is a decision for whoever owns the brand; the package ships no brand entries.

## Tables

Abbreviations, units, letter names, acronym policy and English function words are TSV files in `src/donglaog2p/data`. Pass
`tables_dir=` with files of the same relative path (`vi/abbreviations.tsv`, `acronyms.tsv`...) to add or override entries without
touching the package. Single-letter units are case-sensitive (`A V W` upper, `m g l s` lower).

## English words the dictionary cannot read

Order: user lexicon, dictionary (CMUdict), regular inflection (`-s -ed -ing -ly -er -est`), compound of dictionary words,
learned model, letter names. Until the model is trained the last two steps are just the letter-name fallback, which is what the
`fallback` source flags. Train it (a 5.6M-parameter Transformer; the script prints progress and the dev word and phoneme error
rates, and its training time has not been measured here):

```bash
python -m donglaog2p.en.train_g2p --out src/donglaog2p/data/en/g2p.pt --steps 12000 --device cuda
```

`G2P()` loads `src/donglaog2p/data/en/g2p.pt` when it exists (or pass `en_model=path`; `en_model=None` disables it).

## Options

| `G2P(...)` | |
|---|---|
| `default_lang="vi"` | language when nothing in the text says otherwise (`"en"` for English-first) |
| `numbers="north"` | `"south"`: "linh" and "ngàn" instead of "lẻ" and "nghìn" |
| `glottal_onset=False` | emit `ʔ` before vowel-initial Vietnamese syllables |
| `switch_cost=2.0` | price of a language switch in language detection (higher: longer runs) |
| `user_lexicon`, `tables_dir`, `en_model`, `model_device` | see above |

`phones`, `normalize`, `convert` and `phonemize_batch` take `workers=None` (here), `0` (every core) or `n` (at most `n`; a process is
worth about 250 texts, so short lists use fewer).

## Known limits

- Vietnamese is one dialect (Hanoi, consistently: `r`, `d`, `gi` are `z`; `tr`, `ch` are `tɕ`). The dialect is a data object
  (`vi.syllable.Dialect`); a southern table needs a native speaker's review and is not included.
- Accent-free Vietnamese ("toi muon mua ve") is recognised and read. Without `restore_accents` every syllable is level (or sắc
  after p/t/c/ch); with it the accents are restored first, at about 92% of syllables right on text like the training text and less
  elsewhere (see [docs/ACCENT_RESTORATION.md](docs/ACCENT_RESTORATION.md)).
- Language detection is rule-based and was checked on hand-picked sentences, not on a labelled set. An ambiguous word follows its
  neighbours; use `<en>`/`<vi>` when it matters.
- Heteronyms (about 35 words such as `live`, `read`, `record`, `polish`) are chosen by neighbouring-word cues, not by a tagger.
- English names the dictionary lacks are read letter by letter until the model is trained, and are then as good as the model.
- Nothing here was judged by listening; checks are tests, invariants over real text, and the robustness script.


## More

- [docs/DESIGN.md](docs/DESIGN.md): pipeline, decisions, how it is tested.
- [docs/NATIVE.md](docs/NATIVE.md): the C and Rust cores, what they decide and what they hand back.
- [docs/SPEED.md](docs/SPEED.md): measurements and how to repeat them.
- [docs/ACCENT_RESTORATION.md](docs/ACCENT_RESTORATION.md): `restore_accents`, which needs a model you train.
- [CONTRIBUTING.md](CONTRIBUTING.md), [CHANGELOG.md](CHANGELOG.md).

## License

Apache License 2.0, see [LICENSE](LICENSE). The English dictionary is the CMU Pronouncing Dictionary (BSD-style licence); see
[NOTICE](NOTICE).
