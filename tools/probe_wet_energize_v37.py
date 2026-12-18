#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V37: WET-segment e2e compare on silicon.

V35/V36 law: production relay program is static under raw installs
AND the k845 bring-up path - the harness e2e PLAN machinery (plan +
postamble + per-sample kick + cell witness), not the lane, is what
makes k845 execute. The bundle law for the certified WET body
(k1458_fx.asm.json): transfer targets 0x200A/0x200B (8202/8203) are
the observable output cells; feed = 0x0300/0301; gates/tanks are
poked immediates (seed via --seed-poked-auto).

V37 = THE Phase-1b comparison on silicon, harness compare machinery
(the proven k845 gate path):
  compare --dsp 5 --prog-a stock:1458 --prog-b k1458_fx.asm.json
          --in-cells 0300,0301 --out-cells 200A,200B --samples 8
          --seed-poked-auto --stimulus sustained
Verdicts by the gate's own report:
  non-zero frames on 200A/200B + BIT-EXACT -> WET segment executes
    on the production bus and the eDSL build is certified (Phase-1b
    achieved on the production lane);
  zero frames both sides -> cell visibility gap: production programs
    land in DT taps, not the cell mirror - harness plan-level out
    plumbing is the next leg.
Self-restoring (compare parks lanes). Run:
`python3 tools/probe_wet_energize_v37.py` (live mc1r1 boot).
"""
from __future__ import annotations

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
WS = os.path.dirname(os.path.dirname(HERE))
PROG_B = "roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k1458_fx.asm.json"

CMD = [
    sys.executable, os.path.join(HERE, "dsp_silicon_harness.py"), "compare",
    "--dsp", "5", "--prog-a", "stock:1458", "--prog-b", PROG_B,
    "--in-cells", "2008,2009", "--out-cells", "200A,200B",
    "--samples", "1024", "--seed-poked-auto", "--seed-bank6-auto",
    "--stimulus", "sustained", "--no-delay-zero",
]


def main() -> int:
    r = subprocess.run(CMD, cwd=WS, capture_output=True, text=True,
                       timeout=900)
    lines = (r.stdout + "\n" + r.stderr).strip().splitlines()
    print("\n".join(lines[-16:]))
    res = {"rc": r.returncode, "tail": lines[-24:]}
    tail = " ".join(lines[-4:])
    exact = "BIT-EXACT MATCH" in tail
    nonzero = "0x200A:" in tail and "0/3" not in tail
    print("V37:", "WET EXECUTES + CERTIFIED on the production bus"
          if (exact and nonzero) else
          ("compare ran, zero output frames - DT-tap visibility is "
           "the next leg" if r.returncode == 0 and exact else
           f"compare rc={r.returncode} - see log"))
    res["exact"], res["nonzero"] = exact, nonzero
    with open(os.path.join(OUTDIR, "v37.json"), "w") as f:
        json.dump(res, f, indent=1)
    return 0 if (exact and nonzero) else 2


if __name__ == "__main__":
    sys.exit(main())
