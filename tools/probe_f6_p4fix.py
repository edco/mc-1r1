#!/usr/bin/env python3
"""P4 final: POP next-bundle (0-gap) visibility, hand-built word stream
using only measured encodings (seg42 group forms):
  bundle N   : 0a02 9f61          f6 r1, r1   (POP r1)
  bundle N+1 : 6507               addxy r0, r0, r1   (ALU read of r1, 0 gap)
               0c02 9fe2 a010     st r1, [a010]@1    (store of r1, 0 gap)
  bundle N+2 : 0c02 8fe0 a011     st r0, [a011]      (ALU result)
a010 = st r1@N+1: 0x30000000 (=1.0) -> POP result visible in the very next
bundle; 0x42000000 (=2.0) -> needs a delay slot. a011 = r0 + r1 at N+1.
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_f6_arch5 import alloc  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402

PROG = [
    0x0903, 0x7050, 0x6780,      # mov r7, #120 (decorative; P1: not the base)
    0x0903, 0x1050, 0x3000,      # mov r1, #1
    0x0a02, 0x9f60,              # f6 r1, r0  (SAVE 1.0 -> slot r1)
    0x0903, 0x1050, 0x4200,      # mov r1, #2 (clobber)
    0x0903, 0x0050, 0x0000,      # mov r0, #0
    0x0a02, 0x9f61,              # N:   f6 r1, r1 (POP)
    0x6507,                      # N+1: addxy r0, r0, r1 (0-gap ALU read)
    0x0c02, 0x9fe2, 0xa010,      # N+1: st r1, [a010]@1 (0-gap store)
    0x0c02, 0x8fe0, 0xa011,      # N+2: st r0, [a011] (add result)
    0x1e05, 0x2fe0, 0x3fe2, 0xa010, 0xa011,   # ld r2, [a010] | ld r3, [a011]
]

CELL = 0x0060  # capture cells: [0x60, 0x61]


def main():
    h = dsh.Mc101Harness("/dev/ttyACM0")
    try:
        prog = PROG + [0x1e05, 0xafe0, 0xbfe2, CELL, CELL + 1, 0x0001, 0x0001]
        print("words:", " ".join(f"{w:04x}" for w in prog))
        h.dspload(4, prog, stage_only=True)
        out = [dsh.DSP_HW_MAPS[4].dt0_raw + c * 4 for c in (CELL, CELL + 1)]
        row = [dsh.f32_to_u32(v) for v in
               [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]]
        cap = h.dspcapture(4, len(prog), out, [row, row])[-1]
        print("raw: 0x%08X 0x%08X  float: [%s, %s]" % (
            cap[0] & 0xFFFFFFFF, cap[1] & 0xFFFFFFFF,
            dsh.raw_to_float(cap[0]), dsh.raw_to_float(cap[1])))
    finally:
        h.close()


if __name__ == "__main__":
    main()
