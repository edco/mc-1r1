#!/usr/bin/env python3
"""DSP5-port micro-probe: fused `mac_p1p2` pair co-issue (mul_units law).

Model claims under test (isa.json `mac_p1p2`, coefreg=1: `rD <- rX + W + rC*Z`
-- X is a PLAIN addend; the ONLY product is C*Z = 1 multiplier-unit):

  1. binding: for arbitrary (non-stock) operands,
     `mac_p1p2 D, X, Y, Z, C, W` computes `D = X + W + C*Z` (Y free),
  2. co-issue: TWO such 1-product macs in ONE bundle compute CORRECTLY --
     the shape stock:42 ships 161x as class 0x478 `MMTTTNNRR`. If this
     passes, the promoted law is general: "a fused 1-product mac costs 1
     multiplier-unit; pairs co-issue", and cpsat may form them from plain
     a*x + b*y expressions with zero kernel knowledge.

Flow per probe_timings.run_probe_regs: sentinels r0..r7 = 1,2,4,...,128 fed
via dspcapture DPC in-row, program = preamble + body + postamble, result
registers read back from DT0 captures.

usage: probe_mac_pair.py [--port /dev/ttyACM0] [--chan 4]
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT.parent / "roland-plugout-reveng" / "asm"))

import asm as dsp_asm
import dsp_silicon_harness as dsh
import isa as dsp_isa

TABLE = dsp_isa.Table.load(quarantine="off")
ASM = dsp_asm.Assembler(TABLE, allow_inferred=True)
SENTINELS = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]
NOP = ".class 0x0000\nraw"


def assemble(lines: list[str]) -> list[int]:
    res = ASM.assemble("\n".join(lines) + "\n")
    if not res.ok:
        raise SystemExit(f"asm failed: {res.errors}\n--- src ---\n{lines}")
    return [int(w) & 0xFFFF for w in res.words]


def run_regs(h: dsh.Mc101Harness, chan: int, body: list[str], base_cell: int = 0x0060) -> list[float]:
    hw = dsh.DSP_HW_MAPS[chan]
    prog = assemble(
        [f"ld r{i}, [a00{i}]@0" for i in range(8)] + body
        + [NOP] * 5 + [f"st r{i}, [{base_cell+i:04x}]@0" for i in range(8)]
    )
    h.dspload(chan, prog, stage_only=True)
    out_addrs = [hw.dt0_raw + (base_cell + k) * 4 for k in range(8)]
    in_row = [dsh.f32_to_u32(v) for v in SENTINELS]
    cap = h.dspcapture(chan, len(prog), out_addrs, [in_row, in_row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    args = ap.parse_args()

    # r0=1 r1=2 r2=4 r3=8 r4=16 r5=32 r6=64 r7=128
    # Round 1 (mac_p1p2 6-operand, coefreg=1) MEASURED: rD = rX*Y + W + rC*Z
    # (2 products; PAIR DROPPED BOTH OPS = over-budget kills the bundle).
    # Round 2: mac_p1p2c0 (shows D,X,Z,W; documented `rX + W + Z`, op1=6
    # modeY=0): if per-unit cost is 1 (modeY=0 => Y field = 1.0 factor,
    # X*1), pairs co-issue under P6=2; triples (3 units) must corrupt.
    #   Q1: mac_p1p2c0 r0, r1, r4, r2 -> r0 = r1 + r2 + r4 = 22
    #   Q2: mac_p1p2c0 r5, r6, r1, r0 -> r5 = r6 + r0 + r1 = 67
    #   Q3: mac_p1p2c0 r6, r4, r3, r1 -> r6 = r4 + r1 + r3 = 26
    cases = [
        ("c0-solo-Q1", ["mac_p1p2c0 r0, r1, r4, r2"], {0: 22.0}),
        ("c0-solo-Q2", ["mac_p1p2c0 r5, r6, r1, r0"], {5: 67.0}),
        ("c0-pair-Q1Q2", ["mac_p1p2c0 r0, r1, r4, r2 | mac_p1p2c0 r5, r6, r1, r0"],
         {0: 22.0, 5: 67.0}),
        # stock 0x478 shape: 2M + 3T transfers:
        ("c0-pair+ldst",
         ["mac_p1p2c0 r0, r1, r4, r2 | mac_p1p2c0 r5, r6, r1, r0 | ld r1, [a001] | st r6, [0050] | ld r6, [a006]"],
         {0: 22.0, 5: 67.0}),
        # over-budget control: THREE 3-sums (3 M slots; expect corruption
        # or assembler class rejection):
        ("c0-triple-Q1Q2Q3",
         ["mac_p1p2c0 r0, r1, r4, r2 | mac_p1p2c0 r5, r6, r1, r0 | mac_p1p2c0 r6, r4, r3, r1"],
         {0: 22.0, 5: 67.0, 6: 26.0}),
    ]

    h = dsh.Mc101Harness(args.port)
    try:
        print("Device:", h.ver())
        h.dsprun(args.chan, 0)
        for name, body, want in cases:
            try:
                regs = run_regs(h, args.chan, body)
            except SystemExit as e:
                print(f"  {name:18s} ASSEMBLER REJECTED (layout law): {e}")
                continue
            checks = [f"r{k}={regs[k]:g} want {v:g} {'OK' if abs(regs[k] - v) < 1e-4 else 'MISMATCH'}"
                      for k, v in want.items()]
            print(f"  {name:18s} " + "; ".join(checks))
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
