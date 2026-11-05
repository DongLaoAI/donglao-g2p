import sys
from pathlib import Path

import pytest

torch = pytest.importorskip("torch", reason="the English OOV model needs PyTorch (pip install donglaog2p[model])")
nn = torch.nn

from donglaog2p import G2P
from donglaog2p.en import train_g2p
from donglaog2p.en.lexicon import Lexicon
from donglaog2p.en.model import BOS, EOS, GRAPHEMES, PAD, G2PModel, OovModel


def _train_small(pairs, steps=300):
    phoneme_list = sorted({p for _, phones in pairs for p in phones})
    graphemes = {c: i + 3 for i, c in enumerate(GRAPHEMES)}
    phonemes = {p: i + 3 for i, p in enumerate(phoneme_list)}
    torch.manual_seed(0)
    model = G2PModel(len(GRAPHEMES) + 3, len(phoneme_list) + 3, d_model=96, heads=2, layers=2, ff=192, dropout=0.0)
    optimizer = torch.optim.AdamW(model.parameters(), lr=3e-3)
    loss_fn = nn.CrossEntropyLoss(ignore_index=PAD)
    src, tgt = train_g2p.collate(pairs, graphemes, phonemes, "cpu")
    model.train()
    for _ in range(steps):
        logits = model(src, tgt[:, :-1])
        loss = loss_fn(logits.reshape(-1, logits.size(-1)), tgt[:, 1:].reshape(-1))
        optimizer.zero_grad()
        loss.backward()
        optimizer.step()
    return model, phoneme_list


def test_a_small_model_memorises_its_training_words(tmp_path):
    pairs = train_g2p.load_pairs(Lexicon())[:40]
    model, phoneme_list = _train_small(pairs)
    path = tmp_path / "g2p.pt"
    torch.save({"model": model.state_dict(), "config": model.config, "graphemes": list(GRAPHEMES), "phonemes": phoneme_list}, path)
    predictor = OovModel(path)
    predicted = predictor.predict_many([w for w, _ in pairs])
    exact = sum(" ".join(gold) == guess for (_, gold), guess in zip(pairs, predicted))
    assert exact >= 36, f"only {exact}/40 reproduced"


def test_unsupported_input_gives_none(tmp_path):
    pairs = train_g2p.load_pairs(Lexicon())[:8]
    model, phoneme_list = _train_small(pairs, steps=5)
    path = tmp_path / "g2p.pt"
    torch.save({"model": model.state_dict(), "config": model.config, "graphemes": list(GRAPHEMES), "phonemes": phoneme_list}, path)
    predictor = OovModel(path)
    assert predictor("naïve") is None and predictor("") is None and predictor("x" * 80) is None


def test_edit_distance_and_split_are_stable():
    assert train_g2p.edit_distance(list("kitten"), list("sitting")) == 3
    pairs = train_g2p.load_pairs(Lexicon())
    train, dev = train_g2p.split_dev(pairs, 0.02)
    assert len(train) + len(dev) == len(pairs) and 1500 < len(dev) < 3500
    assert train_g2p.split_dev(pairs, 0.02)[1] == dev  # the split is a function of the spelling only


def test_the_training_script_runs_and_writes_a_checkpoint(tmp_path, monkeypatch):
    out = tmp_path / "g2p.pt"
    monkeypatch.setattr(sys, "argv", [
        "train_g2p", "--out", str(out), "--max-words", "60", "--steps", "6", "--batch", "16", "--warmup", "2",
        "--device", "cpu", "--dev-fraction", "0.1", "--eval-every", "0", "--layers", "1", "--d-model", "32",
    ])
    train_g2p.main()
    state = torch.load(out, map_location="cpu", weights_only=True)
    assert state["steps"] == 6 and set(state) >= {"model", "config", "graphemes", "phonemes"}
    # and the pipeline can load what the script wrote
    assert G2P(en_model=out).model is not None


def test_the_pipeline_uses_the_model_only_for_words_the_dictionary_cannot_read():
    g = G2P(en_model=None)
    g.model = lambda word: "K AE1 T"  # stands in for a trained checkpoint
    unknown, known = g.phonemize("xyzzyq hello").tokens
    assert unknown.source == "model" and unknown.phones == ("ˈ", "k", "æ", "t")
    assert known.source == "lexicon"
    g.model = lambda word: "NOT ARPA"  # an invalid prediction is not trusted
    assert g.phonemize("xyzzyq").tokens[0].source == "fallback"


def test_special_tokens_do_not_collide():
    assert len({PAD, BOS, EOS}) == 3 and min(PAD, BOS, EOS) == 0
