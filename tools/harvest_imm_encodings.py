#!/usr/bin/env python3
"""Harvest PROVEN immediate encodings: bit patterns that the device's
own programs render as a decimal immediate at a given slot field.

A staged probe immediate must be bits the DECODER reads back as the
value we claim (the generator asserts this per probe word); the safest
staging material is encodings the corpus itself uses. For every slot
field (S:W) we record value -> cell bits, proven by a real corpus
instruction decoding through the real table.

Output: docs/kernels/imm_encodings.json
        { "S:W": { value: [cell words...], ... } }
"""
import argparse
import collections
import concurrent.futures
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
OUT = os.path.join(ROOT, "docs", "kernels", "imm_encodings.json")
ARGS = {}

TOK = re.compile(r"#(-?\d+(?:\.\d+)?)(?:@(\d+))?(?::(\d+))?")


def _init():
    sys_path_insert()
    import isa, disasm                       # noqa: F401,E402
    ARGS["disasm"] = disasm
    ARGS["table"] = isa.Table.load(quarantine="off")
    from gen_prog_golden import program_insns
    ARGS["program_insns"] = program_insns


def sys_path_insert():
    import sys
    sys.path.insert(0, os.path.join(RPR, "asm"))
    sys.path.insert(0, HERE)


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
            if dec.status != "raw":
                for m in TOK.finditer(dec.text):
                    val = m.group(1)
                    if "raw." in dec.text[m.start():m.start() + 9]:
                        continue
                    s = int(m.group(2) or 0)
                    w = int(m.group(3) or 32)
                    if s >= len(ins):
                        continue
                    cell = ([ins[s], ins[s + 1]] if w in (32, 24)
                            and s + 1 < len(ins) else [ins[s]])
                    out.append(("%d:%d" % (s, w), float(val), cell))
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
    enc = collections.defaultdict(dict)
    for key, val, cell in rows:
        enc[key].setdefault(val, cell)
    out = {k: {repr(v): c for v, c in sorted(d.items())}
           for k, d in sorted(enc.items())}
    json.dump(out, open(OUT, "w"), indent=1)
    for k in sorted(out, key=lambda k: (len(k), k)):
        vals = sorted(float(v) for v in out[k])
        print("%-6s %3d proven values, span %g .. %g"
              % (k, len(vals), vals[0], vals[-1]))


if __name__ == "__main__":
    main()
