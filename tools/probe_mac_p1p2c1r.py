#!/usr/bin/env python3
"""T3 owed probe v2: measure the `mac_p1p2c1r` law-shape directly.

isa.json declares `mac_p1p2c1r`: fields D, X, Y(imm), C=coef_imm16,
Z(register), W(register); result "rD <- rX*Y + W + imm16*Z" (P8-S3
2026-12-15). The sole stock site (seg64.s:66, shows-order D,X,Y,C,Z,W =
`r5, r5, #0@10:16, #1@4, r7, #0@14:16`) is C=#1 coef, Z=r7, W=#0.
v1 mis-ordered the operands (W=imm, Z=reg swapped); v2 fits:
  term(X*Y), addend W (register), coef scale s (C*Z), per the sweep.
Sentinels: a001=2.0 a002=4.0 a004=16.0.

usage: probe_mac_p1p2c1r.py [--port /dev/ttyACM0] [--chan 4]
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import probe_emission_parity as pep  # noqa: E402


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    args = ap.parse_args()

    std = ["ld r5, [a001]@0", "ld r6, [a002]@0", "ld r7, [a004]@0"]
    # (mac text) with shows-order D, X, Y, C(coef16), Z(reg), W(reg).
    cases = [
        ("mac_p1p2c1r r5, r5, #0,   #1, r7, r6", "base: 0 + 4 + 1*s*16"),
        ("mac_p1p2c1r r5, r5, #0,   #2, r7, r6", "C=2: +16s"),
        ("mac_p1p2c1r r5, r5, #0,   #4, r7, r6", "C=4: +64s? (linearity)"),
        ("mac_p1p2c1r r5, r5, #0.5, #1, r7, r6", "X*Y = 2*0.5 = +1"),
        ("mac_p1p2c1r r5, r6, #0.5, #1, r7, r6", "X*Y = 4*0.5 = +2"),
        ("mac_p1p2c1r r5, r5, #0,   #1, r7, r5", "W = 2 (was 4): -2"),
        ("mac_p1p2c1r r5, r5, #0,   #1, r6, r6", "Z = 4: coef*4"),
        ("mac_p1p2c1r r5, r5, #0,   #1, r5, r6", "Z = 2: coef*2"),
    ]
    lines, cells = [], []
    for i, (mac, _) in enumerate(cases):
        c = pep.BASE + i
        lines += std + [mac, f"st r5, [{c:04x}]@0"]
        cells.append(c)

    h = pep.dsh.Mc101Harness(port=args.port)
    try:
        got = pep.run_cap(h, args.chan, lines, cells)
    finally:
        h.close()
    print("mac_p1p2c1r probe v2 (a001=2 a002=4 a004=16):")
    for (mac, why), g in zip(cases, got):
        print(f"  {mac[12:]:36s} -> {g!r:14}  [{why}]")
    g = got
    print(f"\ncoef*Z: C1..C4 deltas: {g[1]-g[0]!r}  {g[2]-g[1]!r}")
    print(f"X*Y products: {g[3]-g[0]!r} (exp +1)  {g[4]-g[0]!r} (exp +2)")
    print(f"W addend: {g[5]-g[0]!r} (exp -2)")
    print(f"Z linearity: {g[6]-g[0]!r} (Z=4)  {g[7]-g[0]!r} (Z=2)"
          f"  ratio {(g[6]-g[0])/(g[7]-g[0]) if g[7] != g[0] else '?'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
