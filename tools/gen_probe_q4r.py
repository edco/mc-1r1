#!/usr/bin/env python3
"""P6-Q4R (NEXT-OP-6 Track 4a): the r8..r15 register-visibility probe.

Track 3 evidence (P6-Q3, 2026-12-14): every D-field 8..15 program
(13 alu_b D>=8 variants, 20 mac_*h pairs) leaves the readable r0..r7
window showing the staging residue - the destination lands OUTSIDE
the seeded window. The dspprobe console reads 16-bit data addresses
(read_off 0x10 = window slot 0); this grid reads the window ABOVE
r7 (read_off 0x18 = 8 words, slots 8..15) to find where those
programs write, and adjudicates the pre-registered laws:

  G-VIS      per program x seed: SOME slot k of the 8-word window
             equals the pre-registered value law -> the window above
             r7 is VISIBLE and the dest slot is found (a program
             with no hit on any slot, on all seeds: invisible,
             recorded).
  G-VALUE-8  at the identified slot the law holds on all seeds:
             shl1 -> rX*2^3, shr1 -> rX*2^-3, frexp1 -> mantissa
             (frexp |X| = m*2^e, m in [0.5,1)), absxi -> |rX|,
             absyi -> |imm|, divseedf -> rX*sign(N)*2^-e (N =
             regs[2*mode], mode from X bits [2,1]).
             X field = r0 in every probe word (X=r4 carries only the
             nibble bit), so values come from seed[0] (divseed N:
             seed[4] on the mode-2 word, seed[2] on the Y-bit3 word).
  G-H2-8     mac_*h at the r8..r15 dest == f32(base dest / 2), the
             base dest from the pass-1 journal rows q3/<mn>/h/twin.
             Four representative pairs (p1wh, p1p2c2h, p1p2c3rh,
             p1wc1h).
  G-DET      every probe row has a window-repeat (word_eq, same
             slot); ALL-ONES recorded, never gated.

Construction: same validated words as gen_probe_q3 (text assembler
round-trip; mac pairs from the corpus base words, unit D nibble +8).
read_off=0x18, read_words=8: row D = slot index 0..7 (window r8+8..
r8+15 = physical slots 8..15).

    python3 tools/gen_probe_q4r.py            -> docs/kernels/p6_q4r_probes.json
    python3 tools/gen_probe_q4r.py --report   -> docs/kernels/p6_q4r_verdict.json
"""
import argparse
import json
import math
import os
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))
import asm                                                     # noqa: E402
import disasm                                                  # noqa: E402
import isa                                                     # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_q4r_probes.json")
OUT_JSON = os.path.join(ROOT, "docs", "kernels", "p6_q4r_verdict.json")
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
MW = os.path.join(ROOT, "docs", "kernels", "mac_variant_words.json")

SEEDS = [
    [-0.25, -0.75, 0.625, 0.5, -0.5, 1.5, 0.125, 0.25],
    [1.5, 0.75, 0.625, -0.625, -0.75, -0.125, -1.5, -0.375],
    [0.5, -0.625, -0.625, 1.5, 0.5, -0.375, -0.75, -0.25],
]
ALLONES = 0xFFFFFFFF
IMM = -0.375
READ_OFF = 0x18          # window slot 8: physical r8..r15
MAC_PAIRS = ("mac_p1wh", "mac_p1p2c2h", "mac_p1p2c3rh", "mac_p1wc1h")


def f32(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


def frexp_e(v):
    if v == 0 or not math.isfinite(v):
        return 0
    return math.floor(math.log2(abs(v))) + 1


def mant(v):
    if v == 0:
        return 0.0
    return float(np.float32(v) * np.float32(2.0 ** -frexp_e(v)))


def encode(table, text, mn):
    r = asm.Assembler(table, allow_inferred=True, synthesize=True).assemble(text)
    if not r.ok:
        raise SystemExit("assembly failed %r: %s" % (text, r.errors[:2]))
    d = disasm.disassemble_insn(table, r.words)
    if (d.text or "").split()[0] != mn:
        raise SystemExit("round-trip mismatch %r -> %r" % (text, d.text))
    return r.words


def build():
    table = isa.Table.load()          # quarantine ON (claims' grammar)
    ag = []

    def add(pid, words, slot, seed, si, pred):
        ag.append({"id": "q4r/%s/s%d/k%d" % (pid, si, slot), "kind": "q4r",
                   "words": list(words), "read_off": READ_OFF,
                   "read_words": 8, "seed": si, "stage": "p", "D": slot,
                   "regs": list(seed), "pred": pred})

    # ---- alu_b D>=8 families: pre-registered value laws, 8 slots ----
    x = lambda s: np.float32(s[0])
    progs = [
        ("shl1", "shl1 r0, r4, 3", "shl1", lambda s: float(x(s) * 8.0)),
        ("shr1", "shr1 r0, r4, 3", "shr1", lambda s: float(x(s) * 0.125)),
        ("frexp1", "frexp1 r0, r4, r2", "frexp1", lambda s: mant(s[0])),
        ("absxi", "absxi r0, r4, #%g@0:16" % IMM, "absxi",
         lambda s: abs(float(s[0]))),
        ("absyi", "absyi r0, r4, #%g@0:16" % IMM, "absyi", lambda s: abs(IMM)),
    ]
    for mn, tx, mnn, vf in progs:
        w = encode(table, tx, mnn)
        for si, seed in enumerate(SEEDS):
            for k in range(8):
                add(mn, w, k, seed, si, {"kind": "value", "v": vf(seed)})
                add(mn + "/rep", w, k, seed, si,
                    {"kind": "word_eq",
                     "ref": "q4r:%s/s%d/k%d" % (mn, si, k)})
    # divseedf pair: mode 2 (N = regs[4] = r4) vs mode 0 (N = r0)
    base = encode(table, "divseed r0, r0, r2", "divseedf")
    pf = [base[0], base[1] | 0x10]

    def nval(s, n):
        r = s[n]
        return f32(np.float32(s[0]) * np.float32(math.copysign(1.0, r))
                   * np.float32(2.0 ** -frexp_e(r)))
    for pid, w, n in (("divseedf", pf, 4), ("divseed-base", base, 0)):
        for si, seed in enumerate(SEEDS):
            for k in range(8):
                add(pid, w, k, seed, si,
                    {"kind": "value", "v": nval(seed, n)})
                add(pid + "/rep", w, k, seed, si,
                    {"kind": "word_eq",
                     "ref": "q4r:%s/s%d/k%d" % (pid, si, k)})

    # ---- mac_*h pairs at the r8+ dest: /2 of the pass-1 base dest ----
    mw = json.load(open(MW))
    base_by_mn = {fam: ents[0] for fam, ents in mw.items()}
    for mn in MAC_PAIRS:
        ent = base_by_mn.get(mn[:-1])
        if ent is None:
            continue
        words = ent["words"]
        d = (words[1] >> 12) & 0xF
        pw = list(words)
        pw[1] = (words[1] & 0x0FFF) | ((d + 8) << 12)
        dec = disasm.disassemble_insn(table, pw)
        if (dec.text or "").split()[0] != mn:
            continue
        for si, seed in enumerate(SEEDS):
            for k in range(8):
                add(mn, pw, k, seed, si,
                    {"kind": "ref", "store": "q4r:%s/s%d/k%d" % (mn, si, k)})
                add(mn + "/rep", pw, k, seed, si,
                    {"kind": "word_eq", "ref": "q4r:%s/s%d/k%d"
                     % (mn, si, k)})
    ids = [e["id"] for e in ag]
    assert len(ids) == len(set(ids)), "id collision %s" % (
        sorted({i for i in ids if ids.count(i) > 1})[:6])
    return ag


def report(outpath=OUT_JSON):
    ag = build()
    agb = {e["id"]: e for e in ag}
    done = {}
    for line in open(JOURNAL):
        r = json.loads(line)
        if r.get("id", "") in agb and r.get("status") == "done":
            done.setdefault(r["id"], r)

    def wv(rec, k):
        return rec["out"][k][0]

    def f32w(u):
        return struct.unpack("<f", struct.pack("<I", u))[0]

    vis = {}
    det = {"n": 0, "eq": 0}
    ones = 0
    for e in ag:
        rid = e["id"]
        rec = done.get(rid)
        if not rec:
            continue
        rest = rid[len("q4r/"):]
        fam_si, k = rest.rsplit("/k", 1)
        k = int(k)
        fam, si = fam_si.rsplit("/s", 1)
        si = int(si)
        core = fam[:-4] if fam.endswith("/rep") else fam
        v = vis.setdefault(core, {"hit_slots": {}, "seeds": {}, "ones": 0})
        gi = wv(rec, k)
        if gi == ALLONES:
            v["ones"] += 1
            ones += 1
            continue
        p = e["pred"]
        if p["kind"] == "value":
            v["seeds"].setdefault(si, []).append(
                (k, f32(p["v"]) == f32w(gi), gi))
        elif p["kind"] == "word_eq":
            ref = done.get(p["ref"].replace("q4r:", "q4r/", 1))
            det["n"] += 1
            det["eq"] += bool(ref is not None and ref["out"][k] == rec["out"][k])
    # verdict per family: slot k where value matched on every seed
    out = {}
    for fam, v in sorted(vis.items()):
        slots = {}
        for si, rows in v["seeds"].items():
            for k, ok, gi in rows:
                slots.setdefault(k, []).append(ok)
        hits = sorted(k for k, oks in slots.items() if all(oks))
        out[fam] = {"visible": bool(hits), "dest_slots": hits,
                    "seeds_seen": sorted(v["seeds"]), "ones": v["ones"]}
    # G-H2-8: mac h at hit slot == f32(base dest / 2) (pass-1 twin)
    q3 = {}
    for line in open(JOURNAL):
        r = json.loads(line)
        i = r.get("id", "")
        if i.startswith("q3/") and "/h/twin/" in i and r.get("status") == "done":
            q3[i] = r
    h2 = {}
    q3agb = {}
    for w in ("a", "b", "c"):
        f = os.path.join(ROOT, "docs", "kernels", "p6_q3%s_probes.json" % w)
        for e in json.load(open(f)):
            q3agb[e["id"]] = e
    for mn in MAC_PAIRS:
        v = out.get(mn, {})
        ks = v.get("dest_slots", [])
        eq = ne = 0
        for si in range(3):
            rb = q3.get("q3/%s/h/twin/seed%d" % (mn, si))
            if rb is None:
                continue
            agt = q3agb.get("q3/%s/h/twin/seed%d" % (mn, si))
            gb = rb["out"][agt["D"]][0] if agt else None
            if gb is None:
                continue
            vb = f32w(gb) / 2.0
            for k in ks:
                rh = done.get("q4r/%s/s%d/k%d" % (mn, si, k))
                if rh is None:
                    continue
                vh = f32w(rh["out"][k][0])
                eq += (f32(vb) == f32(vh))
                ne += (f32(vb) != f32(vh))
        h2[mn] = {"eq": eq, "ne": ne, "slots": ks}
    res = {"window": "P6-Q4R", "date": "2026-12-14",
           "rows_agenda": len(ag), "rows_benched": len(done),
           "g_det": det, "all_ones_recorded": ones,
           "families": out, "h2_r8": h2}
    json.dump(res, open(outpath, "w"), indent=1)
    print(json.dumps(res, indent=1)[:3500])
    return 0


def selftest():
    ag = build()
    for e in ag:
        assert e.get("pred"), e["id"]
        assert e["read_off"] == READ_OFF and e["read_words"] == 8
    print("selftest: %d rows (read_off 0x18: window slots 8..15)" % len(ag))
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
