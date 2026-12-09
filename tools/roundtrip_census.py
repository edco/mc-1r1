#!/usr/bin/env python3
"""Loader-catalog round-trip census (decode -> listing -> re-encode).

For every segment: words -> `disasm.program` (the asm-table listing) ->
`asm.Assembler(allow_inferred=True)` -> compare words. This measures the
emitter (compiler) coverage of the classes the decoder (dspcomp + 120
inferred templates) accepts:

  identical  re-encode reproduces every word (full round-trip)
  value      a word differs (slot/operand assignment gap)
  length     word count differs (sizing gap)
  rejected   the assembler refused lines (no syntax: decode-only classes)
  no-syntax  segments whose listing carries `.class` + `raw <words>`
             pass-through (classes with no mnemonic syntax); these are
             counted by round-trip outcome like the rest — the assembler
             replays raw lines verbatim, so they stay byte-identical

Writes `docs/kernels/roundtrip_census.json` and prints a summary.

    python3 tools/roundtrip_census.py
"""
import sys, os, re, json, collections

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = "/home/ecoffey/dev/reverse-engineering/mc101/roland-plugout-reveng"
sys.path.insert(0, os.path.join(RPR, "examples/from_scratch/emu"))
sys.path.insert(0, os.path.join(RPR, "examples/from_scratch/re"))
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)

import isa, disasm, asm  # noqa: E402
from gen_prog_golden import program_insns  # noqa: E402

OUT = os.path.join(ROOT, "docs", "kernels", "roundtrip_census.json")
PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")


def _status_line(text):
    for l in text.splitlines():
        if l.startswith("; status:"):
            return l
    return ""


def classes_of(words):
    return {w >> 5 for w in words}


def main():
    table = isa.Table.load()
    known = set(c for c in table.class_ids()) if hasattr(table, "class_ids") \
        else set(int(k, 16) for k in json.load(
            open(os.path.join(RPR, "asm/isa.json")))["classes"]
            if not k.startswith("$"))
    census = {"identical": [], "value": [], "length": [], "rejected": [],
              "decode-gap": [], "no-syntax": []}
    status_all = collections.Counter()  # listing status -> instruction count
    cls_fail = collections.Counter()   # class -> segments failing round-trip
    cls_all = collections.Counter()    # class -> segments using it
    for p in json.load(open(PROGRAMS)):
        seg = p["id"]
        try:
            ins = program_insns(seg)
        except StopIteration:
            continue
        words = [w for x in ins for w in x]
        if not words:
            continue
        cls = classes_of(words)
        for c in cls:
            cls_all[c] += 1
        text, rep = disasm.program(words, table, f"SEG{seg}")
        # disasm marks classes it has no syntax for as `.class 0xNNNN` +
        # `raw <words>` lines; `; status: exact n, measured n, ...` in the
        # header counts the per-instruction listing status
        n_raw = sum(1 for l in text.splitlines() if l.strip().startswith("raw "))
        for m in re.finditer(r"(\w+) (\d+)", _status_line(text)):
            status_all[m.group(1)] += int(m.group(2))
        if n_raw:
            census["no-syntax"].append(seg)
            for c in cls - known:
                cls_fail[c] += 1
        a = asm.Assembler(table, allow_inferred=True)
        r = a.assemble(text)
        if r.rejected:
            census["rejected"].append(seg)
            for c in cls - known:
                cls_fail[c] += 1
        elif r.words == words:
            census["identical"].append(seg)
        elif len(r.words) != len(words):
            census["length"].append(seg)
            for c in cls - known:
                cls_fail[c] += 1
        else:
            census["value"].append(seg)
            for c in cls - known:
                cls_fail[c] += 1
        print(seg, len(words), flush=True)
    total = sum(len(v) for v in census.values())
    json.dump({"total": total,
               "counts": {k: len(v) for k, v in census.items()},
               "status_instructions": dict(status_all),
               "segments": census,
               "class_fail": {hex(c): n for c, n in cls_fail.most_common()},
               "class_all": {hex(c): n for c, n in cls_all.most_common()}},
              open(OUT, "w"), indent=1)
    print("counts:", {k: len(v) for k, v in census.items()})
    print("instruction listing status:", dict(status_all))
    print("report ->", OUT)


if __name__ == "__main__":
    main()
