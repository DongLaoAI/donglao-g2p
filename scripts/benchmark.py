"""How fast is it on your text? Times each half on one process, then the whole over several.

    python scripts/benchmark.py --file corpus.txt --limit 20000
    python scripts/benchmark.py --file data.jsonl --field transcript --workers 8 16 0

One process first (normalize, convert, both), then `phones` with each worker count (0 = every core). The first 300 texts are
run once beforehand so the caches are warm, as they are in any long run. Each figure is the median of --repeat runs with the range beside it, so run-to-run noise is visible. Numbers are for this machine
and this text: texts per second, and words per second (whitespace-separated) so that corpora with different line lengths can be compared.
"""
from __future__ import annotations

import argparse
import json
import os
import random
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))

from donglaog2p import G2P  # noqa: E402


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--file", type=Path, required=True)
    parser.add_argument("--field", help="read this field of each JSON line instead of plain text lines")
    parser.add_argument("--limit", type=int, default=20000)
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("--workers", type=int, nargs="*", default=[4, 16, 0])
    parser.add_argument("--user-lexicon", action="append")
    parser.add_argument("--default-lang", choices=("vi", "en"), default="vi")
    parser.add_argument("--repeat", type=int, default=5, help="runs per figure; the median and the range are reported")
    parser.add_argument("--no-native", action="store_true", help="do not use the Rust core even if it is built")
    args = parser.parse_args()

    texts = []
    for line in args.file.read_text(encoding="utf-8", errors="replace").splitlines():
        line = json.loads(line)[args.field] if args.field else line
        if line.strip():
            texts.append(line.strip())
    random.Random(args.seed).shuffle(texts)
    texts = texts[: args.limit]
    words = sum(len(t.split()) for t in texts)

    g2p = G2P(user_lexicon=args.user_lexicon, en_model=None, default_lang=args.default_lang,
              native=False if args.no_native else "auto")
    print(f"{len(texts)} texts, {words} words ({words / len(texts):.1f} per text), {os.cpu_count()} cores; core: {g2p.native_status}")

    def report(label, function, items):
        function(items[:300])  # warm the caches
        rates = []
        for _ in range(max(1, args.repeat)):
            started = time.perf_counter()
            function(items)
            rates.append(len(items) / (time.perf_counter() - started))
        rates.sort()
        median = rates[len(rates) // 2]
        print(f"  {label:34s} {median:9.0f} texts/s {words / len(items) * median:11.0f} words/s   "
              f"range {rates[0]:.0f}-{rates[-1]:.0f} over {len(rates)} runs")

    normalized = [g2p.normalize(t) for t in texts]
    report("normalize, 1 process", lambda xs: [g2p.normalize(t) for t in xs], texts)
    report("convert, 1 process", lambda xs: [g2p.convert(t) for t in xs], normalized)
    report("phones (both halves), 1 process", lambda xs: [g2p.phones(t) for t in xs], texts)
    for n in args.workers:
        report(f"phones, workers={n or os.cpu_count()}", lambda xs, n=n: g2p.phones(xs, workers=n), texts)


if __name__ == "__main__":
    main()
