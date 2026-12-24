#!/usr/bin/env python3
"""k42_dsp5 budget-guarded link builder.

CP-SAT rolling scheduling is nondeterministic: the same kernel + window_time
emits sec0 makespans that vary by >100 bundles run-to-run, and DSP5's live
sample budget is 2,048 cycles. This script links the program across several
CP-SAT seeds and keeps the first candidate whose probed dynamic-cycle estimate
fits the budget with margin, stopping early.

  usage: k42_build_guard.py [--window-time 0.85] [--budget 2048] [--margin 40]
                            [--seeds 101,202,303,404] [--out <asm.json>]

Requires the Rust export (`k42_dsp5.prog.json`) to already exist; run
`cargo run --manifest-path mc-1r1/dsp-build/Cargo.toml -- --prg-base 0x0010 k42_dsp5`
first (the Rust export pass also emits the bundle JSON the linker consumes).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent                       # mc-1r1/
WS = ROOT.parent                         # workspace root
EDSL = WS / "roland-plugout-reveng" / "sdk" / "bmc_edsl"
VENV_PY = EDSL / ".venv/bin/python"
LINK = EDSL / "sched" / "link_program.py"
PROG_JSON = ROOT / "target" / "dsp-edsl" / "k42_dsp5.prog.json"
DEFAULT_OUT = ROOT / "target" / "dsp-edsl" / "k42_dsp5.asm.json"

sys.path.insert(0, str(ROOT / "tools"))
from k42_cycle_probe import probe, BUDGET  # noqa: E402


def link(prog: Path, out: Path, window_time: float, seed: int,
         passes: int | None = None, overlap_cycles: int | None = None) -> float:
    t0 = time.time()
    cmd = [str(VENV_PY if VENV_PY.exists() else "python3"), str(LINK),
           "--program", str(prog), "--prg-base", "16", "--mode", "rolling",
           "--window-time", str(window_time), "--seed", str(seed),
           "--cpsat-small-blocks",
           "--out", str(out)]
    if passes is not None:
        cmd += ["--passes", str(passes)]
    if overlap_cycles is not None:
        cmd += ["--overlap-cycles", str(overlap_cycles)]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"link_program failed (seed {seed}):\n{r.stderr}")
    return time.time() - t0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--window-time", type=float, default=0.85)
    ap.add_argument("--passes", type=int, default=None,
                    help="linker CP-SAT passes (default: scheduler default)")
    ap.add_argument("--overlap-cycles", type=int, default=None,
                    help="linker window overlap cycles (default: scheduler default)")
    ap.add_argument("--budget", type=int, default=BUDGET)
    ap.add_argument("--margin", type=int, default=40,
                    help="required cycles of slack under the budget")
    ap.add_argument("--seeds", default="101,202,303,404")
    ap.add_argument("--est-cap", type=int, default=1727,
                    help="max harness_est for ACCEPTANCE: cert Test B "
                         "passes on streams with est <= 1,727 and fails at "
                         ">= 1,728 (live-sec1 sample-tick interleave; "
                         "measured 2026-12-24 on streams c73eb83c/8ced622d/"
                         "fa727305). 0 disables.")
    ap.add_argument("--prog", type=Path, default=PROG_JSON)
    ap.add_argument("--out", type=Path, default=DEFAULT_OUT)
    args = ap.parse_args()

    limit = args.budget - args.margin
    if args.est_cap:
        limit = min(limit, args.est_cap)
    best = None
    for seed in (int(s) for s in args.seeds.split(",")):
        cand = args.out.with_suffix(f".cand{seed}.json")
        wall = link(args.prog, cand, args.window_time, seed,
                    args.passes, args.overlap_cycles)
        r = probe(str(cand))
        print(f"seed={seed} wall={wall:.1f}s {json.dumps(r)}", flush=True)
        if best is None or r["harness_est"] < best[1]["harness_est"]:
            best = (seed, r, cand)
        if r["harness_est"] <= limit:
            break

    seed, r, cand = best
    if r["harness_est"] > limit:
        print(f"FAIL: best seed {seed} est {r['harness_est']} > limit {limit} "
              f"(budget {args.budget} - margin {args.margin})", file=sys.stderr)
        return 2
    cand.replace(args.out)
    # Archive discipline (2026-12-24): certification attaches to the WORD
    # STREAM and CP-SAT relinks are not reproducible; a cert-rejected stream
    # must never overwrite the last accepted one. Every accepted stream is
    # archived under its word-stream digest in `accepted/` next to the
    # output (same digest scheme as k42_cert.py: little-endian word stream).
    a = json.load(open(args.out))
    words_digest = hashlib.sha256(bytearray(
        sum([[w & 0xFF, w >> 8] for w in a["words"]], []))).hexdigest()
    arch = args.out.parent / "accepted"
    arch.mkdir(exist_ok=True)
    arch_copy = arch / f"{words_digest[:16]}.asm.json"
    if not arch_copy.exists():
        shutil.copy2(args.out, arch_copy)
    print(f"ACCEPTED seed={seed} est={r['harness_est']} margin={r['margin']} "
          f"[wt={args.window_time} passes={args.passes} overlap={args.overlap_cycles}] -> {args.out} "
          f"digest={words_digest[:16]} archived={arch_copy.name}")
    # Static-bundle scoreboard vs stock:42 (k42-optimisation.md goal metric).
    from k42_bundle_census import census
    c = census(k42_json=args.out)
    print(f"census sec0 {c['k42']['sec0']}/{c['stock']['sec0']} "
          f"sec1 {c['k42']['sec1']}/{c['stock']['sec1']} "
          f"(targets: <{c['stock']['sec0']} and <{c['stock']['sec1']})")
    for stale in args.out.parent.glob("k42_dsp5.asm.cand*.json"):
        stale.unlink(missing_ok=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
