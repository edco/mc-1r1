#!/usr/bin/env python3
"""Offline kernel scan: coefficient-bank feeds in the real corpus.

Tests the P6-MACPH5 hidden-plane hypothesis (RECORDED as hypothesis,
2026-12-13: the c0y/c2r plane is a DSP data-bank cell, fed by the
`ld rN, [AAAA]@B` co-unit; the probe rig has no bank-write channel)
against the captured program corpus - zero bench:

  P1 (kernel corroboration): a segment that executes a bank-fed MAC
     form should contain a store into the SAME [AAAA]@B cell (the
     coefficient is patchable state written by the program).
  P2 (source-select correlation): the MAC FORMS whose co set carries
     a bank load should line up with the INFERRED floors (plane
     carriers the rig cannot drive); forms with no bank load should
     line up with the MEASURED floors (register-fed, preloadable).

Output: docs/kernels/bank_feeds.json
  feeds: per mnemonic -> {segs, cells [(addr,bank)], store_to_cell_segs,
          store_before_use_segs}
  form_status: each mnemonic's cohort status for the correlation view.

Usage: python3 tools/scan_bank_feeds.py [--jobs N]
"""
import collections
import concurrent.futures
import hashlib
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
OUT = os.path.join(ROOT, "docs", "kernels", "bank_feeds.json")
ARGS = {}

CELL_RE = re.compile(r"\[([0-9a-fA-F]{3,4})\]@(\d+)")
# instruction lines: "mnem ops | co | co" (kernel_stats op-split law)
CO_LOAD = ("ld", "lds", "ldd")


def _init(quarantine):
    sys.path.insert(0, os.path.join(RPR, "asm"))
    sys.path.insert(0, HERE)
    import isa, disasm                        # noqa: F401,E402
    from gen_prog_golden import program_insns
    ARGS["disasm"] = disasm
    ARGS["table"] = isa.Table.load(quarantine=quarantine)
    ARGS["program_insns"] = program_insns


def _scan(seg):
    disasm, table = ARGS["disasm"], ARGS["table"]
    ins = list(ARGS["program_insns"](seg))
    words = [w for x in ins for w in x]
    text, rep = disasm.program(words, table, "SEG%s" % seg)
    events = []          # (insn_index, mnem, kind, addr, bank, reg)
    idx = -1
    for line in text.splitlines():
        t = line.strip()
        if t.startswith((";", ".class", ".free", ".slot", ".words", "raw ")) \
                or not t:
            continue
        idx += 1
        head = t.split(" ; ")[0]
        parts = [p.strip() for p in head.split(" | ")]
        mnem = parts[0].split()[0] if parts[0] else ""
        for co in parts[1:]:
            m = CELL_RE.search(co)
            if not m:
                continue
            kind = co.split()[0] if co.split() else ""
            reg = ""
            mm = re.match(r"(?:ld|st)\w*\s+r(\d+)", co)
            if mm:
                reg = "r" + mm.group(1)
            events.append((idx, mnem, kind, m.group(1).lower(),
                           int(m.group(2)), reg))
    return events


def main():
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--jobs", type=int, default=os.cpu_count())
    ap.add_argument("--quarantine", choices=("on", "off"), default="off")
    args = ap.parse_args()
    progs = json.load(open(os.path.join(ROOT, "dsp-model", "kernels",
                                        "programs.json")))
    seg_ids = [p["id"] for p in progs]
    with concurrent.futures.ProcessPoolExecutor(
            max_workers=max(1, args.jobs), initializer=_init,
            initargs=(args.quarantine,)) as ex:
        all_events = list(ex.map(_scan, seg_ids))

    seg_of = {s: ev for s, ev in zip(seg_ids, all_events)}
    feeds = collections.defaultdict(lambda: {
        "segs": set(), "cells": set(), "n_ops": 0,
        "store_to_cell_segs": set(), "store_before_use_segs": set(),
        "store_same_insn_segs": set()})
    all_stores = collections.defaultdict(set)   # (addr,bank) -> segs
    for seg, ev in seg_of.items():
        stores = [(i, a, b) for (i, m, k, a, b, r) in ev
                  if k.startswith("st") and "pc" not in k]
        for (i, a, b) in stores:
            all_stores[(a, b)].add(seg)
        for (i, m, k, a, b, r) in ev:
            if k.startswith(CO_LOAD) or (k.startswith("ld")):
                f = feeds[m]
                f["segs"].add(seg)
                f["cells"].add((a, b))
                f["n_ops"] += 1
                if seg in all_stores[(a, b)]:
                    f["store_to_cell_segs"].add(seg)
                    if any(si < i for (si, sa, sb) in stores
                           if (sa, sb) == (a, b)):
                        f["store_before_use_segs"].add(seg)
                    if any(si == i for (si, sa, sb) in stores
                           if (sa, sb) == (a, b)):
                        f["store_same_insn_segs"].add(seg)

    # cohort status join (for the correlation view)
    cpath = os.path.join(ROOT, "docs", "kernels", "softop_cohort.json")
    fam = {}
    if os.path.exists(cpath):
        fam = json.load(open(cpath)).get("families", {})

    isa_sha = hashlib.sha256(
        open(os.path.join(RPR, "asm", "isa.json"), "rb").read()
    ).hexdigest()[:16]
    out = {"isa_sha": isa_sha,
           "quarantine": args.quarantine,
           "note": "kernel-level test of the coefficient-bank "
         "hypothesis (P1 store-to-cell; P2 feed/status correlation)",
           "feeds": {m: {"segs": len(v["segs"]),
                         "cells": sorted("%s@%d" % c for c in v["cells"]),
                         "n_loads": v["n_ops"],
                         "store_to_cell_segs": len(v["store_to_cell_segs"]),
                         "store_before_use_segs":
                             len(v["store_before_use_segs"]),
                         "store_same_insn_segs":
                             len(v["store_same_insn_segs"]),
                         "cohort_status": fam.get(m, {}).get(
                             "status", "n/a")}
                   for m, v in sorted(feeds.items())}}
    with open(OUT, "w") as f:
        json.dump(out, f, indent=1)
    print("-> %s" % OUT)
    hdr = ("%-18s %-10s %5s %5s %6s %6s %6s  %s"
           % ("mnemonic", "cohort", "segs", "ld", "st->cell", "st<b4",
              "st@ins", "cells"))
    print(hdr)
    for m, v in out["feeds"].items():
        print("%-18s %-10s %5d %5d %6d %6d %6d  %s"
              % (m, v["cohort_status"], v["segs"], v["n_loads"],
                 v["store_to_cell_segs"], v["store_before_use_segs"],
                 v["store_same_insn_segs"], ",".join(v["cells"][:4])))


if __name__ == "__main__":
    main()
