#!/usr/bin/env python3
"""k42_dsp5 deterministic, budget-guarded link builder.

By default, runs ONE fully deterministic, stage-cached rolling CP-SAT build
(single seed 101, `num_search_workers=1`, front-loaded
`CPSAT_DET_SCHEDULE=2.5,1.5,1.0,0.8`, `linearization_level=0`,
`cp_model_probing_level=0`, 12 parallel disjoint windows, zero-live stage
splitting with disk cache under `target/dsp-edsl/stage_cache/`): independent of
wall-clock time and system load (~4m32s cold, ~6s warm, ~22s per edited stage),
bit-for-bit reproducible. No seed hunting or separate "ship-quality" build is
needed to certify a change.

  usage: k42_build_guard.py [--window-time 1.2] [--passes 4] [--overlap-cycles 28]
                            [--budget 2048] [--margin 40]
                            [--seeds 101] [--out <asm.json>]

Requires the Rust export (`k42_dsp5.prog.json`) to already exist; run
`cargo run --manifest-path mc-1r1/dsp-build/Cargo.toml -- --prg-base 0x0010 k42_dsp5`
first (the Rust export pass also emits the bundle JSON the linker consumes).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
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

# Inputs that invalidate an export when newer than prog.json (relink-1
# lesson: a stale pre-producer prog.json was silently linked).
EXPORT_INPUTS = [
    ROOT / "dsp-build" / "src",
    ROOT / "dsp-build" / "Cargo.toml",
    ROOT / "dsp",                            # included layout sources
    EDSL / "src",
    EDSL / "Cargo.toml",
]
DSP_BUILD_BINS = [
    ROOT / "dsp-build" / "target" / "debug" / "mc1r1-dsp-build",
    ROOT / "dsp-build" / "target" / "release" / "mc1r1-dsp-build",
]

sys.path.insert(0, str(ROOT / "tools"))
from k42_cycle_probe import probe, BUDGET  # noqa: E402


def _fmt(mtime: float) -> str:
    return time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(mtime))


def _newest_input(inputs: list[Path]) -> tuple[float, Path | None]:
    """Newest mtime among files under the given dirs/files (missing skipped)."""
    newest, path = 0.0, None
    for p in inputs:
        if p.is_dir():
            for f in p.rglob("*"):
                if f.is_file():
                    m = f.stat().st_mtime
                    if m > newest:
                        newest, path = m, f
        elif p.is_file():
            m = p.stat().st_mtime
            if m > newest:
                newest, path = m, p
    return newest, path


def check_staleness(prog: Path) -> None:
    """prog.json must exist and be at least as new as every export input."""
    reexport = ("re-run the export first: DSP_EXPORT_ONLY=1 cargo run "
                "--manifest-path mc-1r1/dsp-build/Cargo.toml -- "
                "--prg-base 0x0010 k42_dsp5")
    if not prog.exists():
        raise SystemExit(f"STALENESS FAIL: {prog} does not exist; {reexport}")
    pm = prog.stat().st_mtime
    inputs = EXPORT_INPUTS + [b for b in DSP_BUILD_BINS if b.exists()]
    newest, f = _newest_input(inputs)
    if f is not None and newest > pm:
        raise SystemExit(
            f"STALENESS FAIL: {prog} (mtime {_fmt(pm)}) is older than export "
            f"input {f} (mtime {_fmt(newest)}); the export predates a source "
            f"change; {reexport} (or --allow-stale for reproduction runs)"
        )


def check_shadow_knob(prog: Path) -> None:
    """The export must record the DSP_SHADOW_SPILL state the guard expects.

    Matches dsp-build/src/main.rs: knob is ON iff the env var is set
    (std::env::var("DSP_SHADOW_SPILL").is_ok()). Never inferred from
    ShadowSpilled event counts (0-spill programs would false-fail).
    """
    meta_path = prog.with_name(prog.name.replace(".prog.json",
                                                 ".export_meta.json"))
    if not meta_path.exists():
        raise SystemExit(
            f"KNOB CHECK FAIL: {meta_path} missing: prog.json was exported "
            f"by a dsp-build predating export metadata, so its "
            f"DSP_SHADOW_SPILL state is unknown; re-export with the "
            f"intended knob (or --allow-stale)"
        )
    meta = json.loads(meta_path.read_text())
    recorded = bool(meta.get("shadow_spill"))
    env_on = "DSP_SHADOW_SPILL" in os.environ
    if recorded != env_on:
        raise SystemExit(
            f"KNOB MISMATCH FAIL: env DSP_SHADOW_SPILL is "
            f"{'SET' if env_on else 'UNSET'} but {meta_path.name} records "
            f"shadow_spill={recorded}; the link would silently pair the "
            f"wrong export; re-export matching the knob (or --allow-stale)"
        )


def preflight(prog: Path, allow_stale: bool) -> None:
    if allow_stale:
        print("WARNING: --allow-stale: skipping prog.json staleness and "
              "DSP_SHADOW_SPILL metadata checks (historical/reproduction "
              "runs only)", file=sys.stderr)
        return
    check_staleness(prog)
    check_shadow_knob(prog)


def link(prog: Path, out: Path, window_time: float, seed: int,
         passes: int | None = None, overlap_cycles: int | None = None,
         win_workers: int | None = None) -> float:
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
    env = dict(os.environ)
    # Deterministic, load-independent, stage-cached default (~4m32s cold,
    # ~6s warm, ~22s per edited stage; bit-for-bit reproducible, CERT PASS on
    # DSP5 silicon): single-threaded per persistent worker, bounded by
    # front-loaded OR-Tools deterministic ticks, pure SAT (linearization_level=0,
    # cp_model_probing_level=0). Explicit env vars still override.
    det_defaults = {
        "CPSAT_LIST_MODE": "pair",
        "CPSAT_PRUNE": "1",
        "CPSAT_DIRTY_SKIP": "1",
        "CPSAT_LB_SKIP": "1",
        "CPSAT_PAR_WINDOWS": str(min(12, max(1, (os.cpu_count() or 4) - 2))),
        "CPSAT_WIN_WORKERS": "1",
        "CPSAT_DET_SCHEDULE": "2.5,1.5,1.0,0.8",
        "CPSAT_LIN_LEVEL": "0",
        "CPSAT_PROBING_LEVEL": "0",
        "CPSAT_STAGE_SPLIT": "1",
        "CPSAT_STAGE_CACHE": str(ROOT / "target" / "dsp-edsl" / "stage_cache"),
    }
    for k, v in det_defaults.items():
        env.setdefault(k, v)
    if win_workers is not None:
        env["CPSAT_WIN_WORKERS"] = str(win_workers)
    r = subprocess.run(cmd, capture_output=True, text=True, env=env)
    if r.returncode != 0:
        raise SystemExit(f"link_program failed (seed {seed}):\n{r.stderr}")
    return time.time() - t0


def main() -> int:
    ap = argparse.ArgumentParser()
    # Defaults = the settings that produced the CERTIFIED 1,696 stream
    # (af165e97c2b5404a: seed 101, wt 1.2, passes 4, overlap 28,
    # ISA-PROMOTION-TICKETS.md:759). The old wt 0.85 / 1-pass / overlap 18
    # defaults (linker defaults) relink the SAME prog.json at 1,749-1,797
    # (2026-12-25 sec0 bisect), i.e. ~+50-90 sec0 vs the certified band -
    # they under-search and must not be the guard's resting defaults.
    ap.add_argument("--window-time", type=float, default=1.2)
    ap.add_argument("--passes", type=int, default=4,
                    help="linker CP-SAT rolling passes (certified default 4)")
    ap.add_argument("--overlap-cycles", type=int, default=28,
                    help="linker window overlap cycles (certified default 28)")
    ap.add_argument("--budget", type=int, default=BUDGET)
    ap.add_argument("--margin", type=int, default=40,
                    help="required cycles of slack under the budget")
    ap.add_argument("--seeds", default="101")
    ap.add_argument("--jobs", type=int, default=1,
                    help="run up to N seeds concurrently (default 1 = serial)")
    ap.add_argument("--win-workers", type=int, default=None,
                    help="override CPSAT_WIN_WORKERS per seed subprocess")
    ap.add_argument("--est-cap", type=int, default=1727,
                    help="max harness_est for ACCEPTANCE: cert Test B "
                         "passes on streams with est <= 1,727 and fails at "
                         ">= 1,728 (live-sec1 sample-tick interleave; "
                         "measured 2026-12-24 on streams c73eb83c/8ced622d/"
                         "fa727305). 0 disables.")
    ap.add_argument("--prog", type=Path, default=PROG_JSON)
    ap.add_argument("--out", type=Path, default=DEFAULT_OUT)
    ap.add_argument("--allow-stale", action="store_true",
                    help="skip the prog.json staleness and DSP_SHADOW_SPILL "
                         "metadata preflight (historical/reproduction runs)")
    args = ap.parse_args()

    preflight(args.prog, args.allow_stale)

    limit = args.budget - args.margin
    if args.est_cap:
        limit = min(limit, args.est_cap)
    print(f"guard: prog={args.prog} out={args.out} seeds={args.seeds} "
          f"wt={args.window_time} passes={args.passes} "
          f"overlap={args.overlap_cycles} est_limit={limit} "
          f"[DSP_SHADOW_SPILL={'SET' if 'DSP_SHADOW_SPILL' in os.environ else 'UNSET'}]",
          flush=True)
    seeds = [int(s) for s in args.seeds.split(",")]
    best = None
    if args.jobs > 1 and len(seeds) > 1:
        from concurrent.futures import ThreadPoolExecutor, as_completed
        w_workers = args.win_workers
        if w_workers is None:
            cores = os.cpu_count() or 4
            w_workers = max(1, (cores - 2) // min(args.jobs, len(seeds)))
        def _run_seed(seed: int):
            cand = args.out.with_suffix(f".cand{seed}.json")
            wall = link(args.prog, cand, args.window_time, seed,
                        args.passes, args.overlap_cycles, win_workers=w_workers)
            r = probe(str(cand))
            return seed, wall, r, cand
        with ThreadPoolExecutor(max_workers=args.jobs) as ex:
            futs = [ex.submit(_run_seed, s) for s in seeds]
            for f in as_completed(futs):
                seed, wall, r, cand = f.result()
                print(f"seed={seed} wall={wall:.1f}s {json.dumps(r)}", flush=True)
                if best is None or r["harness_est"] < best[1]["harness_est"]:
                    best = (seed, r, cand)
    else:
        for seed in seeds:
            cand = args.out.with_suffix(f".cand{seed}.json")
            wall = link(args.prog, cand, args.window_time, seed,
                        args.passes, args.overlap_cycles, win_workers=args.win_workers)
            r = probe(str(cand))
            print(f"seed={seed} wall={wall:.1f}s {json.dumps(r)}", flush=True)
            if best is None or r["harness_est"] < best[1]["harness_est"]:
                best = (seed, r, cand)
            if r["harness_est"] <= limit:
                break

    seed, r, cand = best
    if r["harness_est"] > limit:
        print(f"FAIL: best seed {seed} est {r['harness_est']} > limit {limit} "
              f"(budget {args.budget} - margin {args.margin}) "
              f"[wt={args.window_time} passes={args.passes} overlap={args.overlap_cycles}]",
              file=sys.stderr)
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
