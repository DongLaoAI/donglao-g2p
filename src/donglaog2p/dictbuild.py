"""Build the binary dictionary the native core maps into memory.

Everything in it is computed by the Python code that reads words when the core does not: the English entries by
`arpabet.to_syllables` over the bundled CMUdict, the Vietnamese ones by `vi.syllable.phonemize` over every spelling of every
valid syllable (so the core never decides anything the Python side would decide differently). Words that need context
(heteronyms) and words that need computation (inflections, compounds, anything unknown) are left out: the core hands those back.

File layout, little-endian, all offsets in bytes from the start of the file unless marked "blob":

    0   "DGD1"
    4   u32 flags            bit 0: built with glottal_onset
    8   u32 n_vocab          phoneme tokens (ids are one byte)
    12  u32 en_count         entries in the English index
    16  u32 vi_count         entries in the Vietnamese index
    20  u32 vocab_off        n_vocab x u32, offsets into the blob of  u8 length + UTF-8 token
    24  u32 en_off           en_count x (u32 key_off, u32 rec_off), sorted by key bytes; offsets into the blob
    28  u32 vi_off           the same for Vietnamese
    32  u32 blob_off
    36  u32 file size
    40  32 bytes             fingerprint of what the content was computed from (see `fingerprint`)
    72  index tables, then the blob. A key is  u8 length + bytes; a record is  u8 n + n token ids.
"""
from __future__ import annotations

import hashlib
import re
import struct
import unicodedata
from pathlib import Path
from typing import Dict, Iterable, List, Tuple

from . import phoneset
from .en import arpabet, heteronyms
from .en.lexicon import Lexicon
from .vi import orthography as orth
from .vi import syllable as vi_syllable

HEADER_SIZE = 72
_PACKAGE = Path(__file__).parent
_TONE_MARK_OF = {tone: mark for mark, tone in orth.TONE_MARKS.items()}


def fingerprint(lexicon: Lexicon, glottal_onset: bool) -> bytes:
    """A hash of the dictionary file and of the source of every module whose behaviour the content copies."""
    digest = hashlib.sha256()
    digest.update(lexicon.path.read_bytes())
    for name in ("phoneset.py", "en/arpabet.py", "en/heteronyms.py", "vi/syllable.py", "vi/orthography.py", "dictbuild.py"):
        digest.update((_PACKAGE / name).read_bytes())
    digest.update(b"glottal" if glottal_onset else b"plain")
    return digest.digest()


def vietnamese_surfaces() -> List[str]:
    """Every lower-case NFC spelling of every syllable `vi.syllable.parse` accepts: the tone mark on each vowel in turn."""
    bases = set()
    for onset in ("",) + vi_syllable.ORTH_ONSETS:
        for run in list(vi_syllable._RIMES) + list(vi_syllable._LENIENT_RIMES):
            for coda in vi_syllable.ORTH_CODAS:
                base = onset + run + coda
                if vi_syllable.parse(base) is not None:
                    bases.add(base)
    surfaces = set(bases)
    for base in bases:
        decomposed = unicodedata.normalize("NFD", base)
        # positions just after each vowel letter together with its own marks (breve, circumflex, horn)
        spots, i = [], 0
        while i < len(decomposed):
            if unicodedata.normalize("NFC", decomposed[i]) in orth.VOWELS:
                j = i + 1
                while j < len(decomposed) and unicodedata.combining(decomposed[j]) and decomposed[j] not in orth.TONE_MARKS:
                    j += 1
                spots.append(j)
                i = j
            else:
                i += 1
        for spot in spots:
            for mark in _TONE_MARK_OF.values():
                surfaces.add(unicodedata.normalize("NFC", decomposed[:spot] + mark + decomposed[spot:]))
    return sorted(surfaces)


def _record(tokens: Iterable[str]) -> bytes:
    ids = bytes(phoneset.TOKEN_TO_ID[t] for t in tokens)
    return bytes([len(ids)]) + ids


def build(path: Path, lexicon: Lexicon, glottal_onset: bool = False) -> Dict[str, int]:
    """Write the dictionary to `path`; returns the entry counts."""
    path = Path(path)
    assert len(phoneset.VOCAB) < 256
    english: List[Tuple[bytes, bytes]] = []
    for word, prons in lexicon.entries.items():
        if not re.fullmatch(r"[a-z']+", word) or len(word) > 255:
            continue
        if len(prons) > 1 and heteronyms.is_heteronym(word):
            continue  # read from context, by the Python side
        tokens: List[str] = []
        for k, syllable in enumerate(arpabet.to_syllables(prons[0])):
            if k:
                tokens.append(phoneset.SYLLABLE_BOUNDARY)
            tokens.extend(syllable)
        record = _record(tokens)
        if len(tokens) < 256:
            english.append((word.encode(), record))
    vietnamese: List[Tuple[bytes, bytes]] = []
    for surface in vietnamese_surfaces():
        phones = vi_syllable.phonemize(surface, glottal_onset=glottal_onset)
        key = surface.encode("utf-8")
        if phones and len(key) <= 255:
            vietnamese.append((key, _record(phones)))
    english.sort(key=lambda kv: kv[0])
    vietnamese.sort(key=lambda kv: kv[0])

    blob = bytearray()
    vocab_offsets = []
    for token in phoneset.VOCAB:
        vocab_offsets.append(len(blob))
        raw = token.encode("utf-8")
        blob += bytes([len(raw)]) + raw

    def index(entries: List[Tuple[bytes, bytes]]) -> bytes:
        out = bytearray()
        for key, record in entries:
            key_off = len(blob)
            blob.extend(bytes([len(key)]) + key)
            rec_off = len(blob)
            blob.extend(record)
            out += struct.pack("<II", key_off, rec_off)
        return bytes(out)

    en_index, vi_index = index(english), index(vietnamese)
    vocab_table = b"".join(struct.pack("<I", o) for o in vocab_offsets)
    vocab_off = HEADER_SIZE
    en_off = vocab_off + len(vocab_table)
    vi_off = en_off + len(en_index)
    blob_off = vi_off + len(vi_index)
    size = blob_off + len(blob)
    header = (b"DGD1" + struct.pack("<IIIIIIIII", 1 if glottal_onset else 0, len(phoneset.VOCAB), len(english), len(vietnamese),
                                     vocab_off, en_off, vi_off, blob_off, size) + fingerprint(lexicon, glottal_onset))
    assert len(header) == HEADER_SIZE
    path.write_bytes(header + vocab_table + en_index + vi_index + bytes(blob))
    return {"english": len(english), "vietnamese": len(vietnamese), "bytes": size}


def read_fingerprint(path: Path) -> Tuple[bytes, bool]:
    """`(fingerprint, built with glottal onset)` from a dictionary file's header, or raises ValueError."""
    with open(path, "rb") as f:
        header = f.read(HEADER_SIZE)
    if len(header) < HEADER_SIZE or header[:4] != b"DGD1":
        raise ValueError(f"{path} is not a donglaog2p dictionary")
    return header[40:72], bool(struct.unpack_from("<I", header, 4)[0] & 1)
