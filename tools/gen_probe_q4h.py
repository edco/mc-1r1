#!/usr/bin/env python3
"""P6-Q4H (NEXT-OP-6 Track 4b): cond/jmp non-zero high bits - is the
`.free` mask semantic?

Each probe runs a 3-word program whose units are (cond|jmp, add), the
add's result is the visible dest: the branch decides whether the add
executes. Every high-bit setting of the branch unit that the grammar
masks `.free` must be INERT: dest == the base program's dest.

  G-HIGH  dest(cond|jmp unit | 1<<k, k in 12..15) == dest(base unit)
          on every seed; the base programs carry their own exact
          value law: cond-true / cond-false -> add executes:
          dest == f32(seed[0]+seed[1]); jmp -> add skipped:
          dest == seed[0] (passthrough). A base row that misses its
          law voids the high-bit pairs built on it (construction
          tier, recorded).
  G-DET   every probe row has a word_eq repeat. ALL-ONES recorded.

    python3 tools/gen_probe_q4h.py            -> docs/kernels/p6_q4h_probes.json
    python3 tools/gen_probe_q4h.py --report   -> docs/kernels/p6_q4h_verdict.json
"""
import argparse
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))
import asm                                                     # noqa: E402
import disasm                                                  # noqa: E402
import isa                                                     # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_q4h_probes.json")
OUT_JSON = os.path.join(ROOT, "docs", "kernels", "p6_q4h_verdict.json")
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
SEEDS = [
    [-0.25, -0.75, 0.625, 0.5, -0.5, 1.5, 0.125, 0.25],
    [1.5, 0.75, 0.625, -0.625, -0.75, -0.125, -1.5, -0.375],
    [0.5, -0.625, -0.625, 1.5, 0.5, -0.375, -0.75, -0.25],
]
ALLONES = 0xFFFFFFFF
BITS = (12, 13, 14, 15)


def f32(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


def encode(table, text):
    r = asm.Assembler(table, allow_inferred=True, synthesize=True).assemble(text)
    if not r.ok:
        raise SystemExit("assembly failed %r: %s" % (text, r.errors[:2]))
    return r.words


def build():
    table = isa.Table.load()
    ag = []

    def add(pid, words, seed, si, pred, extra=None):
        e = {"id": "q4h/%s/seed%d" % (pid, si), "kind": "q4h",
             "words": list(words), "read_off": 0, "read_words": 8,
             "seed": si, "stage": "p", "D": 0, "regs": list(seed),
             "pred": pred}
        if extra:
            e.update(extra)
        ag.append(e)

    cases = [
        # (pid, text, branch-unit word index)
        # The branch unit is word 0 (header 0x1703/0x1704: the C-class
        # pattern masks .free = bit 12, ALREADY SET in these headers,
        # so the inert-bit test is the TOGGLE: clear bit 12). Bits
        # 13/14/15 are controls: mask-covered -> semantic, bit 15
        # flips the class nibble -> raw listing.
        ("cond-0", "cond 0, 4, 15 | add r0, r1", 0),
        ("cond-1", "cond 1, 4, 15 | add r0, r1", 0),
        ("jmp", "jmp .+1@0 | add r0, r1", 0),
    ]
    laws = {
        "cond-0": (lambda s: f32(s[0] + s[1]), lambda s: s[0]),
        "cond-1": (lambda s: f32(s[0] + s[1]), lambda s: s[0]),
        "jmp": (lambda s: s[0], lambda s: f32(s[0] + s[1])),
    }
    for pid, text, ui in cases:
        w = encode(table, text)
        law1, law2 = laws[pid]
        # base rows: both direction laws (report computes both)
        for si, seed in enumerate(SEEDS):
            add(pid, w, seed, si, {"kind": "value", "v": law1(seed),
                                   "v2": law2(seed)})
            add(pid + "/rep", w, seed, si,
                {"kind": "word_eq", "ref": "q4h:%s/seed%d" % (pid, si)})
        # high-bit rows: toggle bit k of the branch unit; G-HIGH inert
        # == base dest (word_eq). Decode text recorded agenda-side.
        for k in BITS:
            pw = list(w)
            pw[ui] = w[ui] ^ (1 << k)
            dec = disasm.disassemble_insn(table, pw)
            for si, seed in enumerate(SEEDS):
                add(pid + "/b%d" % k, pw, seed, si,
                    {"kind": "word_eq", "ref": "q4h:%s/seed%d" % (pid, si)},
                    extra={"decoded": dec.text, "dec_status": dec.status})
                add(pid + "/b%d/rep" % k, pw, seed, si,
                    {"kind": "word_eq",
                     "ref": "q4h:%s/b%d/seed%d" % (pid, k, si)})
    ids = [e["id"] for e in ag]
    assert len(ids) == len(set(ids)), "id collision"
    return ag


def report(outpath=OUT_JSON):
    ag = build()
    agb = {e["id"]: e for e in ag}
    done = {}
    for line in open(JOURNAL):
        r = json.loads(line)
        if r.get("id", "") in agb and r.get("status") == "done":
            done.setdefault(r["id"], r)

    def f32w(u):
        return struct.unpack("<f", struct.pack("<I", u))[0]

    fam = {}
    det = {"n": 0, "eq": 0}
    ones = 0
    for e in ag:
        rid = e["id"]
        rec = done.get(rid)
        if not rec:
            continue
        rest = rid[len("q4h/"):]
        pid = rest.rsplit("/seed", 1)[0]
        core = pid
        for suf in ("/rep",):
            if core.endswith(suf):
                core = core[:-len(suf)]
        core = core.split("/b")[0]
        g = fam.setdefault(core, {"base": [0, 0], "high": {}, "ones": 0})
        gi = rec["out"][0][0]
        if gi == ALLONES:
            g["ones"] += 1
            ones += 1
            continue
        p = e["pred"]
        if (p["kind"] == "value" and "/b" not in pid
                and not pid.endswith("/rep")):
            v1 = f32(p["v"]) == f32w(gi)
            v2 = f32(p["v2"]) == f32w(gi)
            g["base"][0] += v1
            g["base"][1] += 1
            g.setdefault("base2", [0, 0])
            g["base2"][0] += v2
            g["base2"][1] += 1
        elif p["kind"] == "word_eq":
            if "/rep" in pid:
                det["n"] += 1
                ref = done.get(p["ref"].replace("q4h:", "q4h/", 1))
                det["eq"] += bool(ref and ref["out"][0] == rec["out"][0])
            elif "/b" in pid:
                bit = pid.rsplit("/b", 1)[1]
                ref = done.get("q4h/%s/seed%s" %
                               (pid.split("/b")[0], rid.rsplit("/seed", 1)[1]))
                h = g["high"].setdefault(int(bit), [0, 0])
                h[0] += bool(ref and ref["out"][0] == rec["out"][0])
                h[1] += 1
    out = {}
    for core, g in sorted(fam.items()):
        inert = [b for b, (eq, n) in g["high"].items() if eq == n and n]
        sem = [b for b, (eq, n) in g["high"].items() if eq < n]
        b1, b2 = g["base"], g.get("base2", [0, 0])
        direction = ("add-executes" if b1[0] == b1[1]
                     else "add-skipped" if b2[0] == b2[1]
                     else "BASE-UNRESOLVED")
        out[core] = {"base_law_add_executes": "%d/%d" % tuple(b1),
                     "base_law_add_skipped": "%d/%d" % tuple(b2),
                     "direction": direction,
                     "bits_inert": sorted(inert), "bits_semantic": sorted(sem),
                     "detail": {str(b): "%d/%d" % tuple(v)
                                for b, v in sorted(g["high"].items())}}
    res = {"window": "P6-Q4H", "date": "2026-12-14",
           "rows_agenda": len(ag), "rows_benched": len(done),
           "g_det": det, "all_ones_recorded": ones, "families": out}
    json.dump(res, open(outpath, "w"), indent=1)
    print(json.dumps(res, indent=1)[:3500])
    return 0


def selftest():
    ag = build()
    for e in ag:
        assert e.get("pred"), e["id"]
    print("selftest: %d rows" % len(ag))
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if a.report:
        return report()
    ag = build()
    json.dump(ag, open(AGENDA, "w"), indent=1)
    print("agenda: %d entries -> %s" % (len(ag), AGENDA))
    return 0


if __name__ == "__main__":
    sys.exit(main())
