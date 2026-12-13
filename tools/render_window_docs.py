#!/usr/bin/env python3
"""Render append-only window documentation from a canonical verdict JSON.

Eliminates 5-way manual prose sync across:
  - docs/KERNELS-SURVEY-1.md   (auto-numbered `## N.` section)
  - docs/kernels/ISA-GAPS.md   (dated disposition addendum)
  - docs/kernels/NEXT-OP-K.md  (results addendum)
  - stdout                     (commit message template)

Strict append-only guard: refuses to duplicate a window tag already present in
a target doc. Defaults to `--dry` (stdout preview); pass `--apply` to append.

Canonical verdict JSON schema (schema_ver: 1):
{
  "schema_ver": 1,
  "window": "P6-MACP9",
  "date": "2026-12-14",
  "title": "short headline",
  "brief": "docs/kernels/NEXT-OP-6.md",
  "isa_sha_before": "...",
  "isa_sha_after": "...",
  "rows_benched": 42,
  "crashes": 0,
  "journal_range": "4051 -> 4093",
  "gates": [{"id": "G1", "acceptance": "...", "observed": "...", "passed": true, "disposition": "RECORDED"}],
  "laws": ["..."],
  "lattice": {"vectors": 380, "survivors_before": 8, "survivors_after": 1, "notes": "..."},
  "promotions": [{"family": "cond", "ops": 7126, "from": "measured", "to": "exact", "protocol_ok": true}],
  "next": ["..."]
}

Usage:
    python3 tools/render_window_docs.py --verdict docs/kernels/p6_macp9_verdict.json --dry
    python3 tools/render_window_docs.py --verdict docs/kernels/p6_macp9_verdict.json --apply
"""
import argparse
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SURVEY = os.path.join(ROOT, "docs", "KERNELS-SURVEY-1.md")
ISA_GAPS = os.path.join(ROOT, "docs", "kernels", "ISA-GAPS.md")


def validate_verdict(v):
    required = ("window", "date")
    missing = [k for k in required if not v.get(k)]
    if missing:
        raise SystemExit(f"verdict missing required keys: {missing}")


def next_survey_num(path=SURVEY):
    nums = [int(m.group(1)) for m in re.finditer(r"^## (\d+)\.", open(path).read(), re.M)]
    return (max(nums) + 1) if nums else 1


def format_gates(gates):
    lines = []
    if isinstance(gates, list):
        for g in gates:
            st = "PASS" if g.get("passed") else "FAIL"
            disp = f" [{g['disposition']}]" if g.get("disposition") else ""
            lines.append(f"  - **{g['id']} ({st}{disp}):** {g.get('observed', '')}")
    elif isinstance(gates, dict):
        for k, val in gates.items():
            lines.append(f"  - **{k}:** {val}")
    return lines


def render_survey_section(v, sec_num):
    win, date = v["window"], v["date"]
    title = v.get("title") or win
    lines = [f"## {sec_num}. {win}: {title} ({date})", ""]
    if v.get("brief"):
        lines.append(f"Brief: `{v['brief']}`. Rows benched: {v.get('rows_benched', '?')} "
                     f"(crashes: {v.get('crashes', 0)}, journal: {v.get('journal_range', '?')}).")
        lines.append("")
    if v.get("laws"):
        lines.append("- **Laws / findings:**")
        for item in v["laws"]:
            lines.append(f"  - {item}")
    if v.get("gates"):
        lines.append("- **Pre-registered gates:**")
        lines.extend(format_gates(v["gates"]))
    if v.get("lattice"):
        lat = v["lattice"]
        lines.append(f"- **Lattice:** {json.dumps(lat)}")
    if v.get("promotions"):
        lines.append("- **Promotions:**")
        for p in v["promotions"]:
            lines.append(f"  - `{p.get('family')}` ({p.get('ops', '?')} ops): "
                         f"{p.get('from', '?')} -> {p.get('to', '?')} "
                         f"(protocol_ok={p.get('protocol_ok')})")
    if v.get("next"):
        lines.append("- **Next:** " + "; ".join(str(x) for x in v["next"]))
    lines.append("")
    return "\n".join(lines)


def render_isagaps_addendum(v):
    win, date = v["window"], v["date"]
    title = v.get("title") or win
    lines = [f"## Addendum {date} ({win}) — {title}", ""]
    for item in v.get("laws", []):
        lines.append(f"- {item}")
    for line in format_gates(v.get("gates", [])):
        lines.append(line.lstrip())
    for p in v.get("promotions", []):
        lines.append(f"- **Promoted:** `{p.get('family')}` ({p.get('ops', '?')} ops) "
                     f"{p.get('from')} -> {p.get('to')}.")
    lines.append("")
    return "\n".join(lines)


def render_commit_msg(v):
    win, date = v["window"], v["date"]
    title = v.get("title") or win
    lines = [
        f"{win}: {title}",
        "",
        f"Date: {date} | Brief: {v.get('brief', 'n/a')} | "
        f"Rows benched: {v.get('rows_benched', '?')} (crashes: {v.get('crashes', 0)})",
        f"Journal: {v.get('journal_range', '?')} | "
        f"ISA SHA: {v.get('isa_sha_before', '?')} -> {v.get('isa_sha_after', '?')}",
    ]
    if v.get("gates"):
        lines.append("")
        lines.append("Gates:")
        lines.extend(format_gates(v["gates"]))
    if v.get("promotions"):
        lines.append("")
        lines.append("Promotions:")
        for p in v["promotions"]:
            lines.append(f"  - {p.get('family')}: {p.get('from')} -> {p.get('to')} ({p.get('ops')} ops)")
    return "\n".join(lines)


def safe_append(path, marker, text):
    existing = open(path).read() if os.path.exists(path) else ""
    if marker in existing:
        print(f"  [SKIP] {os.path.relpath(path, ROOT)} already contains {marker!r}")
        return False
    with open(path, "a") as f:
        if existing and not existing.endswith("\n\n"):
            f.write("\n" if existing.endswith("\n") else "\n\n")
        f.write(text)
    print(f"  [APPEND] {os.path.relpath(path, ROOT)}")
    return True


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--verdict", required=True, help="path to verdict JSON")
    ap.add_argument("--apply", action="store_true", help="append to docs (default: dry preview)")
    a = ap.parse_args()

    v = json.load(open(a.verdict))
    validate_verdict(v)
    sec_num = next_survey_num()
    survey_md = render_survey_section(v, sec_num)
    gaps_md = render_isagaps_addendum(v)
    commit_msg = render_commit_msg(v)

    if not a.apply:
        print("=== DRY PREVIEW: KERNELS-SURVEY-1.md ===")
        print(survey_md)
        print("=== DRY PREVIEW: ISA-GAPS.md ===")
        print(gaps_md)
        print("=== COMMIT MESSAGE TEMPLATE ===")
        print(commit_msg)
        return 0

    tag = v["window"]
    safe_append(SURVEY, f". {tag}:", survey_md)
    safe_append(ISA_GAPS, f"({tag})", gaps_md)
    brief = v.get("brief")
    if brief:
        bpath = os.path.join(ROOT, brief)
        if os.path.exists(bpath):
            safe_append(bpath, f"— {tag}", f"\n---\n\n## Results ({v['date']}) — {tag}\n\n" + gaps_md)
    print("\n=== COMMIT MESSAGE TEMPLATE ===")
    print(commit_msg)
    return 0


if __name__ == "__main__":
    sys.exit(main())
