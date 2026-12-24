#!/usr/bin/env python3
"""DSP5 micro-probe suite v2: ARCHITECTURE of the f6 register-adjacent file.

v2 lesson (from v1 run, 2026-12-25): slot state CARRIES across program loads,
and a blind "clear all slots" preamble CHANGES the semantics being measured
(POP'd slots behave differently from never-touched slots: P1a POP,POP with
SAVE=1.0 -> [2.0, 0.0]: first POP wrote nothing, second POP WROTE 0.0).
So v2 programs control the EXACT operation history of the probed slot and
report raw readbacks.

Known good anchor (v1 probe_f6_shadow_window (1)): base16 SAVE(2.0) r1 ->
clobber -> POP r1 = 2.0 (wrote saved value).

Questions:
 A  SAVE-value visibility sweep (is int(value) a control/valid field?)
 B  clean-slate slot map: fresh single POP at bases 0,16,32 (valid-zero slots?)
 C  slot state after single POP (valid-zero? no-write?) - controlled history
 D  cross-load slot persistence
 E  cross-register slot aliasing (flat int(base)+D) with visible value 2.0
 F  base source: r7 writes, hset h7
 G  non-integer / negative base truncation
 H  Y sweep 0..15 vs controlled slot state
 I  bundling: same-bundle SAVE+POP; POP+ld/A-op writeback collision
 J  predicated POP consumption

usage: probe_f6_arch2.py [--port /dev/ttyACM0] [--chan 4]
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
BASE = 0x0060


def assemble(lines: list[str]) -> list[int]:
    res = ASM.assemble("\n".join(lines) + "\n")
    if not res.ok:
        raise SystemExit(f"asm failed: {res.errors}\n--- src ---\n{lines}")
    return [int(w) & 0xFFFF for w in res.words]


def run_cap(h, chan, lines, cells, ypatch=None):
    prog = assemble(lines + [NOP] * 5)
    if ypatch is not None:
        idx, y = ypatch
        seen = -1
        for i, w in enumerate(prog):
            if (w & 0x0FF0) == 0x0F60:
                seen += 1
                if seen == idx:
                    prog[i] = (w & ~0xF) | y
                    break
        if seen != idx:
            raise SystemExit(f"ypatch: f6 occurrence {idx} not found")
    h.dspload(chan, prog, stage_only=True)
    out_addrs = [dsh.DSP_HW_MAPS[chan].dt0_raw + c * 4 for c in cells]
    row = [dsh.f32_to_u32(v) for v in SENT]
    cap = h.dspcapture(chan, len(prog), out_addrs, [row, row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def store_out(lines, reg, cell, slot):
    lines.append(f"st {reg}, [2165]@{slot}")


def readout(lines, cells, pairs):
    """pairs: [(reg, cell)] -> ld into r2..r(1+len) then st to capture cells."""
    regs = []
    loads = []
    for i, (src, c) in enumerate(pairs):
        r = f"r{2 + i}"
        loads.append(f"ld {r}, [2165]@{i}" if src == "T" else f"mov {r}, {src}")
        regs.append((r, c))
    # bank1 cell per readback slot: store side used [2165+slot]
    lines.extend(loads)
    stores = []
    for i, (r, c) in enumerate(regs):
        stores.append(f"st {r}, [{c:04x}]@{i}")
    lines.append(" | ".join(stores) if stores else "mov r2, r2")


def mk_store_read(lines, regs_cells):
    """bank1 probe-cell staging (4 transfer slots per bundle): st rX,[2165+i]
    then ld r(2+i),[2165+i] then st to dt0 capture cells."""
    n = len(regs_cells)
    for lo in range(0, n, 4):
        part = regs_cells[lo:lo + 4]
        lines.append(" | ".join(
            f"st {r}, [216{5 + i}]@{i}" for i, (r, _) in enumerate(part)))
    lines.extend(
        f"ld r{2 + lo + i}, [216{5 + i}]@{i}"
        for lo in range(0, n, 4)
        for i in range(len(regs_cells[lo:lo + 4])))
    for lo in range(0, n, 4):
        part = regs_cells[lo:lo + 4]
        lines.append(" | ".join(
            f"st r{2 + lo + i}, [{c:04x}]@{i}"
            for i, (_, c) in enumerate(part)))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    args = ap.parse_args()
    h = dsh.Mc101Harness(args.port)
    cell = 0x0060
    results = {}

    def cap(n=1):
        nonlocal cell
        cs = list(range(cell, cell + n))
        cell += n
        return cs

    def rec(name, vals):
        results[name] = vals
        print(f"{name}: {vals}")

    try:
        # ============ A: SAVE-value visibility (controlled: slot fresh) =====
        # Each program: base16; rD=v; SAVE; clobber rD=8.0; POP; capture.
        # Slot indices are DISTINCT per value (use r0..r7? same slot 17!)
        # -> run in increasing order and record; interpretation uses history.
        for v, src in [("2.0", "a002"), ("4.0", "a003"), ("8.0", "a004"),
                       ("16.0", "a005"), ("32.0", "a006"), ("64.0", "a007"),
                       ("128.0", "a008")]:
            cs = cap(1)
            r = run_cap(h, args.chan, [
                "ld r7, [a005]@0",        # base 16
                f"ld r1, [{src}]@0",      # v
                "f6 r1, r0",              # SAVE slot17 = v
                "ld r1, [a004]@0",        # clobber 8.0
                "f6 r1, r1",              # POP
                f"st r1, [{cs[0]:04x}]@0",
            ], cs)
            rec(f"A SAVE={v} -> POP rD", r)
        for v in ["0", "0.5", "1.5", "3", "-1", "1"]:
            cs = cap(1)
            r = run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                f"mov r1, #{v}@0:16",
                "f6 r1, r0",
                "mov r1, #8@0:16",
                "f6 r1, r1",
                f"st r1, [{cs[0]:04x}]@0",
            ], cs)
            rec(f"A SAVE={v} -> POP rD", r)

        # ============ B: clean-slate single-POP slot map ---------------------
        # Fresh slots only (never touched by probes above: bases 0 and 48).
        for base_src, base_v in [("a005", 16), ("a006", 32), ("a008", 128)]:
            cs = cap(4)
            lines = [f"ld r7, [{base_src}]@0"]
            for d in range(8):
                lines.append(f"mov r{d}, #8@0:16")
                lines.append(f"f6 r{d}, r1")
            lines.append("st r0, [2165]@0 | st r1, [2166]@1 | st r2, [2167]@2 | st r3, [2168]@3")
            lines.append("st r4, [2165]@0 | st r5, [2166]@1 | st r6, [2167]@2 | st r7, [2168]@3")
            lines.append("ld r2, [2165]@0 | ld r3, [2166]@1")
            lines.append("ld r4, [2167]@0 | ld r5, [2168]@1")
            lines.append("ld r6, [2165]@0 | ld r7, [2166]@1")
            # r0,r1 first pair: re-load r0/r1 results via bank1 staging again
            lines.append("st r0, [2169]@0 | st r1, [216a]@1")
            lines.append("ld r0, [2169]@0 | ld r1, [216a]@1")
            for quad in [(0, 1, 2, 3), (4, 5, 6, 7)]:
                lines.append(" | ".join(
                    f"st r{r}, [{cs[i]:04x}]@{i}" for i, r in enumerate(quad)))
            rec(f"B base-only f6 rD,r1 map (base {base_v}) [r0..r7 after]",
                run_cap(h, args.chan, lines, cs[:4] + cs[4:8] +
                        list(range(cell, cell + 4))))

        # ============ C: slot state after single POP (valid-zero?) ----------
        # History: SAVE 2.0 -> POP (observed write) -> clobber rD 4.0 -> POP again
        cs = cap(2)
        lines = [
            "ld r7, [a005]@0",
            "ld r1, [a002]@0",        # 2.0
            "f6 r1, r0",              # SAVE 2.0 (visible anchor)
            "ld r1, [a003]@0",        # 4.0
            "f6 r1, r1",              # POP1 (expect 2.0 write)
            "f6 r1, r1",              # POP2 (state after POP1)
            f"st r1, [{cs[0]:04x}]@0",
            "ld r1, [a004]@0",        # 8.0
            "f6 r1, r2",              # PEEK state after POP2
            f"st r1, [{cs[1]:04x}]@1",
        ]
        rec("C history SAVE2.0,POP1?,POP2,PEEK [rD, rD]",
            run_cap(h, args.chan, lines, cs))

        # ============ D: cross-load persistence -----------------------------
        cs = cap(1)
        run_cap(h, args.chan, [
            "ld r7, [a005]@0",
            "mov r1, #128@0:16",
            "f6 r1, r0",              # SAVE 128.0 slot 17
            "mov r1, #0@0:16",
        ], cap(1))
        r = run_cap(h, args.chan, [
            "ld r7, [a005]@0",
            "mov r1, #2@0:16",
            "f6 r1, r1",              # POP in NEXT program
            f"st r1, [{cs[0]:04x}]@0",
        ], cs)
        rec("D cross-load POP (128.0=persists)", r)

        # ============ E: cross-register aliasing (flat file) ----------------
        # slot 17 = base16+r1. POP r0 at base 17 -> slot 17+0=17 (flat alias?)
        cs = cap(2)
        rec("E SAVE r1@16(17); POP r0@17, POP r0@16 [alias, control-miss]",
            run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "mov r1, #32@0:16",
                "f6 r1, r0",                  # SAVE 32.0 slot 17
                "mov r0, #2@0:16",
                "mov r2, #1@0:16",
                "addxy r7, r7, r2",           # base 17.0
                "f6 r0, r1",                  # POP slot 17+0=17
                f"st r0, [{cs[0]:04x}]@0",
                "ld r7, [a005]@0",            # base 16
                "mov r0, #2@0:16",
                "f6 r0, r1",                  # POP slot 16+0=16 (control)
                f"st r0, [{cs[1]:04x}]@1",
            ], cs))
        cs = cap(2)
        rec("E2 SAVE r1@16(17); POP r2@15(17), POP r1@16(17) [alias, re-see]",
            run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "mov r1, #64@0:16",
                "f6 r1, r0",                  # SAVE 64.0 slot 17
                "mov r2, #2@0:16",
                "mov r3, #1@0:16",
                "addxy r7, r7, r3",           # base 17
                "subxy r2, r2, r3",           # r2 = 1 (keep sentinel)
                "mov r2, #1@0:16",            # value 1
                "subxy r7, r7, r2",           # base 16 (17-1)
                "f6 r2, r1",                  # POP slot 16+2=18? (r2 at base16)
                f"st r2, [{cs[0]:04x}]@0",
                "f6 r1, r1",                  # POP slot 17 (r1)
                f"st r1, [{cs[1]:04x}]@1",
            ], cs))

        # ============ F: base source: r7 vs h7 ------------------------------
        cs = cap(1)
        rec("F hset h7=2 between SAVE@16 and POP [4.0=h7 not base / 16.0=h7 is base]",
            run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "mov r1, #2@0:16",
                "f6 r1, r0",                  # r1 += int(r7)=16  -> 18
                "hset h7, #2@0:16",
                "mov r1, #8@0:16",
                "f6 r1, r1",                  # +16 (r7) = 24 vs +2 (h7) = 10
                f"st r1, [{cs[0]:04x}]@0",
            ], cs))
        cs = cap(1)
        rec("F2 base = r7 directly: ld r7=32, SAVE r1, POP r1 (2.0 self-consistent)",
            run_cap(h, args.chan, [
                "ld r7, [a006]@0",            # 32
                "mov r1, #2@0:16",
                "f6 r1, r0",                  # slot 33
                "mov r1, #8@0:16",
                "f6 r1, r1",                  # slot 33
                f"st r1, [{cs[0]:04x}]@0",
            ], cs))

        # ============ G: non-integer / negative base -------------------------
        cs = cap(2)
        rec("G base16.75 SAVE r1(2.0); POP@16 / POP@17 [trunc(16)+1=17 alias]",
            run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "mov r2, #0.5@0:16",          # 0.5 imm16: exact
                "addxy r7, r7, r2",           # base 16.5
                "mov r1, #2@0:16",
                "f6 r1, r0",                  # SAVE: slot int(16.5)+1
                "ld r7, [a005]@0",
                "mov r1, #8@0:16",
                "f6 r1, r1",                  # POP slot 17 (trunc) / 18 (round)
                f"st r1, [{cs[0]:04x}]@0",
                "mov r1, #4@0:16",
                "addxy r7, r7, r2",           # base 16.5
                "f6 r1, r1",                  # POP slot int(16.5)+1
                f"st r1, [{cs[1]:04x}]@1",
            ], cs))
        cs = cap(1)
        rec("G2 base -16 SAVE r1(2.0): POP@-16 [wrap?]",
            run_cap(h, args.chan, [
                "ld r7, [a006]@0",            # 32
                "mov r2, #16@0:16",
                "subxy r7, r7, r2",           # -16? (unsigned: 16)
                "mov r1, #2@0:16",
                "f6 r1, r0",
                "mov r1, #8@0:16",
                "f6 r1, r1",
                f"st r1, [{cs[0]:04x}]@0",
            ], cs))

        # ============ H: Y sweep vs CONTROLLED populated slot (2.0) ---------
        for y in list(range(8)) + [12, 15]:
            cs = cap(3)
            r = run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "mov r1, #2@0:16",
                "f6 r1, r0",                  # SAVE 2.0 slot 17
                "mov r1, #8@0:16",            # clobber
                "f6 r1, r0",                  # patched -> Y=y
                f"st r1, [{cs[0]:04x}]@0",    # rD after op
                "st r7, " + f"[{cs[1]:04x}]" + "@1",  # base after (auto-incr?)
                "mov r1, #4@0:16",
                "f6 r1, r1",                  # slot state: 2.0 alive / 4.0 gone
                f"st r1, [{cs[2]:04x}]@2",
            ], cs, ypatch=(0, y))
            rec(f"H Y={y} [rD, base, slotstate]", r)

        # ============ I: bundling --------------------------------------------
        cs = cap(2)
        rec("I1 same-bundle SAVE+POP slot17 [rD, slotstate]",
            run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "mov r1, #2@0:16",
                "f6 r1, r0 | f6 r1, r1",      # SAVE + POP same slot, same bundle
                f"st r1, [{cs[0]:04x}]@0",
                "mov r1, #4@0:16",
                "f6 r1, r1",                  # slot alive after co-bundle?
                f"st r1, [{cs[1]:04x}]@1",
            ], cs))
        cs = cap(2)
        rec("I2 POP+ld same rD same bundle [rD], next-bundle [rD]",
            run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "mov r1, #2@0:16",
                "f6 r1, r0",
                "mov r1, #8@0:16",
                "f6 r1, r1 | ld r1, [a003]@0",   # POP + ld 4.0 -> same r1
                f"st r1, [{cs[0]:04x}]@0",
                "st r1, " + f"[{cs[1]:04x}]" + "@1",
            ], cs))
        cs = cap(1)
        rec("I3 POP + A-op (addxy 1+4=5) same rD same bundle [6.0=sum,5.0=add,2.0=pop]",
            run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "mov r1, #2@0:16",
                "f6 r1, r0",
                "mov r1, #8@0:16",
                "mov r0, #1@0:16 | mov r2, #4@0:16",
                "f6 r1, r1 | addxy r1, r0, r2",
                f"st r1, [{cs[0]:04x}]@0",
            ], cs))

        # ============ J: predicated POP (best-effort syntax) ----------------
        cs = cap(2)
        rec("J cond'd POP then plain POP [slotstate: 2.0=cond-off intact]",
            run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "mov r1, #2@0:16",
                "f6 r1, r0",                  # SAVE 2.0 slot 17
                "mov r1, #8@0:16",
                "cond 4, 1, 0 | f6 r1, r1",   # POP under cond (polarity guess)
                f"st r1, [{cs[0]:04x}]@0",
                "mov r1, #4@0:16",
                "f6 r1, r1",                  # plain POP: slot intact?
                f"st r1, [{cs[1]:04x}]@1",
            ], cs))
    finally:
        h.close()

    print("\n=== done ===")
    return 0


if __name__ == "__main__":
    sys.exit(main())
