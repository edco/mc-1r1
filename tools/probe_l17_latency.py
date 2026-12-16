#!/usr/bin/env python3
"""Law-17 micro-probes: mac_p1p2 W-slot semantics + consume latency (DSP 5).

Seg 1458's phase-lag fix (`latency_cycles = 1` on `mac_p1p2`) was confounded:
the pre-fix port consumed BOTH `mac_p1p2` results AND bank-2 delay-window
loads (`[4016]`, `[4018]`) at distance 1 in the lagging chains, and the fix
moved consumers one cycle later for both. These probes separate the effects.

RESULTS (DSP5, 2026-12-16):
  * P6: [0010] == [0011] == +0.5 on all steady frames. 0.5 == X*Y + W*C + Z
    (0.125 + (-0.5*0.25) + 0.5) — the ISA's addend reading (`X*Y + W + C*Z`
    = -0.25) is REFUTED, and the distance-1 store captured the FRESH result
    (the `bic #9.0` marker never appears), so the result is consumable ONE
    cycle after issue: `latency_cycles = 1` is REMOVED and the bridge marks
    the mac_p1p2 family `w_mul_c = true` (the scheduler binds the swapped
    flat (W, C, Z) = (Zt, Ct, Wt); see AUDIO_AND_DSP.md law 17).
  * P7: all zeros — the bank-2 window tap pairing is NOT +1: st[4017] never
    reaches ld[4018].
  * P7b: with the stock pairing st[4014] -> ld[4018] (+4), the tap appears
    one frame later with [0020] == [0021] every frame: bank-2 loads are
    consumable at distance 1 (latency 2 would lag [0020] one frame).
  * P8: bank-0 ring control fresh at distance 1, as expected.
  => The seg 1458 "phase lag" was the diffuser math error (the port's
     mac_p1p2c3 emissions computing imm*C + Z instead of imm + C*Z), not a
     latency law. Probe designs kept for reference.

Probe designs:
  P6  mac_p1p2 consume distance 1/2:
      `ld r0|ld r1|ld r2 ; bic r7,r0,#9 ; mac_p1p2 r7,r0,r1,-r2,r1,r2 ; st r7,[0010] ; nop ; st r7,[0011]`
      addend reading predicts -0.25, factor reading +0.5; stale marker = 9.
  P7  bank-2 ld, +1 link: `st r0,[4017] ; ld r4,[4018]` -> nothing lands.
  P7b bank-2 ld, stock +4 pairing: `st r0,[4014] ; ld r4,[4018]`.
  P8  bank-0 control: `st r0,[0350] ; ld r5,[0351]` (ring shift +1).

Usage: python3 mc-1r1/tools/probe_l17_latency.py [--port /dev/ttyACM0] [P6|P7|P7b|P8]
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
OUT_CELLS = [0x0010, 0x0011, 0x0020, 0x0021, 0x0030, 0x0031]
TABLE = isa.Table.load(quarantine="off")
FRAMES = 8


def raw(v: float) -> int:
    return TABLE.raw_encode(v)


def build(src: str) -> list[int]:
    res = asm.Assembler(TABLE).assemble(src)
    if not res.ok:
        raise SystemExit(f"assembler rejected probe:\n  {src}\n  {res.errors}")
    print(f"  src: {src}")
    print(f"  hex: {' '.join(f'{w:04X}' for w in res.words)}  ({len(res.words)} hw)")
    return res.words


def run(h: H.Mc101Harness, src: str, label: str, delay_zero: list[int] | None = None):
    words = build(src)
    rows = [[0.5, 0.25, 0.5]] * FRAMES
    in_stream = [[raw(v) for v in row] for row in rows]
    trace = H.capture_run(
        h, CHAN, words, IN_CELLS, OUT_CELLS, FRAMES, {}, in_stream,
        sorted(set(IN_CELLS) | set(OUT_CELLS)), [], delay_zero,
    )
    hdr = "  ".join(f"0x{c:04X}" for c in OUT_CELLS)
    print(f"  {label}")
    print(f"    frames -> {hdr}")
    for t, row in enumerate(trace):
        vals = "  ".join(f"{H.raw_to_float(w):+.6g}/{w:08X}" for w in row)
        print(f"    [{t:2d}] {vals}")
    return trace


def main() -> int:
    which = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("-") else "all"
    h = H.Mc101Harness(os.environ.get("MC1R1_PORT", "/dev/ttyACM0"))
    print(f"DSP{CHAN} law-17 latency probes; RAW words shown as value/word; steady frames 3..7")
    try:
        if which in ("all", "P6"):
            print("\n== P6 mac_p1p2 write-back: latency1 -> [0010]=[0011]=-0.25; latency2 -> [0010]=9, [0011]=-0.25")
            run(h,
                "ld r0, [0300] | ld r1, [0301] | ld r2, [0302]\n"
                "bic r7, r0, #9.0\n"
                "mac_p1p2 r7, r0, r1, -r2, r1, r2\n"
                "st r7, [0010]\n"
                "mul r6, r6, r6\n"
                "st r7, [0011]",
                label="mac_p1p2 r7; st d1=[0010], st d2=[0011]")
        if which in ("all", "P7"):
            print("\n== P7 bank-2 ld: latency1 -> [0020]=[0021]=0.5; latency2 -> [0020]=0, [0021]=0.5")
            run(h,
                "ld r0, [0300]\n"
                "st r0, [4014]\n"
                "ld r4, [4018]\n"
                "st r4, [0020]\n"
                "mul r6, r6, r6\n"
                "st r4, [0021]",
                label="bank-2 ld r4 (pair 4014->4018); st d1=[0020], st d2=[0021]",
                delay_zero=[0x4014, 0x4018])
        if which in ("all", "P7b"):
            print("\n== P7b bank-2 ld, tap direction swapped (st [4018] -> ld [4017]): same reading as P7")
            run(h,
                "ld r0, [0300]\n"
                "st r0, [4018]\n"
                "ld r4, [4017]\n"
                "st r4, [0020]\n"
                "mul r6, r6, r6\n"
                "st r4, [0021]",
                label="bank-2 ld r4 (swapped); st d1=[0020], st d2=[0021]",
                delay_zero=[0x4017, 0x4018])
        if which in ("all", "P7b"):
            print("\n== P7b bank-2 tap, stock pairing st[4014] -> ld[4018] (+4): expect 0.5 at [0020]+[0021] from frame 2")
            run(h,
                "ld r0, [0300]\n"
                "st r0, [4014]\n"
                "ld r4, [4018]\n"
                "st r4, [0020]\n"
                "mul r6, r6, r6\n"
                "st r4, [0021]",
                label="bank-2 +4 tap r4; st d1=[0020], st d2=[0021]",
                delay_zero=[0x4014, 0x4018])
        if which in ("all", "P8"):
            print("\n== P8 control bank-0 ld: distance-1 capture works -> [0030]=[0031]=0.5")
            run(h,
                "ld r0, [0300]\n"
                "st r0, [0350]\n"
                "ld r5, [0351]\n"
                "st r5, [0030]\n"
                "mul r6, r6, r6\n"
                "st r5, [0031]",
                label="bank-0 ld r5; st d1=[0030], st d2=[0031]")
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
