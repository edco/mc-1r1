#!/usr/bin/env python3
"""RMW-input legality audit (2026-12-24, cert v2 Test B root cause).

An RMW binding (bridge `dest_read`) writes the result BACK into the input
register, destroying it. Two ops taking RMW encodings on the SAME input value
(k42 stereo L/R lattice pairs sharing a coefficient-page load) make the first
write clobber the second lane's result: measured on silicon as the Test B
lane collapse (0x212d == 0x212e; cert v2 21-cell FAIL). Exemptions (measured
design, not bugs): `f6` shadow-token chains (register NUMBER = shadow slot,
law 25) and complementary pair-conds predicated selects (hardware gates <= 1
write per cc/polarity).

Modes:
  --prog k42_dsp5.prog.json   preflight: count shared RMW-input values and
                              consumers with no non-RMW fallback (the sites
                              the export-side producer-clone pass must cover)
  --asm k42_dsp5.asm.json     post-link: scan the emitted word stream for the
                              collapse signature - two arithmetic RMW ops
                              (ymacd/ymsubd/mad) writing the SAME destination
                              register (legal only between a
                              complementary pair-conds / f6-token pair, not
                              detectable from asm; this scan reports ALL for
                              manual review and fails on same-bundle pairs)

usage: probe_rmw_share.py [--prog PROG] [--asm ASM]
"""
import argparse
import json
import re
from collections import defaultdict
from pathlib import Path

RMW_MNEM = ("ymacd", "ymsubd", "mad")


def audit_prog(prog_path: Path) -> int:
    prog = json.load(open(prog_path))
    tot, nofb = 0, 0
    for bi, blk in enumerate(prog["main"]["blocks"]):
        by = {int(it["inst_id"]): it for it in blk["insts"]}
        users = defaultdict(set)
        for it in blk["insts"]:
            iid = int(it["inst_id"])
            for c in it["candidates"]:
                for p in c.get("rmw_pairs", ()):
                    users[int(p[0])].add(iid)
        for v, iids in users.items():
            if len(iids) < 2:
                continue
            tot += 1
            for iid in iids:
                if not [c for c in by[iid]["candidates"] if not c.get("rmw_pairs")]:
                    nofb += 1
    print(f"{prog_path.name}: shared RMW-input values={tot} consumers-without-fallback={nofb}")
    return 0


def audit_asm(asm_path: Path) -> int:
    a = json.load(open(asm_path))
    bad = 0
    for li, line in enumerate(a["asm"].split("\n")):
        toks = [t.strip() for t in line.strip().split(" | ") if t.strip() and not t.startswith(".")]
        dests = defaultdict(list)
        for t in toks:
            m = re.match(r"(ymacd|ymsubd|mad)\s+r(\d)\b", t)
            if m:
                dests[f"r{m.group(2)}"].append(t)
        for reg, ops in dests.items():
            if len(ops) >= 2:
                print(f"  COLLAPSE line {li}: {len(ops)} ops write {reg} in one bundle: {ops}")
                bad += 1
    print(f"{asm_path.name}: same-bundle RMW dest-collapse sites: {bad}")
    return 1 if bad else 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--prog", type=Path)
    ap.add_argument("--asm", type=Path)
    args = ap.parse_args()
    rc = 0
    if args.prog:
        audit_prog(args.prog)
    if args.asm:
        rc |= audit_asm(args.asm)
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
