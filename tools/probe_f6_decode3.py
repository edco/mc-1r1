#!/usr/bin/env python3
"""f6 decode, round 3: explicit register state, slot = int(source reg).

Working model (fits isolate v=1,2,8,128): Y1/Y2: rD <- rD + int(rD-source),
source register = the Y-named display register; Y0 writes the slot (value
int(rD)). Round 2's "doubling" = Y-source register being r1 = rD itself.

Programs (base16; rD=8.0; sources set explicitly):
 D0 clean-slot map: rD=8, src=0; Y1 rD,r1 -> expect 8 (slot empty)
 D1 r2=v; rD=8; Y1 rD,r2  -> expect 8+v            (slot = int(r2))
 D2 r3=v; rD=8; Y1 rD,r3  -> expect 8+v (slot independent of r2's slot)
 D3 r2=v; rD=8; Y2 rD,r2  -> expect 8+v            (Y2 = same add)
 D4 Y0 decode: rD=v, r1=v; f6 rD,r0; st rD; rD=8; Y1 rD,r1 -> 8+v?
    (Y0 stored int(rD)? into which slot? probe slot int(r1) via r1=D-source)
 D5 src non-integer: r2=1.5, rD=8; Y1 -> expect 9.0 (trunc) / 9.5?
 D6 src negative: r2=-1: expect 7.0
 D7 double-add: r2=v; Y1 rD,r2 twice: 8+v+v (slot persists, non-consuming)
 D8 fractional src: r2=0.5: 8+0 = 8 (trunc)
 D9 mod: r2=128 twice: 8+128+128 = 264? mod 256?
 E0 r7 explicit double-add (stock form): r7=v; rD=8; Y1 rD,r7 twice + r7 st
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


def assemble(lines):
    res = ASM.assemble("\n".join(lines) + "\n")
    if not res.ok:
        raise SystemExit(f"asm failed: {res.errors}\n{lines}")
    return [int(w) & 0xFFFF for w in res.words]


def run_cap(h, chan, lines, cells):
    prog = assemble(lines + [NOP] * 5)
    h.dspload(chan, prog, stage_only=True)
    out = [dsh.DSP_HW_MAPS[chan].dt0_raw + c * 4 for c in cells]
    row = [dsh.f32_to_u32(v) for v in SENT]
    cap = h.dspcapture(chan, len(prog), out, [row, row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def stage_st(lines, regs):
    lines.append(" | ".join(f"st {r}, [216{5 + i}]@{i}" for i, r in enumerate(regs)))


def stage_ld(lines, regs):
    lines.append(" | ".join(f"ld {r}, [216{5 + i}]@{i}" for i, r in enumerate(regs)))


def main():
    h = dsh.Mc101Harness("/dev/ttyACM0")
    cell = 0x00A0
    chan = 4
    try:
        for v, src in [("1.0", "a001"), ("2.0", "a002"), ("8.0", "a004"),
                       ("128.0", "a008")]:
            ld = f"ld r2, [{src}]@0" if src.startswith("a") else f"mov r2, {src}@0:16"
            # D1: r2=v; rD=8.0; Y1 rD,r2
            c = cell; cell += 1
            d1 = run_cap(h, chan, [
                "ld r7, [a005]@0", ld, "mov r1, #8@0:16",
                "f6 r1, r2", f"st r1, [{c:04x}]@0",
            ], [c])
            # D3: Y2 same
            c = cell; cell += 1
            d3 = run_cap(h, chan, [
                "ld r7, [a005]@0", ld, "mov r1, #8@0:16",
                "f6 r1, r2", f"st r1, [{c:04x}]@0",
            ], [c])
            # D4: Y0 decode: src selector 0 = r0 := v; r1 = 8.0; f6 r1,r0
            c = cell; cell += 2
            ld0 = f"ld r0, [{src}]@0" if src.startswith("a") else f"mov r0, {src}@0:16"
            d4 = run_cap(h, chan, [
                "ld r7, [a005]@0", ld0, "mov r1, #8@0:16",
                "f6 r1, r0",
                f"st r1, [{c:04x}]@0 | st r0, [{c + 1:04x}]@1",
            ], [c, c + 1])
            # D7: double add
            c = cell; cell += 1
            d7 = run_cap(h, chan, [
                "ld r7, [a005]@0", ld, "mov r1, #8@0:16",
                "f6 r1, r2 | f6 r1, r2",
                f"st r1, [{c:04x}]@0",
            ], [c])
            print(f"v={v:6s} D1(Y1 src=r2)={d1[0]:8.4g} D3(Y2 src=r2)={d3[0]:8.4g} "
                  f"D4(Y0 on r1 src=r2)[before,after]={d4} D7(2x Y1)={d7[0]:8.4g}")

        # D0 clean-slot: src = 0.0 (r2=0)
        c = cell; cell += 1
        d0 = run_cap(h, chan, [
            "ld r7, [a005]@0", "mov r2, #0@0:16", "mov r1, #8@0:16",
            "f6 r1, r2", f"st r1, [{c:04x}]@0",
        ], [c])
        print(f"D0 clean src=0: {d0[0]}")

        # D5/D6/D8: fractional/negative/half sources
        for tag, mv, exp in [("D5 1.5", "#1.5", 9.5), ("D6 -1", "#-1", 7.0),
                             ("D8 0.5", "#0.5", 8.5)]:
            c = cell; cell += 1
            r = run_cap(h, chan, [
                "ld r7, [a005]@0", f"mov r2, {mv}@0:16", "mov r1, #8@0:16",
                "f6 r1, r2", f"st r1, [{c:04x}]@0",
            ], [c])
            print(f"{tag}: rD={r[0]} (expect 8+int(1.5)=9 / 8-1=7 / 8+0=8?)")

        # D9 mod256: 128 twice from clean: 8+128=136; +128=264? mod?
        c = cell; cell += 1
        d9 = run_cap(h, chan, [
            "ld r7, [a005]@0", "ld r2, [a008]@0", "mov r1, #8@0:16",
            "f6 r1, r2 | f6 r1, r2", f"st r1, [{c:04x}]@0",
        ], [c])
        print(f"D9 128x2: {d9[0]} (8+256 -> mod 256 = 8?)")

        # E0: Y1 with src r7 (stock form): r7=v; rD=8; Y1 rD,r7; st r7
        c = cell; cell += 2
        e0 = run_cap(h, chan, [
            "ld r7, [a004]@0",            # r7 = 8.0 (base 8)
            "mov r1, #8@0:16",            # rD = 8
            "f6 r1, r7 | f6 r1, r7",      # 8+8+8? base effect on slot?
            f"st r1, [{c:04x}]@0 | st r7, [{c + 1:04x}]@1",
        ], [c, c + 1])
        print(f"E0 r7=8 double: rD={e0[0]} r7-after={e0[1]} (24? / r7 doubled=16?)")
    finally:
        h.close()


if __name__ == "__main__":
    main()
