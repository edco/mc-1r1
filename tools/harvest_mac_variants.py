#!/usr/bin/env python3
"""Harvest real corpus instances (word lists) for mac-family target variants.

Layout facts come FROM THE DISASSEMBLY, not from claims: for each target
mnemonic we record the first corpus instructions that decode to it, with
their exact words and rendered text. gen_probe_macp2.py builds probe
templates from these (co-units rewritten as scratch stores; every probe
word disasm round-trip asserted at generation).
"""
import argparse
import collections
import concurrent.futures
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
OUT = os.path.join(ROOT, "docs", "kernels", "mac_variant_words.json")
ARGS = {}


def _init():
    sys.path.insert(0, os.path.join(RPR, "asm"))
    sys.path.insert(0, HERE)
    import isa, disasm                       # noqa: F401,E402
    ARGS["disasm"] = disasm
    ARGS["table"] = isa.Table.load(quarantine="off")
    from gen_prog_golden import program_insns
    ARGS["program_insns"] = program_insns


def _scan(seg):
    disasm, table = ARGS["disasm"], ARGS["table"]
    out = []
    words = [w for x in ARGS["program_insns"](seg) for w in x]
    i = 0
    while i < len(words):
        n = words[i] & 0x1F
        if n == 0 or i + n > len(words):
            break
        ins = words[i:i + n]
        if n > 1:
            dec = disasm.disassemble_insn(table, ins)
            mn = ""
            if dec.status != "raw":
                for u in dec.text.split(" | "):
                    t = u.split()
                    if t and t[0].rstrip(",;").startswith("mac_"):
                        mn = t[0].rstrip(",;")
                        break
            if mn:
                out.append([seg, mn, ins, dec.text, dec.status])
        i += n
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--jobs", type=int, default=os.cpu_count())
    a = ap.parse_args()
    segs = [p["id"] for p in
            json.load(open(os.path.join(ROOT, "dsp-model", "kernels",
                                        "programs.json")))]
    with concurrent.futures.ProcessPoolExecutor(
            max_workers=a.jobs, initializer=_init) as ex:
        rows = [r for chunk in ex.map(_scan, segs, chunksize=8) for r in chunk]
    by = collections.defaultdict(list)
    for seg, mn, ins, text, st in rows:
        if len(by[mn]) < 4:
            by[mn].append({"seg": seg, "words": ins, "text": text,
                           "status": st})
    json.dump({k: v for k, v in sorted(by.items())}, open(OUT, "w"), indent=1)
    for mn in sorted(by):
        w = by[mn][0]
        print("%-14s n=%d seg%d words=%s\n%15s%s" % (
            mn, len(w["words"]), w["seg"],
            " ".join("%04x" % x for x in w["words"]), " ", w["text"]))


if __name__ == "__main__":
    main()
