#!/usr/bin/env python3
"""Refresh (or verify freshness of) all corpus-derived JSON artifacts after
an isa.json change.

Artifacts covered:
  - docs/kernels/kernel_stats.json       (quarantine=off, evidence view)
  - docs/kernels/softop_cohort.json      (quarantine=off, evidence view)
  - docs/kernels/bank_feeds.json         (quarantine=off)
  - docs/kernels/isa_gaps.json + ISA-GAPS.md (tables only; append-only log preserved)

Usage:
    python3 tools/refresh_corpus.py              # refresh all stale artifacts
    python3 tools/refresh_corpus.py --force      # refresh unconditionally
    python3 tools/refresh_corpus.py --check      # exit 1 if any artifact is stale
"""
import argparse
import hashlib
import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
KDIR = os.path.join(ROOT, "docs", "kernels")

ARTIFACTS = [
    ("kernel_stats.json", [sys.executable, "tools/kernel_stats.py", "--quarantine", "off"]),
    ("softop_cohort.json", [sys.executable, "tools/softop_report.py", "--quarantine", "off"]),
    ("bank_feeds.json", [sys.executable, "tools/scan_bank_feeds.py", "--quarantine", "off"]),
    ("isa_gaps.json", [sys.executable, "tools/gap_register.py"]),
]


def current_isa_sha():
    return hashlib.sha256(
        open(os.path.join(RPR, "asm", "isa.json"), "rb").read()
    ).hexdigest()[:16]


def artifact_sha(fname):
    p = os.path.join(KDIR, fname)
    if not os.path.exists(p):
        return None
    try:
        return json.load(open(p)).get("isa_sha")
    except Exception:
        return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true",
                    help="check freshness only (no writes); exit 1 if stale")
    ap.add_argument("--force", action="store_true",
                    help="regenerate even if isa_sha matches")
    a = ap.parse_args()

    want = current_isa_sha()
    stale = []
    for fname, _cmd in ARTIFACTS:
        got = artifact_sha(fname)
        if got != want:
            stale.append((fname, got))
    if a.check:
        if stale:
            print(f"STALE artifacts (current isa_sha={want}):")
            for fn, got in stale:
                print(f"  {fn}: {got}")
            return 1
        print(f"ALL corpus artifacts fresh (isa_sha={want})")
        return 0

    t0 = time.perf_counter()
    for fname, cmd in ARTIFACTS:
        got = artifact_sha(fname)
        if not a.force and got == want:
            print(f"  [FRESH]   {fname} (isa_sha={want})")
            continue
        ts = time.perf_counter()
        r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
        dt = time.perf_counter() - ts
        if r.returncode != 0:
            print(f"  [FAIL]    {fname} ({dt:.2f}s): {r.stderr[-400:]}")
            return r.returncode
        print(f"  [REFRESH] {fname} ({dt:.2f}s)")
    print(f"Done in {time.perf_counter() - t0:.2f}s (isa_sha={want})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
