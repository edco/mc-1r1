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
import argparse
import collections
import hashlib
import json
import multiprocessing as mp
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "examples/from_scratch/emu"))
sys.path.insert(0, os.path.join(RPR, "examples/from_scratch/re"))
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)

import isa, disasm, asm  # noqa: E402
from gen_prog_golden import program_insns  # noqa: E402
from check_promotion_partition import parse_listing  # noqa: E402

OUT = os.path.join(ROOT, "docs", "kernels", "roundtrip_census.json")
PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")

_WORKER = {}


def _status_line(text):
    for l in text.splitlines():
        if l.startswith("; status:"):
            return l
    return ""


def classes_of(words):
    return {w >> 5 for w in words}


def _init_worker():
    _WORKER["table"] = isa.Table.load()
    _WORKER["table_off"] = isa.Table.load(quarantine="off")
    _WORKER["known"] = (
        set(c for c in _WORKER["table"].class_ids())
        if hasattr(_WORKER["table"], "class_ids")
        else set(
            int(k, 16)
            for k in json.load(open(os.path.join(RPR, "asm/isa.json")))["classes"]
            if not k.startswith("$")
        )
    )


def _check_seg(seg):
    try:
        ins = program_insns(seg)
    except StopIteration:
        return None
    words = [w for x in ins for w in x]
    if not words:
        return None
    table = _WORKER["table"]
    table_off = _WORKER["table_off"]
    known = _WORKER["known"]
    cls = classes_of(words)
    text, _rep = disasm.program(words, table, f"SEG{seg}")
    text_off, _ = disasm.program(words, table_off, f"SEG{seg}")
    st_off = collections.Counter()
    for m in re.finditer(r"(\w+) (\d+)", _status_line(text_off)):
        st_off[m.group(1)] += int(m.group(2))
    n_raw = sum(1 for l in text.splitlines() if l.strip().startswith("raw "))
    st_all = collections.Counter()
    for m in re.finditer(r"(\w+) (\d+)", _status_line(text)):
        st_all[m.group(1)] += int(m.group(2))
    by_cl = {}
    for rec in parse_listing(text):
        _pin, _free, _slot, _text, st, ins_w = rec
        if st == "words":
            continue
        key = "%04x/%d" % (ins_w[0] >> 5, (ins_w[0] & 0x1F) - 1)
        by_cl.setdefault(key, collections.Counter())[st] += 1
    a = asm.Assembler(table, allow_inferred=True)
    r = a.assemble(text)
    if r.rejected:
        bucket = "rejected"
    elif r.words == words:
        bucket = "identical"
    elif len(r.words) != len(words):
        bucket = "length"
    else:
        bucket = "value"
    fail_cls = list(cls - known) if (n_raw or bucket != "identical") else []
    return (seg, len(words), list(cls), bucket, bool(n_raw), fail_cls,
            dict(st_all), dict(st_off), {k: dict(v) for k, v in by_cl.items()})


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    ap.add_argument("--out", default=OUT)
    ap.add_argument("--verbose", action="store_true")
    args = ap.parse_args()

    isa_sha = hashlib.sha256(
        open(os.path.join(RPR, "asm", "isa.json"), "rb").read()
    ).hexdigest()[:16]
    segs = [p["id"] for p in json.load(open(PROGRAMS))]

    census = {"identical": [], "value": [], "length": [], "rejected": [],
              "decode-gap": [], "no-syntax": []}
    status_all = collections.Counter()
    status_off = collections.Counter()
    status_by_class_len = {}
    cls_fail = collections.Counter()
    cls_all = collections.Counter()

    if args.jobs <= 1:
        _init_worker()
        rows = [_check_seg(s) for s in segs]
    else:
        with mp.Pool(args.jobs, initializer=_init_worker) as pool:
            rows = pool.map(_check_seg, segs, chunksize=8)

    for row in rows:
        if row is None:
            continue
        seg, nwords, cls_list, bucket, has_raw, fail_cls, st_all, st_off, by_cl = row
        for c in cls_list:
            cls_all[c] += 1
        status_all.update(st_all)
        status_off.update(st_off)
        for k, v in by_cl.items():
            status_by_class_len.setdefault(k, collections.Counter()).update(v)
        if has_raw:
            census["no-syntax"].append(seg)
            for c in fail_cls:
                cls_fail[c] += 1
        census[bucket].append(seg)
        if bucket != "identical":
            for c in fail_cls:
                cls_fail[c] += 1
        if args.verbose:
            print(seg, nwords, flush=True)

    total = sum(len(v) for v in census.values())
    per_len_total = collections.Counter()
    for c in status_by_class_len.values():
        per_len_total.update(c)
    if dict(per_len_total) != dict(status_all):
        raise SystemExit("status_by_class_len total %r != status_instructions %r"
                         % (dict(per_len_total), dict(status_all)))
    json.dump({"isa_sha": isa_sha,
               "total": total,
               "counts": {k: len(v) for k, v in census.items()},
               "status_instructions": dict(status_all),
               "status_instructions_quarantine_off": dict(status_off),
               "status_by_class_len": {k: dict(v)
                                       for k, v in sorted(status_by_class_len.items())},
               "segments": census,
               "class_fail": {hex(c): n for c, n in cls_fail.most_common()},
               "class_all": {hex(c): n for c, n in cls_all.most_common()}},
              open(args.out, "w"), indent=1)
    print("counts:", {k: len(v) for k, v in census.items()})
    print("instruction listing status:", dict(status_all))
    print("quarantine-off (evidence-only) status:", dict(status_off))
    print("report ->", args.out)


if __name__ == "__main__":
    main()
