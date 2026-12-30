"""The output notation: the closed set of symbols a result is written in (see README, "Read the output")."""
from ._native import check, compact_vocab, expand, nonverbal, tokenize, vocab

VOCAB = tuple(vocab())
COMPACT_VOCAB = tuple(compact_vocab())  # the chars of G2P(compact=True), one per symbol
NONVERBAL = dict(nonverbal())  # "[name]" -> its symbol
__all__ = ["COMPACT_VOCAB", "NONVERBAL", "VOCAB", "check", "expand", "tokenize"]
