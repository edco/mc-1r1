#!/usr/bin/env python3
"""f6 decode, round 4: FULL-REGISTER MATRIX, clean-slate, fresh slots.

Rounds 1-3 confounded by (a) slot state carrying across program loads and
(b) UNINITIALIZED registers (rounds: isolate P used r0 never set). Rounds
showed: values loaded via `ld [sentinel]` get DOUBLED by Y0 (1->2, 2->4,
8->16, 128->0), while values from `mov #imm` pass Y0/Y1/Y2 UNCHANGED
(0.5, 1.5, 3, -1, 1, 128). E0: `f6 r1, r7` doubled r7 (ld 8.0 -> 16.0),
left r1 untouched. D4: `f6 r1, r0` (r1=mov 8, r0=ld v) doubled r0, not r1.

Round 4 protocol: EVERY program
  - initializes all 8 registers explicitly (mov #1..7, r7 = fresh base
    96+8k so the slot bank is never reused),
  - performs ONE controlled op history,
  - captures ALL EIGHT registers (bank1 staging cells -> dt0).

Init modes: M = all mov imm; L = values loaded via ld from sentinel row.
Tests: Y0 alone; Y0 then Y1; Y0 then Y2; Y1 alone (empty slot); Y2 alone.
"""
from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT.parent / "roland-plugout-reveng" / "asm"))
import asm as dsp_asm  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402
import isa as dsp_isa  # noqa: E402

TABLE = dsp_isa.Table.load(quarantine="off")
ASM = dsp_asm.Assembler(TABLE, allow_inferred=True)
NOP = ".class 0x0000\nraw"
SENT = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]
# r0..r6 values: 1,2,3,4,5,6,7 (exact small ints); sentinel cells: a001=1,
# a002=2, a004=8; others from row: a003=4, a004=8 (power-of-2 ld set only).
MOV = ["#1", "#2", "#3", "#4", "#5", "#6", "#7"]
# for L mode, use ld of sentinel cells with the SAME values where possible:
# r0=1 [a001], r1=2 [a002]; r2=3 not a power of 2 -> use mov; r3=4 [a003];
# r4=5 mov; r5=6 mov; r6=7 mov. ld set: r0, r1, r3.
LDSEL = {0: "a001", 1: "a002", 3: "a003"}


def assemble(lines):
    res = ASM.assemble("\n".join(lines) + "\n")
    if not res.ok:
        raise SystemExit(f"asm failed: {res.errors}\n{lines}")
    return [int(w) & 0xFFFF for w in res.words]


def init_regs(k, mode):
    """r0..r6 = 1..7 via mov (M) or ld sentinel where exact (L); r7 = base."""
    lines = []
    for d in range(7):
        if mode == "L" and d in LDSEL:
            lines.append(f"ld r{d}, [{LDSEL[d]}]@0")
        else:
            lines.append(f"mov r{d}, {MOV[d]}@0:16")
    # base: 96 + 8k as mov imm (104, 112... up to 504? imm16 range unknown;
    # use mov for <=16, else mul from mov: base = 16 * (6 + k//8) + 8*(k%8)
    base = 96 + 8 * k
    # build base = 8*(base/8): mov r7 #base/8 (12..63), mul by 8 via r6? r6=7.
    # simpler: mov r7,#16 then addxy loop? bundle budget fine: use mul:
    # r7 = (k+12) * 8 : mov r7 #<k+12>, ld r5? r5=6 taken. Use r2 (val 3+?):
    # r7 = (k+12)*8 = (k+12)*(8): ld r1,[a002]=2... keep: mul r7,r7,r3 (r3=4)
    # (k+12)*4 * 2 = ... (k+12)*8 = ((k+12)*4)*2: mul r7,r7,r3 | mul r7,r7,r1
    lines.append(f"mov r7, #{k + 12}@0:16")
    lines.append("mul r7, r7, r3")   # (k+12)*4
    lines.append("mul r7, r7, r1")   # *2 = 8k+96 (sequential: co-bundle
                                     # muls would both see pre-bundle r7)
    return lines


def capture_all(lines, cs):
    """st all 8 regs -> bank1 cells 2160+i; stage ld pairs -> dt0 cells cs."""
    lines.append("st r0, [2160]@0 | st r1, [2161]@1 | st r2, [2162]@2 | st r3, [2163]@3")
    lines.append("st r4, [2164]@0 | st r5, [2165]@1 | st r6, [2166]@2 | st r7, [2167]@3")
    for j, pair in enumerate([(0, 1), (2, 3), (4, 5), (6, 7)]):
        lines.append(f"ld r2, [216{pair[0]}]@0 | ld r3, [216{pair[1]}]@1")
        lines.append(f"st r2, [{cs[2 * j]:04x}]@0 | st r3, [{cs[2 * j + 1]:04x}]@1")


def run_cap(h, chan, lines, cells):
    prog = assemble(lines + [NOP] * 5)
    h.dspload(chan, prog, stage_only=True)
    out = [dsh.DSP_HW_MAPS[chan].dt0_raw + c * 4 for c in cells]
    row = [dsh.f32_to_u32(v) for v in SENT]
    cap = h.dspcapture(chan, len(prog), out, [row, row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def main():
    h = dsh.Mc101Harness("/dev/ttyACM0")
    chan = 4
    cell = 0x00C0
    k = 0  # fresh base counter
    try:

        tests = []
        # (tag, extra op lines beyond init) with (d,sel) pairs and histories
        cases = [
            ("Y0 alone d=1 sel=0", ["f6 r1, r0"]),
            ("Y0 alone d=1 sel=7", ["f6 r1, r7"]),
            ("Y0 d=1,1 then Y1 d=1 sel=0", ["f6 r1, r0", "f6 r1, r1"]),
            ("Y0 d=1 then Y2 d=1 sel=0", ["f6 r1, r0", "f6 r1, r2"]),
            ("Y1 alone empty d=1", ["f6 r1, r1"]),
            ("Y2 alone empty d=1", ["f6 r1, r2"]),
            ("Y0 d=1; Y1 d=1; Y1 d=1 again",
             ["f6 r1, r0", "f6 r1, r1", "f6 r1, r1"]),
        ]
        for mode in ("M", "L"):
            for tag, ops in cases:
                cs = list(range(cell, cell + 8))
                cell += 8
                lines = init_regs(k, mode)
                lines.extend(ops)
                capture_all(lines, cs)
                r = run_cap(h, chan, lines, cs)
                print(f"[{mode}] {tag} base={96 + 8 * k} r0..r7={r}")
                k += 1
    finally:
        h.close()


if __name__ == "__main__":
    main()
