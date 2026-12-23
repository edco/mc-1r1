#!/usr/bin/env python3
"""DSP5 micro-probes for the ISA emission-parity tickets (ISA-PROMOTION-
TICKETS.md, 2026-12-23/24):

T1 — transfer-mode aliases. isa.json claims `ff/3e/0e/10/12 are the same
access as fe` (ldf/stf = mode 0xff; ld/st mode 62/14/16/18). The bridge
keeps them `lift_only` (decode-only) and the assembler "always writes
fe", so the aliases are NOT reachable from the builder. This probe
verifies on silicon that every alias mode performs the IDENTICAL access
to 0xfe: programs assemble plain, then targeted transfer words are
patched to the alias mode (transfer word = R<<12 | mode<<4 | slot).

T2 — `f6 rD, rY` (bridge op `add_h_mod512`, rule plumbed, producer
missing; stock seg42 x200). isa.json law: `rD <- (rD + h(Y-8)) mod 512`.
Probe (a) which h-register each Y field selects (h4..h7 set to distinct
sentinels), and (b) the mod-512 wrap law (512 + 8 -> 8 vs no-wrap 520).

Program shape follows `probe_mac_y_law.py` (one transfer per bundle,
NOP padding, sentinel row via DPC preamble, cells from 0x0060).

usage: probe_emission_parity.py [--port /dev/ttyACM0] [--chan 4]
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


def patch_mode(words: list[int], word: int, mode: int) -> None:
    """Replace transfer word `word` (mode = bits 11..4) with the same
    access at alias `mode`; raise if the word is absent."""
    i = words.index(word)
    words[i] = (word & 0xF000) | (mode << 4) | (word & 0x000F)


def patch_mode_where(words: list[int], r_field: int, mode: int) -> int:
    """Patch EVERY transfer word with destination field `r_field` and mode
    0xfe to alias `mode` (transfer word = R<<12 | mode<<4 | slot). Slot
    indices are assembler-assigned, so match on the R field, not the word."""
    n = 0
    for i, w in enumerate(words):
        if (w >> 12) == r_field and ((w >> 4) & 0xFF) == 0xFE:
            words[i] = (w & 0xF000) | (mode << 4) | (w & 0x000F)
            n += 1
    if n == 0:
        raise SystemExit(f"no transfer word with R field {r_field:x} and mode fe")
    return n


def xfer(r: int, slot: int = 0, mode: int = 0xFE, store: bool = False) -> int:
    field = r + (8 if store else 0)
    return (field << 12) | (mode << 4) | slot


def run_cap(h: dsh.Mc101Harness, chan: int, lines: list[str], cells: list[int]) -> list[float]:
    prog = assemble(lines + [NOP] * 5)
    h.dspload(chan, prog, stage_only=True)
    out_addrs = [dsh.DSP_HW_MAPS[chan].dt0_raw + c * 4 for c in cells]
    row = [dsh.f32_to_u32(v) for v in SENT]
    cap = h.dspcapture(chan, len(prog), out_addrs, [row, row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def probe_t1(h: dsh.Mc101Harness, chan: int) -> None:
    print("== T1: transfer-mode alias law (expect every mode == 0xfe) ==")
    # r0..r3 = 2,4,8,16 ; r5,r6 = 2,4
    loads = [
        "ld r0, [a001]@0",
        "ld r1, [a002]@0",
        "ld r2, [a003]@0",
        "ld r3, [a004]@0",
    ]
    plain = [f"st r{i}, [{BASE + i:04x}]@0" for i in range(4)]
    r = run_cap(h, chan, loads + plain, [BASE + i for i in range(4)])
    print(f"  baseline fe st:  {r}   {'PASS' if r == [2, 4, 8, 16] else 'FAIL'}")

    # ldf/stf via the assembler (mode 0xff path exists in isa.json)
    r = run_cap(h, chan, ["ldf r4, [a001]@0", "stf r4, [0064]@0"], [0x0064])
    print(f"  ldf/stf (asm, 0xff): {r}   {'PASS' if r == [2.0] else 'FAIL'}")

    for mode in (62, 14, 16, 18):
        lines = [
            "ld r2, [a003]@0",                       # patched load-mode probe
            "ld r3, [a004]@0",
            f"st r2, [{BASE:04x}]@0",
            f"st r3, [{BASE + 1:04x}]@0",
        ]
        prog = assemble(lines + [NOP] * 5)
        patch_mode(prog, xfer(2, store=True), mode)  # st r2
        patch_mode(prog, xfer(3, store=True), mode)  # st r3
        patch_mode(prog, xfer(2), mode)              # ld r2 (loads 8.0)
        patch_mode(prog, xfer(3), mode)              # ld r3
        r = run_cap_from_words(h, chan, prog, [BASE, BASE + 1])
        ok = r == [8.0, 16.0]
        print(f"  st+ld mode 0x{mode:02x} ({mode:2d}): {r}   {'PASS' if ok else 'FAIL'}")


def run_cap_from_words(h, chan, prog, cells):
    h.dspload(chan, prog, stage_only=True)
    out_addrs = [dsh.DSP_HW_MAPS[chan].dt0_raw + c * 4 for c in cells]
    row = [dsh.f32_to_u32(v) for v in SENT]
    cap = h.dspcapture(chan, len(prog), out_addrs, [row, row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def probe_t1b(h: dsh.Mc101Harness, chan: int) -> None:
    """T1b (2026-12-24): stf/ldf ADDRESS DOMAIN discriminator.

    The k42 cert regression evidence: edsl bundles that took `stf/ldf`
    at DATA cells (stock uses plain slot-form `ld/st @` there) diverge
    at exactly those cells, while field-form at I/O cells (stock's own
    `stf [2066]/[2086]` sites) is certified. Corpus partition (600-seg
    scan): field-form high-bytes {0x20,0x28..0x2a,0x30,0xa4..0xaa,
    0xac,0xcc}; slot-form also owns 0x00..0x07/0x21..0x25/0x40.. Data
    writes via the field window alias land at a DIFFERENT physical cell.
    Probe: store 2.0 to DATA cell 0x2165 via stf, read back via plain
    slot ld; seed DATA cell 0x212f via plain st, read via ldf.
    """
    print("== T1b: stf/ldf address domain (expect: data cells NOT field-accessible) ==")
    # Capture peeks BANK 2, so every loop must close through a bank-2
    # DATA cell. (0) control: plain st / plain ld at 0x2165.
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",            # r4 = 2.0 (field cell, proven value)
        "st r4, [2165]@0",             # plain write to DATA cell
        "ld r5, [2165]@0",             # plain read-back
        f"st r5, [{BASE:04x}]@0",
    ], [BASE])
    print(f"  control plain st/ld [2165]: {r}   {'PASS' if r == [2.0] else 'FAIL (harness!)'}")

    # (1) stf to data cell 0x2165, plain ld read-back.
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",
        "stf r4, [2165]@0",            # field-form write to DATA cell
        "ld r5, [2165]@0",             # plain read-back
        f"st r5, [{BASE + 1:04x}]@0",
    ], [BASE + 1])
    print(f"  stf [2165] -> plain ld [2165]: {r}   "
          f"{'IDENTICAL (field form covers data cells)' if r == [2.0] else 'DIVERGENT (field-form write lands outside the data cell)'}")

    # (2) plain st seeds data cell 0x2165 = 2.0; ldf field read.
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",            # r4 = 2.0
        "st r4, [2165]@0",             # plain write to DATA cell
        "ldf r5, [2165]@0",            # field-form read
        f"st r5, [{BASE + 2:04x}]@0",
    ], [BASE + 2])
    print(f"  plain st [2165] -> ldf [2165]: {r}   "
          f"{'IDENTICAL' if r == [2.0] else 'DIVERGENT (ldf does not see plain data-cell writes)'}")


def probe_t1c(h: dsh.Mc101Harness, chan: int) -> None:
    """T1c (2026-12-24): `stf/ldf` (mode 0xff) SLOT-domain law.

    The k42 cert FAIL sites are exactly `stf rX, [cell]@n` /
    `ldf rX, [cell]@n` at n>0 on bank-2 data cells (cert: edsl writes
    nonzero where stock keeps 0). T1/T1b proved the 0xff alias at slot
    @0 only. This probe tests slot>0: co-bundle the field transfer at
    slot 1/2 with a leading T-unit and close the loop through a bank-2
    data cell into the capture out-cell.
    """
    print("== T1c: stf/ldf slot domain (expect: alias holds at slots 1..2) ==")
    # (1) control: plain `st` at slot 1, plain read-back.
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",                                  # r4 = 2.0
        "ld r7, [a002]@0 | st r4, [2165]@1",                 # plain st at slot 1
        "ld r5, [2165]@0",
        f"st r5, [{BASE:04x}]@0",
    ], [BASE])
    print(f"  control st@slot1 [2165]: {r}   {'PASS' if r == [2.0] else 'FAIL (harness!)'}")

    # (2) `stf` at slot 1: does the write land on the cell?
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",
        "ld r7, [a002]@0 | stf r4, [2165]@1",
        "ld r5, [2165]@0",
        f"st r5, [{BASE + 1:04x}]@0",
    ], [BASE + 1])
    print(f"  stf@slot1 [2165] -> plain ld: {r}   "
          f"{'IDENTICAL' if r == [2.0] else 'DIVERGENT (0xff MISSES the cell at slot>0)'}")

    # (3) `stf` at slot 2.
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",
        "ld r7, [a002]@0 | ld r6, [a003] | stf r4, [2165]",
        "ld r5, [2165]@0",
        f"st r5, [{BASE + 2:04x}]@0",
    ], [BASE + 2])
    print(f"  stf@slot2 [2165] -> plain ld: {r}   "
          f"{'IDENTICAL' if r == [2.0] else 'DIVERGENT (0xff MISSES the cell at slot 2)'}")

    # (4) `ldf` at slot 1 reading a plain-st-seeded data cell.
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",
        "st r4, [2165]@0",
        "ld r7, [a002]@0 | ldf r5, [2165]@1",
        f"st r5, [{BASE + 3:04x}]@0",
    ], [BASE + 3])
    print(f"  plain st -> ldf@slot1 [2165]: {r}   "
          f"{'IDENTICAL' if r == [2.0] else 'DIVERGENT (0xff read MISSES the cell at slot>0)'}")


def probe_t1d(h: dsh.Mc101Harness, chan: int) -> None:
    """T1d (2026-12-24): mode-0xff STREAM law.

    Stock seg42 writes SIX values through ONE `stf r0, [2066]@0` line per
    value (lines 17-22: `ldb5h7 r0, 3 | stf r0, [2066]` through
    `ldb5h7 r0, 8 | stf r0, [2066]`) — the field form is a WINDOW-FILL
    port: successive 0xff writes advance (r0,3..8 land at successive
    cells), they do NOT overwrite one cell. The k42 cert diff signature
    (odd data cells 0x2165/2171 receiving values after even-pair `stf`
    stores at 0x2163/2170) fits stream-increment. T1b/T1c proved only the
    SINGLE-ACCESS alias. This probe decides the multi-write law.
    """
    print("== T1d: stf stream law (stock: successive 0xff writes ADVANCE) ==")
    # (1) TWO stf to the SAME address co-bundled: r4=2.0, r5=4.0.
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",                      # r4 = 2.0
        "ldf r5, [a002]@0",                      # r5 = 4.0
        "stf r4, [2165]@0 | stf r5, [2165]@1",   # same cell, one bundle
        "ld r6, [2165]@0",
        f"st r6, [{BASE:04x}]@0",
    ], [BASE])
    print(f"  co-bundle stf r4,stf r5 -> ld [2165]: {r}   "
          f"{'= 2.0 (FIRST wins / stream to cell)' if r == [2.0] else ('= 4.0 (PLAIN alias: last write wins)' if r == [4.0] else f'OTHER {r}')}")

    # (2) TWO stf to ADJACENT cells co-bundled (the k42 cert pattern):
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",                      # 2.0
        "ldf r5, [a002]@0",                      # 4.0
        "stf r4, [2163]@0 | stf r5, [2164]@1",   # pair stores (cert pattern)
        "ld r6, [2163]@0 | ld r7, [2165]@1",     # even cell + NEXT-odd cell
        f"st r6, [{BASE + 1:04x}]@0 | st r7, [{BASE + 2:04x}]@1",
    ], [BASE + 1, BASE + 2])
    print(f"  pair stf [2163]/[2164] -> ld [2163],[2165]: {r}   "
          f"{'[2.0, 0.0] = PLAIN pair alias' if r == [2.0, 0.0] else ('[2.0, 4.0] = STREAM: second write landed at 2165' if r == [2.0, 4.0] else f'OTHER {r}')}")

    # (3) TWO stf to the same cell in SEPARATE consecutive bundles
    #     (stock's fill pattern: one stf per bundle, successive values).
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",                      # 2.0
        "ldf r5, [a002]@0",                      # 4.0
        "stf r4, [2167]@0",                      # bundle k
        "stf r5, [2167]@0",                      # bundle k+1, SAME address
        "ld r6, [2167]@0",
        f"st r6, [{BASE + 3:04x}]@0",
    ], [BASE + 3])
    print(f"  two bundles stf same [2167] -> ld: {r}   "
          f"{'= 4.0 (plain overwrite)' if r == [4.0] else ('= 2.0 (first wins: stream advanced)' if r == [2.0] else f'OTHER {r}')}")


def probe_t1e(h: dsh.Mc101Harness, chan: int) -> None:
    """T1e (2026-12-24): mode-0xff LOW-BIT law.

    T1d measured: co-bundled `stf r4,[2163]@0 | stf r5,[2164]@1` lands
    2.0 at 2163 and 4.0 at **2165** — the write encoded at the EVEN cell
    2164 landed at the ODD neighbour. All T1d results fit: mode-ff
    transfers access `addr | 1` (low bit forced). T1b/T1c probed odd
    cells only (alias identity there is consistent with the shift).
    This probe decides the read side and the field-cell side:
      (1) ldf from an even data cell with distinct neighbours.
      (2) ldf/stf at the stock field cells 0x2066/0x2067 (stock writes
          [2066]; if the law holds, the write lands at 2067).
    """
    print("== T1e: mode-0xff addr|1 law (data read side + field cells) ==")
    # (1) READ side at data cells: seed 2164=2.0, 2165=4.0 with plain st.
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",                       # 2.0
        "ldf r5, [a002]@0",                       # 4.0
        "st r4, [2164]@0 | st r5, [2165]@1",      # plain seeds (mode fe)
        "ldf r6, [2164]@0",                       # ff read of EVEN cell
        f"st r6, [{BASE:04x}]@0",
    ], [BASE])
    print(f"  ldf [2164] (2164=2.0, 2165=4.0): {r}   "
          f"{'= 2.0 plain alias' if r == [2.0] else ('= 4.0 -> ff READ lands at addr|1 = 2165' if r == [4.0] else f'OTHER {r}')}")

    # (2) FIELD cells: seed 2066=3.0, 2067=5.0 plain; ff read [2066].
    r = run_cap(h, chan, [
        "ldf r4, [a003]@0",                       # 8.0
        "ldf r5, [a004]@0",                       # 16.0
        "st r4, [2066]@0 | st r5, [2067]@1",      # plain seeds (mode fe)
        "ldf r6, [2066]@0",                       # ff read of EVEN field cell
        f"st r6, [{BASE + 1:04x}]@0",
    ], [BASE + 1])
    print(f"  ldf [2066] (2066=8.0, 2067=16.0): {r}   "
          f"{'= 8.0 plain alias at field cells' if r == [8.0] else ('= 16.0 -> addr|1 law at FIELD cells (stock stf [2066] writes 2067!)' if r == [16.0] else f'OTHER {r}')}")

    # (3) WRITE side at field cells: stf r4,[2068] (even) -> which cell?
    r = run_cap(h, chan, [
        "ldf r4, [a001]@0",                       # 2.0
        "stf r4, [2068]@0",                       # ff write, EVEN field cell
        "ld r6, [2068]@0 | ld r7, [2069]@1",
        f"st r6, [{BASE + 2:04x}]@0 | st r7, [{BASE + 3:04x}]@1",
    ], [BASE + 2, BASE + 3])
    print(f"  stf [2068] -> ld [2068],[2069]: {r}   "
          f"{'[2.0, 0.0] = plain alias' if r == [2.0, 0.0] else ('[0.0, 2.0] = addr|1 law (landed 2069)' if r == [0.0, 2.0] else f'OTHER {r}')}")


def probe_t2(h: dsh.Mc101Harness, chan: int) -> None:
    print("== T2: f6 rD, rY — h-select + mod-512 (law rD <- (rD + h(Y-8)) mod 512) ==")
    # hset imm16 is Q2.14 (values < 4): h4=1, h5=2, h6=3, h7=0.5.
    # Per Y: r7 = 16 (a004), f6 r7, rY, store.
    lines = ["hset h4, #1@0:16", "hset h5, #2@0:16", "hset h6, #3@0:16", "hset h7, #0.5@0:16"]
    for y in range(8):
        lines += [
            "ld r7, [a004]@0",
            f"f6 r7, r{y}",
            f"st r7, [{BASE + y:04x}]@0",
        ]
    r = run_cap(h, chan, lines, [BASE + y for y in range(8)])
    print("  base r7 = 16.0; h4=1 h5=2 h6=3 h7=0.5")
    for y, v in enumerate(r):
        delta = v - 16.0
        sel = {1.0: "h4", 2.0: "h5", 3.0: "h6", 0.5: "h7", 0.0: "none"}.get(delta, "?")
        print(f"    f6 r7, r{y}:  {v:8.4f}  (+{delta:6.4f} -> {sel})")

    # mod-512 wrap on the h7 chain: r6 = 64*8 = 512, then f6 (+0.5); 256 control.
    lines = [
        "hset h7, #0.5@0:16",
        "ld r6, [a006]@0",
        "mul r6, r6, #8@0:16",       # 512
        "f6 r6, r7",
        f"st r6, [{BASE:04x}]@0",
        "ld r6, [a006]@0",
        "mul r6, r6, #4@0:16",       # 256
        "f6 r6, r7",
        f"st r6, [{BASE + 1:04x}]@0",
    ]
    r = run_cap(h, chan, lines, [BASE, BASE + 1])
    print(f"  512 + h7: {r[0]}  (mod-512 wrap -> 8; no wrap -> 520)")
    print(f"  256 + h7: {r[1]}  (control, expect 264)")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    args = ap.parse_args()
    h = dsh.Mc101Harness(port=args.port)
    try:
        probe_t1(h, args.chan)
        probe_t1b(h, args.chan)
        probe_t1c(h, args.chan)
        probe_t1d(h, args.chan)
        probe_t1e(h, args.chan)
        probe_t2(h, args.chan)
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
