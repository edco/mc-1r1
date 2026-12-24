#!/usr/bin/env python3
"""f6 arch probe v22: owner-supplied EXACT hex streams, executed verbatim.

Owner fix (2026-12-25): Unit A mov puts D in bits 15-12 (my v8-v21 helper
emitted D<<8 = nibble swap: 0150 = addh5 r0,#imm, so poison/clobbers never
wrote r1..r7 and stores wrote stale r1 = 0x24000000 = 0.25 canary residue;
"silent streams" was this bug, not scheduler poison).

Gate: CHK must read a010 = a011 = 0x47000000 (7.0) or STOP.
Path: dspprobe bank postamble (probe_g9_5.run_bank, cell 0xA010).
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_g9_5 import Mc101Probe  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402

PROBES = [
    ("CHK", [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
             0x0c03, 0x9fe0, 0xa011], 2, "gate"),
]
for T, nm in [(0xC0, "h7"), (0x80, "h6"), (0x40, "h5"), (0x00, "h4")]:
    PROBES.append((f"P1h {nm}", [
        0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
        0x0903, 0x0050, 0x5000, 0x0b02, 0x4000 | T,
        0x0903, 0x1050, 0x3000, 0x0a02, 0x9f60,
        0x0903, 0x0050, 0x6200, 0x0b02, 0x4000 | T,
        0x0903, 0x1050, 0x4200, 0x0a02, 0x9f61,
        0x0c03, 0x9fe0, 0xa010], 1, nm))
for D in range(1, 8):
    w = lambda imm: [0x0903, (D << 12) | 0x050, imm]     # noqa: E731
    PROBES.append((f"P2 r{D}", [
        0x0903, 0x1050, 0x4700,
        0x0c03, 0x9fe0, 0xa010, 0x0c03, 0x9fe0, 0xa011,
    ] + w(0x3000) + [0x0a02, ((8 + D) << 12) | 0xF60]
        + w(0x4200) + [0x0a02, ((8 + D) << 12) | 0xF61,
                       0x0c03, ((8 + D) << 12) | 0xFE0, 0xa010]
        + w(0x4300) + [0x0a02, ((8 + D) << 12) | 0xF61,
                       0x0c03, ((8 + D) << 12) | 0xFE0, 0xa011],
        2, f"r{D}"))
PROBES.append(("P4a store", [
    0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
    0x0903, 0x1050, 0x3000, 0x0a02, 0x9f60,
    0x0903, 0x1050, 0x4200, 0x0a02, 0x9f61,
    0x0c03, 0x9fe0, 0xa010], 1, "store"))
PROBES.append(("P4b ALU", [
    0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
    0x0903, 0x1050, 0x3000, 0x0a02, 0x9f60,
    0x0903, 0x1050, 0x4200,
    0x0903, 0x0050, 0x0000,
    0x0a02, 0x9f61, 0x0902, 0x0c01,
    0x0c03, 0x8fe0, 0xa010], 1, "ALU"))


def main():
    import os
    only = os.environ.get("ONLY")
    pk = Mc101Probe("/dev/ttyACM0")
    try:
        for name, prog, ncell, _tag in PROBES:
            if only and not name.startswith(only.split(",")[0]) \
               and not any(name.startswith(o) for o in only.split(",")):
                continue
            print(f"--- {name} ---")
            print("words:", " ".join(f"{w:04x}" for w in prog))
            out = pk.run_bank(prog, cell=0xA010, n_words=ncell)
            raws = [raw & 0xFFFFFFFF for _ieee, raw in out]
            print("raw:", " ".join(f"0x{w:08X}" for w in raws),
                  " float:", [dsh.raw_to_float(w) for w in raws])
            if name == "CHK" and raws != [0x47000000, 0x47000000]:
                raise SystemExit("GATE FAIL: CHK poison not visible; STOP")
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
