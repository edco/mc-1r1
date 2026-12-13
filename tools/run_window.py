#!/usr/bin/env python3
"""Two-phase MC-101 bench window runner with explicit pre-registration barrier.

Phase 1 (`prepare` — ZERO bench):
  1. Check corpus artifact freshness (`tools/refresh_corpus.py --check`)
  2. Validate journal integrity (`tools/validate_journal.py`)
  3. Run generator build + `--selftest`
  4. Dry-run `tools/run_agenda_bench.py --dry`
  5. Print the agenda's SHA-256 pre-registration fingerprint and STOP.
     Inspect/commit the pre-registered agenda before invoking `execute`.

Phase 2 (`execute` — live bench, post-pre-registration):
  1. Verify agenda SHA-256 matches `--prereg-sha` (if provided)
  2. Preflight `tools/recover.py`
  3. Validation slice (`--limit N`, default 20)
  4. Full `tools/run_agenda_bench.py`
  5. Post-bench `tools/validate_journal.py` + `tools/joint_bridge.py` +
     `dsp-profile-solver` sweep (if `--trace-out` given)
  Never auto-promotes `isa.json` (promotions require `tools/promote_gate.py`).

Usage:
    python3 tools/run_window.py prepare --generator tools/gen_probe_macp8.py \\
        --agenda docs/kernels/p6_macp8_probes.json
    python3 tools/run_window.py execute --agenda docs/kernels/p6_macp8_probes.json \\
        --prereg-sha <sha> [--port /dev/ttyACM0] [--slice 20]
"""
import argparse
import hashlib
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def sha256_file(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def run_checked(label, cmd):
    print(f"==> {label}: {' '.join(cmd)}")
    r = subprocess.run(cmd, cwd=ROOT)
    if r.returncode != 0:
        raise SystemExit(f"STOP: {label} failed with rc={r.returncode}")


def cmd_prepare(a):
    run_checked("corpus freshness check", [sys.executable, "tools/refresh_corpus.py", "--check"])
    run_checked("journal integrity", [sys.executable, "tools/validate_journal.py"])
    if a.generator:
        if not a.skip_build:
            run_checked("generator build", [sys.executable, a.generator])
        run_checked("generator selftest", [sys.executable, a.generator, "--selftest"])
    run_checked("bench dry-run", [sys.executable, "tools/run_agenda_bench.py", "--dry", "--agenda", a.agenda])
    digest = sha256_file(os.path.join(ROOT, a.agenda))
    print("\n=== PRE-REGISTRATION BARRIER ===")
    print(f"  agenda:     {a.agenda}")
    print(f"  prereg-sha: {digest}")
    print("  Next (after inspecting/committing pre-registration):")
    print(f"    python3 tools/run_window.py execute --agenda {a.agenda} --prereg-sha {digest[:16]}")
    return 0


def cmd_execute(a):
    digest = sha256_file(os.path.join(ROOT, a.agenda))
    if a.prereg_sha and not digest.startswith(a.prereg_sha):
        raise SystemExit(
            f"STOP: agenda SHA {digest[:16]} does not match --prereg-sha {a.prereg_sha}"
        )
    run_checked("preflight recover", [sys.executable, "tools/recover.py", "--port", a.port])
    if a.slice > 0:
        run_checked(
            f"validation slice ({a.slice} probes)",
            [sys.executable, "tools/run_agenda_bench.py",
             "--agenda", a.agenda, "--port", a.port, "--limit", str(a.slice)],
        )
    run_checked(
        "full bench window",
        [sys.executable, "tools/run_agenda_bench.py",
         "--agenda", a.agenda, "--port", a.port],
    )
    run_checked("post-bench journal validation", [sys.executable, "tools/validate_journal.py"])
    if a.trace_out:
        run_checked("joint bridge", [sys.executable, "tools/joint_bridge.py", "-o", a.trace_out])
        solver = os.path.join(ROOT, "target", "x86_64-unknown-linux-gnu", "release", "dsp-profile-solver")
        if os.path.exists(solver):
            run_checked("lattice sweep", [solver, a.trace_out])
    return 0


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)

    p1 = sub.add_parser("prepare", help="zero-bench prep + pre-registration fingerprint")
    p1.add_argument("--generator", help="generator script path")
    p1.add_argument("--agenda", required=True, help="agenda JSON path")
    p1.add_argument("--skip-build", action="store_true", help="run selftest/dry only")

    p2 = sub.add_parser("execute", help="live bench execution after pre-registration")
    p2.add_argument("--agenda", required=True, help="agenda JSON path")
    p2.add_argument("--prereg-sha", help="expected agenda SHA-256 prefix from prepare")
    p2.add_argument("--port", default="/dev/ttyACM0")
    p2.add_argument("--slice", type=int, default=20, help="validation slice size (0=skip)")
    p2.add_argument("--trace-out", help="optional joint_bridge CSV output + solver sweep")

    a = ap.parse_args()
    return cmd_prepare(a) if a.cmd == "prepare" else cmd_execute(a)


if __name__ == "__main__":
    sys.exit(main())
