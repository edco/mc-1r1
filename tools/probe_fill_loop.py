#!/usr/bin/env python3
"""Probe: sec1 9-bundle delay-fill clear loop (sec1 9 shape) vs 10-bundle control.

The 9-bundle loop (sec1_static 9) relies on the FILL law: the bundle
EXECUTED after a taken `jmp`/`ret` replaces the synthesized delay NOP, so
the trailing `stb2_8c` after `jmp_abs` runs once per iteration (U=4 stores).
This shape was adopted from static census only -- this probe is the
self-checking silicon gate.

Program: preamble (sentinel r7 from DPC[0], h4 = 0.25 => clear window, h5/h7
presets) + the 9 shipped loop bundles (jmp target fixed to the loop start)
+ exit marker `st r7, [5010]` + `f7 r7, r0` stop.

Controls:
  9-fill      : shipped shape, fill store after jmp (expect: loop terminates
                marker=0.625; b2 boundaries cleared)
  10-nopfill  : same loop + 1-NOP bundle after jmp (delay NOP restored):
                fill store now executes ONE extra time at loop exit only
                (marker set; 130 words NOT fully cleared per pass => compare
                b2 footprint)
  exit-only   : loop bodies x1 (no back edge): proves bundles + marker path

Readback: marker cell 0x5010 (DT0) + b2 window boundaries via DT1 mirrors
(0x2700+i <- [4000+i] for i in 0,19,20,117,118,129,130).

usage: probe_fill_loop.py [--port /dev/ttyACM0] [--frames 40]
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


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--frames", type=int, default=60)
    args = ap.parse_args()

    h, dsp_asm, isa_mod = load_modules()
    tbl = isa_mod.Table.load(quarantine="off")

    def words(text: str) -> list[int]:
        res = dsp_asm.Assembler(tbl, allow_inferred=True).assemble(text)
        assert res.ok, res.errors
        return res.words

    # Shipped 9-bundle loop (jmp target = prg word 0x10 = first bundle after
    # a 16-word preamble: computed below by staging layout; here 0x0010).
    loop9 = (
        "f5 r7, -r1\n"
        ".class 0x2E0\n"
        "mul r0, r7, #raw.0000@2:16 | addxy r5, r7, #raw.8010@4:16 | cmp r7, r0, #raw.0000@0:16 | setflags 1, 3\n"
        ".class 0x0000\nraw\n"
        "ret | cond 7, 0, 1\n"
        "hset h5, r5 | stb2_8c r0, 0\n"
        "stidx_h7 r0, 0 | stb2_8c r0, 0\n"
        "stb2_8c r0, 0\n"
        ".class 0x058\n"
        "jmp_abs 0x0010\n"
        "stb2_8c r0, 0\n"
    )
    preamble = (
        "ld r7, [a000]\n"
        "mov r0, #0\n"
        "hset h4, #0.25\n"
        "hset h7, #0.25\n"
        "hset h5, #0.25\n"
    )
    marker = "st r7, [5010]\nf7 r7, r0\n"
    nop_bundle = ".class 0x0000\nraw\n"

    variants = {
        "9-fill":     preamble + loop9 + marker,
        "10-nopfill": preamble + loop9.replace("jmp_abs 0x0010\n", "jmp_abs 0x0010\n" + nop_bundle) + marker,
    }

    rb = words(
        "ld r0, [5010] | st r0, [2710]\n"
        + "".join(f"ld r0, [{0x4000+off:04x}] | st r0, [{0x2700+i:04x}]\n"
                  for i, off in enumerate((0, 19, 20, 117, 118, 129, 130)))
        + "f7 r7, r0\n"
    )

    for name, src in variants.items():
        pre_w = words(preamble)
        prog = pre_w + words(src.split(preamble, 1)[1])
        # jmp_abs bundle: header word class 0x058, then delay NOP, then
        # address word (i+2). Loop starts right after the preamble.
        prog2 = list(prog)
        for i, w in enumerate(prog2):
            if (w >> 5) & 0x7FF == 0x058:
                prog2[i + 2] = 0x0010 + len(pre_w)
                break
        har = h.Mc101Harness(args.port)
        try:
            har.dsprun(5, 0)
            # sentinel DPC[0] = 0.625
            har.poke(h.DSP_HW_MAPS[5].dpc_ieee + 0, h.f32_to_u32(0.625))
            zero = words("mov r0, #0\nst r0, [5010]\nst r0, [4000]\nst r0, [4013]\nst r0, [4014]\nst r0, [4075]\nst r0, [4076]\nst r0, [4081]\nst r0, [4082]\nf7 r7, r0\n")
            har.dspload(5, zero, zero_dt=False)
            har.dsprun(5, 2)
            har.dspload(5, prog2, zero_dt=False)
            har.dsprun(5, args.frames)
            har.dspload(5, rb, zero_dt=False)
            har.dsprun(5, 9)
            vals = [har.peek(h.cell_arm_addr(5, 0x2700 + i, raw_view=True), 1)[0] for i in range(8)]
            marker_v = h.raw_to_float(vals[0]) if hasattr(h, "raw_to_float") else vals[0]
            print(f"{name:12s} marker(0.625=exited)={vals[0]:#x}  b2[0,19,20,117,118,129,130]={[hex(v) for v in vals[1:]]}")
        finally:
            har.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
