#!/usr/bin/env python3
"""G9.5 item 2 — promoted-class collision scan.

A promoted (patterned) class may not OVERLAP the decode set of an existing
class: if words that decode to a measured class also match a promoted class's
pattern at the same length, the listing line of that decode stops assembling
(ambiguous), which breaks the round-trip law. The mask law makes the check
exact: a word matches a pattern iff every `(word & mask) == value` pair holds
(pattern words `null` match anything).

For every (promoted variant, baseline class) pair whose prefixes share the
same letters at the same prefix length (the assembler's multiset law) and
whose lengths intersect, count the corpus words of the baseline class that
match the promoted pattern. Zero = the promoted variant is provably disjoint.
Nonzero = the variant over-claims: it must be strengthened or excluded
(recorded in tools/isa_promotion_residue.json).

    python3 tools/check_promotion_collisions.py [--out FILE]

Writes the per-variant counts as JSON. Exit code: 0 (report only).
"""
import argparse
import json
import multiprocessing as mp
import os
import sys
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)

import isa                                  # noqa: E402
from layout import prefix_length            # noqa: E402
from gen_prog_golden import program_insns   # noqa: E402
from check_promotion_partition import ensure_baseline  # noqa: E402

PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")
BASELINE = "/tmp/opencode/g95/isa-baseline.json"
_COLL_W = {}


def _init_coll_worker(base_path):
    import disasm
    from check_promotion_partition import parse_listing
    _COLL_W["t0"] = isa.Table.load(base_path)
    _COLL_W["disasm"] = disasm
    _COLL_W["parse_listing"] = parse_listing


def collect_words(seg):
    """baseline decode: class -> list of full word lists (decoded insns)"""
    t0 = _COLL_W["t0"]
    disasm = _COLL_W["disasm"]
    parse_listing = _COLL_W["parse_listing"]
    try:
        ins_list = program_insns(seg)
    except StopIteration:
        return {}
    words = [w for x in ins_list for w in x]
    text, _ = disasm.program(words, t0, "SEG%d" % seg)
    out = defaultdict(list)
    for pin, free, slot, text_i, status, ins in parse_listing(text):
        if status == "raw" or status == "words":
            continue
        out[ins[0] >> 5].append(ins)
    return dict(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="/tmp/opencode/g95/collisions.json")
    ap.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 4) - 1))
    args = ap.parse_args()

    base_path = ensure_baseline(BASELINE)
    t0 = isa.Table.load(base_path)
    t1 = isa.Table.load()
    promo = {c: d for c, d in t1.classes.items() if d.pattern is not None}
    base = {c: d for c, d in t0.classes.items()}

    # candidate pairs: same prefix multiset at the same prefix length
    pairs = defaultdict(set)               # base class -> {promoted class}
    for pc, pd in promo.items():
        pp = prefix_length(pd.layout)
        pm = sorted(pd.layout[:pp])
        for bc, bd in base.items():
            bp = prefix_length(bd.layout)
            if pp == bp and pm == sorted(bd.layout[:bp]):
                pairs[bc].add(pc)
    print("candidate base classes with promoted multiset partners:", len(pairs))

    segs = [p["id"] for p in json.load(open(PROGRAMS))]
    with mp.Pool(args.jobs, initializer=_init_coll_worker,
                 initargs=(base_path,)) as pool:
        per_seg = pool.map(collect_words, segs, chunksize=8)

    counts = Counter()                     # (promoted, base) -> matching insns
    examples = {}
    for d in per_seg:
        for bc, ins_list in d.items():
            for pc in pairs.get(bc, ()):
                pat = promo[pc].pattern
                for ins in ins_list:
                    L = (ins[0] & 0x1f) - 1
                    if L not in pat:
                        continue
                    body = ins[1:]
                    if all(p is None or (w & p[0]) == p[1]
                           for w, p in zip(body, pat[L])):
                        counts[(pc, bc)] += 1
                        examples.setdefault((pc, bc),
                                            ["%04x" % w for w in ins])
    report = {
        "pairs": [{"promoted": "%#x" % pc, "base": "%#x" % bc,
                   "matches": n, "example": examples[(pc, bc)]}
                  for (pc, bc), n in sorted(counts.items(), key=lambda x: -x[1])],
        "candidate_pairs": len(pairs),
        "clean_variants": sum(1 for pc in promo
                              if not any(k[0] == pc for k in counts)),
    }
    os.makedirs(os.path.dirname(args.out), exist_ok=True)
    json.dump(report, open(args.out, "w"), indent=1)
    print("colliding promoted variants:", len({k[0] for k in counts}),
          "of", len(promo))
    for r in report["pairs"][:20]:
        print("  ", r["promoted"], "overlays", r["base"], "x", r["matches"],
              " ".join(r["example"])[:40])
    print("clean promoted variants:", report["clean_variants"])
    print("report ->", args.out)


if __name__ == "__main__":
    main()
