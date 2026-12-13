#!/usr/bin/env python3
"""Full ISA-promotion protocol orchestrator (zero weakening of any gate).

Runs every mandatory promotion gate and writes a machine-readable JSON report:
  1. reveng asm pytest suite         (roland-plugout-reveng/asm/tests)
  2. mc-1r1 make lint                (Rust mod_decl + Python tool lint)
  3. mc-1r1 make test                (all 8 Rust suites + 1,575 golden replays)
  4. roundtrip_census.py             (1,561/1,561 byte-identical)
  5. check_promotion_partition.py    (--selftest + full 1,567-seg partition)
  6. check_promotion_collisions.py   (promoted-class collision scan)
  7. validate_journal.py             (append-only journal integrity)

Usage:
    python3 tools/promote_gate.py [--out PATH] [--expected-preexisting-violations N]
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


def run_step(name, cmd, cwd=ROOT, allow_rc=(0,)):
    t0 = time.perf_counter()
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)
    dt = time.perf_counter() - t0
    ok = r.returncode in allow_rc
    tail = (r.stdout.strip().splitlines() + r.stderr.strip().splitlines())[-3:]
    status = "PASS" if ok else "FAIL"
    print(f"  [{status}] {name:34s} {dt:6.2f}s (rc={r.returncode})")
    if not ok:
        for line in tail:
            print(f"         {line}")
    return {"name": name, "ok": ok, "rc": r.returncode,
            "elapsed_s": round(dt, 3), "tail": tail}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=None,
                    help="write JSON gate report to PATH")
    ap.add_argument("--dry-outputs", action="store_true",
                    help="write census/partition/collisions JSONs to /tmp instead of docs/kernels/")
    ap.add_argument("--expected-preexisting-violations", type=int, default=0,
                    help="known pre-existing partition violations (0 since 2026-12-13 "
                         "re-baseline at reveng 7a88547); fail if actual violations exceed this count")
    a = ap.parse_args()

    isa_path = os.path.join(RPR, "asm", "isa.json")
    isa_sha = hashlib.sha256(open(isa_path, "rb").read()).hexdigest()[:16]
    print(f"=== MC-101 Promotion Protocol Gate (isa_sha={isa_sha}) ===")

    census_out = "/tmp/promote_gate_census.json" if a.dry_outputs else os.path.join(ROOT, "docs", "kernels", "roundtrip_census.json")
    part_out = "/tmp/promote_gate_partition.json" if a.dry_outputs else os.path.join(ROOT, "docs", "kernels", "promotion_partition.json")
    coll_out = "/tmp/promote_gate_collisions.json"

    t_all = time.perf_counter()
    steps = []
    steps.append(run_step("reveng asm pytest", ["pytest", "asm/tests"], cwd=RPR))
    steps.append(run_step("make lint", ["make", "lint"], cwd=ROOT))
    steps.append(run_step("make test", ["make", "test"], cwd=ROOT))
    steps.append(run_step("validate_journal", [sys.executable, "tools/validate_journal.py"], cwd=ROOT))
    steps.append(run_step("roundtrip_census", [sys.executable, "tools/roundtrip_census.py", "--out", census_out], cwd=ROOT))
    steps.append(run_step("partition --selftest", [sys.executable, "tools/check_promotion_partition.py", "--selftest"], cwd=ROOT))
    part_step = run_step(
        "partition full",
        [sys.executable, "tools/check_promotion_partition.py", "--out", part_out] + (["--compact"] if a.dry_outputs else []),
        cwd=ROOT,
        allow_rc=(0, 1),
    )
    if os.path.exists(part_out):
        pd = json.load(open(part_out))
        n_viol = pd.get("violations_count", len(pd.get("violations", [])))
        part_step["violations"] = n_viol
        part_step["ok"] = n_viol <= a.expected_preexisting_violations
        if not part_step["ok"]:
            print(f"         FAIL: {n_viol} violations > expected {a.expected_preexisting_violations}")
    steps.append(part_step)
    steps.append(run_step("collisions", [sys.executable, "tools/check_promotion_collisions.py", "--out", coll_out], cwd=ROOT))

    # Verify roundtrip census exact counts
    census_ok = False
    census_counts = {}
    if os.path.exists(census_out):
        cd = json.load(open(census_out))
        census_counts = cd.get("counts", {})
        census_ok = (
            census_counts.get("value", 1) == 0
            and census_counts.get("length", 1) == 0
            and census_counts.get("rejected", 1) == 0
            and census_counts.get("decode-gap", 1) == 0
        )

    total_s = round(time.perf_counter() - t_all, 2)
    all_ok = all(s["ok"] for s in steps) and census_ok
    report = {
        "isa_sha": isa_sha,
        "all_ok": all_ok,
        "total_elapsed_s": total_s,
        "census_counts": census_counts,
        "steps": steps,
    }
    print(f"=== Gate Result: {'PASS' if all_ok else 'FAIL'} in {total_s:.2f}s ===")
    if a.out:
        json.dump(report, open(a.out, "w"), indent=1)
        print("->", a.out)
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
