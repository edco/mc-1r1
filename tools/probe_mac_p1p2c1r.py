#!/usr/bin/env python3
"""T3 owed probe v3: pin the `mac_p1p2c1r` coef*Z term EXACTLY.

Round 2 (round-1 facts: X*Y product exact; W addend exact; C-immEDIATE
field INERT; coef_term(16)=0.750732421875, coef_term(4)=0.18768310546875,
coef_term(2)~3.05e-05 NONLINEAR). v3 zeroes product (X=r5, Y=#0, D=#0)
and W (#0), and synthesizes Z by imm `mov` (no sentinel limit):
    rD = coef_term(Z)  exactly, for Z in a power/nice sweep.
Shows-order D, X, Y(imm), C(coef-imm16), Z(reg), W(reg); C fixed #1
plus a re-confirm sweep at Z=16 (C=#1/#2/#4 inert re-check).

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

    zs = ["#1", "#2", "#3", "#4", "#6", "#8", "#12", "#16",
          "#24", "#32", "#64", "#128", "#0.5", "#-16", "#0"]
    lines, cells, zvals = [], [], []
    for i, z in enumerate(zs):
        c = pep.BASE + i
        lines += [
            "mov r5, #0",            # D = 0, X = 0 (product = 0)
            "mov r6, #0",            # W = 0
            f"mov r4, {z}",          # Z
            "mac_p1p2c1r r5, r5, #0, #1, r4, r6",
            f"st r5, [{c:04x}]@0",
        ]
        cells.append(c)
        zvals.append(float(z[1:]))
    # C-inert re-confirm at Z=16.
    for j, cimm in enumerate(["#1", "#2", "#4"]):
        c = pep.BASE + len(zs) + j
        lines += [
            "mov r5, #0", "mov r6, #0", "mov r4, #16",
            f"mac_p1p2c1r r5, r5, #0, {cimm}, r4, r6",
            f"st r5, [{c:04x}]@0",
        ]
        cells.append(c)

    h = pep.dsh.Mc101Harness(port=args.port)
    try:
        got = pep.run_cap(h, args.chan, lines, cells)
    finally:
        h.close()
    print("mac_p1p2c1r v3: coef_term(Z) with X*Y=W=0, C=#1:")
    for z, g in zip(zvals, got[:len(zvals)]):
        print(f"  Z={z!r:8} -> coef_term = {g!r}")
    print("C-inert re-confirm at Z=16:", got[len(zvals):])
    # Fit hint: ratio to Z.
    z16 = got[:len(zvals)][zvals.index(16.0)]
    for z, g in zip(zvals, got[:len(zvals)]):
        print(f"  Z={z!r:8} coef_term/Z = {g / z if z else float('nan')!r}"
              f"   (vs Z=16 slope {z16 / 16.0!r})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
