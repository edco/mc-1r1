#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase 1: decay attribution (rig; protocol = WET_OBS_PHASE0_MEMO §3).

Question: does the wet-streamer decay come from OUR capture hygiene, and which?
Code-named candidates (memo §3):
  R1a chan-6 park: the fingerprint tool's `finally` park
      (`h.dspload(6,[0x0A02,0xFF70])`) -> DspLoad handler
      (core1/src/main.rs:403-439) HALTS the master + overwrites its PRG RAM
      from word 0 + NOP-fills the slot = master streamer program destroyed.
  R1b DT/bank-2 zeroing: EVERY capture_run zeroes the referenced bank-2 window
      (dsp_silicon_harness.py:833 + :1120, `--no-delay-zero` to defer); the
      P9 probe clears 0x4000..0x4069 too (probe_wet_fingerprint.py:102) =
      consumed wet-window contents erased.
  R2 scheduler idle-path aging: memo §1 found NO code candidate -> if decay
      continues with ALL hygiene deferred, report; no harness patch.

Method: repeat the EXACT recorded cert capture command (svs shape:
stock:1458 vs identical-words stock1458_asb.json, wet 200A/200B defused +
dry 2008/0352/0360/036E, dc stimulus, --seed-bank6-auto --seed-poked-auto
--bank6-value .5 --poked-value .5) in 4 batches with hygiene selectively
DEFERRED (opt-in env guards on the fingerprint tool + harness
`--no-delay-zero`; default-off, no firmware change):
  A = full hygiene            (baseline: decay expected)
  C = park deferred, b2 kept  (isolates R1a)
  D = b2 deferred, park kept  (isolates R1b)
  B = both deferred           (isolates R2)
Per run: fingerprint pre (full: masks + DT2 + P9 tap map) and post (light),
wet raw non-zero totals (checklist #7), dry per-cell mismatches (safety gate:
dry must stay bit-exact, else halt). k845 Control A/B after each batch.
Chan-6 parked once at the end (default env).

Usage: python3 mc-1r1/tools/probe_wet_decay_probe.py [runs-per-batch]
Logs: /tmp/opencode/wet1458_phase1/ (probe.json + per-step logs).
"""
from __future__ import annotations

import datetime
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
WS = os.path.dirname(ROOT)
HARNESS = os.path.join(HERE, "dsp_silicon_harness.py")
FPRINT = os.path.join(HERE, "probe_wet_fingerprint.py")
B_SIDE = "/tmp/opencode/wet1458_p3/stock1458_asb.json"
K845_B = "roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json"
OUTDIR = "/tmp/opencode/wet1458_phase1"

OUT_CELLS = [0x2008, 0x0352, 0x0360, 0x036E, 0x200A, 0x200B]
WET = (0x200A, 0x200B)
DRY = (0x2008, 0x0352, 0x0360)

# recorded cert command shape, verbatim (svs driver)
CMP_CMD = [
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
    "--dsp", "4", "--prog-a", "stock:845", "--prog-b", K845_B,
    "--in-cells", "2030,2031", "--out-cells", "2032,2033",
    "--samples", "16", "--seed-bank6-auto",
]

# batch: (name, skip_park, skip_b2zero)
BATCHES = [("A", False, False), ("C", True, False), ("D", False, True), ("B", True, True)]
ENV = {"park": "MC1458_SKIP_PARK", "b2": "MC1458_SKIP_B2ZERO"}


def sh(cmd: list[str], log: str, env_extra: dict[str, str] | None = None) -> tuple[int, str]:
    env = dict(os.environ)
    if env_extra:
        env.update(env_extra)
    r = subprocess.run(cmd, cwd=WS, capture_output=True, text=True, timeout=900, env=env)
    txt = r.stdout + ("\n" + r.stderr if r.stderr else "")
    with open(log, "w") as f:
        f.write("$ " + " ".join(cmd) + (" " + json.dumps(env_extra) if env_extra else "") + "\n" + txt)
    return r.returncode, txt


def fingerprint(mode: str, log: str, env_extra: dict[str, str]) -> dict | None:
    rc, txt = sh([sys.executable, FPRINT, mode], log, env_extra)
    line = next((l for l in txt.splitlines() if l.startswith("FINGERPRINT ")), None)
    if not line:
        print(f"  FINGERPRINT({mode}) MISSING rc={rc}: {txt[-200:]}")
        return None
    fp = json.loads(line[len("FINGERPRINT "):])
    fp["rc"] = rc
    return fp


def parse_trace(txt: str) -> list[list[int]] | list[list[int]]:
    a, b = [], []
    for line in txt.splitlines():
        m = re.match(r"^\s*([AB])\[\s*(\d+)\]\s+((?:[0-9A-F]{8}\s*)+)$", line)
        if m:
            (a if m.group(1) == "A" else b).append([int(w, 16) for w in m.group(3).split()])
    return a, b


def cell_stats(a: list[list[int]], b: list[list[int]]) -> dict:
    n = min(len(a), len(b))
    stats = {}
    for ci, cell in enumerate(OUT_CELLS):
        wa = [row[ci] for row in a[:n]]
        wb = [row[ci] for row in b[:n]]
        stats[cell] = {
            "mism": sum(1 for t in range(n) if wa[t] != wb[t]),
            "nz_a": sum(1 for w in wa if w),
            "nz_b": sum(1 for w in wb if w),
        }
    return stats


def fp_line(fp: dict | None) -> str:
    if not fp:
        return "fp=MISSING"
    p9 = fp.get("p9") or {}
    dt2 = fp.get("dt2") or {}
    nzA = {k: v for k, v in (dt2.get("A") or {}).items() if v}
    return (f"sys04=0x{fp['masks']['sys04']:02X} p9={p9.get('state', '-')} "
            f"dt2A={nzA if nzA else {}}")


def main() -> int:
    runs = int(sys.argv[1]) if len(sys.argv) > 1 and sys.argv[1].isdigit() else 2
    only = sys.argv[2].upper() if len(sys.argv) > 2 else "ACDB"
    os.makedirs(OUTDIR, exist_ok=True)
    results: list[dict] = []

    def save() -> None:
        with open(os.path.join(OUTDIR, "probe.json"), "w") as f:
            json.dump(results, f, indent=1)

    for name, skip_park, skip_b2 in BATCHES:
        if name not in only:
            continue
        env_extra = {}
        if skip_park:
            env_extra[ENV["park"]] = "1"
        if skip_b2:
            env_extra[ENV["b2"]] = "1"
        cmp_cmd = list(CMP_CMD) + (["--no-delay-zero"] if skip_b2 else [])
        for i in range(1, runs + 1):
            tag = f"{name}{i}"
            pre = fingerprint("full", os.path.join(OUTDIR, f"fp_pre_{tag}.log"), env_extra)
            rc, txt = sh(cmp_cmd, os.path.join(OUTDIR, f"cmp_{tag}.log"), env_extra)
            a, b = parse_trace(txt)
            stats = cell_stats(a, b) if a and len(a) == len(b) else {}
            post = fingerprint("light", os.path.join(OUTDIR, f"fp_post_{tag}.log"), env_extra)
            wet_nz = sum(stats.get(c, {}).get("nz_a", 0) + stats.get(c, {}).get("nz_b", 0) for c in WET)
            dry_mism = sum(stats.get(c, {}).get("mism", 0) for c in DRY)
            rec = {
                "ts": datetime.datetime.now().isoformat(timespec="seconds"),
                "batch": name, "i": i, "skip_park": skip_park, "skip_b2": skip_b2,
                "pre": pre, "post": post, "cells": {hex(k): v for k, v in stats.items()},
                "wet_nz": wet_nz, "dry_mism": dry_mism, "cmp_rc": rc,
                "cmp_tail": txt.strip().splitlines()[-1] if txt.strip() else "",
            }
            results.append(rec)
            save()
            print(f"[{tag}] wet_nz={wet_nz:4d} dry_mism={dry_mism} rc={rc} "
                  f"| pre: {fp_line(pre)} | post: {fp_line(post)}")
            for c in WET:
                s = stats.get(c)
                if s:
                    print(f"        wet 0x{c:04X}: mism={s['mism']:3d} nzA={s['nz_a']}/64 nzB={s['nz_b']}/64")
            if dry_mism:
                print(f"[{tag}] SAFETY: dry cells diverged (mism={dry_mism}) -> HALT, report")
                save()
                return 3
        rc, txt = sh(K845_CMD, os.path.join(OUTDIR, f"k845_{name}.log"))
        tail = txt.strip().splitlines()[-1] if txt.strip() else "NO OUTPUT"
        print(f"[{name}] k845 Control A/B: rc={rc} :: {tail}")
        results.append({"ts": datetime.datetime.now().isoformat(timespec="seconds"),
                        "batch": name, "k845_rc": rc, "k845": tail})
        save()

    # close: park chan-6 with DEFAULT hygiene (no env)
    sh([sys.executable, FPRINT, "full"], os.path.join(OUTDIR, "fp_close.log"))

    def wet_active(r: dict) -> bool:
        return r.get("wet_nz", 0) > 0

    act = {b: [int(wet_active(r)) for r in results
               if r.get("batch") == b and "wet_nz" in r] for b, _, _ in BATCHES}
    print("\n=== Phase-1 decay attribution ===")
    print("wet-active per run:", {b: v for b, v in act.items()})
    a_live, c_live = any(act["A"]), any(act["C"])
    d_live, b_live = any(act["D"]), any(act["B"])
    if set(only) != set("ACDB"):
        print(f"PARTIAL batch set: {only}")
        if "A" in only and "B" in only:
            if b_live and not a_live:
                print("-> Phase-1b: A decays, B stabilizes = decay is HYGIENE-INFLICTED")
            elif a_live and b_live:
                print("-> Phase-1b: wet alive under FULL hygiene = no decay at this cadence")
            elif not b_live:
                print("-> Phase-1b: decay continues with ALL hygiene deferred -> R2 (report, no patch)")
            else:
                print("-> Phase-1b: mixed -> inspect probe.json")
        return 0
    if not any(any(v) for v in act.values()):
        print("VERDICT: wet 0/0 in ALL batches (streamer fully decayed at session start) "
              "-> INCONCLUSIVE at this cadence; rerun right after energize (Phase 2 gate).")
        return 2
    if b_live and not a_live:
        if c_live and not d_live:
            print("VERDICT: R1a — park deferral stabilizes wet, bank-2-defer alone does not "
                  "(chan-6 end-marker park destroys the master program, main.rs:403-439).")
        elif d_live and not c_live:
            print("VERDICT: R1b — bank-2 zero deferral stabilizes wet (window-clear erases "
                  "consumed wet contents, harness :833/:1120 + fingerprint :102).")
        else:
            print("VERDICT: hygiene-inflicted (both factors needed / see trajectory).")
    elif a_live and b_live and c_live and d_live:
        print("VERDICT: wet alive in ALL batches incl. full hygiene -> NO decay at this "
              "cadence; R2 idle-path aging NOT observed -> no harness patch.")
    elif a_live and not b_live:
        print("VERDICT: decay continues with ALL hygiene deferred -> R2 (hardware slot-arm "
              "aging): REPORT, no harness patch (memo §3).")
    else:
        print("VERDICT: mixed trajectory -> inspect probe.json.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
