#!/usr/bin/env python3
"""DSP5 micro-probe suite: ARCHITECTURE of the f6 register-adjacent file.

Goal (owner, 2026-12-24): before locking the f6 design in IR/allocator/
scheduler, separate PROVEN silicon behavior from assumptions. Questions:

 P1  POP semantics: consumed read vs XCHG vs non-destructive (A,B,C sentinels)
 P2  slot addressing: flat (int(base)+D aliases across D) vs 8 sliced banks
 P3  capacity: deep slots, wrap-at-512, base 0
 P4  full Y sweep 0..15 vs populated/empty slot + slot-state + base intactness
 P5  base register identity (r7 vs h7), non-integer base, POP latency,
     writeback collision (POP+ld, POP+A-op same bundle), hset->f6 0-gap
 P6  persistence across program loads; bank0/1/5 non-aliasing
 P7  bundling: same-bundle SAVE+POP same slot; predicated POP consumption

Conventions: probe_f6_shadow_window.py harness (sentinel row, dt0 capture
cells 0x0060+). Every program starts by POPping slots base16+r0..r7 (empty-
slot POPs write nothing [measured], consumed-slot POPs clear: contamination
control). f6 word = ((8+D)<<12)|0xf60|Y; high Y are raw-patched.

usage: probe_f6_arch.py [--port /dev/ttyACM0] [--chan 4]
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

# contamination control: base=16, consume slots 16..23 (no-ops when empty)
CLEAR = ["ld r7, [a005]@0"] + [f"f6 r{i}, r1" for i in range(8)]


def assemble(lines: list[str]) -> list[int]:
    res = ASM.assemble("\n".join(lines) + "\n")
    if not res.ok:
        raise SystemExit(f"asm failed: {res.errors}\n--- src ---\n{lines}")
    return [int(w) & 0xFFFF for w in res.words]


def run_cap(h, chan, lines, cells, ypatch=None):
    """ypatch = (occurrence_idx, Y): rewrite the Y nibble of the idx-th f6 word."""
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


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    args = ap.parse_args()
    h = dsh.Mc101Harness(args.port)
    cell = 0x0060  # monotone capture-cell allocator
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
        # ---- P1: POP / PEEK consumption: SAVE A; wr B; x1; wr C; x2 -------
        rec("P1a POP,POP (expect consumed=(1.0,4.0) XCHG=(1.0,2.0) nondestr=(1.0,1.0))",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",            # base 16
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0",                  # SAVE slot17 = 1.0
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r1",                  # x1 = POP
                "st r1, [2165]@0",
                "ld r1, [a003]@0",            # 4.0
                "f6 r1, r1",                  # x2 = POP again
                "st r1, [2166]@1",
                "ld r2, [2165]@0 | ld r3, [2166]@1",
                f"st r2, [{cap(2)[0]:04x}]@0 | st r3, [{cell-1:04x}]@1",
            ], [cell - 2, cell - 1]))
        rec("P1b PEEK,PEEK (same trichotomy)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0",                  # SAVE 1.0
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r2",                  # x1 = PEEK
                "st r1, [2165]@0",
                "ld r1, [a003]@0",            # 4.0
                "f6 r1, r2",                  # x2 = PEEK again
                "st r1, [2166]@1",
                "ld r2, [2165]@0 | ld r3, [2166]@1",
                f"st r2, [{cap(2)[0]:04x}]@0 | st r3, [{cell-1:04x}]@1",
            ], [cell - 2, cell - 1]))

        # ---- P2: flat file vs sliced banks --------------------------------
        rec("P2a POP@base32 (expect 2.0=miss) + POP r1@base16 (expect 1.0)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",            # base 16
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0",                  # SAVE slot17
                "ld r7, [a006]@0",            # base 32
                "ld r0, [a002]@0",            # 2.0
                "f6 r0, r1",                  # POP slot 32+0
                "st r0, [2165]@0",
                "ld r7, [a005]@0",            # base 16
                "f6 r1, r1",                  # POP slot 17
                "st r1, [2166]@1",
                "ld r2, [2165]@0 | ld r3, [2166]@1",
                f"st r2, [{cap(2)[0]:04x}]@0 | st r3, [{cell-1:04x}]@1",
            ], [cell - 2, cell - 1]))
        rec("P2a' r7 NOT the base? POP r1 at base32 (expect 2.0=miss, 1.0=r7-decoupled?)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",
                "f6 r1, r0",                  # SAVE slot 17
                "ld r7, [a006]@0",            # base 32
                "f6 r1, r1",                  # POP slot 32+1 = 33: miss
                f"st r1, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))
        rec("P2b cross-D alias: SAVE r1@16(=17); POP r0@base17 (1.0=FLAT alias, 2.0=sliced)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0",                  # slot 17
                "ld r0, [a001]@0",            # 1.0
                "add r7, r7, r0",             # base 17.0
                "ld r0, [a002]@0",            # 2.0
                "f6 r0, r1",                  # POP slot 17+0
                f"st r0, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))
        rec("P2c cross-D alias2: SAVE r1@16(=17); POP r2@base15 (1.0=FLAT, 2.0=sliced)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",
                "f6 r1, r0",
                "ld r0, [a001]@0",
                "sub r7, r7, r0",             # base 15.0
                "ld r2, [a002]@0",            # 2.0
                "f6 r2, r1",                  # POP slot 15+2
                f"st r2, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))

        # ---- P3: capacity / wrap ------------------------------------------
        rec("P3a wrap512: SAVE r1@16(17); POP r1@base512 (1.0=mod512 wrap, 2.0=no-wrap)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0",
                "ld r7, [a008]@0",            # 128
                "ld r0, [a003]@0",            # 4.0
                "mul r7, r7, r0",             # base 512.0
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r1",
                f"st r1, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))
        rec("P3b deep slots: base256 SAVE r3(8.0); POP r1(2.0=miss); POP r3(8.0=hit)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a008]@0",
                "ld r0, [a002]@0",
                "mul r7, r7, r0",             # base 256.0
                "ld r3, [a004]@0",            # 8.0
                "f6 r3, r0",                  # SAVE slot 259
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r1",                  # POP slot 257: miss
                "st r1, [2165]@0",
                "f6 r3, r1",                  # POP slot 259: 8.0
                "st r3, [2166]@1",
                "ld r2, [2165]@0 | ld r4, [2166]@1",
                f"st r2, [{cap(2)[0]:04x}]@0 | st r4, [{cell-1:04x}]@1",
            ], [cell - 2, cell - 1]))
        rec("P3c flat-deep alias: SAVE r1@255(=256); POP r0@256 (1.0=flat, 2.0=no)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a008]@0",
                "ld r0, [a002]@0",
                "mul r7, r7, r0",             # base 256.0
                "ld r2, [a001]@0",            # 1.0
                "sub r7, r7, r2",             # base 255.0
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0",                  # SAVE slot 256
                "add r7, r7, r2",             # base 256.0
                "ld r0, [a002]@0",            # 2.0
                "f6 r0, r1",                  # POP slot 256
                f"st r0, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))
        rec("P3d base0: SAVE r1@0(=1); POP r1@0 (1.0=slot0-domain works, 2.0=no)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "sub r7, r7, r7",             # base 0.0
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0",                  # SAVE slot 1
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r1",                  # POP slot 1
                f"st r1, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))

        # ---- P4: Y sweep (slot17 populated w/ 1.0; rD=8.0) ---------------
        for y in range(16):
            cs = cap(3)
            r = run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",            # base 16
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0",                  # SAVE slot17 = 1.0
                "ld r1, [a003]@0",            # r1 = 8.0
                "f6 r1, r0",                  # <- patched to r{y}
                f"st r1, [{cs[0]:04x}]@0",    # rD after op
                "st r7, [{cs[1]:04x}]@1",     # base after op (auto-incr?)
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r1",                  # POP: slot state probe
                f"st r1, [{cs[2]:04x}]@2",    # 1.0=slot alive, 2.0=consumed/absent
            ], cs, ypatch=(0, y))
            rec(f"P4 Y={y} [rD, base, slotstate]", r)
        # Y=12..15 with hset h4..h7 sentinels (h-add form?)
        for y, hv in [(12, 64.0), (13, 32.0), (14, 16.0)]:
            cs = cap(1)
            r = run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                f"hset h{y-8}, #{hv}@0:16",
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0",                  # (patched)
                f"st r1, [{cs[0]:04x}]@0",
            ], cs, ypatch=(1, y))
            rec(f"P4h Y={y} hset h{y-8}={hv} [rD] (h-add: {1+hv})", r)

        # ---- P5: base identity, truncation, latency, collisions -----------
        rec("P5a h7 vs r7: SAVE r1@r7=16; hset h7=32; POP r1 (1.0=h7!=base, 2.0=h7=base)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",
                "f6 r1, r0",                  # SAVE slot 17
                "hset h7, #32@0:16",
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r1",                  # POP: slot int(h7)+1=33 vs int(r7)+1=17
                f"st r1, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))
        rec("P5b non-int base 16.75: SAVE r1; POP r1@16 (1.0=trunc, 2.0=round?)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "add r7, r7, #0.75",          # 16.75
                "ld r1, [a001]@0",
                "f6 r1, r0",
                "ld r7, [a005]@0",            # 16.0
                "ld r1, [a002]@0",
                "f6 r1, r1",
                f"st r1, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))
        cs = cap(3)
        rec("P5c POP latency: same-bundle st rD / next-bundle st rD / same-bundle ALU read",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",
                "f6 r1, r0",
                "ld r1, [a003]@0",            # 4.0
                "ld r0, [a001]@0",            # 1.0
                "f6 r1, r1 | st r1, [2165]@0",        # POP + st same bundle
                "addxy r2, r1, r0 | st r2, [2166]@1", # ALU read next bundle (+1)
                "st r1, [2167]@2",                     # r1 next-next bundle
                "ld r3, [2165]@0 | ld r4, [2166]@1 | ld r5, [2167]@2",
                f"st r3, [{cs[0]:04x}]@0 | st r4, [{cs[1]:04x}]@1 | st r5, [{cs[2]:04x}]@2",
            ], cs))
        rec("P5d POP + ld same rD same bundle (1.0=POP wins / 4.0=ld wins / 5.0=sum)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",
                "f6 r1, r0",
                "ld r1, [a003]@0",            # 4.0
                "f6 r1, r1 | ld r1, [a003]@0",
                f"st r1, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))
        rec("P5e POP + A-op same rD same bundle (1.0=POP / 5.0=add / 6.0=sum)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",
                "f6 r1, r0",
                "ld r1, [a003]@0",            # 4.0
                "ld r0, [a001]@0 | ld r2, [a003]@1",   # 1.0, 4.0
                "f6 r1, r1 | addxy r1, r0, r2",
                f"st r1, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))
        rec("P5f hset->f6 Y12 0-gap (1.0=pre-bundle h4 / 33.0=hset visible in-bundle)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "hset h4, #0@0:16",
                "ld r1, [a001]@0",            # 1.0
                "hset h4, #32@0:16 | f6 r1, r0",  # patched to Y=12
                f"st r1, [{cap(1)[0]:04x}]@0",
            ], [cell - 1], ypatch=(0, 12)))

        # ---- P6: persistence across program loads; bank non-alias ---------
        run_cap(h, args.chan, CLEAR + [
            "ld r7, [a005]@0",
            "ld r1, [a001]@0",                # 1.0
            "f6 r1, r0",                      # SAVE slot 17 = 1.0
            "f6 r2, r1",                      # consume other slots: touch r2
        ], [cap(1)[0]])                        # (no readback; program ends dirty)
        rec("P6a cross-load persistence: POP r1 in NEXT program (1.0=persists)",
            run_cap(h, args.chan, [
                "ld r7, [a005]@0",
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r1",                  # POP slot 17
                f"st r1, [{cap(1)[0]:04x}]@0",
            ], [cell - 1]))
        rec("P6b bank non-alias after heavy f6 (expect sentinels 1.0,128.0 + bank1 4.0)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "sub r7, r7, r7",             # base 0: hammer low slots
                "ld r1, [a001]@0 | ld r2, [a002]@1 | ld r3, [a003]@2",
                "f6 r1, r0 | f6 r2, r0 | f6 r3, r0",
                "f6 r1, r1 | f6 r2, r1 | f6 r3, r1",
                "ld r7, [a008]@0 | ld r4, [a002]@1",
                "mul r7, r7, r4",             # base 256
                "f6 r0, r0 | f6 r4, r1 | f6 r5, r1",
                "ld r7, [a005]@0",
                "ld r5, [2165]@0",            # 4.0 (bank1 probe cell)
                "ld r6, [a001]@1",            # 1.0 sentinel (bank5)
                "ld r0, [a008]@2",            # 128.0 sentinel
                f"st r5, [{cap(3)[0]:04x}]@0 | st r6, [{cell-2:04x}]@1 | st r0, [{cell-1:04x}]@2",
            ], [cell - 3, cell - 2, cell - 1]))

        # ---- P7: bundling / predication -----------------------------------
        rec("P7a same-bundle SAVE+POP slot17 [rD, slotstate-after] (pre-bundle slot=empty)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",            # 1.0
                "f6 r1, r0 | f6 r1, r1",      # SAVE + POP same slot, same bundle
                "st r1, [2165]@0",
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r1",                  # slot alive?
                "st r1, [2166]@1",
                "ld r2, [2165]@0 | ld r3, [2166]@1",
                cs := cap(2),
                f"st r2, [{cs[0]:04x}]@0 | st r3, [{cs[1]:04x}]@1",
            ], cs))
        cs = cap(2)
        rec("P7c predicated POP off [slotstate, rD] (slot alive => cond-off does NOT consume)",
            run_cap(h, args.chan, CLEAR + [
                "ld r7, [a005]@0",
                "ld r1, [a001]@0",
                "f6 r1, r0",                  # SAVE slot17 = 1.0
                "ld r1, [a003]@0",            # 4.0
                "cond 4, 1, 0 | f6 r1, r1",   # POP under cond (guess: evaluates false)
                "st r1, [2165]@0",            # rD after cond'd POP
                "ld r1, [a002]@0",            # 2.0
                "f6 r1, r1",                  # POP unpredicated: slot intact?
                "st r1, [2166]@1",
                "ld r2, [2165]@0 | ld r3, [2166]@1",
                f"st r2, [{cs[0]:04x}]@0 | st r3, [{cs[1]:04x}]@1",
            ], cs))
    finally:
        h.close()

    print("\n=== done ===")
    return 0


if __name__ == "__main__":
    sys.exit(main())
