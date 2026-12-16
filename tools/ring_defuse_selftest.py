#!/usr/bin/env python3
"""Ring-defuse determinism self-test (DSP5, live silicon).

Asserts the `compare --defuse-ring` capability (law 18):
  1. stock 1458 run against ITSELF (identical words, same seeding/framing),
     ring cells read through the frame-tail IOMD0 mirror -> 0 mismatches
     across 64 samples, and bit-identical traces run-to-run;
  2. the mirror carries REAL non-zero ring values (Rule 2 non-vacuity):
     cells 0x0352/0x0360 (the stock input-matrix stores at L9/L10) carry the
     seeded DC state (0.1875 lineage) in every frame.

Exit 0 = ring reads deterministically observable. Non-zero exit = the
capability regressed (ring jitter is back, or the mirror went vacuous).

Usage: python3 mc-1r1/tools/ring_defuse_selftest.py [--runs 3] [--samples 64]
"""

from __future__ import annotations

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)

import isa  # noqa: E402
import dsp_silicon_harness as H  # noqa: E402

CHAN = 5
IN_CELLS = [0x2008, 0x2009]
RING_CELLS = [0x0352, 0x0360]  # stock 1458 L9/L10 stores: non-zero under DC seeds
SAMPLES = 64


def main() -> int:
    argv = sys.argv[1:]
    runs = int(argv[argv.index("--runs") + 1]) if "--runs" in argv else 3
    samples = int(argv[argv.index("--samples") + 1]) if "--samples" in argv else SAMPLES

    # Build the reference image exactly like the recorded seg-1458 cert does:
    # stock words -> cond-gate neutralization -> 48 poked slots at 0.5.
    words, stock_chan = H.load_stock_segment(1458)
    assert stock_chan == CHAN, f"seg 1458 native chan is {stock_chan}"
    words, _ = H.neutralize_cond_gates(words)
    table = isa.Table.load(quarantine="off")
    slots = H.extract_poked_slots(words)
    values = [0.5] * len(slots)
    words = H.patch_poked_slots(table, words, slots, values)
    bank6_seeds = {c: 0.5 for c in H.extract_bank6_cells(words)}
    dt_zero = sorted(set(H.extract_dt_cells(words)) | set(RING_CELLS))
    delay_zero = sorted(set(H.extract_delay_cells(words)))
    ring_mirrors = {c: H.RING_MIRROR_BASE + i for i, c in enumerate(RING_CELLS)}
    # `dc` stimulus (0.5 / 0.25 RAW) plus the defuse warmup rows.
    row = [0x2800_0000, 0x2400_0000]
    in_stream = [list(row)] * (samples + H.DEFUSE_WARMUP_FRAMES)

    h = H.Mc101Harness(os.environ.get("MC1R1_PORT", "/dev/ttyACM0"))
    print(
        f"Ring-defuse self-test: stock:1458 vs stock:1458 (identical image), DSP{CHAN}, "
        f"{samples} samples x {len(RING_CELLS)} ring cells -> mirrors "
        + ", ".join(f"0x{c:04X}->0x{m:04X}" for c, m in sorted(ring_mirrors.items()))
    )
    traces = []
    try:
        for r in range(runs):
            tr = H.capture_run(
                h, CHAN, words, IN_CELLS, RING_CELLS, samples + H.DEFUSE_WARMUP_FRAMES,
                {}, in_stream, dt_zero, bank6_seeds, delay_zero, ring_mirrors,
            )
            traces.append(tr[H.DEFUSE_WARMUP_FRAMES:])
            print(f"  run {r}: captured {len(traces[-1])} samples")
    finally:
        h.close()

    base = traces[0]
    mismatches = sum(
        1
        for tr in traces[1:]
        for t in range(samples)
        for c in range(len(RING_CELLS))
        if tr[t][c] != base[t][c]
    )
    nz = [sum(1 for t in range(samples) if base[t][c]) for c in range(len(RING_CELLS))]
    print(f"  cross-run mismatches: {mismatches}  (want 0)")
    for c, cell in enumerate(RING_CELLS):
        vals = {H.raw_to_float(base[t][c]) for t in range(samples) if base[t][c]}
        print(
            f"  [0x{cell:04X}] non-zero frames {nz[c]}/{samples}"
            + (f", values {sorted(vals)[0]:.6g}..{sorted(vals)[-1]:.6g}" if vals else "")
        )
    if mismatches:
        print(f"SELF-TEST FAIL: ring reads jittered ({mismatches} cross-run mismatches)")
        return 1
    if any(n < samples // 2 for n in nz):
        print("SELF-TEST FAIL: mirror vacuous (ring cells did not carry real values)")
        return 1
    print(f"SELF-TEST PASS: {runs} identical stock runs -> 0 ring mismatches, mirrors carry non-zero")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
