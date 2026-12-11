#!/usr/bin/env python3
"""G9.5 raw-tail taxonomy: WHY does each raw line stay raw?

The census says 5,039 listing lines are `raw` (byte-copy). The kernel docs
record three buckets (handwritten-class-tail / fitted-reassembly-fail /
thin residue), but a bucket is not a cause. This tool gets the cause: for
every raw instruction of the 1,561-segment listing, run `disasm`'s unit
decode; if the units decode, run the listing's own reassembly check
(`assembles_to`, the honesty gate) and record the assembler's error.

Output: docs/kernels/raw_tail_taxonomy.json — per reason:
  {reason: {count, example, classes: {cls/len: count}}}

Reasons: the disasm decode reason (decode never reached the assembler),
the assembler's AsmError message (decode ok, reassembly rejected), or
`word-diff` (assembles to different words: field-model gap).
"""
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)
import isa          # noqa: E402
import disasm       # noqa: E402
import asm as asmmod  # noqa: E402
from gen_prog_golden import program_insns  # noqa: E402

PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")
OUT = os.path.join(ROOT, "docs", "kernels", "raw_tail_taxonomy.json")


def normalize(msg):
    """collapse an AsmError to a canonical cause key"""
    import re
    m = re.search(r"register out of range: '(-?r\d+)'", msg)
    if m:
        return "register-out-of-range %s" % m.group(1)
    m = re.search(r"mnemonic \S+", msg)
    if m:
        return m.group(0)
    return msg.split(";")[0].split(":")[0][:90]


def main():
    qoff = "--quarantine-off" in sys.argv
    table = isa.Table.load(quarantine="off" if qoff else "keep")
    reasons = collections.Counter()
    per_class = collections.defaultdict(collections.Counter)
    example = {}
    n_raw = n_tot = 0
    for p in json.load(open(PROGRAMS)):
        for ins in program_insns(p["id"]):
            n_tot += 1
            key = "%04x/%d" % (ins[0] >> 5, len(ins) - 1)
            if len(ins) == 1:
                continue      # program() lists 1-word units as exact no-ops
            # the census's per-line status, mirrored (disasm.program loop):
            # the listing's gate is the PINNED one (program() knows the class;
            # `assembles_to` without pin is the stricter listing-identity
            # check, not a status cause), so probe the pin form
            dec = disasm.disassemble_insn(table, ins)
            if dec.status != "raw" and disasm.assembles_to(
                    table, dec.text, ins, dec.free, pin=ins[0] >> 5,
                    slots=dec.slots):
                continue        # the line lists decoded: not in the tail
            n_raw += 1
            if dec.status == "raw":
                r = "decode: " + normalize(dec.reason or "?")
            else:
                # capture the assembler's error for the pinned line
                lines = [".class %#06x" % (ins[0] >> 5)]
                lines += [".free @%d %#06x" % (k + 1, m) for k, m in dec.free]
                lines += [".slot @%d %04x" % (k, v) for k, v in dec.slots]
                lines.append(dec.text)
                try:
                    rep = asmmod.Assembler(table, allow_inferred=True).assemble(
                        "\n".join(lines))
                    if rep.words == list(ins):
                        r = "pin-assembles (ambiguity)"
                    else:
                        diffs = sorted({i for i, (a, b) in enumerate(zip(ins, rep.words))
                                        if a != b})
                        r = "word-diff slots %s" % diffs[:4]
                        if rep.errors:
                            r = "assemble-error: " + normalize(str(rep.errors[0][1]))
                except asmmod.AsmError as e:
                    r = "assemble-error: " + normalize(str(e))
            reasons[r] += 1
            per_class[r][key] += 1
            example.setdefault(r, (p["id"], " ".join("%04x" % w for w in ins[:6])))
    report = {r: {"count": n, "classes": dict(per_class[r].most_common(6)),
                 "example_seg": example[r][0], "example_words": example[r][1]}
              for r, n in reasons.most_common()}
    json.dump({"n_raw": n_raw, "grammar": "quarantine-off" if qoff else "full", "reasons": report}, open(OUT, "w"), indent=1)
    print("raw insns probed:", n_raw)
    for r, n in reasons.most_common(25):
        print("%6d  %s" % (n, r[:100]))
    print("report ->", OUT)


if __name__ == "__main__":
    main()
