#!/usr/bin/env python3
"""Round-3a probe (2026-12-24): is the compiler's complement rewrite bit-exact?

`fuse_ymacd` round 3 (owner ruling: no vendor encodings in the eDSL - the
PASS invents what it needs) wants to rewrite, at lattice sites shaped

    ya = P2 + (D - Q(D*c))            (producer today: ymsubd + add)

into

    ya = ymacd(D, nc, P2) = P2 + Q(D*(1-c))    (ONE A-unit word, nc = 1-c)

The algebra is exact (D - D*c == D*(1-c)); the Q-format ROUNDING positions
are not obviously equal: path 1 rounds D*c then subtracts from exact D;
path 2 rounds D*(1-c) once. This probe measures bit-equality ON SILICON
across lattice-style coefficients (incl. quantization-adversarial 1/3,
0.6) x adversarial (non-power-of-2) D states synthesized in-program.

Ops (law 14 family, register forms, dest_read):
    ymsubd r5, r3, r1 : r5 <- r1 - r5*r3   (r5 holds D on entry)
    ymacd  r7, r4, r2 : r7 <- r2 + r7*r4   (r7 holds D on entry)

usage: probe_ymacd_complement.py [--port /dev/ttyACM0] [--chan 4]
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import probe_emission_parity as pep  # noqa: E402


def site_lines(k: int, c: float, base: str, frac: float) -> list[str]:
    """11 lines computing both paths for one (c, D) pair into cells BASE+k
    (path 1) and BASE+k+0x40 (path 2)."""
    nc = 1.0 - c
    return [
        f"ld r1, [{base}]@0",      # base sentinel
        f"mov r2, #{frac!r}",
        "mul r1, r1, r2",          # r1 = D (adversarial non-pow2 state)
        "ld r3, [a002]@0",         # P2
        f"mov r4, #{c!r}",         # c
        f"mov r5, #{nc!r}",        # nc = 1-c (compensation literal)
        "mov r6, r1",              # dest_read copy
        "ymsubd r6, r4, r1",       # s = D - Q(D*c)   [P2-addend form below]
        "addxy r6, r6, r3",        # ya1 = P2 + (D - Q(D*c))
        f"st r6, [{pep.BASE + k:04x}]@0",
        "mov r7, r1",              # dest_read copy
        "ymacd r7, r5, r3",        # ya2 = P2 + Q(D*(1-c))
        f"st r7, [{pep.BASE + k + 0x40:04x}]@0",
    ]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    args = ap.parse_args()

    # lattice-style coefficients (imm16-exact and quantization-adversarial)
    pairs = [0.0625, 0.5, 0.25, 0.75, 1.0 / 3.0, 0.6]
    # D = base * frac: adversarial fractional states (base sentinels 2,8,16)
    dexprs = [("a001", 0.1), ("a003", 0.3), ("a004", 0.7), ("a003", 0.55)]

    sites = [(c, b, f) for c in pairs for (b, f) in dexprs]

    h = pep.dsh.Mc101Harness(port=args.port)
    rows = []
    try:
        step = 3  # 3 sites x 13 lines = 39 lines, under the capture limit
        for lo in range(0, len(sites), step):
            grp = sites[lo:lo + step]
            lines, cells1, cells2 = [], [], []
            for j, (c, b, f) in enumerate(grp):
                lines += site_lines(j, c, b, f)
                cells1.append(pep.BASE + j)
                cells2.append(pep.BASE + j + 0x40)
            v1 = pep.run_cap(h, args.chan, lines, cells1)
            v2 = pep.run_cap(h, args.chan, lines, cells2)
            for j, (c, b, f) in enumerate(grp):
                rows.append((c, b, f, v1[j], v2[j]))
    finally:
        h.close()

    print("P2 + (D - Q(D*c))   vs   P2 + Q(D*(1-c))   (bit-equality):")
    exact = 0
    for (c, b, f, a, bb) in rows:
        eq = (a == bb)
        exact += eq
        print(f"  c={c:<10.6f} D={b}*{f:<5} : {a!r:14} vs {bb!r:14} "
              f"{'EXACT' if eq else 'DIVERGE'}")
    print(f"bit-exact: {exact}/{len(rows)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
