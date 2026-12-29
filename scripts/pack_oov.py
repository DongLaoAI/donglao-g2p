"""Packs `rust/data/en/oov.npz` into `oov.bin` for the Rust core: a JSON header, then every tensor as little-endian float16.

Layout: b"OOV1", u32 header length, header JSON {"config": {...}, "tensors": [[name, shape, offset, count], ...]}, raw data.
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np

data = Path(sys.argv[1] if len(sys.argv) > 1 else "rust/data/en")
z = np.load(data / "oov.npz", allow_pickle=False)
config = json.loads(bytes(z["config"]).decode("utf-8"))
tensors, blobs, offset = [], [], 0
for name in z.files:
    if name == "config":
        continue
    a = z[name].astype("<f2")
    tensors.append([name, list(a.shape), offset, int(a.size)])
    blobs.append(a.tobytes())
    offset += a.size * 2
header = json.dumps({"config": config, "tensors": tensors}).encode("utf-8")
with open(data / "oov.bin", "wb") as f:
    f.write(b"OOV1" + struct.pack("<I", len(header)) + header + b"".join(blobs))
print("wrote", data / "oov.bin", offset, "bytes of weights")
