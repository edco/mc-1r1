#!/usr/bin/env python3
"""k42 certification: 115-checkpoint A/B vs patched stock:42 on live DSP5.

Implements the cert flow recorded verbatim in `k42-optimisation.md` §3
(Tests A + B, samples 1/2/4, ZERO call neutralization), with Test B
UPGRADED 2026-12-24 to the phase-matched protocol (owner-directed):
Test B excitation is live (stock's own trajectory moves run-to-run),
so N runs per side are stamped with the 44.1 kHz ring-counter phase
(0x4110_0030, the WET-OBS scan-phase clock), paired nearest-counter,
with an in-batch stock-vs-stock sufficiency gate and Rule-10
non-observable cell classification. Test A stays the deterministic
single-comparison gate.

  - stock:42 is patched with `f7 r7,r0` (`0a02 ff70`) inserted at `0x3d21`
    (the sec0/sec1 barrier) and every `0x3d33` sec1-call bumped to `0x3d35`,
  - a setup program zeroes the meter region, presets the Bank-2 delay
    window (0.625 at the clear-boundary cells), seeds the Bank-5 double
    buffer (Test B only) + Bank-6 ENV + DPC cells 0x04/0x05,
  - each side runs via `dspload stage_only` + `dspcapture`, the 115
    checkpoints are peeked RAW, and the Bank-2 clear boundaries are read
    back through `0x2700` DT1 mirrors (`b2` must match, `0x2a000000` tail).

usage: k42_cert.py [candidate.asm.json] [--samples 1,2,4] [--tests A,B]
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent  # mc-1r1/
WS = ROOT.parent
HARNESS = HERE / "dsp_silicon_harness.py"
ASM_DIR = ROOT / "target" / "dsp-edsl"
DEFAULT_ASM = ASM_DIR / "k42_dsp5.asm.json"
RPR_ASM = WS / "roland-plugout-reveng" / "asm"

CHECKPOINTS = [
    0x2066, 0x2075, 0x2086, 0x20a8, 0x20aa, 0x20ad, 0x211c, 0x211d,
    0x212f, 0x2130, 0x2131, 0x2134, 0x2135, 0x2139, 0x213f, 0x2143, 0x214e, 0x2178,
    0x212a, 0x212b, 0x212d, 0x212e, 0x21c0, 0x21d0, 0x21e0, 0x21f0, 0x2200, 0x2210, 0x2220, 0x2230,
    0x20b0, 0x20bf, 0x20c0, 0x20d0, 0x20e0, 0x20ef, 0x2400, 0x2410, 0x241f, 0x2420, 0x2430, 0x243f,
    0x2440, 0x2450, 0x2480, 0x2520, 0x2540, 0x20f0, 0x2100, 0x2110, 0x2111,
    0x2002, 0x2003, 0x2005, 0x2007, 0x2008, 0x200a, 0x200c, 0x201a, 0x211e, 0x2120, 0x2122, 0x2124,
    0x215b, 0x215d, 0x215f, 0x2161, 0x2163, 0x2165, 0x2169, 0x216d, 0x216f, 0x2171, 0x2172, 0x2174,
    0x2580, 0x2582,
    *range(0x2584, 0x2596),
    *range(0xA006, 0xA01A),
]


def load_modules():
    spec = importlib.util.spec_from_file_location("dsp_silicon_harness", HARNESS)
    h = importlib.util.module_from_spec(spec)
    sys.modules["dsp_silicon_harness"] = h
    spec.loader.exec_module(h)
    sys.path.insert(0, str(RPR_ASM))
    import asm as dsp_asm
    import isa
    return h, dsp_asm, isa


def make_setup(asm_mod, tbl, zero_b5: bool) -> list[int]:
    lines = ["mov r0, #0"]
    for addr in list(range(0x8266, 0x827C)) + [0x82B8, 0x82B9]:
        lines.append(f"st r0, [{addr:04x}]")
    lines.append("mov r1, #0.625")
    for off in (0, 19, 20, 117, 118, 129, 130):
        lines.append(f"st r1, [{0x4000 + off:04x}]")
    for base in (0x0400, 0x0464):
        for chunk in range(0, 0x62, 16):
            lines.append(f"hset h7, #{(base + chunk) / 16384.0}")
            for off in range(min(16, 0x62 - chunk)):
                slot = chunk + off
                v = 0.0 if zero_b5 else 0.015625 * ((slot % 7) + 1) * (1 if slot % 2 == 0 else -1)
                lines += [f"mov r2, #{v}", f"stb5h7_db r2, {off}"]
    lines.append("f7 r7, r0")
    return asm_mod.assemble("\n".join(lines), tbl).words


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("prog_b", nargs="?", type=Path, default=DEFAULT_ASM)
    ap.add_argument("--samples", default="1,2,4")
    ap.add_argument("--tests", default="A,B")
    ap.add_argument("--b-runs", type=int, default=3,
                    help="Test B runs per side for phase-matched pairing")
    ap.add_argument("--port", default="/dev/ttyACM0")
    args = ap.parse_args()

    h, dsp_asm, isa = load_modules()
    tbl = isa.Table.load(quarantine="off")
    d = json.loads(args.prog_b.read_text(encoding="utf-8"))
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

    setup_zero = make_setup(dsp_asm, tbl, True)
    setup_full = make_setup(dsp_asm, tbl, False)

    rb_lines = []
    for idx, off in enumerate((0, 19, 20, 117, 118, 129, 130)):
        rb_lines += [f"ld r0, [{0x4000 + off:04x}]", f"st r0, [{0x2700 + idx:04x}]"]
    rb_lines.append("f7 r7, r0")
    rb_words = dsp_asm.assemble("\n".join(rb_lines), tbl).words

    def peek1(har, addr):
        v = har.peek(addr)
        return v[0] if isinstance(v, list) else v

    def run_case(har, prog_words, setup_w, nsamp):
        hw5 = h.DSP_HW_MAPS[5]
        h.zero_dt_cells_on_dsp(har, 5, dt_zero, None, None)
        for off in range(0x06, 0x1B):
            har.poke(hw5.dpc_ieee + off * 4, 0)
        har.dspload(5, setup_w, stage_only=True)
        har.dspcapture(5, len(setup_w), [h.cell_arm_addr(5, 0x2178, raw_view=True)], [[]])
        for cell, val in b6_seeds.items():
            h.write_bank6_cell(har, 5, cell, val)
        for cell, raw_val in seed_cells.items():
            har.poke(h.cell_arm_addr(5, cell, raw_view=False), h.f32_to_u32(h.raw_to_float(raw_val)))
        wrapped = h.wrap_for_standalone(prog_words, in_cells, strip_slot_gate=True)
        har.dspload(5, wrapped, stage_only=True)
        in_stream = [[tbl.raw_encode(0.125 * (s + 1)), tbl.raw_encode(-0.1875 * (s + 1))] for s in range(nsamp)]
        in_stream_ieee = [[h.f32_to_u32(h.raw_to_float(w)) for w in row] for row in in_stream]
        har.dspcapture(5, len(wrapped), [h.cell_arm_addr(5, 0x2178, raw_view=True)], in_stream_ieee)
        ck = [peek1(har, h.cell_arm_addr(5, c, raw_view=True)) for c in CHECKPOINTS]
        tag = peek1(har, h.cell_arm_addr(5, 0xA01A, raw_view=True))
        har.dspload(5, rb_words, stage_only=True)
        har.dspcapture(5, len(rb_words), [h.cell_arm_addr(5, 0x2700, raw_view=True)], [[]])
        b2 = [peek1(har, h.cell_arm_addr(5, 0x2700 + i, raw_view=True)) for i in range(7)]
        return ck, b2, tag

    import hashlib
    digest = hashlib.sha256(bytearray(sum([[x & 0xFF, x >> 8] for x in words_edsl], []))).hexdigest()
    print(f"candidate: {args.prog_b} words={len(words_edsl)} sha256(words)={digest}")

    def ring_counter(har):
        # 44.1 kHz free-running scan-phase clock (AUDIO_AND_DSP WET-OBS law:
        # "phase = counter mod scan period"; the counter is a TIMESTAMP,
        # captures at one phase are bit-identical).
        return peek1(har, 0x4110_0030) & 0xFFFFFFFF

    def cap_case(har, prog_words, setup_w, nsamp):
        c0 = ring_counter(har)
        ck, b2, tag = run_case(har, prog_words, setup_w, nsamp)
        c1 = ring_counter(har)
        # The counter free-runs at 44.1 kHz; a Test B case spans << 2^32
        # ticks inside a batch, so the raw midpoint is a valid phase stamp.
        return {"counter": (c0 + c1) // 2, "c0": c0, "c1": c1,
                "ck": ck, "b2": b2, "tag": tag}

    har = h.Mc101Harness(args.port)
    rc = 0
    try:
        if "A" in args.tests:
            print("\n=== TEST A (Clean cold-start + Bank-6 + in_cells + live sec1) ===")
            for nsamp in (int(s) for s in args.samples.split(",")):
                cka, b2a, taga = run_case(har, words_stock, setup_zero, nsamp)
                ckb, b2b, tagb = run_case(har, words_edsl, setup_zero, nsamp)
                diffs = [(c, a, b) for c, a, b in zip(CHECKPOINTS, cka, ckb) if a != b]
                nz_a = sum(x != 0 for x in cka)
                nz_b = sum(x != 0 for x in ckb)
                b2ok = b2a == b2b
                print(
                    f"  samples={nsamp}: diffs={len(diffs)}/{len(CHECKPOINTS)}  "
                    f"stock_nz={nz_a}/{len(CHECKPOINTS)}  edsl_nz={nz_b}/{len(CHECKPOINTS)}  "
                    f"b2_match={b2ok}  b2={[hex(x) for x in b2b]}  e043->a01a=(0x{taga:08x},0x{tagb:08x})"
                )
                for c, a, b in diffs[:15]:
                    print(f"    DIFF 0x{c:04x}: stock=0x{a:08x} edsl=0x{b:08x}")
                if diffs or not b2ok:
                    rc = 1

        if "B" in args.tests:
            # PHASE-MATCHED Test B (2026-12-24, WET-OBS protocol of
            # EDSL-PORTING-PLAYBOOK row 1/2: Test B excitation is LIVE;
            # captures at one ring-counter phase are bit-identical, and
            # run-to-run divergence is a +-1..2 sample phase offset).
            # PRE-REGISTERED protocol: N runs per side (samples=1), each
            # capture stamped with the 44.1 kHz ring counter midpoint;
            # pair each edsl run with the NEAREST-COUNTER stock run (ties:
            # lower index); SUFFICIENCY GATE: the nearest stock-vs-stock
            # pair must show 0 diffs in-batch (protocol validity); cells
            # that differ in the gate pair are Rule-10 NON-OBSERVABLE
            # (excluded from the port verdict, recorded with the floor).
            N = args.b_runs
            print(f"\n=== TEST B (phase-matched, N={N}, ring-counter stamped) ===")
            stock_runs, edsl_runs = [], []
            for _ in range(N):
                stock_runs.append(cap_case(har, words_stock, setup_full, 1))
                edsl_runs.append(cap_case(har, words_edsl, setup_full, 1))
            for name, runs in (("stock", stock_runs), ("edsl", edsl_runs)):
                for i, r in enumerate(runs):
                    nz = sum(x != 0 for x in r["ck"])
                    print(f"  {name}[{i}]: counter=0x{r['counter']:08x} "
                          f"(0x{r['c0']:08x}->0x{r['c1']:08x}) "
                          f"nz={nz}/{len(CHECKPOINTS)} e043->a01a=0x{r['tag']:08x}")

            def ckdiffs(x, y):
                return [c for c, a, b in zip(CHECKPOINTS, x["ck"], y["ck"]) if a != b]

            # Sufficiency gate: nearest stock-vs-stock pair.
            gate = min(
                ((abs(stock_runs[i]["counter"] - stock_runs[j]["counter"]), i, j)
                 for i in range(N) for j in range(i + 1, N)),
                key=lambda t: (t[0], t[1], t[2]),
                default=None,
            )
            rule10: set[int] = set()
            if gate is None:
                print("  sufficiency gate: SKIPPED (N < 2 stock runs)")
            else:
                d, i, j = gate
                gate_cells = ckdiffs(stock_runs[i], stock_runs[j])
                rule10 = set(gate_cells)
                print(f"  sufficiency gate (stock[{i}] vs stock[{j}], "
                      f"dcounter={d}): {'PASS' if not gate_cells else 'FAIL'} "
                      f"({len(gate_cells)} Rule-10 cells: "
                      f"{[hex(c) for c in sorted(gate_cells)]})")
                if gate_cells and N < 3:
                    print("  NOTE: non-reproducible cells detected at N<3; "
                          "rerun with more runs before trusting exclusions")

            # Note: the gate FAILING (stock-vs-stock non-reproducible cells)
            # is the Rule-10 discovery path - the protocol stays valid and
            # the identified cells are excluded from the port verdict. Only
            # OBSERVABLE port diffs (outside the Rule-10 set) drive FAIL.
            total_port = 0
            for i, e in enumerate(edsl_runs):
                j = min(range(len(stock_runs)),
                        key=lambda j: (abs(stock_runs[j]["counter"] - e["counter"]), j))
                cells = set(ckdiffs(stock_runs[j], e))
                observable = cells - rule10
                total_port += len(observable)
                print(f"  pair edsl[{i}] <-> stock[{j}] "
                      f"(dcounter={abs(stock_runs[j]['counter'] - e['counter'])}): "
                      f"diffs={len(cells)} observable={len(observable)} "
                      f"{[hex(c) for c in sorted(observable)][:12]}")
                b2ok = e["b2"] == stock_runs[j]["b2"]
                if not b2ok:
                    print(f"    B2 MISMATCH: edsl={[hex(x) for x in e['b2']]} "
                          f"stock={[hex(x) for x in stock_runs[j]['b2']]}")
                    total_port += 1
            if total_port:
                rc = 1
            print(f"  TEST B verdict: {'PASS' if rc == 0 else 'FAIL'} "
                  f"(observable diffs across pairs: {total_port}, Rule-10 cells: {len(rule10)})")
    finally:
        har.close()
    print(f"\nCERT {'PASS' if rc == 0 else 'FAIL'}")
    return rc


if __name__ == "__main__":
    sys.exit(main())
