#!/usr/bin/env python3
"""seg 1458: energized stock-vs-stock wet CONTROL (Gate-4 attribution, Step 2).

Hard Rule 10 control, NEVER before run on energized wet (Manager 2026-12-17):
`compare stock:1458 vs stock:1458` (the reference against ITSELF: prog-b is the
identical-words export `stock1458_asb.json` — byte-identical to stock after the
harness's own cond-neutralization, with the 48 poked-relocation table so
--seed-poked-auto pairs symmetrically), energized streamer, wet `200A/200B`
DEFUSED (frame-tail IOMD mirrors, law 18), seeds/words identical to the
recorded cert command, >= 3 runs, each run fingerprinted (Step 1 tool) and
k845-Control-A/B-gated.

Decision (Manager trichotomy):
  wet diverges stock-vs-stock (non-zero, reproducible divergence)
     -> wet is NON-REPRODUCIBLE in the energized regime -> Rule-10
        non-observable (like 0x0358) -> NO port edit, NO compiler package.
  wet bit-exact stock-vs-stock (fingerprints equal within pairs)
     -> wet is a valid cert observable -> port-vs-stock under pinned
        streamer (Step 3) attributes the divergence.

Rule 2: a run whose wet reads 0 on both sides (streamer dropped — check the
fingerprint mask) is INVALID for the wet leg (the harness says VACUOUS, exit
2); it is never counted as evidence, vacuous or not. >= 3 VALID (non-zero
stock wet) runs required.

Usage: python3 mc-1r1/tools/probe_wet_svs_control.py [runs] [--outdir DIR]
Logs land in DIR (default /tmp/opencode/wet1458_p3): svs_run{i}.log,
k845_run{i}.log, svs_results.json, summary table on stdout.
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
HARNESS = os.path.join(HERE, "dsp_silicon_harness.py")
FPRINT = os.path.join(HERE, "probe_wet_fingerprint.py")
B_SIDE = "/tmp/opencode/wet1458_p3/stock1458_asb.json"

OUT_CELLS = [0x2008, 0x0352, 0x0360, 0x036E, 0x200A, 0x200B]
WET = (0x200A, 0x200B)

# recorded 1458 cert command shape (verbatim flags) + --defuse-ring + --show-trace
SVS_CMD = [
    sys.executable, HARNESS, "compare",
    "--dsp", "5", "--prog-a", "stock:1458", "--prog-b", B_SIDE,
    "--in-cells", "2008,2009",
    "--out-cells", "2008,0352,0360,036e,200a,200b",
    "--samples", "64", "--stimulus", "dc",
    "--seed-bank6-auto", "--seed-poked-auto",
    "--bank6-value", "0.5", "--poked-value", "0.5",
    "--defuse-ring", "--show-trace",
]
K845_CMD = [
    sys.executable, HARNESS, "compare",
    "--dsp", "4", "--prog-a", "stock:845",
    "--prog-b", "roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json",
    "--in-cells", "2030,2031", "--out-cells", "2032,2033",
    "--samples", "16", "--seed-bank6-auto",
]


WS = os.path.dirname(ROOT)  # workspace root: recorded commands run from here


def sh(cmd: list[str], log: str, cwd: str) -> tuple[int, str]:
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=900)
    txt = r.stdout + ("\n" + r.stderr if r.stderr else "")
    with open(log, "w") as f:
        f.write("$ " + " ".join(cmd) + "\n" + txt)
    return r.returncode, txt


def fingerprint(mode: str, log: str) -> dict | None:
    rc, txt = sh([sys.executable, FPRINT, mode], log, WS)
    line = next((l for l in txt.splitlines() if l.startswith("FINGERPRINT ")), None)
    if not line:
        print(f"  FINGERPRINT({mode}) MISSING rc={rc}: {txt[-300:]}")
        return None
    fp = json.loads(line[len("FINGERPRINT "):])
    fp["rc"] = rc
    return fp


def parse_trace(txt: str) -> tuple[list[list[int]], list[list[int]]] | None:
    """--show-trace RAW words per side: '  A[ 2] XXXXXXXX  XXXXXXXX ...'."""
    a, b = [], []
    for line in txt.splitlines():
        m = re.match(r"^\s*([AB])\[\s*(\d+)\]\s+((?:[0-9A-F]{8}\s*)+)$", line)
        if m:
            row = [int(w, 16) for w in m.group(3).split()]
            (a if m.group(1) == "A" else b).append(row)
    if not a or len(a) != len(b):
        return None
    return a, b


def cell_stats(a, b) -> dict:
    n = len(a)
    stats = {}
    for ci, cell in enumerate(OUT_CELLS):
        wa = [row[ci] for row in a]
        wb = [row[ci] for row in b]
        mism = sum(1 for t in range(n) if wa[t] != wb[t])
        stats[f"0x{cell:04X}"] = {
            "samples": n,
            "mismatch": mism,
            "nz_A": sum(1 for w in wa if w),
            "nz_B": sum(1 for w in wb if w),
            "first2_A": [raw_f(raw) for raw in wa[:2]],
            "first2_B": [raw_f(raw) for raw in wb[:2]],
        }
    return stats


def raw_f(w: int) -> float:
    """RAW grid -> float, identical decode as the harness verdict path."""
    sys.path.insert(0, HERE)
    import dsp_silicon_harness as h
    return round(h.raw_to_float(w), 7)


def fp_wet(fp: dict) -> str:
    if not fp:
        return "MISSING"
    m = fp.get("masks", {})
    return (f"sys04=0x{m.get('sys04', 0):02X} "
            f"p9={fp.get('p9', {}).get('state', '-')} "
            f"dt2A={ {k: v for k, v in (fp.get('dt2', {}).get('A') or {}).items() if v} }"
            f"dt2B={ {k: v for k, v in (fp.get('dt2', {}).get('B') or {}).items() if v} }")


def main() -> int:
    argv = sys.argv[1:]
    runs = int(argv[0]) if argv and argv[0].isdigit() else 3
    outdir = "/tmp/opencode/wet1458_p3"
    if "--outdir" in argv:
        outdir = argv[argv.index("--outdir") + 1]
    os.makedirs(outdir, exist_ok=True)
    results = []
    for i in range(1, runs + 1):
        print(f"=== control run {i}/{runs} ===")
        fp_pre = fingerprint("full" if i == 1 else "light",
                             os.path.join(outdir, f"fp_pre_{i}.log"))
        print(f"  pre: {fp_wet(fp_pre)}")
        rc, txt = sh(SVS_CMD, os.path.join(outdir, f"svs_run{i}.log"), WS)
        fp_post = fingerprint("light", os.path.join(outdir, f"fp_post_{i}.log"))
        print(f"  post: {fp_wet(fp_post)}")
        k_rc, k_txt = sh(K845_CMD, os.path.join(outdir, f"k845_run{i}.log"), WS)
        if k_rc != 0:
            rec_k = next((l for l in k_txt.splitlines()
                          if l.startswith(("TOTAL", "VACUOUS"))), "?")
            print(f"  k845 CONTROL FAILED rc={k_rc}: {rec_k}")
            print("  HARD GATE: k845 Control A/B not BIT-EXACT -> stop, report")
            break
        parsed = parse_trace(txt)
        total = next((l for l in txt.splitlines()
                      if l.startswith("TOTAL MISMATCHES")
                      or l.startswith("BIT-EXACT")
                      or l.startswith("VACUOUS")), "?")
        rec = {"run": i, "svs_rc": rc, "verdict_line": total,
               "k845_rc": k_rc, "fp_pre": fp_pre, "fp_post": fp_post}
        if parsed:
            rec["cells"] = cell_stats(*parsed)
            wetm = sum(rec["cells"][f"0x{c:04X}"]["mismatch"] for c in WET)
            drym = sum(rec["cells"][f"0x{c:04X}"]["mismatch"]
                       for c in OUT_CELLS if c not in WET)
            rec["wet_mismatch"] = wetm
            rec["dry_mismatch"] = drym
            wet_nz = min(rec["cells"][f"0x{c:04X}"]["nz_A"] for c in WET)
            rec["wet_valid_nonzero_A"] = wet_nz
            rec["valid_wet_leg"] = rc != 2 and wet_nz > 0
        results.append(rec)
        if parsed:
            for cell in OUT_CELLS:
                s = rec["cells"][f"0x{cell:04X}"]
                print(f"  0x{cell:04X}: mism={s['mismatch']:3d} "
                      f"nzA={s['nz_A']:2d}/{s['samples']} nzB={s['nz_B']:2d} "
                      f"A{[round(v,4) for v in s['first2_A']]} B{[round(v,4) for v in s['first2_B']]}")
        print(f"  svs rc={rc} k845 rc={k_rc} | {total}")
        print(f"  wet stock-vs-stock mismatches={rec.get('wet_mismatch')} "
              f"dry={rec.get('dry_mismatch')} valid_wet_leg={rec.get('valid_wet_leg')}")
    with open(os.path.join(outdir, "svs_results.json"), "w") as f:
        json.dump(results, f, indent=1)
    valid = [r for r in results if r.get("valid_wet_leg")]
    print(f"\nvalid wet-leg runs: {len(valid)}/{runs} (Rule 2: wet non-zero required)")
    if len(valid) >= 3:
        all_exact = all(r["wet_mismatch"] == 0 for r in valid)
        print("VERDICT: wet stock-vs-stock bit-exact in all valid runs"
              if all_exact else
              "VERDICT: wet DIVERGES stock-vs-stock -> Rule-10 non-observable (hypothesis 1)")
    else:
        print("VERDICT: insufficient valid runs (streamer wet dropped) — rerun")
    return 0


if __name__ == "__main__":
    sys.exit(main())
