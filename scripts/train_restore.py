"""Train the accent-restoration model on accented Vietnamese text and measure it on lines it has not seen.

    python scripts/train_restore.py --text corpus.txt --out donglaog2p/data/vi/restore.tsv.gz --holdout 20

Every `--holdout`-th line (by position) is kept out of the training and used to test: the accents are stripped from it, the
model restores them, and the restored syllables are compared with the originals. Reported: accuracy over all syllables of the test lines (those the training text never contained count, restored or not), over the ones it did
contain, over the ambiguous ones, and for the baseline that always picks the most frequent form of a syllable. The file written is the one that was measured.
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))

from donglaog2p import restore  # noqa: E402
from donglaog2p.vi import orthography as orth  # noqa: E402


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--text", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--holdout", type=int, default=20, help="keep every Nth line for testing (0: train on everything)")
    parser.add_argument("--min-bigram", type=int, default=1, help="drop bigrams seen fewer times (1 scored best on a development split)")
    parser.add_argument("--weight", type=float, default=restore.BIGRAM_WEIGHT, help="weight of the bigram against the unigram")
    args = parser.parse_args()

    lines = [l.strip() for l in args.text.read_text(encoding="utf-8", errors="replace").splitlines() if l.strip()]
    test = [l for i, l in enumerate(lines) if args.holdout and i % args.holdout == 0]
    train_lines = [l for i, l in enumerate(lines) if not (args.holdout and i % args.holdout == 0)]
    unigrams, bigrams = restore.train(train_lines, args.min_bigram)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    restore.save(args.out, unigrams, bigrams)
    print(f"{len(train_lines)} training lines, {len(test)} test lines; {len(unigrams)} syllables, {len(bigrams)} bigrams "
          f"-> {args.out} ({args.out.stat().st_size / 1e6:.2f} MB)")
    if not test:
        return

    model = restore.AccentRestorer(args.out, args.weight)
    total = right = unseen = unseen_right = ambiguous = ambiguous_right = base_right = 0
    for line in test:
        gold = restore.syllables_of(orth.clean(line))
        if not gold:
            continue
        stripped = [restore.skeleton(w) for w in gold]
        guess = model.restore(stripped)
        for g, r, s in zip(gold, guess, stripped):
            options = model.candidates.get(s, [])
            total += 1
            right += g == r
            base_right += g == (options[0] if options else s)
            if g not in model.unigram:
                unseen += 1  # never seen in training: it can only be right by luck
                unseen_right += g == r
            if len(options) > 1:
                ambiguous += 1
                ambiguous_right += g == r
    print(f"syllables tested: {total} ({unseen} not in the training text, {ambiguous} with more than one accented form)")
    print(f"  all syllables      model {100 * right / total:.2f}%   most-frequent baseline {100 * base_right / total:.2f}%")
    print(f"  seen in training   model {100 * (right - unseen_right) / (total - unseen):.2f}%")
    print(f"  ambiguous          model {100 * ambiguous_right / ambiguous:.2f}%")

if __name__ == "__main__":
    main()
