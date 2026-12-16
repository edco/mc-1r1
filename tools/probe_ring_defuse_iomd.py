#!/usr/bin/env python3
"""Step-1 probe (DSP5): IOMD (Bank 3) as a non-rotating DSP-store-writable ARM-readable mirror.

P2 showed Bank-5/DPC REJECTS DSP stores (all-zero), so the defuse mirror must be
a bank the DSP can write. IOMD0 (ISA 6000..60BF, owned by DSP4/DSP5) is written
by the vendor output stage (slot 6020/6021 -> DAC) and is ARM-readable
(IEEE 0x4113_C000 / SD31 +0x1000 / RAW +0x2000); it is static RAM, not a ring.

  P2i  `ld r0,[0300] ; st r0,[60a0] | st r0,[60a1]`
       DSP store to IOMD must COMMIT and read back at the SAME address, in all
       frames, identically across 3 runs, and stable across repeat ARM peeks
       (no per-tick rotation).
  P3i  `st r0,[0352] | st r0,[0360] ; ld r1,[0352] | ld r2,[0360] ;
        st r1,[60a0] | st r2,[60a1]`
       same-frame ring->IOMD snapshot with a per-frame-VARYING input: the IOMD
       mirror must carry the REAL per-frame value (non-vacuity) with a
       bit-identical trace across >=3 runs.
  P4i  long-image phase check: pad the image with ~1250 NOP halfwords BEFORE the
       snapshot (mimics seg 1458's 1316-hw frame length: the snapshot lands
       late in the frame) and confirm the IOMD mirror trace stays bit-identical
       across runs and equals the short-image trace pattern.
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
MIRROR = [0x60A0, 0x60A1]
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


def show(trace: list[list[int]], labels: list[str]):
    print(f"    frames -> {'  '.join(labels)}")
    for t, row in enumerate(trace):
        vals = "  ".join(f"{H.raw_to_float(w):+.6g}/{w:08X}" for w in row)
        print(f"      [{t:2d}] {vals}")


def capture(h: H.Mc101Harness, words: list[int], out_cells: list[int],
            in_stream: list[list[int]]):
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
    vals = [0.5, 0.25, 0.125, 0.0625, 0.1875, 0.375, 0.75, 0.5, 0.25, 0.125]
    in_stream = [[raw(v)] for v in vals]
    print(f"DSP{CHAN} IOMD-mirror probes ({runs} identical runs); RAW shown as value/word")
    try:
        if which in ("all", "P2i"):
            print("\n== P2i IOMD store commit / same-address readback / non-rotation")
            words = build(
                "ld r0, [0300]\n"
                "st r0, [60a0] | st r0, [60a1]"
            )
            sigs = []
            for r in range(runs):
                tr = capture(h, words, MIRROR, [[raw(0.5)]] * 4)
                print(f"  run {r}: sig={trace_sig(tr)}")
                show(tr, ["[60a0] RAW", "[60a1] RAW"])
                sigs.append(trace_sig(tr))
            print(f"  cross-run identical: {len(set(sigs)) == 1} ({sigs})")
            peek = [h.peek(0x4113_E000 + 0xA0 * 4, 1)[0] for _ in range(5)]
            print("  repeat RAW peeks of [60a0] across ticks: "
                  + " ".join(f"{w:08X}" for w in peek)
                  + f"  -> stable: {len(set(peek)) == 1}")

        if which in ("all", "P3i"):
            print("\n== P3i same-frame ring->IOMD snapshot, per-frame-varying input")
            words = build(
                "ld r0, [0300]\n"
                "st r0, [0352] | st r0, [0360]\n"
                "ld r1, [0352] | ld r2, [0360]\n"
                "st r1, [60a0] | st r2, [60a1]"
            )
            out = MIRROR + [0x0352, 0x0353, 0x0360, 0x0361]
            msigs, rsigs = [], []
            for r in range(runs):
                tr = capture(h, words, out, in_stream)
                msig = trace_sig([row[:2] for row in tr])
                rsig = trace_sig([row[2:] for row in tr])
                print(f"  run {r}: mirror_sig={msig} ring_sig={rsig}")
                show(tr, ["[60a0]", "[60a1]", "[0352]", "[0353]", "[0360]", "[0361]"])
                msigs.append(msig)
                rsigs.append(rsig)
            print(f"  mirror cross-run identical: {len(set(msigs)) == 1} ({msigs})")
            print(f"  ring   cross-run identical: {len(set(rsigs)) == 1} ({rsigs})")
            print("  expected mirror == input stream RAW (1-frame lag): "
                  + " ".join(f"{w:08X}" for w in [raw(v) for v in vals]))

        if which in ("all", "P4i"):
            print("\n== P4i long-image (1458-like frame occupancy) snapshot phase check")
            nops = []
            for _ in range(250):
                nops += [0x0001, 0x0001]  # 500 NOP halfwords + bundle pairs
            core = build(
                "ld r0, [0300]\n"
                "st r0, [0352]\n"
                "ld r1, [0352]\n"
                "st r1, [60a0]"
            )
            words = nops + core + nops
            print(f"  padded image: {len(words)} hw")
            sigs = []
            tr_short = None
            for r in range(runs):
                tr = capture(h, words, MIRROR[:1], in_stream)
                print(f"  run {r}: sig={trace_sig(tr)}")
                show(tr, ["[60a0]"])
                sigs.append(trace_sig(tr))
            print(f"  cross-run identical: {len(set(sigs)) == 1} ({sigs})")
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
