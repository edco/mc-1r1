#!/usr/bin/env python3
"""f6 architecture probe suite v5 (owner protocol, 2026-12-25).

Rules: inputs via `mov #imm` only; outputs staged to bank5 0xA010+
(avoid 0xA002/3); readbacks printed as literal 32-bit raw hex + decoded
float; every program <= 16 bundles; fixed syntax: `add rD, rY` is 2-op;
`hset hN, #v` encodes v*16384 (so h7=16.0 is `#0.0009765625`).

P1  base isolation: r7 vs h7 (then h4/h5/h6 if neither moves the slot)
P2  three-sentinel A/B/C: POP,POP and PEEK,PEEK + fresh-slot POP
P3  cross-register aliasing: SAVE r1@base, POP r0@base+1 / POP r2@base-1
P4  next-bundle (0-gap) visibility of POP result: st bank5 + ALU read

usage: probe_f6_arch5.py [--base r7|h7|h4|h5|h6] [--all]
"""
from __future__ import annotations

import argparse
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
CELL = 0x0060  # dt0 capture cell allocator (proven 0x60..0x7F region)


def hset_imm(v: float) -> str:
    """hset #v sets hN = v*16384 raw; to SET hN to X, pass X/16384."""
    return f"#{v / 16384.0}"


def base_set(reg: str, val: int) -> str:
    if reg == "r7":
        return f"mov r7, #{val}@0:16"
    return f"hset {reg}, {hset_imm(val)}@0:16"


def run(h, chan, lines, cells, label):
    prog = [int(w) & 0xFFFF for w in
            ASM.assemble("\n".join(lines) + "\n" + NOP + "\n" + NOP).words]
    print(f"--- {label} ---")
    print("src:", " ; ".join(lines))
    print("words:", " ".join(f"{w:04x}" for w in prog))
    h.dspload(chan, prog, stage_only=True)
    out = [dsh.DSP_HW_MAPS[chan].dt0_raw + c * 4 for c in cells]
    row = [dsh.f32_to_u32(v) for v in SENT]
    cap = h.dspcapture(chan, len(prog), out, [row, row])
    raw = cap[-1]
    print("raw:", " ".join(f"0x{w & 0xFFFFFFFF:08X}" for w in raw),
          " float:", [dsh.raw_to_float(w) for w in raw])
    return [w & 0xFFFFFFFF for w in raw]


def stage_out(lines, cells_bank5, cells):
    """Readback legs: bank5 cells -> r2,r3,... -> dt0 capture cells."""
    n = len(cells_bank5)
    lines.append(" | ".join(f"ld r{2 + i}, [{c:04x}]@{i}"
                            for i, c in enumerate(cells_bank5)))
    lines.append(" | ".join(f"st r{2 + i}, [{cells[i]:04x}]@{i}"
                            for i in range(n)))


def alloc(k=1):
    global CELL
    cs = list(range(CELL, CELL + k))
    CELL += k
    return cs


def p1(h, chan):
    """Base isolation. Programs differ ONLY in which reg changes after SAVE.
    Setup pins r7=16 AND h7=16. SAVE r1(1.0) -> slot 17 (any base=16).
    1a: r7:=32 (h7 stays 16); POP r1 -> 1.0 (0x3F800000) iff h7 is base.
    1b: h7:=32 (r7 stays 16); POP r1 -> 1.0 iff h7 is base.
    No-write/clobber visible as 2.0 (0x40000000)."""
    for tag, swap in [("1a r7->32", True), ("1b h7->32", False)]:
        c = alloc()
        lines = [
            "mov r7, #16@0:16",
            "hset h7, " + hset_imm(16) + "@0:16",
            "mov r1, #1@0:16",
            "f6 r1, r0",                       # SAVE 1.0, base 16 -> slot 17
            ("mov r7, #32@0:16" if swap
             else "hset h7, " + hset_imm(32) + "@0:16"),
            "mov r1, #2@0:16",                 # clobber 2.0
            "f6 r1, r1",                       # POP
            "st r1, [a010]@0",
            "ld r2, [a010]@0",
            f"st r2, [{c[0]:04x}]@0",
        ]
        run(h, chan, lines, c, f"P1{tag}")


def p1c(h, chan, reg):
    """h4/h5/h6 isolation: setup pins r7=16, h7=16, hX=16; vary hX:=32."""
    c = alloc()
    lines = [
        "mov r7, #16@0:16",
        "hset h7, " + hset_imm(16) + "@0:16",
        f"hset {reg}, " + hset_imm(16) + "@0:16",
        "mov r1, #1@0:16",
        "f6 r1, r0",
        f"hset {reg}, " + hset_imm(32) + "@0:16",
        "mov r1, #2@0:16",
        "f6 r1, r1",
        "st r1, [a011]@0",
        "ld r2, [a011]@0",
        f"st r2, [{c[0]:04x}]@0",
    ]
    run(h, chan, lines, c, f"P1c vary {reg} (h7 pinned 16)")


def p2(h, chan, base):
    # POP,POP (fresh base 110: slot 111)
    c = alloc(2)
    lines = [base_set(base, 110),
             "mov r1, #1@0:16", "f6 r1, r0",     # SAVE A=1.0
             "mov r1, #2@0:16", "f6 r1, r1",     # POP -> read1
             "st r1, [a010]@0",
             "mov r1, #3@0:16", "f6 r1, r1",     # POP again -> read2
             "st r1, [a011]@0"]
    stage_out(lines, [0xA010, 0xA011], c)
    run(h, chan, lines, c, "P2a POP,POP [read1, read2] base110")
    # PEEK,PEEK (fresh base 111)
    c = alloc(2)
    lines = [base_set(base, 111),
             "mov r1, #1@0:16", "f6 r1, r0",
             "mov r1, #2@0:16", "f6 r1, r2",     # PEEK -> read1
             "st r1, [a010]@0",
             "mov r1, #3@0:16", "f6 r1, r2",     # PEEK again -> read2
             "st r1, [a011]@0"]
    stage_out(lines, [0xA010, 0xA011], c)
    run(h, chan, lines, c, "P2b PEEK,PEEK [read1, read2] base111")
    # fresh-slot POP (base 100 untouched slot 101)
    c = alloc(1)
    lines = [base_set(base, 100),
             "mov r1, #2@0:16",
             "f6 r1, r1",                        # POP untouched -> ?
             "st r1, [a012]@0",
             "ld r2, [a012]@0",
             f"st r2, [{c[0]:04x}]@0"]
    run(h, chan, lines, c, "P2c fresh-slot POP [0.0=writes0 / 2.0=no-write]")


def p3(h, chan, base):
    # A: SAVE r1@200 (slot 201, val 1.0); POP r0@201 (flat: slot 201 alias)
    c = alloc(1)
    lines = [base_set(base, 200),
             "mov r1, #1@0:16", "f6 r1, r0",
             base_set(base, 201),
             "mov r0, #2@0:16", "f6 r0, r1",
             "st r0, [a013]@0",
             "ld r2, [a013]@0",
             f"st r2, [{c[0]:04x}]@0"]
    run(h, chan, lines, c, "P3a SAVE r1@200; POP r0@201 [1.0=flat/0.0=sliced]")
    # B: SAVE r3@199 (slot 202, val 4.0); POP r2@200 (flat: slot 202 alias)
    c = alloc(1)
    lines = [base_set(base, 199),
             "mov r3, #4@0:16", "f6 r3, r0",
             base_set(base, 200),
             "mov r2, #3@0:16", "f6 r2, r1",
             "st r2, [a014]@0",
             "ld r3, [a014]@0",
             f"st r3, [{c[0]:04x}]@0"]
    run(h, chan, lines, c, "P3b SAVE r3@199; POP r2@200 [4.0=flat/0.0=sliced]")


def p4(h, chan, base):
    c = alloc(2)
    lines = [base_set(base, 120),
             "mov r1, #1@0:16", "f6 r1, r0",      # SAVE 1.0 slot 121
             "mov r1, #2@0:16",                   # clobber 2.0
             "f6 r1, r1 | mov r2, #0@0:16",       # N: POP + r2=0
             "st r1, [a010]@0 | add r2, r1",      # N+1: st bank5 + ALU read
             "st r2, [a011]@0"]                   # N+2
    stage_out(lines, [0xA010, 0xA011], c)
    run(h, chan, lines, c, "P4 [st(N+1), add(N+1)->st(N+2)] 1.0=0-gap visible")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    ap.add_argument("--base", default=None)
    ap.add_argument("--all", action="store_true")
    a = ap.parse_args()
    h = dsh.Mc101Harness(a.port)
    try:
        p1(h, a.chan)
        if a.base:
            p2(h, a.chan, a.base)
            p3(h, a.chan, a.base)
            p4(h, a.chan, a.base)
        elif a.all:
            for reg in ("h4", "h5", "h6"):
                p1c(h, a.chan, reg)
    finally:
        h.close()


if __name__ == "__main__":
    main()
