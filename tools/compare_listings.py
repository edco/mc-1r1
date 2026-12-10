#!/usr/bin/env python3
"""Listing-manifest comparison: the per-segment byte-identity law, as a gate.

A grammar step (isa.json schema, disasm floor) must change NOTHING about the
listings until a table entry uses the new grammar. This tool lists every
loader-catalog segment with a given (asm tree, isa.json) pair, hashes each
listing, and compares two runs:

  compatibility proof (grammar-only step):
      old asm tree + current isa.json  ==  new asm tree + current isa.json
  census delta of a promotion:
      current asm tree + isa before  vs  current asm tree + isa after
      (the per-line diff of the two manifests, with the moved listing lines)

    python3 tools/compare_listings.py --a ASM_TREE:ISA_PATH --b ASM_TREE:ISA_PATH
        [--out FILE]

ASM_TREE may be "current" (the live roland-plugout-reveng/asm). Writes a JSON
report {segments, identical, differing: [seg...]}; exit 0 iff identical.
"""
import argparse
import hashlib
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")

_WORKER = r"""
import sys, json, hashlib
sys.path.insert(0, %r)          # the asm tree under test (first)
sys.path.insert(0, %r)          # mc-1r1/tools (gen_prog_golden)
import isa, disasm
from gen_prog_golden import program_insns
segs = [p["id"] for p in json.load(open(%r))]
out = []
for seg in segs:
    try:
        ins = program_insns(seg)
    except StopIteration:
        continue
    words = [w for x in ins for w in x]
    if not words:
        continue
    table = isa.Table.load(%r)
    text, _ = disasm.program(words, table, "SEG%%d" %% seg)
    out.append((seg, hashlib.sha256(text.encode()).hexdigest()))
print(json.dumps(out))
"""


def manifest(asm_tree, isa_path):
    """seg -> listing sha256, computed in a subprocess on the given asm tree"""
    src = _WORKER % (asm_tree, HERE, PROGRAMS, isa_path)
    r = subprocess.run([sys.executable, "-W", "ignore", "-c", src],
                       capture_output=True, text=True)
    if r.returncode:
        raise SystemExit("worker failed on %s:%s\n%s" % (asm_tree, isa_path, r.stderr[-2000:]))
    return dict(json.loads(r.stdout))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--a", required=True, help="ASM_TREE:ISA_PATH")
    ap.add_argument("--b", required=True, help="ASM_TREE:ISA_PATH")
    ap.add_argument("--out", default="/tmp/opencode/g95/listing_manifest.json")
    args = ap.parse_args()

    def split(spec):
        tree, isa_path = spec.rsplit(":", 1)
        tree = os.path.join(RPR, "asm") if tree == "current" else tree
        return tree, isa_path

    tree_a, isa_a = split(args.a)
    tree_b, isa_b = split(args.b)
    ma, mb = manifest(tree_a, isa_a), manifest(tree_b, isa_b)
    segs = sorted(set(ma) | set(mb))
    differing = [s for s in segs if ma.get(s) != mb.get(s)]
    report = {"a": args.a, "b": args.b, "segments": len(segs),
              "identical": len(segs) - len(differing), "differing": differing}
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    json.dump({"report": report, "manifest_a": ma, "manifest_b": mb},
              open(args.out, "w"), indent=1)
    print("segments:", len(segs), "identical:", report["identical"],
          "differing:", len(differing), differing[:20])
    print("report ->", args.out)
    return 0 if not differing else 1


if __name__ == "__main__":
    sys.exit(main())
