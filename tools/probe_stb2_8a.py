#!/usr/bin/env python3
"""Probe: `stb2_8a` (bank 2[h6 + Y] <- rR, NO post-inc) addressing + co-issue law.

k42 inline delay clear wants NON-CHAINED stores: 130 independent `stb2_8a`
stores (offsets 0..15 per h6 base) replace the serialized `stb2_8c` post-inc
chain, letting cpsat absorb them into sec0's slack T-slot bundles.

Method (fully self-contained per variant, no cross-run state): ONE program
  fill: 16 cells 0x4000..0x400f (IDM words 4096..4111) := 0.625
  restore: same cells := 0.625 (kills any prior-run residue)
  body: hset h6, #0.25; <candidate bundles>
  stop: f7
Readback program copies cells -> DT1 mirror 0x2700+i. Detection: cell != 0.625.
`stb2_8a r0` stores r0 (#0 set in body); a cell reading 0 proves the store
executed at address h6+Y.

Round-1 findings encoded in the variants (2026-12-23): pair 8a|8a cleared
BOTH cells (no alias, unlike 8c duals which alias to 1 word); triple
cleared ONE; solo/pair Y offsets exact. The `control` variant here must show
cleared=[]: self-check of fill-restore-observe.

usage: probe_stb2_8a.py [--port /dev/ttyACM0]
"""
from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
HARNESS = HERE / "dsp_silicon_harness.py"
spec = importlib.util.spec_from_file_location("dsp_silicon_harness", HARNESS)
h = importlib.util.module_from_spec(spec)
sys.modules["dsp_silicon_harness"] = h
spec.loader.exec_module(h)
sys.path.insert(0, str(HERE.parent.parent / "roland-plugout-reveng" / "asm"))
import asm as dsp_asm  # noqa: E402
import isa  # noqa: E402

tbl = isa.Table.load(quarantine="off")
NCELL = 16


def words(text: str) -> list[int]:
    res = dsp_asm.Assembler(tbl, allow_inferred=True).assemble(text)
    assert res.ok, res.errors
    return res.words


def run(har, name: str, body: str) -> None:
    fillrestore = "".join(
        f"st r7, [{0x4000 + i:04x}]\n" for i in range(NCELL)
    ) * 2
    prog = words(f"mov r7, #0.625\n{fillrestore}mov r0, #0\nhset h6, #0.25\n{body}f7 r7, r0\n")
    rb = words(
        "".join(
            f"ld r0, [{0x4000 + i:04x}]\nst r0, [{0x2700 + i:04x}]\n"
            for i in range(NCELL)
        )
        + "f7 r7, r0\n"
    )
    har.dspload(5, prog, zero_dt=False)
    har.dsprun(5, 1)
    har.dspload(5, rb, zero_dt=False)
    har.dsprun(5, 1)
    w = [har.peek(h.cell_arm_addr(5, 0x2700 + i, raw_view=True), 1)[0] for i in range(NCELL)]
    sentinel = tbl.raw_encode(0.625)
    cleared = [i for i, v in enumerate(w) if v == 0]
    other = [i for i, v in enumerate(w) if v not in (0, sentinel)]
    ok = not other
    print(f"{name:30s} cleared={cleared} clean={ok}" + (f" odd={[(i, hex(w[i])) for i in other]}" if other else ""))


VARIANTS = [
    ("control (no stores)",     ""),
    ("solo Y=3",                "stb2_8a r0, 3\n"),
    ("solo Y=15",               "stb2_8a r0, 15\n"),
    ("Y=5 | ld bank2dir",       "stb2_8a r0, 5 | ld r1, [2005]\n"),
    ("Y=6 | st bank2dir",       "stb2_8a r0, 6 | st r7, [2007]\n"),
    ("Y=7 | mad",               "stb2_8a r0, 7 | mad r3, r4, r5\n"),
    ("pair 8a 8 | 8a 9",        "stb2_8a r0, 8 | stb2_8a r0, 9\n"),
    ("triple 10 | 11 | 12",     "stb2_8a r0, 10 | stb2_8a r0, 11 | stb2_8a r0, 12\n"),
    ("mix 8a 13 | 8c 4 (h4 set)", "hset h4, #0.25\nstb2_8a r0, 13 | stb2_8c r0, 4\n"),
]

har = h.Mc101Harness("/dev/ttyACM0")
try:
    for name, body in VARIANTS:
        try:
            run(har, name, body)
        except AssertionError as e:
            print(f"{name:30s} ASSEMBLER REJECTED: {str(e)[:80]}")
finally:
    har.close()
