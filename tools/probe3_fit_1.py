#!/usr/bin/env python3
"""probe3 battery #1 shadow-register fit (FIT session 2026-12-10) — NEW tool.

Scores the shadow battery at the shadow positions 5/7 (the recorded
NO-SHADOW model-FAIL baseline) against the pre-registered sub-laws
(probes_v3_design s2 #1, fit-recorded):

  "ld r7 fills BOTH shadow positions (12/12)"
  "RAW-lane load-result = load-result grid words; IEEE[5] pad-sensitive"
  "store probes read (1st,3rd)-from-last"
  "0x079x store window clobbers the source register"

Per set (17 families x 2 read variants, 12 seeds): classify the device
values at positions 5 and 7 against
  keep      = seed value
  model     = the core model's predicted value (NO-SHADOW semantics)
  grid(L*)  = the load-result grid word of the program's load k
              (identified structurally: the model's exp[p] words, the
              load targets from meta.pins.targets, and the seed words)
  other     = unclassified value (recorded verbatim)

Success law (pre-registered): a shadow law that matches 12/12 (IEEE lane;
RAW lane reported separately) is a MODEL EXTENSION candidate (dspcore.h +
Rust mirror in lockstep, goldens); anything less stays a RECORD here.

Cure-window sidecar rows are excluded (tools/probe3_cure_windows.py).

Output: per-set table (stdout + /tmp/opencode/fit/probe3_b1_fit.json).
"""
import json
import struct
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe3_fit_base as F  # noqa: E402

OUT = Path("/tmp/opencode/fit/probe3_b1_fit.json")


def u32(v):
    return struct.unpack("<I", struct.pack("<f", v))[0]


def analyze():
    sets = F.sets("1", clean=True)
    table = {}
    for key, rs in sorted(sets.items()):
        pins = rs[0]["meta"]["pins"]
        fam = key.split("/")[1]                     # load3, mix1, store2...
        rows_out = []
        for r in sorted(rs, key=lambda x: x["seed"]):
            o, oraw, exp, seed = (r["obs"], r["obs_raw"], r["expected"],
                                  r["seed_obs"])
            seedw = [u32(v) for v in seed]
            rec = {"seed": r["seed"]}
            grid = {}
            for q in range(8):
                if exp["ieee"][q] != seedw[q]:
                    grid["w%d" % q] = exp["ieee"][q]
            for p in range(8):
                cands = {"keep": o[p] == seedw[p],
                         "model": o[p] == exp["ieee"][p]}
                # grid words the program loads: model exp values
                for name, val in grid.items():
                    cands["grid:" + name] = (o[p] == val)
                hits = [k for k, v in cands.items() if v]
                rec["p%d" % p] = ("+".join(sorted(hits)) if hits
                                  else "other:%08x" % o[p])
            rec["rawok"] = all(oraw[q] == exp["raw"][q] for q in range(8))
            rows_out.append(rec)
        # set signature: p5/p7 law + where model-deviation lives (all 8)
        def m8(r):
            return ",".join(str(p) for p in range(8)
                            if "model" not in r["p%d" % p])
        sig = Counter((r["p5"], r["p7"], m8(r)) for r in rows_out)
        table[key] = {"pins": {k: pins.get(k) for k in
                               ("sweep", "count", "targets", "fail_indices")},
                      "per_seed": rows_out,
                      "signature": {"|".join(k): v for k, v in sig.items()}}
    OUT.write_text(json.dumps(table, indent=1))
    # summary: per set, dominant (p5,p7,deviation-positions) law + 12/12?
    print("sets:", len(table))
    for key, ent in table.items():
        sig = ent["signature"]
        n = len(ent["per_seed"])
        top = max(sig.items(), key=lambda kv: kv[1])
        print(f"  {key:<16} n={n:<3} x{top[1]:<3} p5/p7/dev-pos: {top[0]}")
    print("report ->", OUT)


if __name__ == "__main__":
    analyze()
