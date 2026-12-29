"""Read a UTF-8 file one line at a time: python examples/run_file.py sentences.txt."""
import sys
from pathlib import Path

from donglaog2p import G2P


def main() -> None:
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).with_name("sample_sentences.txt")
    g2p = G2P(language=None)
    with path.open(encoding="utf-8") as source:
        for line in source:
            text = line.strip()
            if text:
                print(text)
                print(g2p.phones(text))
                print()


if __name__ == "__main__":
    main()
