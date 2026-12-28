#!/usr/bin/env python3
"""f6 arch probes, completion round: h0..h3 base sweep + fresh-slot
POP/PEEK histories on register slots never touched in-session (r4, r5, r6).
mov-only inputs; bank5 staging at 0xA010+; raw hex + decoded floats."""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_f6_arch5 import run, stage_out, alloc, hset_imm  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402


def hvar(h, chan, reg):
    c = alloc(1)
    lines = [
        "mov r7, #16@0:16",
        "hset h7, " + hset_imm(16) + "@0:16",
        f"hset {reg}, " + hset_imm(16) + "@0:16",
        "mov r1, #1@0:16",
        "f6 r1, r0",                       # SAVE 1.0 (slot r1)
        f"hset {reg}, " + hset_imm(32) + "@0:16",
        "mov r1, #2@0:16",                 # clobber 2.0
        "f6 r1, r1",                       # POP
        "st r1, [a010]@0",
        "ld r2, [a010]@0",
        f"st r2, [{c[0]:04x}]@0",
    ]
    run(h, chan, lines, c, f"P1d vary {reg} (r7=h7=16)")


def pp(h, chan, reg, yword, tag, cells_out):
    """SAVE A=1.0; clobber B=2.0; op -> read1; clobber C=3.0; op -> read2."""
    c = alloc(2)
    lines = [
        "mov r7, #16@0:16",
        f"mov {reg}, #1@0:16",
        f"f6 {reg}, r0",
        f"mov {reg}, #2@0:16",
        f"f6 {reg}, {yword}",
        f"st {reg}, [a010]@0",
        f"mov {reg}, #3@0:16",
        f"f6 {reg}, {yword}",
        f"st {reg}, [a011]@0",
    ]
    stage_out(lines, [0xA010, 0xA011], c)
    run(h, chan, lines, c, f"{tag} [read1, read2] (fresh {cells_out})")


def untouched(h, chan, reg):
    c = alloc(1)
    lines = [
        "mov r7, #16@0:16",
        f"mov {reg}, #2@0:16",
        f"f6 {reg}, r1",                   # POP never-SAVEd slot
        f"st {reg}, [a012]@0",
        "ld r2, [a012]@0",
        f"st r2, [{c[0]:04x}]@0",
    ]
    run(h, chan, lines, c, f"P2d untouched-slot POP r{reg} "
                           "[0.0=writes0 / 2.0=no-write]")


def main():
    h = dsh.Mc101Harness("/dev/ttyACM0")
    try:
        for reg in ("h0", "h1", "h2", "h3"):
            hvar(h, 4, reg)
        untouched(h, 4, "r6")              # slot r6 untouched
        pp(h, 4, "r4", "r1", "P2a' POP,POP", "slot r4")
        pp(h, 4, "r5", "r2", "P2b' PEEK,PEEK", "slot r5")
    finally:
        h.close()


if __name__ == "__main__":
    main()
