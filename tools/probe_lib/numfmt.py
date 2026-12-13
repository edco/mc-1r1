"""Canonical MC-101 DSP number-format helpers (single source of truth).

Delegates encoding to `roland-plugout-reveng/asm/isa.py` (`Table.raw_encode`),
which is cross-locked against Rust `DspWord` via `tools/gen_crosslock_vectors.py`
and `make test`.
"""
import math
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(HERE)
ROOT = os.path.dirname(TOOLS)
RPR_ASM = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng", "asm")

if TOOLS not in sys.path:
    sys.path.insert(0, TOOLS)
if RPR_ASM not in sys.path:
    sys.path.insert(0, RPR_ASM)

import isa  # noqa: E402
from probe_g9_5 import raw_value  # noqa: E402

_ISA_TABLE = None


def _table():
    global _ISA_TABLE
    if _ISA_TABLE is None:
        _ISA_TABLE = isa.Table.load(quarantine="off")
    return _ISA_TABLE


def f32(v):
    """Round float to IEEE-754 binary32 (RNE)."""
    return struct.unpack("<f", struct.pack("<f", float(v)))[0]


def raw_encode(v, mode="nearest"):
    """Encode float `v` into canonical 32-bit MC-101 RAW format word.

    - `mode="nearest"` (default): delegates directly to `isa.Table.raw_encode`
      (canonical positive zero for +/-0.0, cross-locked with Rust `DspWord`).
    - `mode="trunc"`: magnitude truncated toward zero at the smallest scale
      grid that fits 29-bit mantissa (canonical positive zero for +/-0.0).
    """
    if v == 0.0:
        return 0
    if mode == "nearest":
        return _table().raw_encode(v)
    if mode != "trunc":
        raise ValueError(f"unknown raw_encode mode: {mode!r}")
    sign = 1 if v < 0 else 0
    a = abs(v)
    for s in (0, 1, 2, 3):
        m = a * (2.0 ** (32 - 4 * s))
        mi = math.floor(m)
        if m < (1 << 29) and mi < (1 << 29):
            return (sign << 31) | (s << 29) | mi
    raise ValueError(f"raw_encode(trunc): {v!r} out of range")


def raw_encode_clamped(v):
    """Canonical `raw_encode`, clamping |v| >= 512 into [-511.999, +511.999]."""
    try:
        return raw_encode(v)
    except ValueError:
        return raw_encode(min(abs(v), 511.999) * (1 if v >= 0 else -1))


def decode_raw_imm(tok, width=None):
    """Decode a disassembled immediate token to float.

    Handles both decimal (`-0.375`) and `#raw.<hex>` (`raw.a010` at 16-bit,
    `raw.40a600` at 24-bit, `raw.a0300011` at 32-bit). Raw immediates are
    MSB-aligned in the 32-bit RAW format word: left-shifted by `32 - width`
    (with `width` defaulting to `4 * len(hex_digits)` when omitted).
    """
    s = tok.lstrip("#")
    mm = re.match(r"raw\.([0-9a-fA-F]+)$", s)
    if mm:
        hx = mm.group(1)
        w = width if width is not None else 4 * len(hx)
        shift = max(0, 32 - w)
        return raw_value(int(hx, 16) << shift)
    return float(s)


def extract_slot_imms(words, array0, disasm_text):
    """Extract exact immediate values directly from `words[array0:]` bytes
    using `disasm_text`'s `@(offset[:width])` selectors.

    Returns list of `(offset_bytes, width_bits, word32, float_val)`.
    """
    mac = disasm_text.split(" | ")[0]
    arr_bytes = b"".join(w.to_bytes(2, "big") for w in words[array0:])
    out = []
    for m in re.finditer(r"#(?:-?[\d.e+-]+|raw\.[0-9a-fA-F]+)@(\d+)(?::(\d+))?", mac):
        off = int(m.group(1))
        width = int(m.group(2)) if m.group(2) else 16
        nbytes = (width + 7) // 8
        chunk = arr_bytes[off:off + nbytes]
        if len(chunk) < nbytes:
            chunk = chunk + b"\x00" * (nbytes - len(chunk))
        word32 = int.from_bytes(chunk, "big") << max(0, 32 - width)
        out.append((off, width, word32, raw_value(word32)))
    return out
