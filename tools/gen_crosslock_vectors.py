#!/usr/bin/env python3
"""Cross-lock word-codec vectors: Python isa <-> Rust DspWord.

The gauge law made playable: the numfmt lattice core and the ISA
number format (roland-plugout-reveng/asm/isa.py, raw_encode/raw_decode
= probe_g9_5.raw_value law) are the SAME convention; this file pins
that identity so a convention drift (the mirror artifact) fails a
test, not a 1.1M-profile scan interpretation.

Output: dsp-model/tests/data/word_vectors.txt, one vector per line:
    <word_u32_hex> <f64_bits_u64_hex>
Vectors are GRID-EXACT words: canonical (isa.raw_encode(raw_value(w))
== w) and Python-double-decodable (isa.raw_decode(w) ==
probe_g9_5.raw_value(w)); the f64 value is exact in double
(m * 2^(4e-32), m < 2^29, |e| shift <= 32).

The Rust test (dsp-model numfmt) asserts per vector:
    DspWord::from_raw(w).to_f64() == f64::from_bits(bits)
    DspWord::from_f64_nearest(value).to_raw() == w
"""
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, os.pardir, os.pardir,
                                "roland-plugout-reveng", "asm"))
from probe_g9_5 import raw_value  # noqa: E402
import isa  # noqa: E402

OUT = os.path.join(HERE, os.pardir, "dsp-model", "tests", "data",
                   "word_vectors.txt")

MANTS = (0x00000001, 0x00000002, 0x00000800, 0x0200_0000, 0x0700_0000,
         0x0800_0000, 0x0AD0_0000, 0x1000_0000, 0x12C0_0000,
         0x1F80_0000, 0x1FFF_FFFE, 0x1FFF_FFFF)


def main():
    table = isa.Table.load(quarantine="off")
    seen, lines = set(), []
    for sign in (0, 1):
        for e in range(4):
            for m in MANTS:
                w = sign << 31 | e << 29 | m
                v = raw_value(w)
                # Python-side locks: the two decoders agree, and the
                # word is canonical under the encode law.
                rd = table.raw_decode(w)
                if rd != v:
                    continue
                if table.raw_encode(v) != w:
                    continue
                if w in seen:
                    continue
                seen.add(w)
                bits = struct.unpack("<Q", struct.pack("<d", v))[0]
                lines.append("%08x %016x" % (w, bits))
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w") as f:
        f.write("# cross-lock: ISA number format (Python isa.py) <-> "
                "numfmt DspWord (Rust)\n"
                "# word_u32_hex f64_bits_u64_hex  (regenerate: "
                "tools/gen_crosslock_vectors.py)\n")
        f.write("\n".join(lines) + "\n")
    print("wrote %d vectors -> %s" % (len(lines), OUT))


if __name__ == "__main__":
    main()
