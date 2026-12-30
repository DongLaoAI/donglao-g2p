<p align="center">
  <img src="assets/logo.svg" alt="donglaog2p" width="520">
</p>

<p align="center">
  <a href="https://github.com/DongLaoAI/donglao-g2p/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/DongLaoAI/donglao-g2p/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://pypi.org/project/donglaog2p/"><img alt="PyPI" src="https://img.shields.io/pypi/v/donglaog2p"></a>
  <img alt="Python" src="https://img.shields.io/pypi/pyversions/donglaog2p">
  <a href="LICENSE"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue"></a>
</p>

<p align="center"><b>English</b> · <a href="README.vi.md">Tiếng Việt</a></p>

**donglaog2p** prepares Vietnamese and English text for text-to-speech:

- Normalize numbers, dates, prices, units and abbreviations into spoken words.
- Turn text into phonemes, with normalization included by default.
- Choose pronunciations for names and terms using `lexicon`.

## Install

Requires Python 3.10 or newer. No runtime dependencies are required.

```bash
pip install donglaog2p
```

For a uv project, use `uv add donglaog2p`.
Wheels are built for Linux, Windows and macOS; installing from the source archive needs Rust 1.97 or newer.

The core is compiled (Rust); the wheel needs no other Python package. English words that the dictionary does not cover
(names, rare words) are read by a small neural model that is built in, then by letter-to-sound rules.

## Read a sentence

Create a `G2P` instance and pass your text to `phones`:

```python
from donglaog2p import G2P

g2p = G2P(language=None)

print(g2p.phones("Xin chào, bạn khỏe không?"))
# sin caːw2, ɓaːn5 xwɛ3 xoŋ.

print(g2p.phones("Hello world"))
# həlˈoʊ wɝːld

print(g2p.phones("Giá 100.000đ"))
# zaː1 mot5 cam ŋin2 ɗoŋ2
```

`phones` expands numbers and abbreviations before generating phonemes, so you can pass your original text directly.
Reuse the same instance for later calls to keep the loaded dictionary and word caches.

## Choose a language

| Constructor | Reading |
|---|---|
| `G2P(language=None)` or `G2P()` | detect Vietnamese and English automatically, including within the same sentence |
| `G2P(language="vi")` | read in Vietnamese |
| `G2P(language="en")` | read in English |

Choose a language when you know how the data should be read. This setting applies to words, numbers and abbreviations:

```python
vi_g2p = G2P(language="vi")
en_g2p = G2P(language="en")

print(vi_g2p.normalize("hello 123"))
# hello một trăm hai mươi ba

print(en_g2p.normalize("hello 123"))
# hello one hundred twenty three
```

For sentences that mix languages, use `language=None`:

```python
print(g2p.phones("Tôi muốn go to the market lúc 3:30 pm."))
# toj muən1 ɡoʊ tə ðə mˈɑːrkət luk1 ɓaː zɤ2 ɓaː mɯəj fut1 ciəw2.
```

Automatic mode favors Vietnamese when the input contains only numbers or too little evidence to choose a language.

## Normalize text before generating phonemes

Use `normalize` to inspect or save the text with numbers and abbreviations written out:

```python
print(g2p.normalize("Giá 100.000đ"))
# Giá một trăm nghìn đồng
```

You can generate phonemes from that saved text later:

```python
text = "Tôi muốn go to the market lúc 3:30 pm."
normalized_text = g2p.normalize(text)
phones = g2p.phones(normalized_text, normalized=True)

assert phones == g2p.phones(text)
```

Set `normalized=True` for text returned by `normalize` with the same configuration.
Normalized text may include `<en>...</en>` or `<spell>...</spell>` markers to preserve reading choices; keep these when saving it.

Inside Vietnamese text, the phrases listed in `rust/data/en/phrases.tsv` (`world cup`, `man city`, `living room`, ...) are read
in English, and single letters inside `<en>...</en>` are read as English letter names (`<en>c p u</en>`).

## Non-verbal sounds

Write a sound as `[name]` (or the English `[laugh]`, `[cough]`, ...); it becomes one symbol, in this order:

| `[cười]` `[hắt hơi]` `[hắng giọng]` `[ngân nga]` `[ợ]` `[ho]` `[rên]` `[thở dài]` |
|---|
| ⓪ ① ② ③ ④ ⑤ ⑥ ⑦ |

```python
G2P().phones("Chào [cười] bạn.")   # caːw2 ⓪ ɓaːn5.
```

## Choose pronunciations with lexicon

For a name, brand or term that needs a particular reading, pass a dict `{word: phonemes}` when creating the instance:

```python
custom_g2p = G2P(language=None, lexicon={
    "zalo": "za lo",
    "skyphone": "skˈaɪfoʊn",
    "kaiser": "kˈaɪzɚ",
})

print(custom_g2p.phones("Dùng Zalo nhé"))
# zuŋ2 za lo ɲɛ1
```

Each key is a single word or code in your text. Matching ignores case, so `zalo`, `Zalo` and `ZALO` share the same entry.
Values use the library's phoneme notation; separate multiple Vietnamese syllables with spaces, as in `"za lo"`.
Entries take priority over built-in readings, including acronym rules. An invalid pronunciation raises `ValueError` at initialization.

## Compact output for character-level models

`G2P(compact=True)` writes each phoneme as exactly one char (`aː` → `A`, `tʰ` → `T`, stressed vowels → Cyrillic letters).
`donglaog2p.notation.expand` converts back to IPA and `COMPACT_VOCAB` lists the chars. The lexicon is still written in IPA.

```python
print(G2P(compact=True).phones("Xin chào, bạn khỏe không?"))
# sin cAw2, ɓAn5 xwɛ3 xoŋ.
```

## Process several sentences

Both `normalize` and `phones` accept a sentence or a list of sentences. Results keep the input order:

```python
texts = ["Xin chào", "Hello world", "Giá 100.000đ"]

normalized_texts = g2p.normalize(texts)
phonemes = g2p.phones(texts)

for text, phones in zip(texts, phonemes):
    print(text)
    print(phones)
    print()
```

For large files, read one line at a time or use small batches to bound memory.
See the [file example](examples/run_file.py) and [quick start](examples/quickstart.py).

## Read the output

Words are separated by spaces. Vietnamese syllables end with a tone digit (none for the level tone); English words use stress marks where needed.

| Example | Meaning |
|---|---|
| `caːw2` | a Vietnamese syllable with tone `2` (huyền) |
| `1`, `2`, `3`, `4`, `5` | sắc, huyền, hỏi, ngã, nặng; the level tone (ngang) is not written |
| `həlˈoʊ` | an English word; `ˈ` sits on the vowel carrying primary stress |
| `,` and `.` | punctuation, attached to the word before it; `?`, `!`, `;`, `:` and ellipses are written as `.` |

Vietnamese follows Hanoi pronunciation; English follows General American.
Use accented Vietnamese where possible. English words missing from the dictionary are read by the built-in model and may be wrong; supply
their pronunciation through `lexicon` when needed. See [known limitations](docs/LIMITATIONS.md).

## Source code

The core is Rust (`rust/src/core/`, data in `rust/data/`); `src/donglaog2p/` is a thin Python layer.
See [the structure guide](docs/DESIGN.md), [contributing](CONTRIBUTING.md) and [changelog](CHANGELOG.md).

## License

Apache License 2.0; see [LICENSE](LICENSE). The English CMU Pronouncing Dictionary has a BSD-style license; see [NOTICE](NOTICE).

## Contact and citation

Report bugs through [GitHub Issues](https://github.com/DongLaoAI/donglao-g2p/issues); for vulnerabilities see [SECURITY.md](SECURITY.md). To cite: [CITATION.cff](CITATION.cff).
