"""The native cores: build them, load them, call them.

Two libraries, both optional, both built by `python -m donglaog2p.native build`:

  * `libdgcore.so` (C, `csrc/`) with the binary dictionary `dict.bin`: the second half, `convert`.
  * `libdgnorm.so` (Rust, `rust/`): the first half, `normalize`. Needs `cargo`; skipped if there is none.

    python -m donglaog2p.native build [--out DIR] [--glottal]     compile csrc/core.c and write the dictionary
    python -m donglaog2p.native info  [--out DIR]                 is there a usable build for this checkout?

`G2P(native="auto")` uses the build in `donglaog2p/_native_build` when it is there and was made from this dictionary and these
rules (the dictionary stores a fingerprint); otherwise the Python code runs, with identical results, only slower. `native=True`
insists and raises if there is no usable build; `native=False` never uses it; a path names another build directory.
"""
from __future__ import annotations

import argparse
import ctypes
from array import array
import hashlib
import shutil
import subprocess
import sys
import threading
from pathlib import Path
from typing import List, Optional, Tuple

from . import dictbuild
from .en.lexicon import Lexicon
from .tables import DATA_DIR

NATIVE_DIR = Path(__file__).parent / "csrc"
BUILD_DIR = Path(__file__).parent / "_native_build"
LIBRARY = "libdgcore.so"
DICTIONARY = "dict.bin"
NORM_LIBRARY = "libdgnorm.so"
NORM_FINGERPRINT = "dgnorm.fingerprint"
RUST_DIR = Path(__file__).resolve().parents[2] / "rust"  # present in a source checkout, not in an installed wheel
# Python files the Rust code mirrors: an edit to one of them makes a Rust build stale until it is rebuilt (and re-verified)
MIRRORED = ("segment.py", "lid.py", "numfmt.py", "pipeline.py", "vi/verbalize.py", "vi/numbers.py", "vi/syllable.py",
            "vi/orthography.py", "en/verbalize.py", "en/numbers.py", "en/lexicon.py")
MISS_FIELDS = 9
SYLLABLES, LANG_MARKS, WORD_MARKS = 1, 2, 4
OK, BAIL, SMALL = 0, 1, 2
MISS_WORD, MISS_SPELL, MISS_PHONEME, MISS_DIGITS = 0, 2, 3, 4

Miss = Tuple[int, ...]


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


def build_rust(out: Path) -> Optional[str]:
    """Compile the Rust core into `out`. Returns None on success, else why it was skipped."""
    cargo = find_cargo()
    if cargo is None or not (RUST_DIR / "Cargo.toml").exists():
        return "no cargo (Rust toolchain) or no rust/ directory"
    target = Path.home() / ".cache" / "donglaog2p" / "rust-target"  # outside the project, keeps the dependencies between builds
    done = subprocess.run([cargo, "build", "--release", "--manifest-path", str(RUST_DIR / "Cargo.toml"), "--target-dir", str(target)],
                          capture_output=True, text=True)
    if done.returncode != 0:
        raise RuntimeError(f"compiling the Rust core failed:\n{done.stderr[-3000:]}")
    shutil.copy2(target / "release" / NORM_LIBRARY, out / NORM_LIBRARY)
    (out / NORM_FINGERPRINT).write_text(rust_fingerprint())
    return None


def build(out_dir: Optional[Path] = None, glottal_onset: bool = False, compiler: str = "cc", rust: bool = True) -> Path:
    """Compile the C core and write the dictionary into `out_dir` (default `_native_build`); also the Rust core when `rust` and
    there is a toolchain."""
    out = Path(out_dir or BUILD_DIR)
    out.mkdir(parents=True, exist_ok=True)
    command = [compiler, "-O2", "-Wall", "-Wextra", "-shared", "-fPIC", "-o", str(out / LIBRARY), str(NATIVE_DIR / "core.c")]
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode != 0:
        raise RuntimeError(f"compiling the native core failed ({' '.join(command)}):\n{done.stderr}")
    dictbuild.build(out / DICTIONARY, Lexicon(), glottal_onset)
    if rust:
        build_rust(out)
    return out


def usable_normalizer(directory: Path) -> Optional[str]:
    """None if `directory` holds a Rust build made from the current sources, else the reason it cannot be used."""
    library, fingerprint = directory / NORM_LIBRARY, directory / NORM_FINGERPRINT
    if not library.exists() or not fingerprint.exists():
        return f"no Rust build in {directory} (python -m donglaog2p.native build, needs cargo)"
    stored, current = fingerprint.read_text().split("\n"), rust_fingerprint().split("\n")
    if len(stored) != 2 or stored[1] != current[1] or (current[0] and stored[0] != current[0]):
        return "the Rust build is stale: the Rust sources or a Python file they mirror changed; rebuild and re-verify"
    return None


def usable(directory: Path, lexicon: Lexicon, glottal_onset: bool) -> Optional[str]:
    """None if `directory` holds a build that matches this checkout, else the reason it cannot be used."""
    library, dictionary = directory / LIBRARY, directory / DICTIONARY
    if not library.exists() or not dictionary.exists():
        return f"no build in {directory} (python -m donglaog2p.native build)"
    try:
        stored, glottal = dictbuild.read_fingerprint(dictionary)
    except ValueError as error:
        return str(error)
    if glottal != glottal_onset or stored != dictbuild.fingerprint(lexicon, glottal_onset):
        return f"the build in {directory} is stale or was made with other options: rebuild it"
    return None


class _Buffers:
    """The output and miss buffers of one thread (the C call writes into them, so threads must not share)."""

    def __init__(self) -> None:
        self.out_cap = self.miss_cap = 0
        self.out_len = ctypes.c_size_t()
        self.miss_n = ctypes.c_size_t()
        self.grow(4096)

    def grow(self, size: int) -> None:
        if size > self.out_cap:
            self.out_cap = size
            self.out = ctypes.create_string_buffer(size)
            self.out_addr = ctypes.addressof(self.out)
        need = MISS_FIELDS * (size // 4 + 2)
        if need > self.miss_cap:
            self.miss_cap = need
            self.miss = (ctypes.c_int32 * need)()
            self.miss_addr = ctypes.addressof(self.miss)


class NativeCore:
    """A mapped dictionary and the functions of the shared library. `convert` may be called from several threads at once (the
    dictionary is read-only, the C side keeps no state between calls, the buffers here are per thread); the processes of
    `workers=` each inherit the mapping."""

    def __init__(self, directory: Path) -> None:
        self._lib = ctypes.CDLL(str(directory / LIBRARY))
        lib = self._lib
        lib.dg_open.restype = ctypes.c_void_p
        lib.dg_open.argtypes = [ctypes.c_char_p]
        lib.dg_close.argtypes = [ctypes.c_void_p]
        lib.dg_error.restype = ctypes.c_char_p
        lib.dg_convert.restype = ctypes.c_int
        lib.dg_convert.argtypes = [
            ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t,
            ctypes.POINTER(ctypes.c_size_t), ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t),
        ]
        self._handle = lib.dg_open(str(directory / DICTIONARY).encode())
        if not self._handle:
            raise RuntimeError(f"cannot open the dictionary: {lib.dg_error().decode()}")
        self._local = threading.local()

    def _buffers(self) -> _Buffers:
        buffers = getattr(self._local, "buffers", None)
        if buffers is None:
            buffers = self._local.buffers = _Buffers()
        return buffers

    def convert(self, data: bytes, default_lang: int, flags: int) -> Optional[Tuple[bytes, List[Miss]]]:
        """`(phoneme stream with placeholders, misses)`, or None when the text has to be read by the Python side."""
        n, b = len(data), self._buffers()
        for attempt in range(2):
            b.grow(16 * n + 256)
            status = self._lib.dg_convert(
                self._handle, data, n, default_lang, flags, b.out_addr, b.out_cap, ctypes.byref(b.out_len),
                b.miss_addr, b.miss_cap, ctypes.byref(b.miss_n),
            )
            if status == OK:
                count = b.miss_n.value
                fields = b.miss[: count * MISS_FIELDS] if count else []
                return ctypes.string_at(b.out_addr, b.out_len.value), [
                    tuple(fields[i:i + MISS_FIELDS]) for i in range(0, count * MISS_FIELDS, MISS_FIELDS)
                ]
            if status == BAIL:
                return None
            b.grow(b.out_cap * 4)  # DG_SMALL: once more with bigger buffers
        return None

    def close(self) -> None:
        if self._handle:
            self._lib.dg_close(self._handle)
            self._handle = None

    def __del__(self) -> None:
        try:
            self.close()
        except Exception:
            pass


class NativeNormalizer:
    """The Rust first half: `normalize(text)` returns what `G2P.normalize` returns, or None when the text has to go to the Python
    code (characters it does not read exactly as Python does, explicit `<sub>`/`<phoneme>`, anything unexpected). Thread safe."""

    def __init__(self, directory: Path, data_dir: Path, default_lang: str, numbers: str, switch_cost: float,
                 extra_dir: Optional[str] = None) -> None:
        self._lib = ctypes.CDLL(str(directory / NORM_LIBRARY))
        lib = self._lib
        lib.dgn_open.restype = ctypes.c_void_p
        lib.dgn_open.argtypes = [ctypes.c_char_p]
        lib.dgn_close.argtypes = [ctypes.c_void_p]
        lib.dgn_error.restype = ctypes.c_char_p
        lib.dgn_normalize.restype = ctypes.c_int
        lib.dgn_normalize.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p, ctypes.c_size_t,
                                      ctypes.POINTER(ctypes.c_size_t)]
        config = (f"data_dir={data_dir}\nextra_dir={extra_dir or ''}\ndefault_lang={default_lang}\nnumbers={numbers}\n"
                  f"switch_cost={switch_cost!r}\n")
        lib.dgn_normalize_batch.restype = ctypes.c_void_p
        lib.dgn_normalize_batch.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t]
        for name in ("dgn_batch_data", "dgn_batch_offsets", "dgn_batch_status"):
            getattr(lib, name).restype = ctypes.c_void_p
            getattr(lib, name).argtypes = [ctypes.c_void_p]
        lib.dgn_batch_free.argtypes = [ctypes.c_void_p]
        self._handle = lib.dgn_open(config.encode())
        if not self._handle:
            raise RuntimeError(f"cannot open the Rust core: {lib.dgn_error().decode(errors='replace').rstrip(chr(0))}")
        self._local = threading.local()

    def normalize(self, text: str) -> Optional[str]:
        try:
            data = text.encode("utf-8")
        except UnicodeEncodeError:
            return None
        local = self._local
        buffer = getattr(local, "buffer", None)
        if buffer is None:
            buffer = local.buffer = ctypes.create_string_buffer(1 << 14)
            local.length = ctypes.c_size_t()
        for _ in range(2):
            status = self._lib.dgn_normalize(self._handle, data, len(data), ctypes.addressof(buffer), len(buffer),
                                             ctypes.byref(local.length))
            if status == OK:
                return ctypes.string_at(ctypes.addressof(buffer), local.length.value).decode("utf-8")
            if status != SMALL:
                return None
            buffer = local.buffer = ctypes.create_string_buffer(local.length.value + 64)
        return None

    def normalize_many(self, texts: List[str], threads: int = 1) -> List[Optional[str]]:
        """`normalize` for a list in one call, on `threads` native threads (no processes, no GIL). Each item is the result or None."""
        n = len(texts)
        if n == 0:
            return []
        encoded: List[bytes] = []
        for text in texts:
            try:
                encoded.append(text.encode("utf-8"))
            except UnicodeEncodeError:
                encoded.append(b"\xff")  # not UTF-8: the core refuses it and the Python code reads the text
        offsets = array("Q", [0])
        total = 0
        for item in encoded:
            total += len(item)
            offsets.append(total)
        batch = self._lib.dgn_normalize_batch(self._handle, b"".join(encoded), offsets.buffer_info()[0], n, threads)
        if not batch:
            return [None] * n
        lib = self._lib
        try:
            status = ctypes.string_at(lib.dgn_batch_status(batch), n)
            out_offsets = (ctypes.c_uint64 * (n + 1)).from_address(lib.dgn_batch_offsets(batch))
            size = out_offsets[n]
            data = ctypes.string_at(lib.dgn_batch_data(batch), size) if size else b""
            return [data[out_offsets[i]:out_offsets[i + 1]].decode("utf-8") if status[i] == OK else None for i in range(n)]
        finally:
            lib.dgn_batch_free(batch)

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
    parser.add_argument("--cc", default="cc")
    parser.add_argument("--no-rust", action="store_true", help="build only the C core")
    args = parser.parse_args()
    if args.command == "build":
        out = build(args.out, args.glottal, args.cc, rust=not args.no_rust)
        print(f"built {out / LIBRARY} and {out / DICTIONARY} ({(out / DICTIONARY).stat().st_size / 1e6:.1f} MB)")
        if (out / NORM_LIBRARY).exists():
            print(f"built {out / NORM_LIBRARY}")
        else:
            print("no Rust core built (no cargo)")
        return
    reason = usable(args.out, Lexicon(), args.glottal)
    print("C core: " + ("usable" if reason is None else reason))
    rust = usable_normalizer(args.out)
    print("Rust core: " + ("usable" if rust is None else rust))
    sys.exit(0 if reason is None else 1)


if __name__ == "__main__":
    main()
