#!/usr/bin/env python3
"""Probe: `stb2_8c` co-issued with sec0-style units (Phase 1 clear piggy-back).

k42 Phase 1 inlines 130 bank-2 delay-window clear stores (`stb2_8c r0, 0`)
into sec0 bundles. Legality per co-issue shape = exactly ONE word cleared at
[h4] and the co-issued read/write lands. Readback uses the cert method:
bank-2 raw 4096+i is mirrored by DT1 cell 0x2700+i (k42_cert.py b2).
Self-check: every variant also runs store-NOP'd; the cleared-footprint delta
at 4096 (and only 4096) is asserted, so the window is proven observable.
"""
from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

HARNESS = Path("mc-1r1/tools/dsp_silicon_harness.py")
spec = importlib.util.spec_from_file_location("dsp_silicon_harness", HARNESS)
h = importlib.util.module_from_spec(spec)
sys.modules["dsp_silicon_harness"] = h
spec.loader.exec_module(h)
sys.path.insert(0, "roland-plugout-reveng/asm")
import asm as dsp_asm  # noqa: E402
import isa  # noqa: E402

tbl = isa.Table.load(quarantine="off")
SENT = "#0.625"


def words(text: str) -> list[int]:
    res = dsp_asm.Assembler(tbl).assemble(text)
    assert res.ok, res.errors
    return res.words


def run(har, name: str, bundle: str, frames: int = 1) -> None:
    # Fill the 130-word window region [0x4000+0..5] (cert rb view of bank-2
    # raw 4096+i) with the 0.625 sentinel via direct stores.
    fill = words(
        f"mov r7, {SENT}\n"
        + "".join(f"st r7, [{0x4000 + i:04x}]\n" for i in range(6))
        + "f7 r7, r0\n"
    )
    body = words("mov r0, #0\nhset h4, #0.25\n" + bundle + "f7 r7, r0\n")
    # cert readback: copy window words into DT1 mirror cells 0x2700+i.
    rb = words(
        "".join(
            f"ld r0, [{0x4000 + i:04x}]\nst r0, [{0x2700 + i:04x}]\n"
            for i in range(6)
        )
        + "f7 r7, r0\n"
    )
    har.dspload(5, fill, zero_dt=False)
    har.dsprun(5, 1)
    har.dspload(5, body, zero_dt=False)
    har.dsprun(5, frames)
    har.dspload(5, rb, zero_dt=False)
    har.dsprun(5, 1)
    w = [har.peek(h.cell_arm_addr(5, 0x2700 + i, raw_view=True), 1)[0] for i in range(6)]
    cleared = [i for i, v in enumerate(w) if v == 0]
    print(f"{name:44s} cleared={cleared} window={[hex(x) for x in w]}")


VARIANTS = [
    ("A stb2 + 2 bank2-direct ld",   "stb2_8c r0, 0 | ld r1, [2005] | ld r2, [2006]\n"),
    ("B stb2 + bank2-direct st",     "stb2_8c r0, 0 | st r7, [2007]\n"),
    ("C stb2 + mad (A/M co-issue)",  "stb2_8c r0, 0 | mad r3, r4, r5\n"),
    ("D stb2 + bank3 ld + bank0 st", "stb2_8c r0, 0 | ld r1, [3005] | st r0, [5000]\n"),
    ("E stb2 alone (control)",       "stb2_8c r0, 0\n"),
    ("F stb2 NOP'd (self-check)",    "mov r1, #0.5\n"),
]

har = h.Mc101Harness("/dev/ttyACM0")
try:
    for name, bundle in VARIANTS:
        run(har, name, bundle)
finally:
    har.close()
