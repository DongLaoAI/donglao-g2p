"""Run the front-end over a text file and report what could go wrong: crashes, tokens outside the vocabulary, digits left in
the output, how much was looked up versus guessed, characters that were not read, speed.

    python scripts/robustness.py --file corpus.txt --limit 20000
    python scripts/robustness.py --file data.jsonl --field transcript --user-lexicon brands.tsv

The most frequent guessed words (`fallback`, `segment`, `model`) are what to add to the user lexicon or the training data.
"""
from __future__ import annotations

import argparse
import collections
import json
import random
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))

from donglaog2p import G2P, check  # noqa: E402


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--file", type=Path, required=True)
    parser.add_argument("--field", help="read this field of each JSON line instead of plain text lines")
    parser.add_argument("--limit", type=int, default=20000)
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("--user-lexicon", action="append")
    parser.add_argument("--en-model", default="auto")
    parser.add_argument("--default-lang", choices=("vi", "en"), default="vi")
    args = parser.parse_args()

    texts = []
    for line in args.file.read_text(encoding="utf-8", errors="replace").splitlines():
        if args.field:
            line = json.loads(line)[args.field]
        if line.strip():
            texts.append(line.strip())
    random.Random(args.seed).shuffle(texts)
    texts = texts[: args.limit]

    g2p = G2P(user_lexicon=args.user_lexicon, en_model=args.en_model, default_lang=args.default_lang)
    crashes, bad_vocab, digits = [], 0, 0
    sources, languages, guessed, dropped = collections.Counter(), collections.Counter(), collections.Counter(), collections.Counter()
    tokens = 0
    started = time.time()
    for text in texts:
        try:
            result = g2p.phonemize(text)
        except Exception as error:  # report, do not stop: the point is to find every failure
            crashes.append((text[:80], repr(error)))
            continue
        bad_vocab += bool(check(result.phones(syllable_marks=True, lang_marks=True)))
        digits += bool(re.search(r"\d", result.to_string()) or re.search(r"\d", result.normalized()))
        for token in result.tokens:
            if token.kind != "punct":
                tokens += 1
                sources[token.source] += 1
                languages[token.lang] += 1
        guessed.update(t.text.lower() for t in result.guessed())
        dropped.update(result.dropped)
    seconds = time.time() - started
    print(f"version {g2p.version}; {len(texts)} texts, {tokens} tokens, {len(texts) / max(seconds, 1e-9):.0f} texts/s")
    print(f"crashes: {len(crashes)} {crashes[:3]}")
    print(f"texts with tokens outside the vocabulary: {bad_vocab}; texts with a digit left in the output: {digits}")
    print("sources:", {k: f"{100 * v / max(tokens, 1):.2f}%" for k, v in sources.most_common()})
    print("languages:", {k: f"{100 * v / max(tokens, 1):.1f}%" for k, v in languages.most_common()})
    print("most frequent guessed words:", guessed.most_common(20))
    print("most frequent characters not read:", dropped.most_common(15))


if __name__ == "__main__":
    main()
