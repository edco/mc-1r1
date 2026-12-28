#!/usr/bin/env python3
"""f6 slot-map completion: SAVE->POP pairs on registers r2,r3,r6,r7
(fresh/clean slot history) to locate the working register index range.
mov-only inputs, bank5 staging 0xA010+, raw hex + decoded floats."""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_f6_arch5 import run, stage_out, alloc  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402


def save_pop(h, chan, reg):
    c = alloc(2)
    lines = [
        "mov r7, #16@0:16",
        f"mov {reg}, #1@0:16",
        f"f6 {reg}, r0",                    # SAVE 1.0
        f"mov {reg}, #2@0:16",              # clobber 2.0
        f"f6 {reg}, r1",                    # POP -> read1
        f"st {reg}, [a010]@0",
        f"mov {reg}, #3@0:16",
        f"f6 {reg}, r1",                    # POP again -> read2
        f"st {reg}, [a011]@0",
    ]
    stage_out(lines, [0xA010, 0xA011], c)
    run(h, chan, lines, c, f"SAVE/POP/POP r{reg} [read1, read2]")


def main():
    h = dsh.Mc101Harness("/dev/ttyACM0")
    try:
        for reg in ("r2", "r3", "r6", "r7"):
            save_pop(h, 4, reg)
    finally:
        h.close()


if __name__ == "__main__":
    main()
