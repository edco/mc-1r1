#!/usr/bin/env python3
"""k42 Test B first-divergence probe (2026-12-24).

The cert v2 phase-matched protocol showed the 21-cell Test B divergence
is GENUINE and stream/packing-dependent (stock-vs-stock gate bit-exact).
Seed cells are SINGLE-WRITER in stock (ledger writer map), so divergence
is computed-value-per-schedule. This probe finds the FIRST divergent
(sample, cell): it reuses k42_cert's setup/program plumbing, then feeds
the Test B input stream SAMPLE BY SAMPLE, peeking the 115 checkpoints
after every sample, for stock and edsl in one batch. The first sample
whose checkpoint set diverges (with the previous sample bit-identical on
both sides) pinpoints the instruction class to root-cause.

usage: probe_k42_firstdiv.py [--candidate asm.json] [--samples 48]
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
WS = ROOT.parent
CERT = HERE / "k42_cert.py"
DEFAULT_ASM = ROOT / "target" / "dsp-edsl" / "k42_dsp5.asm.json"


def load_cert_module():
    spec = importlib.util.spec_from_file_location("k42_cert", CERT)
    m = importlib.util.module_from_spec(spec)
    sys.modules["k42_cert"] = m
    spec.loader.exec_module(m)
    return m


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", type=Path, default=DEFAULT_ASM)
    ap.add_argument("--samples", type=int, default=48)
    ap.add_argument("--port", default="/dev/ttyACM0")
    args = ap.parse_args()

    cert = load_cert_module()
    h, dsp_asm, isa = cert.load_modules()
    tbl = isa.Table.load(quarantine="off")
    d = json.loads(args.candidate.read_text(encoding="utf-8"))
    words_edsl = [int(w) & 0xFFFF for w in d["words"]]
    words_stock_raw, chan = h.load_stock_segment(42)
    assert chan == 5
    words_stock = words_stock_raw[:0x3D21] + [0x0A02, 0xFF70] + words_stock_raw[0x3D21:]
    words_stock = [0x3D35 if w == 0x3D33 else w for w in words_stock]

    in_cells = [0x2119, 0x211B]
    b6_cells = sorted(set(h.extract_bank6_cells(words_stock_raw)) | set(h.extract_bank6_cells(words_edsl)))
    dt_zero = sorted(set(h.extract_dt_cells(words_stock_raw)) | set(h.extract_dt_cells(words_edsl)))
    b6_seeds = {c: 0.125 + 0.0625 * (i % 7) for i, c in enumerate(b6_cells)}
    seed_cells = {0xA004: tbl.raw_encode(0.25), 0xA005: tbl.raw_encode(0.5)}
    setup_full = cert.make_setup(dsp_asm, tbl, False)

    def peek1(har, addr):
        v = har.peek(addr)
        return v[0] if isinstance(v, list) else v

    def trajectory(har, prog_words, nsamp):
        hw5 = h.DSP_HW_MAPS[5]
        h.zero_dt_cells_on_dsp(har, 5, dt_zero, None, None)
        for off in range(0x06, 0x1B):
            har.poke(hw5.dpc_ieee + off * 4, 0)
        har.dspload(5, setup_full, stage_only=True)
        har.dspcapture(5, len(setup_full), [h.cell_arm_addr(5, 0x2178, raw_view=True)], [[]])
        for cell, val in b6_seeds.items():
            h.write_bank6_cell(har, 5, cell, val)
        for cell, raw_val in seed_cells.items():
            har.poke(h.cell_arm_addr(5, cell, raw_view=False), h.f32_to_u32(h.raw_to_float(raw_val)))
        wrapped = h.wrap_for_standalone(prog_words, in_cells, strip_slot_gate=True)
        har.dspload(5, wrapped, stage_only=True)
        traj = []
        probe_addr = h.cell_arm_addr(5, 0x2178, raw_view=True)
        for s in range(nsamp):
            row = [[tbl.raw_encode(0.125 * (s + 1)), tbl.raw_encode(-0.1875 * (s + 1))]]
            row_ieee = [[h.f32_to_u32(h.raw_to_float(w)) for w in row[0]]]
            har.dspcapture(5, len(wrapped), [probe_addr], row_ieee)
            traj.append([peek1(har, h.cell_arm_addr(5, c, raw_view=True))
                         for c in cert.CHECKPOINTS])
        return traj

    har = h.Mc101Harness(args.port)
    try:
        ts = trajectory(har, words_stock, args.samples)
        te = trajectory(har, words_edsl, args.samples)
    finally:
        har.close()

    # First divergent sample: the earliest s where the two trajectories
    # differ (comparing per-sample snapshots, sample 0 = after 1st sample).
    first = None
    for s in range(args.samples):
        cells = [c for c, a, b in zip(cert.CHECKPOINTS, ts[s], te[s]) if a != b]
        if cells:
            first = (s, cells)
            break
    if first is None:
        print(f"NO divergence in {args.samples} samples - Test B trajectory matches")
        return 0
    s, cells = first
    print(f"FIRST DIVERGENT SAMPLE: {s + 1} (0-based {s}); {len(cells)} cells: "
          f"{[hex(c) for c in cells]}")
    if s > 0:
        prev = [c for c, a, b in zip(cert.CHECKPOINTS, ts[s - 1], te[s - 1]) if a != b]
        print(f"  previous sample divergent cells: {len(prev)} "
              f"{[hex(c) for c in prev] if prev else '(NONE - first divergence)'}")
    for c in cells[:24]:
        i = cert.CHECKPOINTS.index(c)
        print(f"  0x{c:04x}: stock=0x{ts[s][i]:08x} edsl=0x{te[s][i]:08x} "
              f"(prev sample: stock=0x{ts[s-1][i]:08x} edsl=0x{te[s-1][i]:08x})"
              if s > 0 else
              f"  0x{c:04x}: stock=0x{ts[s][i]:08x} edsl=0x{te[s][i]:08x}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
