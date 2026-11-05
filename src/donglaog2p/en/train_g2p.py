"""Train the grapheme-to-phoneme model for out-of-dictionary English words on the bundled dictionary.

    python -m donglaog2p.en.train_g2p --out donglaog2p/data/en/g2p.pt --steps 12000 --device cuda

Words are split into train and dev by a hash of the spelling (so the split never changes); dev word error rate (exact ARPAbet
match, stress included), the same without stress, and phoneme error rate are printed during training and with the final model.
"""
from __future__ import annotations

import argparse
import hashlib
import math
import random
import time
from pathlib import Path
from typing import List, Sequence, Tuple

import torch
from torch import nn

from ..tables import DATA_DIR
from .lexicon import Lexicon
from .model import BOS, EOS, GRAPHEMES, MAX_LEN, PAD, G2PModel, encode_word

Pair = Tuple[str, List[str]]


def load_pairs(lexicon: Lexicon) -> List[Pair]:
    """One `(spelling, ARPAbet symbols)` pair per dictionary word: the first listed pronunciation."""
    allowed = set(GRAPHEMES)
    pairs = []
    for word, prons in lexicon.entries.items():
        phones = prons[0].split()
        if word and all(c in allowed for c in word) and len(word) <= MAX_LEN - 2 and len(phones) <= MAX_LEN - 2:
            pairs.append((word, phones))
    return sorted(pairs)


def split_dev(pairs: Sequence[Pair], fraction: float) -> Tuple[List[Pair], List[Pair]]:
    train, dev = [], []
    for pair in pairs:
        bucket = int(hashlib.sha1(pair[0].encode()).hexdigest()[:8], 16) % 10_000
        (dev if bucket < fraction * 10_000 else train).append(pair)
    return train, dev


def collate(batch: Sequence[Pair], graphemes: dict, phonemes: dict, device: str):
    src = [[graphemes[c] for c in word] for word, _ in batch]
    tgt = [[BOS] + [phonemes[p] for p in phones] + [EOS] for _, phones in batch]
    src_t = torch.full((len(batch), max(map(len, src))), PAD, dtype=torch.long)
    tgt_t = torch.full((len(batch), max(map(len, tgt))), PAD, dtype=torch.long)
    for i, (s, t) in enumerate(zip(src, tgt)):
        src_t[i, : len(s)] = torch.tensor(s)
        tgt_t[i, : len(t)] = torch.tensor(t)
    return src_t.to(device), tgt_t.to(device)


def edit_distance(a: Sequence[str], b: Sequence[str]) -> int:
    previous = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        current = [i]
        for j, y in enumerate(b, 1):
            current.append(min(previous[j] + 1, current[j - 1] + 1, previous[j - 1] + (x != y)))
        previous = current
    return previous[-1]


def _strip_stress(phones: Sequence[str]) -> List[str]:
    return [p.rstrip("012") for p in phones]


@torch.no_grad()
def evaluate(model: G2PModel, dev: Sequence[Pair], phoneme_list: Sequence[str], graphemes: dict, device: str,
             limit: int = 5000) -> dict:
    model.eval()
    dev = list(dev)[:limit]
    wrong = wrong_unstressed = errors = total = 0
    for start in range(0, len(dev), 256):
        chunk = dev[start:start + 256]
        src = torch.full((len(chunk), max(len(w) for w, _ in chunk)), PAD, dtype=torch.long)
        for i, (word, _) in enumerate(chunk):
            src[i, : len(word)] = torch.tensor(encode_word(word, graphemes))
        for (_, gold), ids in zip(chunk, model.greedy(src.to(device))):
            guess = [phoneme_list[t - 3] for t in ids]
            wrong += guess != gold
            wrong_unstressed += _strip_stress(guess) != _strip_stress(gold)
            errors += edit_distance(guess, gold)
            total += len(gold)
    model.train()
    return {"WER": wrong / len(dev), "WER_no_stress": wrong_unstressed / len(dev), "PER": errors / total, "words": len(dev)}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=Path, default=DATA_DIR / "en" / "g2p.pt")
    parser.add_argument("--steps", type=int, default=12000)
    parser.add_argument("--batch", type=int, default=512)
    parser.add_argument("--lr", type=float, default=1e-3)
    parser.add_argument("--warmup", type=int, default=500)
    parser.add_argument("--device", default="cuda" if torch.cuda.is_available() else "cpu")
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("--dev-fraction", type=float, default=0.02)
    parser.add_argument("--eval-every", type=int, default=2000)
    parser.add_argument("--layers", type=int, default=3)
    parser.add_argument("--d-model", type=int, default=256)
    parser.add_argument("--max-words", type=int, default=0, help="use only the first N words (smoke tests)")
    args = parser.parse_args()

    random.seed(args.seed)
    torch.manual_seed(args.seed)
    pairs = load_pairs(Lexicon())
    if args.max_words:
        pairs = pairs[: args.max_words]
    train, dev = split_dev(pairs, args.dev_fraction)
    phoneme_list = sorted({p for _, phones in pairs for p in phones})
    graphemes = {c: i + 3 for i, c in enumerate(GRAPHEMES)}
    phonemes = {p: i + 3 for i, p in enumerate(phoneme_list)}
    print(f"{len(train)} train words, {len(dev)} dev words, {len(phoneme_list)} phoneme symbols, device {args.device}")

    model = G2PModel(len(GRAPHEMES) + 3, len(phoneme_list) + 3, d_model=args.d_model, layers=args.layers).to(args.device)
    print(f"{sum(p.numel() for p in model.parameters()) / 1e6:.2f}M parameters")
    optimizer = torch.optim.AdamW(model.parameters(), lr=args.lr, betas=(0.9, 0.98), weight_decay=0.01)
    loss_fn = nn.CrossEntropyLoss(ignore_index=PAD, label_smoothing=0.05)

    def lr_at(step: int) -> float:
        if step < args.warmup:
            return args.lr * (step + 1) / args.warmup
        progress = (step - args.warmup) / max(1, args.steps - args.warmup)
        return args.lr * 0.5 * (1 + math.cos(math.pi * progress))

    order: List[int] = []
    started = time.time()
    model.train()
    for step in range(args.steps):
        if len(order) < args.batch:
            order = random.sample(range(len(train)), len(train))
        batch = [train[order.pop()] for _ in range(min(args.batch, len(order)))]
        src, tgt = collate(batch, graphemes, phonemes, args.device)
        for group in optimizer.param_groups:
            group["lr"] = lr_at(step)
        logits = model(src, tgt[:, :-1])
        loss = loss_fn(logits.reshape(-1, logits.size(-1)), tgt[:, 1:].reshape(-1))
        optimizer.zero_grad(set_to_none=True)
        loss.backward()
        torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
        optimizer.step()
        if (step + 1) % 100 == 0:
            print(f"step {step + 1}/{args.steps} loss {loss.item():.4f} lr {lr_at(step):.2e} {time.time() - started:.0f}s")
        if args.eval_every and (step + 1) % args.eval_every == 0 and step + 1 < args.steps and dev:
            print("dev", evaluate(model, dev, phoneme_list, graphemes, args.device))

    if dev:
        print("final dev", evaluate(model, dev, phoneme_list, graphemes, args.device))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    torch.save(
        {"model": model.state_dict(), "config": model.config, "graphemes": list(GRAPHEMES), "phonemes": phoneme_list,
         "steps": args.steps, "seed": args.seed},
        args.out,
    )
    print(f"saved {args.out}")


if __name__ == "__main__":
    main()
