"""The native core (Rust): build it, load it, call it.

One optional library, `libdgcore.so` (Rust, `rust/`), and one data file, the binary dictionary `dict.bin`:

  * the first half, `normalize` (tagger, language detection, verbalisers), and
  * the second half, `convert` (lookups in the dictionary),

for one text or for a whole list in one call on native threads. Both need `cargo` to build; without it the Python code runs.

    python -m donglaog2p.native build [--out DIR] [--glottal]     compile rust/ and write the dictionary
    python -m donglaog2p.native info  [--out DIR]                 is there a usable build for this checkout?

`G2P(native="auto")` uses the build in `donglaog2p/_native_build` when it is there and was made from this dictionary, these rules
and these Rust sources (fingerprints); otherwise the Python code runs, with identical results, only slower. `native=True` insists
and raises if there is no usable build; `native=False` never uses it; a path names another build directory.
"""
from __future__ import annotations

import argparse
import ctypes
import hashlib
import shutil
import subprocess
import sys
from array import array
from pathlib import Path
from typing import List, Optional, Tuple

from . import dictbuild
from .en.lexicon import Lexicon
from .tables import DATA_DIR

BUILD_DIR = Path(__file__).parent / "_native_build"
LIBRARY = "libdgcore.so"
DICTIONARY = "dict.bin"
FINGERPRINT = "dgcore.fingerprint"
RUST_DIR = Path(__file__).resolve().parents[2] / "rust"  # present in a source checkout, not in an installed wheel
# Python files the Rust code mirrors: an edit to one of them makes a build stale until it is rebuilt (and re-verified)
MIRRORED = ("segment.py", "lid.py", "numfmt.py", "pipeline.py", "vi/verbalize.py", "vi/numbers.py", "vi/syllable.py",
            "vi/orthography.py", "en/verbalize.py", "en/numbers.py", "en/lexicon.py")
MISS_FIELDS = 9
SYLLABLES, LANG_MARKS, WORD_MARKS = 1, 2, 4
OK, BAIL, SMALL = 0, 1, 2
MISS_WORD, MISS_SPELL, MISS_PHONEME, MISS_DIGITS = 0, 2, 3, 4
MODE_NORMALIZE, MODE_CONVERT = 1, 2
# status of one text of a batch (see rust/src/lib.rs)
ST_DONE, ST_REFUSED, ST_MISSES, ST_NO_CONVERT = 0, 1, 2, 3

Miss = Tuple[int, ...]
# one text of a batch: (status, tagged text as bytes or None, phoneme stream as bytes or None, misses)
BatchItem = Tuple[int, Optional[bytes], Optional[bytes], List[Miss]]


def find_cargo() -> Optional[str]:
    return shutil.which("cargo") or (str(Path.home() / ".cargo" / "bin" / "cargo") if (Path.home() / ".cargo" / "bin" / "cargo").exists() else None)


def _digest(files) -> str:
    digest = hashlib.sha256()
    for path in files:
        digest.update(path.name.encode())
        digest.update(path.read_bytes())
    return digest.hexdigest()


def rust_fingerprint() -> str:
    """Two hashes, one per line: the Rust sources with `patterns.tsv`, then the Python files the Rust code mirrors. An installed
    wheel has no Rust sources (the first line is then empty) but still checks the second."""
    package = Path(__file__).parent
    mirrored = _digest([package / name for name in MIRRORED])
    if not (RUST_DIR / "Cargo.toml").exists():
        return f"\n{mirrored}"
    sources = [RUST_DIR / "Cargo.toml", RUST_DIR / "patterns.tsv", *sorted((RUST_DIR / "src").glob("*.rs"))]
    return f"{_digest(sources)}\n{mirrored}"


def build(out_dir: Optional[Path] = None, glottal_onset: bool = False) -> Path:
    """Compile the Rust core and write the dictionary into `out_dir` (default `_native_build`)."""
    out = Path(out_dir or BUILD_DIR)
    cargo = find_cargo()
    if cargo is None or not (RUST_DIR / "Cargo.toml").exists():
        raise RuntimeError("the native core needs cargo (the Rust toolchain, https://rustup.rs) and the rust/ directory of a source checkout")
    out.mkdir(parents=True, exist_ok=True)
    target = Path.home() / ".cache" / "donglaog2p" / "rust-target"  # outside the project, keeps the dependencies between builds
    done = subprocess.run([cargo, "build", "--release", "--manifest-path", str(RUST_DIR / "Cargo.toml"), "--target-dir", str(target)],
                          capture_output=True, text=True)
    if done.returncode != 0:
        raise RuntimeError(f"compiling the Rust core failed:\n{done.stderr[-3000:]}")
    shutil.copy2(target / "release" / LIBRARY, out / LIBRARY)
    dictbuild.build(out / DICTIONARY, Lexicon(), glottal_onset)
    (out / FINGERPRINT).write_text(rust_fingerprint())
    return out


def usable(directory: Path, lexicon: Lexicon, glottal_onset: bool) -> Optional[str]:
    """None if `directory` holds a build that matches this checkout, else the reason it cannot be used."""
    library, dictionary, fingerprint = directory / LIBRARY, directory / DICTIONARY, directory / FINGERPRINT
    if not library.exists() or not dictionary.exists() or not fingerprint.exists():
        return f"no build in {directory} (python -m donglaog2p.native build, needs cargo)"
    try:
        stored, glottal = dictbuild.read_fingerprint(dictionary)
    except ValueError as error:
        return str(error)
    if glottal != glottal_onset or stored != dictbuild.fingerprint(lexicon, glottal_onset):
        return f"the build in {directory} is stale or was made with other options: rebuild it"
    old, current = fingerprint.read_text().split("\n"), rust_fingerprint().split("\n")
    if len(old) != 2 or old[1] != current[1] or (current[0] and old[0] != current[0]):
        return "the build is stale: the Rust sources or a Python file they mirror changed; rebuild and re-verify"
    return None


class NativeEngine:
    """The Rust core: both halves, for one text or a list. Thread safe: the engine and the dictionary are read-only after opening,
    every call keeps its own scratch memory, and the buffers here are created per call."""

    def __init__(self, directory: Path, default_lang: str, numbers: str, switch_cost: float, extra_dir: Optional[str] = None) -> None:
        self._lib = ctypes.CDLL(str(directory / LIBRARY))
        lib = self._lib
        lib.dgn_open.restype = ctypes.c_void_p
        lib.dgn_open.argtypes = [ctypes.c_char_p]
        lib.dgn_close.argtypes = [ctypes.c_void_p]
        lib.dgn_error.restype = ctypes.c_char_p
        lib.dgn_convert.restype = ctypes.c_int
        lib.dgn_convert.argtypes = [
            ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t,
            ctypes.POINTER(ctypes.c_size_t), ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t),
        ]
        lib.dgn_normalize.restype = ctypes.c_int
        lib.dgn_normalize.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p, ctypes.c_size_t,
                                      ctypes.POINTER(ctypes.c_size_t)]
        lib.dgn_run_batch.restype = ctypes.c_void_p
        lib.dgn_run_batch.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t,
                                      ctypes.c_int, ctypes.c_int, ctypes.c_int]
        lib.dgn_batch_status.restype = ctypes.c_void_p
        lib.dgn_batch_status.argtypes = [ctypes.c_void_p]
        lib.dgn_batch_part.restype = ctypes.c_void_p
        lib.dgn_batch_part.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
        lib.dgn_batch_free.argtypes = [ctypes.c_void_p]
        config = (f"data_dir={DATA_DIR}\nextra_dir={extra_dir or ''}\ndefault_lang={default_lang}\nnumbers={numbers}\n"
                  f"switch_cost={switch_cost!r}\ndict_path={directory / DICTIONARY}\n")
        self._handle = lib.dgn_open(config.encode())
        if not self._handle:
            raise RuntimeError(f"cannot open the native core: {lib.dgn_error().decode(errors='replace').rstrip(chr(0))}")

    # -- one text -----------------------------------------------------------------------------------------------------------
    def normalize(self, text: str) -> Optional[str]:
        """What `G2P.normalize` returns, or None when the text has to go to the Python code (characters it does not read exactly
        as Python does, explicit `<sub>`/`<phoneme>`, anything unexpected)."""
        try:
            data = text.encode("utf-8")
        except UnicodeEncodeError:
            return None
        size = max(1 << 12, 4 * len(data))
        length = ctypes.c_size_t()
        for _ in range(2):
            buffer = ctypes.create_string_buffer(size)
            status = self._lib.dgn_normalize(self._handle, data, len(data), ctypes.addressof(buffer), size, ctypes.byref(length))
            if status == OK:
                return buffer.raw[: length.value].decode("utf-8")
            if status != SMALL:
                return None
            size = length.value + 64
        return None

    def convert(self, data: bytes, default_lang: int, flags: int) -> Optional[Tuple[bytes, List[Miss]]]:
        """`(phoneme stream with placeholders, misses)` of normalised text, or None when the Python code has to read it."""
        n = len(data)
        out_cap, miss_cap = 16 * n + 256, MISS_FIELDS * (n // 4 + 2)
        out_len, miss_n = ctypes.c_size_t(), ctypes.c_size_t()
        for _ in range(2):
            out = ctypes.create_string_buffer(out_cap)
            miss = (ctypes.c_int32 * miss_cap)()
            status = self._lib.dgn_convert(self._handle, data, n, default_lang, flags, ctypes.addressof(out), out_cap,
                                           ctypes.byref(out_len), ctypes.addressof(miss), miss_cap, ctypes.byref(miss_n))
            if status == OK:
                count = miss_n.value
                fields = miss[: count * MISS_FIELDS]
                return out.raw[: out_len.value], [tuple(fields[i:i + MISS_FIELDS]) for i in range(0, count * MISS_FIELDS, MISS_FIELDS)]
            if status == BAIL:
                return None
            out_cap, miss_cap = max(out_cap, out_len.value), max(miss_cap, miss_n.value * MISS_FIELDS)  # the buffers were too small: once more
        return None

    # -- a list, in one call, on native threads -----------------------------------------------------------------------------
    def run_batch(self, texts: List[bytes], mode: int, threads: int = 1, default_lang: int = 0, flags: int = 0) -> List[BatchItem]:
        """Read every text in one call on `threads` native threads (no processes, no GIL). `mode` is MODE_NORMALIZE, MODE_CONVERT or
        both; the items are described at `BatchItem`."""
        n = len(texts)
        if n == 0:
            return []
        offsets = array("Q", [0])
        total = 0
        for item in texts:
            total += len(item)
            offsets.append(total)
        lib = self._lib
        batch = lib.dgn_run_batch(self._handle, b"".join(texts), offsets.buffer_info()[0], n, threads, mode, default_lang, flags)
        if not batch:
            return [(ST_REFUSED, None, None, [])] * n
        try:
            status = ctypes.string_at(lib.dgn_batch_status(batch), n)

            def part(which: int, unit: int):
                offs = (ctypes.c_uint64 * (n + 1)).from_address(lib.dgn_batch_part(batch, which, 1))
                size = offs[n]
                if which == 3:
                    values = (ctypes.c_int32 * size).from_address(lib.dgn_batch_part(batch, 3, 0)) if size else ()
                    return offs, list(values)
                return offs, (ctypes.string_at(lib.dgn_batch_part(batch, which, 0), size) if size else b"")

            tagged_off, tagged = part(1, 1)
            stream_off, stream = part(2, 1)
            miss_off, misses = part(3, 4)
            out: List[BatchItem] = []
            for i in range(n):
                code = status[i]
                if code == ST_REFUSED:
                    out.append((code, None, None, []))
                    continue
                t = tagged[tagged_off[i]:tagged_off[i + 1]] if mode & MODE_NORMALIZE else None
                if not mode & MODE_CONVERT or code == ST_NO_CONVERT:
                    out.append((code, t, None, []))
                    continue
                a, b = miss_off[i], miss_off[i + 1]
                found = [tuple(misses[k:k + MISS_FIELDS]) for k in range(a, b, MISS_FIELDS)]
                out.append((code, t, stream[stream_off[i]:stream_off[i + 1]], found))
            return out
        finally:
            lib.dgn_batch_free(batch)

    def normalize_many(self, texts: List[str], threads: int = 1) -> List[Optional[str]]:
        """`normalize` for a list; each item is the result or None."""
        encoded: List[bytes] = []
        for text in texts:
            try:
                encoded.append(text.encode("utf-8"))
            except UnicodeEncodeError:
                encoded.append(b"\xff")  # not UTF-8: the core refuses it and the Python code reads the text
        return [item[1].decode("utf-8") if item[0] == ST_DONE else None for item in self.run_batch(encoded, MODE_NORMALIZE, threads)]

    def close(self) -> None:
        if self._handle:
            self._lib.dgn_close(self._handle)
            self._handle = None

    def __del__(self) -> None:
        try:
            self.close()
        except Exception:
            pass


def main() -> None:
    parser = argparse.ArgumentParser(prog="python -m donglaog2p.native", description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=("build", "info"))
    parser.add_argument("--out", type=Path, default=BUILD_DIR)
    parser.add_argument("--glottal", action="store_true", help="build for G2P(glottal_onset=True)")
    args = parser.parse_args()
    if args.command == "build":
        out = build(args.out, args.glottal)
        print(f"built {out / LIBRARY} and {out / DICTIONARY} ({(out / DICTIONARY).stat().st_size / 1e6:.1f} MB)")
        return
    reason = usable(args.out, Lexicon(), args.glottal)
    print("native core: " + ("usable" if reason is None else reason))
    sys.exit(0 if reason is None else 1)


if __name__ == "__main__":
    main()
