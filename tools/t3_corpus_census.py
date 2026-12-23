#!/usr/bin/env python3
"""T3 corpus census: every stock mnemonic x isa.json status x bridge policy,
aggregated over ALL segments, to set promotion priority (which lift_only /
soft-op families have real vendor users, and where)."""
from __future__ import annotations

import json
import re
import sys
import tomllib
from collections import Counter, defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2] if False else Path("/home/ecoffey/dev/reverse-engineering/mc101")
sys.path.insert(0, str(REPO / "roland-plugout-reveng" / "asm"))
sys.path.insert(0, str(REPO / "mc-1r1" / "tools"))

import isa as dsp_isa  # noqa: E402
import disasm as dsp_disasm  # noqa: E402
from gen_prog_golden import program_insns  # noqa: E402

TABLE = dsp_isa.Table.load(quarantine="off")

# mnemonic -> (family, variant status). isa.Table: forms (families) each
# carry their variants; forms_by_mnemonic maps a mnemonic to its family.
mn2info = {}
for form in TABLE.forms:
    for v in form.variants:
        mn2info[v.mnemonic] = (form.name, v.status)

bridge = tomllib.load(open(REPO / "roland-plugout-reveng/sdk/bmc_edsl/isa_bridge.toml", "rb"))
bpol: dict[str, set] = defaultdict(set)
for r in bridge["rules"]:
    if isinstance(r, dict) and "mnemonic" in r:
        bpol[r["mnemonic"]].add(r.get("policy", "both"))

nprog = json.load(open(REPO / "mc-1r1/dsp-model/kernels/programs.json"))
seg_ids = sorted({p["id"] for p in nprog})

import concurrent.futures  # noqa: E402


def scan(seg):
    try:
        insns = program_insns(seg)
    except Exception:
        return seg, Counter()
    cnt = Counter()
    for ins in insns:
        d = dsp_disasm.disassemble_insn(TABLE, ins)
        for o in d.text.split(" | "):
            t = re.match(r"([a-z0-9_]+)", o.strip())
            if not t:
                continue
            name = t.group(1)
            if name not in mn2info:
                name = "raw"
            cnt[name] += 1
    return seg, cnt


mnem = Counter()          # mnemonic -> occurrences (all segments)
seg_hits = defaultdict(set)  # mnemonic -> segments using it
for seg, cnt in map(scan, seg_ids):
    for name, c in cnt.items():
        mnem[name] += c
        seg_hits[name].add(seg)

soft = {"inferred", "fitted", "unknown", "raw"}
print(f"segments decoded: {len(seg_ids)}")
print(f'{"mnemonic":16s} {"count":>7s} {"segs":>5s}  isa(family:status)  bridge-policy')
rows = []
for name, c in mnem.most_common():
    fam, status = mn2info.get(name, ("raw", "raw"))
    pols = bpol.get(name)
    tag = "NO-ENTRY" if not pols else ("both" if pols == {"both"} else ",".join(sorted(pols)))
    rows.append((name, c, len(seg_hits[name]), f"{fam}:{status}", tag))
for name, c, ns, isat, tag in rows:
    flag = ""
    fam, status = mn2info.get(name, ("raw", "raw"))
    if fam == "raw" or status in soft:
        flag += " SOFT"
    if tag not in ("both", "NO-ENTRY") and "lift_only" in tag:
        flag += " LIFT_ONLY"
    print(f"{name:16s} {c:7d} {ns:5d}  {isat:24s}  {tag:22s}{flag}")

print()
print("=== priority: non-both policies WITH stock users, ranked by occurrences ===")
for name, c, ns, isat, tag in rows:
    if tag in ("NO-ENTRY", "both"):
        continue
    print(f"  {name:16s} x{c:6d} in {ns:3d} segs  bridge[{tag}]  isa[{isat}]")
