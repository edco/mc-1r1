#!/usr/bin/env python3
"""Append-only probe journal validator (`docs/kernels/probe_journal.jsonl`).

Checks:
  1. Every line is valid JSON with required fields (`id`, `status`).
  2. Every `done` row has valid `seed` (8 floats) and `out` (non-empty list of
     `[ieee_u32, raw_u32]` pairs).
  3. Zero NEW duplicate `done` IDs beyond the grandfathered historical list
     (`docs/kernels/journal_dup_allowlist.json`, 28 pre-existing macph rows
     from 2026-12-12 that cannot be deleted under the append-only law).

Usage:
    python3 tools/validate_journal.py [--journal PATH] [--allowlist PATH]
"""
import argparse
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
DEFAULT_JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
DEFAULT_ALLOWLIST = os.path.join(ROOT, "docs", "kernels", "journal_dup_allowlist.json")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--journal", default=DEFAULT_JOURNAL)
    ap.add_argument("--allowlist", default=DEFAULT_ALLOWLIST)
    a = ap.parse_args()

    allow = {}
    if os.path.exists(a.allowlist):
        allow = json.load(open(a.allowlist)).get("grandfathered_done_dups", {})

    errors = []
    done_counts = collections.Counter()
    statuses = collections.Counter()
    n_rows = 0

    with open(a.journal) as f:
        for lineno, line in enumerate(f, 1):
            n_rows += 1
            try:
                rec = json.loads(line)
            except json.JSONDecodeError as exc:
                errors.append(f"L{lineno}: invalid JSON: {exc}")
                continue
            rid = rec.get("id")
            st = rec.get("status")
            if not isinstance(rid, str) or not rid:
                errors.append(f"L{lineno}: missing/invalid id")
            if not isinstance(st, str) or not st:
                errors.append(f"L{lineno}: missing/invalid status")
            statuses[st] += 1
            if st == "done":
                done_counts[rid] += 1
                seed = rec.get("seed")
                out = rec.get("out")
                if not isinstance(seed, list) or len(seed) != 8:
                    errors.append(f"L{lineno} ({rid}): seed must be list of 8")
                if (not isinstance(out, list) or not out
                        or not all(isinstance(p, list) and len(p) == 2 for p in out)):
                    errors.append(f"L{lineno} ({rid}): out must be list of [ieee, raw]")

    new_dups = []
    for rid, cnt in sorted(done_counts.items()):
        if cnt > 1:
            allowed = allow.get(rid, 1)
            if cnt > allowed:
                new_dups.append((rid, cnt, allowed))

    if new_dups:
        for rid, cnt, allowed in new_dups[:20]:
            errors.append(f"NEW duplicate done ID: {rid} (count={cnt}, allowed={allowed})")

    print(f"journal: {n_rows} rows | statuses={dict(statuses)} | "
          f"unique_done={len(done_counts)} | grandfathered_dups={len(allow)} | "
          f"new_dups={len(new_dups)} | errors={len(errors)}")
    if errors:
        for e in errors[:20]:
            print("  ERROR:", e)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
