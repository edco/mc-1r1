#!/usr/bin/env python3
"""Law-30 base-range probe: which BASE (r7) values make f6 shadow SAVE->PEEK
round-trip, in ONE program (per-base bundle saves a sentinel through shadow,
PEEKs it back, stores to a distinct DT cell; second store = bundle-live
control). Reuses probe_emission_parity's proven run_cap flow (chan 4).

usage: probe_shadow_base_range.py [--port /dev/ttyACM0] [--chan 4]
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import probe_emission_parity as pep  # noqa: E402  (dsh, run_cap, BASE, assemble)


BASES = [0, 2, 8, 16, 1024, 4096, 0.0625, 0.03125, 0.0009765625, 16.0625, 4.0625]
# bases >= 512 exceed the mov imm range: build via ld r7,[a004]=16 * imm.
def base_setup(b: int) -> list[str]:
    if b == 1024:
        return ["ld r7, [a004]@0", "mul r7, r7, #64@0:16"]
    if b == 4096:
        return ["ld r7, [a004]@0", "mul r7, r7, #256@0:16"]
    return [f"mov r7, #{b}"]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    args = ap.parse_args()

    lines = []
    cells_peek, cells_ctrl = [], []
    for i, b in enumerate(BASES):
        v = 100 + b / 32  # imm |v| < 512; unique per base
        cp, cc = pep.BASE + 2 * i, pep.BASE + 2 * i + 1
        cells_peek.append(cp)
        cells_ctrl.append(cc)
        lines += [
            *base_setup(b),
            f"mov r3, #{v}",
            "f6 r3, r0",           # SAVE r3 -> shadow[base+3]
            "f6 r3, r2",           # PEEK shadow[base+3] -> r3
            f"st r3, [{cp:04x}]@0",
            f"mov r4, #{v}",
            f"st r4, [{cc:04x}]@0",  # control: bundle ran
        ]
    h = pep.dsh.Mc101Harness(port=args.port)
    try:
        peek = pep.run_cap(h, args.chan, lines, cells_peek)
        ctrl = pep.run_cap(h, args.chan, lines, cells_ctrl)
    finally:
        h.close()
    print("law-30 base-range sweep (SAVE->PEEK round-trip per base, chan", args.chan, ")")
    for i, b in enumerate(BASES):
        exp = 100 + b / 32
        p, c = peek[i], ctrl[i]
        tag = "VALID" if p == exp else ("dropped" if p == 0.0 else f"other {p!r}")
        live = "" if c == exp else f"  CONTROL-MISS {c!r}"
        print(f"  base {b:g}: PEEK={p!r:12} control={c!r:10} -> {tag}{live}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
