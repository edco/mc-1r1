#!/usr/bin/env python3
"""Rung 3 micro-probes: seg 1458 output-gain stage (DSP 5, `dspcapture`).

Isolated 3-5-instruction probes pinning the hardware laws the `k1458_fx` port's
output-gain stage (`0x03B8..0x03BE` -> `0x200A/0x200B`) depends on:

  P1 mul/outlet   `ld|ld ; mul r2,r0,r1 ; st r2,[0010] | st r2,[200a]`
                  baseline: DPC-fed mul + store to a DT0 cell and to the audio
                  outlet cell `200a` (is a standalone store to 0x200a readable?).
  P2 bic operand  `ld|ld ; mul r0,r0,r1 ; bic r2,r0,#imm ; st r2,[0010]`
                  is `bic rD, rX, #imm` a function of rX, or +-#imm with rX a
                  don't-care shadow (isa.json variant `b11_8=14` says
                  `rD <- +-rY`)? Sweeps rX over 0 / 0.25 / 0.5 / 1 / 2 with
                  imm = the stock c_mid literal -0.1176147459.
  P3 mul|mul WAR  `ld|ld|ld ; mul r1,r0,r2 | mul r0,r1,r2 ; st r1,[0010] | st r0,[0020]`
                  the port's final-gain bundle shape (`1503 1584 0444`):
                  does the second mul see the PRE-instruction r1 (snapshot
                  law 7) or the r1 this bundle just wrote (forward)?

Inputs are fed through the harness's own per-frame DPC feed (`capture_run`),
results read from fixed DT0 cells (steady value: each frame re-stores, so the
capture phase reads the last frame's store) plus the outlet cells.

Usage: python3 mc-1r1/tools/probe_r3_outgain.py [--port /dev/ttyACM0] [P1|P2|P3]
"""

from __future__ import annotations

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)

import asm  # noqa: E402
import isa  # noqa: E402
import dsp_silicon_harness as H  # noqa: E402

CHAN = 5
IN_CELLS = [0x0300, 0x0301, 0x0302]
OUT_CELLS = [0x0010, 0x0011, 0x0020, 0x0021, 0x0030, 0x0031, 0x200A, 0x200B]
TABLE = isa.Table.load(quarantine="off")


def raw(v: float) -> int:
    return TABLE.raw_encode(v)


def build(src: str) -> list[int]:
    res = asm.Assembler(TABLE).assemble(src)
    if not res.ok:
        raise SystemExit(f"assembler rejected probe:\n  {src}\n  {res.errors}")
    print(f"  src: {src}")
    print(f"  hex: {' '.join(f'{w:04X}' for w in res.words)}  ({len(res.words)} hw)")
    return res.words


def run(h: H.Mc101Harness, name: str, src: str, rows: list[list[float]], label: str):
    """Run one probe image, one row = one frame's (r0, r1, r2) IEEE input."""
    words = build(src)
    in_stream = [[raw(v) if v is not None else 0 for v in row] for row in rows]
    trace = H.capture_run(
        h, CHAN, words, IN_CELLS, OUT_CELLS, len(rows), {}, in_stream,
        sorted(set(IN_CELLS) | set(OUT_CELLS)), None, [],
    )
    hdr = "  ".join(f"0x{c:04X}" for c in OUT_CELLS)
    print(f"  {label}")
    print(f"    frames -> {hdr}")
    for t, row in enumerate(trace):
        inp = " ".join(f"{v:g}" for v in rows[t])
        vals = "  ".join(f"{H.raw_to_float(w):+.6g}/{w:08X}" for w in row)
        print(f"    A[{t:2d}] in(r0,r1,r2)={inp:16s} {vals}")
    return trace


def main() -> int:
    which = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("-") else "all"
    h = H.Mc101Harness(os.environ.get("MC1R1_PORT", "/dev/ttyACM0"))
    print(f"DSP{CHAN} output-gain micro-probes; RAW words shown as value/word")
    try:
        if which in ("all", "P1"):
            print("\n== P1 mul + outlet store: expected 0x0010 = 0.75*0.5 = 0.375, [200a] = 0.375")
            run(h, "P1",
                "ld r0, [0300] | ld r1, [0301]\n"
                "mul r2, r0, r1\n"
                "st r2, [0010] | st r2, [200a]",
                [[0.75, 0.5, 0.0]], "inputs r0=0.75 r1=0.5")
        if which in ("all", "P2"):
            imm = -0.117_614_745_9
            print(f"\n== P2 bic operand: imm = {imm}; if rD = +-imm then 0x0010 is CONSTANT over the rX sweep")
            rows = [[1.0, x, 0.0] for x in (0.0, 0.25, 0.5, 1.0, 2.0)]
            run(h, "P2",
                "ld r0, [0300] | ld r1, [0301]\n"
                "mul r0, r0, r1\n"
                f"bic r2, r0, #{imm}\n"
                "st r2, [0010]",
                rows, "sweep rX = 0, 0.25, 0.5, 1, 2 (r0=1 * r1)")
        if which in ("all", "P4"):
            print("\n== P4 ymacd operand law (`ymacd rD, rX, rY`): rD+=X*Y -> 0x0010=0.625;"
                  " rY+=X*rD -> 0x0010=0.25 and 0x0030=0.875")
            run(h, "P4",
                "ld r0, [0300] | ld r1, [0301] | ld r2, [0302]\n"
                "ymacd r0, r1, r2\n"
                "st r0, [0010] | st r1, [0020] | st r2, [0030]",
                [[0.25, 0.5, 0.75]], "inputs r0(acc)=0.25 r1(X)=0.5 r2(Y)=0.75")
        if which in ("all", "P5"):
            print("\n== P5 bic 2-destination form (`bic r4, r3, #0.5` -> hex 0A0C):"
                  " single-dest law -> r4=0.5, r3 unchanged; 2-dest law -> r4=r3&~0.5, r3=0.5")
            rows = [[0.0, 0.0, x] for x in (0.0, 0.25, 0.75, 1.0, 3.0)]
            run(h, "P5",
                "ld r0, [0300] | ld r1, [0301] | ld r3, [0302]\n"
                "bic r4, r3, #0.5\n"
                "st r3, [0010] | st r4, [0020]",
                rows, "sweep r3 = 0, 0.25, 0.75, 1, 3")
        if which in ("all", "P3"):
            print("\n== P3 mul|mul same-bundle WAR: snapshot -> 0x0010=0.25, 0x0020=0.25;"
                  " forward -> 0x0020=0.125")
            run(h, "P3",
                "ld r0, [0300] | ld r1, [0301] | ld r2, [0302]\n"
                "mul r1, r0, r2 | mul r0, r1, r2\n"
                "st r1, [0010] | st r0, [0020]",
                [[0.5, 0.5, 0.5]], "inputs r0=r1=r2=0.5")
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
