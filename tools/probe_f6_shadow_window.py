#!/usr/bin/env python3
"""DSP5 micro-probe: f6 shadow-bank REGISTER-WINDOW law (T2 producer gate,
2026-12-24).

The f6 census (stock seg42 x200) is Y=0/1 SAVE/POP PAIRS. The shipped
law25 pins tested token identity (no register clobber between SAVE and POP).
The producer needs the WINDOW law: between SAVE rD and POP rD, register D is
overwritten by other ops, and POP must restore the SAVED value - i.e. the
shadow slot (int(r7)+D, base pinned r7=16 per law 30) is a register-indexed
scratch that frees the register for reuse. Decide the producer design:

  (1) window restore:      SAVE r1; clobber r1; POP r1 -> saved 2.0
  (2) independent slots:   SAVE r1, SAVE r2; clobber both; POP both -> 2.0, 4.0
  (3) slot overwrite:      SAVE r1 (2.0); SAVE r1 (4.0); POP -> 4.0 (latest)
  (4) PEEK in-window:      SAVE; clobber; PEEK -> 2.0; POP -> 2.0 (kept)

usage: probe_f6_shadow_window.py [--port /dev/ttyACM0] [--chan 4]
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


def run_cap(h, chan, lines, cells):
    prog = assemble(lines + [NOP] * 5)
    h.dspload(chan, prog, stage_only=True)
    out_addrs = [dsh.DSP_HW_MAPS[chan].dt0_raw + c * 4 for c in cells]
    row = [dsh.f32_to_u32(v) for v in SENT]
    cap = h.dspcapture(chan, len(prog), out_addrs, [row, row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def probe(h, chan) -> int:
    rc = 0
    # (1) window restore (the producer's load-bearing law).
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # r7 = 16 (slot base, law 30)
        "ld r1, [a001]@0",          # r1 = 2.0
        "f6 r1, r0",                # SAVE slot(16+1) <- 2.0
        "ld r1, [a003]@0",          # clobber r1 = 8.0 (window)
        "f6 r1, r1",                # POP r1 <- shadow slot
        "st r1, [2165]@0",
        "ld r2, [2165]@0",
        f"st r2, [{BASE:04x}]@0",
    ], [BASE])
    ok = r == [2.0]
    rc |= 0 if ok else 1
    print(f"(1) window restore SAVE/clobber/POP: {r}  "
          f"{'PASS: register free in window, POP restores' if ok else f'FAIL ({r})'}")

    # (2) independent slots for two registers.
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0 | ld r2, [a002]@1",   # 2.0, 4.0
        "f6 r1, r0 | f6 r2, r0",    # SAVE slot 17 <- 2.0, slot 18 <- 4.0
        "ld r1, [a003]@0 | ld r2, [a004]@1",   # clobber 8.0, 16.0
        "f6 r1, r1 | f6 r2, r2",    # POP both
        "st r1, [2165]@0 | st r2, [2166]@1",
        "ld r3, [2165]@0 | ld r4, [2166]@1",
        f"st r3, [{BASE + 1:04x}]@0 | st r4, [{BASE + 2:04x}]@1",
    ], [BASE + 1, BASE + 2])
    ok = r == [2.0, 4.0]
    rc |= 0 if ok else 1
    print(f"(2) independent slots (SAVE r1, SAVE r2, clobber, POP): {r}  "
          f"{'PASS' if ok else f'FAIL ({r})'}")

    # (3) slot overwrite: second SAVE wins (single slot per register).
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0",          # 2.0
        "f6 r1, r0",                # SAVE 2.0
        "ld r1, [a002]@0",          # 4.0
        "f6 r1, r0",                # SAVE 4.0 (overwrite slot)
        "ld r1, [a003]@0",          # clobber 8.0
        "f6 r1, r1",                # POP
        "st r1, [2165]@0",
        "ld r2, [2165]@0",
        f"st r2, [{BASE + 3:04x}]@0",
    ], [BASE + 3])
    ok = r == [4.0]
    rc |= 0 if ok else 1
    print(f"(3) slot overwrite latest-SAVE-wins: {r}  "
          f"{'PASS' if ok else f'FAIL ({r})'}")

    # (4) PEEK in-window keeps the slot (POP after PEEK restores again).
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0",          # 2.0
        "f6 r1, r0",                # SAVE 2.0
        "ld r1, [a003]@0",          # clobber 8.0
        "f6 r1, r2",                # PEEK -> 2.0 (slot kept)
        "st r1, [2165]@0",
        "f6 r1, r1",                # POP -> 2.0 (slot kept by PEEK)
        "st r1, [2166]@1",
        "ld r3, [2165]@0 | ld r4, [2166]@1",
        f"st r3, [{BASE + 4:04x}]@0 | st r4, [{BASE + 5:04x}]@1",
    ], [BASE + 4, BASE + 5])
    ok = r == [2.0, 2.0]
    rc |= 0 if ok else 1
    print(f"(4) PEEK in-window (kept) + POP after PEEK: {r}  "
          f"{'PASS' if ok else f'FAIL ({r})'}")

    # (5) BISECT site-2: sequential (no co-bundle) two-register window.
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0",          # 2.0
        "f6 r1, r0",                # SAVE r1
        "ld r2, [a002]@0",          # 4.0
        "f6 r2, r0",                # SAVE r2
        "ld r1, [a003]@0",          # clobber 8.0
        "ld r2, [a004]@0",          # clobber 16.0
        "f6 r1, r1",                # POP r1
        "f6 r2, r2",                # POP r2 (expect 4.0; r2 is Y=2=PEEK!)
        "st r1, [2165]@0",
    ], [BASE + 6])
    print(f"(5a) sequential POP r1: {r}  (expect POP restores 2.0)")
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0",          # 2.0
        "f6 r1, r0",                # SAVE r1
        "ld r2, [a002]@0",          # 4.0
        "f6 r2, r0",                # SAVE r2
        "ld r1, [a003]@0",          # clobber
        "ld r2, [a004]@0",          # clobber
        "f6 r1, r1",                # POP r1
        "f6 r2, r1",                # POP r2 (Y=1)
        "st r2, [2165]@0",
        "ld r3, [2165]@0",
        f"st r3, [{BASE + 7:04x}]@0",
    ], [BASE + 7])
    ok = r == [4.0]
    rc |= 0 if ok else 1
    print(f"(5b) sequential POP r2 (Y=1): {r}  {'PASS' if ok else f'FAIL ({r})'}")

    # (6) co-bundled SAVE pair (stock form `f6 r0,r0 | f6 r4,r0`).
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0",          # 2.0
        "ld r2, [a002]@0",          # 4.0
        "f6 r1, r0 | f6 r2, r0",    # co-bundled SAVE pair
        "ld r1, [a003]@0",          # clobber
        "ld r2, [a004]@0",          # clobber
        "f6 r1, r1",                # POP r1 alone
        "f6 r2, r1",                # POP r2 alone
        "st r1, [2165]@0 | st r2, [2166]@1",
        "ld r3, [2165]@0 | ld r4, [2166]@1",
        f"st r3, [{BASE + 8:04x}]@0 | st r4, [{BASE + 9:04x}]@1",
    ], [BASE + 8, BASE + 9])
    ok = r == [2.0, 4.0]
    rc |= 0 if ok else 1
    print(f"(6) co-bundled SAVE pair, sequential POPs: {r}  "
          f"{'PASS' if ok else f'FAIL ({r})'}")

    # (7) co-bundled POP pair.
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0",          # 2.0
        "ld r2, [a002]@0",          # 4.0
        "f6 r1, r0",                # SAVE sequential
        "f6 r2, r0",
        "ld r1, [a003]@0",          # clobber
        "ld r2, [a004]@0",
        "f6 r1, r1 | f6 r2, r1",    # co-bundled POP pair (stock form)
        "st r1, [2165]@0 | st r2, [2166]@1",
        "ld r3, [2165]@0 | ld r4, [2166]@1",
        f"st r3, [{BASE + 10:04x}]@0 | st r4, [{BASE + 11:04x}]@1",
    ], [BASE + 10, BASE + 11])
    ok = r == [2.0, 4.0]
    rc |= 0 if ok else 1
    print(f"(7) sequential SAVEs, co-bundled POP pair: {r}  "
          f"{'PASS' if ok else f'FAIL ({r})'}")

    # (8) POP then PEEK (law25 order) WITH clobber between.
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0",          # 2.0
        "f6 r1, r0",                # SAVE 2.0
        "ld r1, [a003]@0",          # clobber 8.0
        "f6 r1, r1",                # POP -> 2.0
        "st r1, [2165]@0",
        "ld r1, [a004]@0",          # clobber 16.0
        "f6 r1, r2",                # PEEK: slot emptied by POP -> ?
        "st r1, [2166]@1",
        "ld r3, [2165]@0 | ld r4, [2166]@1",
        f"st r3, [{BASE + 12:04x}]@0 | st r4, [{BASE + 13:04x}]@1",
    ], [BASE + 12, BASE + 13])
    print(f"(8) POP (2.0) then clobber+PEEK slot state: {r}  "
          f"(cell0 expect 2.0; cell1 = slot state after POP)")

    # (5a2) bisect: 5a WITHOUT the PEEK line (POP r1 -> st r1 directly).
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0",          # 2.0
        "f6 r1, r0",                # SAVE r1
        "ld r2, [a002]@0",          # 4.0
        "f6 r2, r0",                # SAVE r2
        "ld r1, [a003]@0",          # clobber
        "ld r2, [a004]@0",          # clobber
        "f6 r1, r1",                # POP r1
        "st r1, [2165]@0",
        "ld r3, [2165]@0",
        f"st r3, [{BASE + 14:04x}]@0",
    ], [BASE + 14])
    ok = r == [2.0]
    rc |= 0 if ok else 1
    print(f"(5a2) 5a minus PEEK (POP r1 after SAVE r2): {r}  "
          f"{'PASS: r2 save/peel does not disturb r1 slot' if ok else f'FAIL ({r})'}")

    # (5a3) PEEK rX after POP rX: does PEEK of the empty slot clobber rX?
    r = run_cap(h, chan, [
        "ld r7, [a004]@0",          # 16
        "ld r1, [a001]@0",          # 2.0
        "f6 r1, r0",                # SAVE r1
        "ld r1, [a003]@0",          # clobber 8.0
        "f6 r1, r1",                # POP -> 2.0
        "f6 r1, r2",                # PEEK: slot emptied -> ?
        "st r1, [2165]@0",
        "ld r3, [2165]@0",
        f"st r3, [{BASE + 15:04x}]@0",
    ], [BASE + 15])
    print(f"(5a3) POP then PEEK (empty slot): {r}  (POP=2.0, PEEK-after -> ?)")
    return rc


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    args = ap.parse_args()
    h = dsh.Mc101Harness(args.port)
    try:
        return probe(h, args.chan)
    finally:
        h.close()


if __name__ == "__main__":
    sys.exit(main())
