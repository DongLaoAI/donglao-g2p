"""Learned grapheme-to-phoneme model for English words the dictionary does not cover (names, brands, new words).

A small encoder-decoder Transformer over characters -> ARPAbet symbols with stress ("AH0", "K"...), trained on the dictionary
itself (`train_g2p.py`). The output goes through the same syllabification and IPA mapping as a dictionary entry.
"""
from __future__ import annotations

import re
from pathlib import Path
from typing import Dict, List, Optional, Sequence

import torch
from torch import nn

PAD, BOS, EOS = 0, 1, 2
MAX_LEN = 48
GRAPHEMES = tuple("abcdefghijklmnopqrstuvwxyz'")


def _causal(length: int, device: torch.device) -> torch.Tensor:
    """True above the diagonal: a position may not look at later ones."""
    return torch.triu(torch.ones(length, length, dtype=torch.bool, device=device), diagonal=1)


class G2PModel(nn.Module):
    def __init__(self, n_graphemes: int, n_phonemes: int, d_model: int = 256, heads: int = 4, layers: int = 3,
                 ff: int = 1024, dropout: float = 0.1) -> None:
        super().__init__()
        self.config = dict(n_graphemes=n_graphemes, n_phonemes=n_phonemes, d_model=d_model, heads=heads, layers=layers,
                           ff=ff, dropout=dropout)
        self.src_embed = nn.Embedding(n_graphemes, d_model, padding_idx=PAD)
        self.tgt_embed = nn.Embedding(n_phonemes, d_model, padding_idx=PAD)
        self.positions = nn.Embedding(MAX_LEN, d_model)
        self.encoder = nn.TransformerEncoder(
            nn.TransformerEncoderLayer(d_model, heads, ff, dropout, batch_first=True, norm_first=True),
            layers, norm=nn.LayerNorm(d_model), enable_nested_tensor=False,
        )
        self.decoder = nn.TransformerDecoder(
            nn.TransformerDecoderLayer(d_model, heads, ff, dropout, batch_first=True, norm_first=True),
            layers, norm=nn.LayerNorm(d_model),
        )
        self.out = nn.Linear(d_model, n_phonemes)

    def _embed(self, table: nn.Embedding, ids: torch.Tensor) -> torch.Tensor:
        positions = torch.arange(ids.size(1), device=ids.device)
        return table(ids) + self.positions(positions)

    def _encode(self, src: torch.Tensor) -> torch.Tensor:
        return self.encoder(self._embed(self.src_embed, src), src_key_padding_mask=src.eq(PAD))

    def forward(self, src: torch.Tensor, tgt_in: torch.Tensor) -> torch.Tensor:
        hidden = self.decoder(
            self._embed(self.tgt_embed, tgt_in), self._encode(src), tgt_mask=_causal(tgt_in.size(1), src.device),
            tgt_key_padding_mask=tgt_in.eq(PAD), memory_key_padding_mask=src.eq(PAD),
        )
        return self.out(hidden)

    @torch.no_grad()
    def greedy(self, src: torch.Tensor, max_len: int = MAX_LEN - 2) -> List[List[int]]:
        """Greedy decoding of a batch; each result stops at EOS."""
        self.eval()
        batch = src.size(0)
        memory = self._encode(src)
        tgt = torch.full((batch, 1), BOS, dtype=torch.long, device=src.device)
        done = torch.zeros(batch, dtype=torch.bool, device=src.device)
        for _ in range(max_len):
            hidden = self.decoder(
                self._embed(self.tgt_embed, tgt), memory, tgt_mask=_causal(tgt.size(1), src.device),
                memory_key_padding_mask=src.eq(PAD),
            )
            step = self.out(hidden[:, -1]).argmax(-1)
            step = step.masked_fill(done, PAD)
            tgt = torch.cat([tgt, step.unsqueeze(1)], dim=1)
            done |= step.eq(EOS)
            if bool(done.all()):
                break
        results = []
        for row in tgt[:, 1:].tolist():
            out = []
            for token in row:
                if token in (EOS, PAD):
                    break
                out.append(token)
            results.append(out)
        return results


def encode_word(word: str, table: Dict[str, int]) -> Optional[List[int]]:
    if not word or len(word) > MAX_LEN - 2 or any(c not in table for c in word):
        return None
    return [table[c] for c in word]


class OovModel:
    """Loads a trained checkpoint on first use and predicts the ARPAbet of a word (None if the word has unsupported characters)."""

    def __init__(self, path: Path, device: str = "cpu") -> None:
        self.path = Path(path)
        self.device = device
        self._model: Optional[G2PModel] = None
        self._cache: Dict[str, Optional[str]] = {}

    def _load(self) -> None:
        state = torch.load(self.path, map_location="cpu", weights_only=True)
        self.graphemes: Sequence[str] = state["graphemes"]
        self.phonemes: Sequence[str] = state["phonemes"]
        self.grapheme_ids = {c: i + 3 for i, c in enumerate(self.graphemes)}
        model = G2PModel(**state["config"])
        model.load_state_dict(state["model"])
        self._model = model.to(self.device).eval()

    def predict_many(self, words: Sequence[str]) -> List[Optional[str]]:
        if self._model is None:
            self._load()
        encoded = [encode_word(w, self.grapheme_ids) for w in words]
        keep = [i for i, e in enumerate(encoded) if e is not None]
        results: List[Optional[str]] = [None] * len(words)
        if keep:
            width = max(len(encoded[i]) for i in keep)
            src = torch.zeros(len(keep), width, dtype=torch.long)
            for row, i in enumerate(keep):
                src[row, : len(encoded[i])] = torch.tensor(encoded[i])
            for row, ids in zip(keep, self._model.greedy(src.to(self.device))):
                results[row] = " ".join(self.phonemes[t - 3] for t in ids) or None
        return results

    def __call__(self, word: str) -> Optional[str]:
        if word not in self._cache:
            self._cache[word] = self.predict_many([word])[0]
        return self._cache[word]
