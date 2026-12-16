#!/usr/bin/env python3
"""Step-1 micro-probes (DSP5, `dspcapture`): prove the ring-defuse-to-mirror primitives.

The harness reads Bank-0/1 (DT ring) cells by absolute ARM address; the rings
shift +1 slot every 44.1 kHz tick (even halted), so inter-command tick latency
rotates the ring by an unpredictable amount by capture-read time and a fixed
absolute read sees a rotating phase (stock-vs-stock control: 1-4 mismatches on
0x0352/0x0360/0x036E). Proposed defuse: snapshot each probed ring cell into a
non-ringing ARM-readable mirror cell INSIDE the frame (program phase is
frame-locked, so ring-read phase is deterministic) and read the mirror.

  P1 relay offset    `ld r0,[0300] ; st r0,[0100] ; ld r1,[0100] ; st r1,[0110]`
                     pin the exact relay/ARM-read offset at the fixed frame
                     phase: where (X, X+1) does a stored value surface, is the
                     in-program ld-after-st forward (law 7), is the pattern
                     identical across 3 identical runs?
  P2 mirror law      `st r0,[a200] | st r0,[a201]` (Bank-5 / DPC, ARM-readable)
                     confirm: DSP store to DPC commits and is ARM-readable at
                     the SAME address (no +1 relay), the value does NOT rotate
                     across ticks (repeat peeks), and 3 identical capture runs
                     are bit-identical -> DPC is a stable sink.
  P3 snapshot law    `ld r0,[0300] ; st r0,[0352] | st r0,[0360] ;
                      ld r1,[0352] | ld r2,[0360] ; st r1,[a200] | st r2,[a201]`
                     per-frame-varying input: the mirror carries the REAL
                     per-frame value (non-vacuity) and the mirror trace is
                     bit-identical across >=3 runs, while the absolute ring
                     reads (0x0352/0x0353, 0x0360/0x0361) may rotate.

Usage: python3 mc-1r1/tools/probe_ring_defuse.py [--runs 3] [P1|P2|P3|all]
"""

from __future__ import annotations

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)

import asm  # noqa: E402
import isa  # noqa: E402
import dsp_silicon_harness as H  # noqa: E402

CHAN = 5
IN_CELLS = [0x0300]
TABLE = isa.Table.load(quarantine="off")


def raw(v: float) -> int:
    return TABLE.raw_encode(v)


def build(src: str) -> list[int]:
    res = asm.Assembler(TABLE).assemble(src)
    if not res.ok:
        raise SystemExit(f"assembler rejected probe:\n  {src}\n  {res.errors}")
    print(f"  src: {' ; '.join(l.strip() for l in src.splitlines())}")
    print(f"  hex: {' '.join(f'{w:04X}' for w in res.words)}  ({len(res.words)} hw)")
    return res.words


def trace_sig(trace: list[list[int]]) -> str:
    import hashlib
    blob = b"".join(w.to_bytes(4, "little") for row in trace for w in row)
    return hashlib.sha256(blob).hexdigest()[:16]


def show(trace: list[list[int]], label: str):
    hdr = "  ".join(label)
    print(f"    frames -> {hdr}")
    for t, row in enumerate(trace):
        vals = "  ".join(f"{H.raw_to_float(w):+.6g}/{w:08X}" for w in row)
        print(f"      [{t:2d}] {vals}")


def capture(h: H.Mc101Harness, words: list[int], out_cells: list[int],
            in_stream: list[list[int]], extra_zero: list[int]):
    # Zero the DPC mirror cells from the ARM side (DPC is ARM-writable) plus
    # the DT cells via the standard DSP zero program, so runs start identical.
    hw = H.DSP_HW_MAPS[CHAN]
    for cell in extra_zero:
        h.poke(hw.dpc_ieee + (cell & 0x3FF) * 4, 0)
    dt_zero = sorted(set(IN_CELLS) | {c for c in out_cells if (c >> 13) & 7 in (0, 1)})
    return H.capture_run(
        h, CHAN, words, IN_CELLS, out_cells, len(in_stream), {}, in_stream,
        dt_zero, None, [],
    )


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    which = args[0] if args else "all"
    runs = int(os.environ.get("PROBE_RUNS", "3"))
    h = H.Mc101Harness(os.environ.get("MC1R1_PORT", "/dev/ttyACM0"))
    print(f"DSP{CHAN} ring-defuse micro-probes ({runs} identical runs each); RAW shown as value/word")
    try:
        if which in ("all", "P1"):
            print("\n== P1 relay/ARM-read offset at fixed frame phase")
            print("   store 0.5 -> [0100]; ld-after-st [0100] -> store [0110]")
            print("   expected: value at X+1 (law 13 relay), ld-after-st forward (law 7)")
            words = build(
                "ld r0, [0300]\n"
                "st r0, [0100]\n"
                "ld r1, [0100]\n"
                "st r1, [0110]"
            )
            in_stream = [[raw(0.5)]] * 4
            sigs = []
            for r in range(runs):
                tr = capture(h, words, [0x0100, 0x0101, 0x0110, 0x0111], in_stream, [])
                print(f"  run {r}: sig={trace_sig(tr)}")
                show(tr, ["[0100]", "[0101]", "[0110]", "[0111]"])
                sigs.append(trace_sig(tr))
            print(f"  cross-run identical: {len(set(sigs)) == 1} ({sigs})")

        if which in ("all", "P2"):
            print("\n== P2 Bank-5/DPC mirror: non-rotating stable sink")
            words = build(
                "ld r0, [0300]\n"
                "st r0, [a200] | st r0, [a201]"
            )
            in_stream = [[raw(0.5)]] * 4
            sigs = []
            for r in range(runs):
                tr = capture(h, words, [0xA200, 0xA201], in_stream, [0xA200, 0xA201])
                print(f"  run {r}: sig={trace_sig(tr)}")
                show(tr, ["[a200] RAW", "[a201] RAW"])
                sigs.append(trace_sig(tr))
            print(f"  cross-run identical: {len(set(sigs)) == 1} ({sigs})")
            # Non-rotation across ticks: repeated ARM peeks (each command costs
            # tens of 44.1 kHz ticks) must all read the same address+value.
            hw = H.DSP_HW_MAPS[CHAN]
            peek = []
            for _ in range(5):
                peek.append(h.peek(hw.dpc_raw + 0x200 * 4, 1)[0])
                time.sleep(0.05)
            print(f"  repeat peeks of dpc_raw+0x200*4 across ticks: "
                  + " ".join(f"{w:08X}" for w in peek)
                  + f"  -> stable: {len(set(peek)) == 1}")

        if which in ("all", "P3"):
            print("\n== P3 same-frame ring->mirror snapshot, per-frame-varying input")
            words = build(
                "ld r0, [0300]\n"
                "st r0, [0352] | st r0, [0360]\n"
                "ld r1, [0352] | ld r2, [0360]\n"
                "st r1, [a200] | st r2, [a201]"
            )
            vals = [0.5, 0.25, 0.125, 0.0625, 0.1875, 0.375, 0.75, 0.5, 0.25, 0.125]
            in_stream = [[raw(v)] for v in vals]
            out = [0xA200, 0xA201, 0x0352, 0x0353, 0x0360, 0x0361]
            mirror_sigs, ring_sigs = [], []
            for r in range(runs):
                tr = capture(h, words, out, in_stream, [0xA200, 0xA201])
                msig = trace_sig([[row[0], row[1]] for row in tr])
                rsig = trace_sig([[row[2], row[3], row[4], row[5]] for row in tr])
                print(f"  run {r}: mirror_sig={msig} ring_sig={rsig}")
                show(tr, ["[a200]", "[a201]", "[0352]", "[0353]", "[0360]", "[0361]"])
                mirror_sigs.append(msig)
                ring_sigs.append(rsig)
            want = [raw(v) for v in vals]
            tr0 = None
            print(f"  mirror cross-run identical: {len(set(mirror_sigs)) == 1} ({mirror_sigs})")
            print(f"  ring   cross-run identical: {len(set(ring_sigs)) == 1} ({ring_sigs})")
            print(f"  expected mirror [a200]==[a201]==input stream RAW: "
                  + " ".join(f"{w:08X}" for w in want))
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
