"""Command line: `python -m donglaog2p "Xin chào, hello 123"` prints the phoneme stream (text from stdin if none is given).

    --normalize   stop after the first half: print the normalised, language-tagged text
    --convert     the input is already normalised text: only the second half runs (fast)
    --workers N   spread many lines over N processes (0: every core)
"""
from __future__ import annotations

import argparse
import json
import sys

from .pipeline import G2P


def main() -> None:
    parser = argparse.ArgumentParser(prog="python -m donglaog2p", description=__doc__)
    parser.add_argument("text", nargs="?", help="text to read; stdin (one line per text) when omitted")
    parser.add_argument("--user-lexicon", action="append", help="user lexicon TSV (repeatable)")
    parser.add_argument("--tables-dir", help="directory of table overrides")
    parser.add_argument("--en-model", default="auto", help="trained English G2P checkpoint, or 'auto'")
    parser.add_argument("--default-lang", choices=("vi", "en"), default="vi")
    parser.add_argument("--numbers", choices=("north", "south"), default="north")
    parser.add_argument("--syllables", action="store_true", help="mark syllable boundaries with ·")
    parser.add_argument("--lang-marks", action="store_true", help="mark language switches with <vi> / <en>")
    parser.add_argument("--normalize", action="store_true", help="print the normalised, language-tagged text")
    parser.add_argument("--convert", action="store_true", help="the input is normalised text: read it, detect nothing")
    parser.add_argument("--native", choices=("auto", "on", "off"), default="auto", help="the Rust core: use it if built, require it, or not")
    parser.add_argument("--workers", type=int, default=None, help="processes for many lines (0: every core)")
    parser.add_argument("--explain", action="store_true", help="one line per token: text, language, source, phonemes")
    parser.add_argument("--json", action="store_true", help="JSON lines with tokens and the version")
    args = parser.parse_args()

    g2p = G2P(user_lexicon=args.user_lexicon, tables_dir=args.tables_dir, en_model=args.en_model,
              default_lang=args.default_lang, numbers=args.numbers,
              native={"auto": "auto", "on": True, "off": False}[args.native])
    texts = [args.text] if args.text is not None else [line.rstrip("\n") for line in sys.stdin]
    marks = dict(syllable_marks=args.syllables, lang_marks=args.lang_marks)
    if args.normalize or args.convert or (args.workers is not None and not args.json and not args.explain):
        if args.normalize:
            lines = g2p.normalize(texts, workers=args.workers)
        elif args.convert:
            lines = g2p.convert(texts, workers=args.workers, **marks)
        else:
            lines = g2p.phones(texts, workers=args.workers, **marks)
        print("\n".join(lines))
        return
    for text in texts:
        result = g2p.phonemize(text)
        if args.json:
            print(json.dumps({
                "text": result.text, "version": result.version, "dropped": list(result.dropped),
                "phones": result.phones(syllable_marks=args.syllables, lang_marks=args.lang_marks),
                "tokens": [{"text": t.text, "lang": t.lang, "kind": t.kind, "source": t.source, "span": t.span,
                            "syllables": [list(s) for s in t.syllables]} for t in result.tokens],
            }, ensure_ascii=False))
        elif args.explain:
            for t in result.tokens:
                print(f"{t.text}\t{t.lang}\t{t.source}\t{' '.join(t.phones)}")
            if result.dropped:
                print(f"# not read: {''.join(result.dropped)}", file=sys.stderr)
        else:
            print(result.to_string(syllable_marks=args.syllables, lang_marks=args.lang_marks))


if __name__ == "__main__":
    main()
