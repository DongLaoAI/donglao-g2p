# Accent restoration

> The package does **not** ship a model: the corpus it was first trained on has no confirmed licence. Train one on text you may use
> (`python scripts/train_restore.py --text yours.txt --out restore.tsv.gz`) and pass `restore_accents="restore.tsv.gz"`.

`G2P(restore_accents=True)` gives toneless Vietnamese words their accents before they are said (`toi muon mua ve may bay` becomes
`tôi muốn mua vé máy bay`), using a syllable bigram language model (`src/donglaog2p/restore.py`, model in
`src/donglaog2p/data/vi/restore.tsv.gz`, 0.8 MB) and a Viterbi search over each run of consecutive Vietnamese words; a word that
already has a mark stays and anchors its neighbours, a number, an English word or punctuation ends a run, and the case of each
word is kept. It is off by default, and a different spelling changes `version`.

Measured by `scripts/train_restore.py` on 2,215 lines held out of the training text (accents stripped, restored, compared with
the originals; 56,388 syllables): **92.1%** of syllables right, against 71.4% for always choosing the most frequent accented form.
The bigram weight and the pruning were chosen on a separate development split, not on those lines. What this does not tell you:
the training text is web text (property listings and news, 1.1 million syllables), the test lines come from the same kind of
text, and SMS, chat or call-centre speech will score lower; 3.5% of the test syllables never occurred in training and cannot be
restored except by luck. Language detection runs before restoration, so a toneless Vietnamese word that is also an English word
(`phi`, `can`) can still be read as English, and a text written entirely in capitals is read as acronyms. To measure your own
domain, train on accented text of it: `python scripts/train_restore.py --text yours.txt --out restore.tsv.gz`, and pass
`restore_accents="restore.tsv.gz"`.

