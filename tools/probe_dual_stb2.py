#!/usr/bin/env python3
"""DSP5 micro-probe: dual `stb2_8c` stores in one bundle (Tier 2b-B law).

k42 emits `1e03 a8c0 a8c0` (slot-A op words); stock:42 sec1 runs
`7605 1030 0e21 f8c0 f8c0` (slot-F op words + 2 conds). Cert b2 readback
showed k42's form writes only base+0 per bundle (aliasing/drop).

Probe: per frame the program zeroes nothing; it runs the variant's store
bundle ONCE per frame with `h4` starting at 0.25 (=cell 4096) on frame 1,
so after N frames h4 = 4096 + (increments per frame)*N and the written
footprint reveals the per-bundle increment/alias behavior.

Readback: B2[4096..4099] via `ld r0,[5000+i] ; st r0,[2700+i]` mirrors.

usage: probe_dual_stb2.py [--frames 2]
"""
from __future__ import annotations

import argparse
import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
HARNESS = HERE / "dsp_silicon_harness.py"


def load_modules():
    spec = importlib.util.spec_from_file_location("dsp_silicon_harness", HARNESS)
    h = importlib.util.module_from_spec(spec)
    sys.modules["dsp_silicon_harness"] = h
    spec.loader.exec_module(h)
    sys.path.insert(0, str(ROOT.parent / "roland-plugout-reveng" / "asm"))
    import asm as dsp_asm
    import isa
    return h, dsp_asm, isa


def asm_words(asm_mod, tbl, text: str) -> list[int]:
    res = asm_mod.Assembler(tbl).assemble(text)
    if not res.ok:
        raise SystemExit(f"asm failed: {res.errors}")
    return res.words


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--frames", type=int, default=2)
    ap.add_argument("--port", default="/dev/ttyACM0")
    args = ap.parse_args()

    h, dsp_asm, isa = load_modules()
    tbl = isa.Table.load(quarantine="off")

    def probe(variant: str, store_words: list[int]) -> None:
        setup = asm_words(dsp_asm, tbl, "mov r7, #0.625\nhset h4, #0.25\n")
        header = (0xF0 << 5) | (1 + len(store_words))  # ROM class 0xf0 (TTRR), TT prefix
        prog = setup + [header] + store_words + [0x0A02, 0xFF70]
        # hset+mov preamble: assemble returns bundles; splicing raw words after
        # the preamble keeps one bundle per frame for the store pair.
        har = h.Mc101Harness(args.port)
        try:
            zero = asm_words(dsp_asm, tbl,
                "mov r0, #0\nst r0, [5000]\nst r0, [5001]\nst r0, [5002]\nst r0, [5003]\nf7 r7, r0")
            har.dspload(5, zero, zero_dt=False)
            har.dsprun(5, 2)
            har.dspload(5, prog, zero_dt=False)
            har.dsprun(5, args.frames)
            rb = asm_words(dsp_asm, tbl,
                "ld r0, [5000] | st r0, [2700]\n"
                "ld r1, [5001] | st r1, [2701]\n"
                "ld r2, [5002] | st r2, [2702]\n"
                "ld r3, [5003] | st r3, [2703]\n"
                "f7 r7, r0")
            har.dspload(5, rb, zero_dt=False)
            har.dsprun(5, 4)
            vals = [har.peek(h.cell_arm_addr(5, 0x2700 + i, raw_view=True), 1)[0] for i in range(4)]
            print(f"{variant:28s} B2[4096..4099] = {[hex(v) for v in vals]}")
        finally:
            har.close()

    # A: k42 emitted form (slot A op words)
    probe("A k42 1e03 a8c0 a8c0", [0xA8C0, 0xA8C0])
    # B: slot-F op words, same header
    probe("B 1e03 f8c0 f8c0", [0xF8C0, 0xF8C0])
    # D: ROM class 0xf0 (TTRR) dual-T: 4 stores, header 0xf0<<5|5
    probe("D 1e03x f8c0 x4", [0xF8C0, 0xF8C0, 0xF8C0, 0xF8C0])
    # E: stock sec1 loop body form (conds gate store slots; flags from hset h5,r4)
    setup2 = asm_words(dsp_asm, tbl,
        "mov r4, #0.015625\nhset h5, r4\nhset h4, #0.25\nmov r7, #0.625\n")
    har = h.Mc101Harness(args.port)
    try:
        zero = asm_words(dsp_asm, tbl,
            "mov r0, #0\nst r0, [5000]\nst r0, [5001]\nst r0, [5002]\nst r0, [5003]\nf7 r7, r0")
        har.dspload(5, zero, zero_dt=False)
        har.dsprun(5, 2)
        body = asm_words(dsp_asm, tbl,
            "cond 0,15,8 | cond !11,1,0 | hset h5, r4\n"
            "cond 8,3,0 | cond 7,2,1 | stb2_8c r7, 0 | stb2_8c r7, 0\n"
            "cond !8,15,13 | stb2_8c r7, 0\n"
            "stb2_8c r7, 0\nf7 r7, r0")
        prog = setup2 + body
        har.dspload(5, prog, zero_dt=False)
        har.dsprun(5, args.frames)
        rb = asm_words(dsp_asm, tbl,
            "ld r0, [5000] | st r0, [2700]\n"
            "ld r1, [5001] | st r1, [2701]\n"
            "ld r2, [5002] | st r2, [2702]\n"
            "ld r3, [5003] | st r3, [2703]\n"
            "f7 r7, r0")
        har.dspload(5, rb, zero_dt=False)
        har.dsprun(5, 4)
        vals = [har.peek(h.cell_arm_addr(5, 0x2700 + i, raw_view=True), 1)[0] for i in range(4)]
        print(f"{'E stock-loop form':28s} B2[4096..4099] = {[hex(v) for v in vals]}")
    finally:
        har.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
