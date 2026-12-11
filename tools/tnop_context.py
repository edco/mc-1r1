#!/usr/bin/env python3
"""Distributional context of the inert-claim words (2026-12-12 audit).

Question: are the 17 corpus-used `tnop` modes filler-like (a register they
name is never touched by the words beside them; they sit at boundaries)
or content-like (the named register participates in the adjacent words'
dataflow; they sit mid-chain)? A filler reading of a mode dies if its
register shows adjacency correlation significantly above chance.

Method: for every listed line containing tnop (full-transcription grammar),
take each tnop unit, the units immediately before/after on the SAME line,
and the register set each names (r<N> tokens in the printed text, plus
the line's slot-array addresses). Compare the tnop word's R-register
register-adjacency rate against the rate for a control register (the same
count sampled from the line's other registers). Per mode: adjacency-
correlation rate; chance ~ 1/8 per register.
"""
import collections
import json
import re
import sys
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)
import isa, disasm                      # noqa: E402
from gen_prog_golden import program_insns  # noqa: E402

REGS = re.compile(r"\br(\d+)\b")
TNOP = re.compile(r"tnop r(\d+), \d+, 0x([0-9a-f]{2})")

def main():
    table = isa.Table.load()
    stats = collections.defaultdict(lambda: {"n": 0, "adj_wr": 0, "adj_rd": 0,
                                             "chance_wr": 0.0, "chance_rd": 0.0,
                                             "first": 0, "last": 0})
    for p in json.load(open(os.path.join(ROOT, "dsp-model", "kernels",
                                         "programs.json"))):
        for ins in program_insns(p["id"]):
            if len(ins) == 1:
                continue
            dec = disasm.disassemble_insn(table, ins)
            if dec.status == "raw" or "tnop" not in dec.text:
                continue
            units = dec.text.split(" | ")
            for i, u in enumerate(units):
                m = TNOP.search(u)
                if not m:
                    continue
                reg, mode = int(m.group(1)), int(m.group(2), 16)
                s = stats[mode]
                s["n"] += 1
                s["first"] += (i == 1)          # unit 0 is the A/M word
                s["last"] += (i == len(units) - 1)
                for j, tag in ((i - 1, "wr"), (i + 1, "rd")):
                    if not 0 <= j < len(units):
                        continue
                    regs_nb = {int(x) for x in REGS.findall(units[j])
                               if int(x) < 8}
                    if reg in regs_nb:
                        s["adj_" + tag] += 1
                    s["chance_" + tag] += len(regs_nb) / 8.0
    print("mode   n   wr-adj/rate/chance   rd-adj/rate/chance   first%  last%")
    for mode, s in sorted(stats.items(), key=lambda kv: -kv[1]["n"]):
        n = s["n"]
        print("0x%02x %4d   %3d %5.2f %5.2f        %3d %5.2f %5.2f       %3.0f%%   %3.0f%%"
              % (mode, n,
                 s["adj_wr"], s["adj_wr"] / n, s["chance_wr"] / n,
                 s["adj_rd"], s["adj_rd"] / n, s["chance_rd"] / n,
                 100.0 * s["first"] / n, 100.0 * s["last"] / n))

if __name__ == "__main__":
    main()
