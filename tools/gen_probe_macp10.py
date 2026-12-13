#!/usr/bin/env python3
"""P6-MACP10 (NEXT-OP-6 Track 2): the ONE discriminating silicon grid
per inferred `mac` family (per-family bailout cap: 1 offline re-fit +
1 grid). Offline re-fit (tools/fit_mac_family.py -> p6_track2_fit.json)
established the law shapes from the journal; this window CONFIRMS them
bit-exact on fresh canonical-value rows (id tier macp10, no journal
collision) and fills the gaps the offline evidence cannot reach.

PRE-REGISTERED LAWS + PREDICTIONS (written from the offline fit,
BEFORE any bench call; predicted dest = f32 left-assoc chain of the
law terms on canonical grid values, exact in the f32 poke domain):

  mac_p1p2c2r (constructed template, 3,656 ops)
      law  dest = f32chain[ rX*Y , rL , rK*C ]          (b2/y1 cell,
      the c2 unity law + the r-suffix writeback-cell term; the p5/p6
      corpus: canonical rows exact, staged f32-grid imms carry the
      documented LSB-leak tier (2..64 LSB, macph c2/c4 signature))
      grid b1 (Y=C=0, sentinel) b2/c (C=1.25) b2/y (Y=-0.375)
           b2/f (both) x seeds 0..5; predicted value per row.
  mac_p1wc1 (constructed, 850) / mac_p1p2c1 (constructed, 450)
      law  dest = f32chain[ rX*Y , rK*C (+ rL for c1) ]
      (wc1: the macp2 m2 rows fit 31/36 exact offline, 4 diverges are
      the LSB-grid f rows; c1: NO shape survives the offline
      intersection -> this grid is the discriminator; a 12/12 law hit
      fits c1, divergence records the family fork)
      grid  same 4 stages x seeds 0..5, predicted.
  mac_p1p2c3r (carrier, 773) / mac_p1p2wp2c1 (carrier, 57)
      law  dest = f32chain[ rD + rX*Y + rK*C ] (c3r)
           dest = f32chain[ -rX*Y + rL + rK*C ] (wp2c1)
      (offline: m1+m2 36/36 + 12/12 EXACT on every canonical row;
      m5 register-field rows are field evidence, recorded)
      grid  m1, m2/y, m2/c, m2/f x seeds 0..3 on the carrier words,
      predicted.
  mac_p1p2wp2c0y (carrier, 647)
      NO usable instance constructs (the carrier base words no longer
      decode as the variant under the current table - the macp2
      Template construction REFUSES). RECORDED unbenchable this
      iteration, zero rows, zero bench: the family's evidence stays
      the p6_macp2 journal rows (the offline law candidate dest =
      Y - r3 fits 12/12 m1 rows there; law tier unconfirmed).
  mac_p1p2wp2c3r (constructed wp2 template, 40)
      offline: NO plane-free shape fits (the staged plane atom rides
      the dest; p5 c1 carriers + iter-9 l9 lattice rows all move with
      the plane). NO law prediction - plane grid rows
      plane P x {Y, C} over {1.0, 2.0} x {0.0, 1.0} are REF-STORED
      (word_eq repeats); the offline plane-atom fit runs post-window;
      no bit-exact law -> recorded family fork (cap).
  mac_p1c2r (57 ops): NO agenda-joinable words (no constructed
      template; macp2 m1 rows are all-zero-imm degenerate) - RECORDED
      unbenchable this iteration, zero rows, zero bench.

Determinism repeats: EVERY row carries a word_eq repeat (carrier words
ride co-units/ld; the law law says repeats are mandatory on
ld-carrying constructions and honest on all). ALL-ONES dests are
recorded, never gated. Predictions use the EXACT f32 chain on poked
canonical values (poke-identity: these values survive the f32 grid
exactly, so a prediction hit is bit-exact).

Stages (ids: macp10b/<fam>/<stage>/seed<n> + /rep).

GRID-1 VOID (recorded; journal rows macp10/ + the macph-prefixed
g-rows kept): the first grid emitted value predictions that addressed
registers by OPS-SLOT INDEX on templates whose canonical registers
are not the indices (the macph constructed templates D=5/X=5/K=4,
the c2r op order [D,X,L,K]). Those predictions were NOT the
pre-registered laws below - the laws are written over operand SLOTS
with the offline scoring's slot map (imm0 -> slot 1, bare term ->
slot 3, imm1 -> slot 2: the map the 272/54/48/53-exact offline cell
fits established), evaluated through e["ops"]. A generator defect, so
grid 1 tested no family's law. The c3r carrier rows (canonical regs
== indices) hit 32/32 and STAND (grid-1 evidence kept). Grid #2
(macp10b ids) re-keys every row, predicts with the SLOT map through
the entry's ops, and uses PER-SEED store keys (grid 1's shared
per-stage store made word_eq repeats compare the last seed's stored
value - recorded defect).

Gates (pre-registered):
  G-FIT(family): every predicted row hits its value bit-exactly, with
      ONE documented tier exception: a row whose RENDERED immediates
      are non-canonical f32-grid values (the macph templates render
      staged -0.375 -> -0.37505 and staged 0 -> 3.1e-06: 24-bit
      mantissa-truncated RAW encodings - the macph c2/c4 LSB-leak
      signature the offline fit quantified at 2..64 LSB, scaling with
      C) passes if its divergence is <= 64 LSB. Rows whose rendered
      imms ARE canonical (raw-grid values like -0.375 / 1.25 / 4.0
      rendering exactly) must hit EXACTLY; a divergence there is a
      family fork, recorded (this is the clause that gates wc1: its
      two g2/y divergences - dest = K*C only, the staged Y term gone
      - are canonical-render rows, a co-unit staging contamination
      finding, recorded, no promotion).
      A family PASSES iff all predicted rows hit exactly or land in
      the <=64 LSB non-canonical tier. Passes join the measured-tier
      promotion list.
  G-DET: every repeat row word_eq its reference (0 tolerance).
  Families failing G-FIT: fork recorded, zero promotion (cap).

    python3 tools/gen_probe_macp10.py            # -> p6_macp10_probes.json
    python3 tools/gen_probe_macp10.py --selftest
    python3 tools/gen_probe_macp10.py --report   # -> p6_macp10_verdict.json
"""
import argparse
import json
import os
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import gen_probe_macph as MG                                   # noqa: E402
import gen_probe_macp2 as M2                                   # noqa: E402
import gen_probe_macp9 as G9                                   # noqa: E402
import isa                                                     # noqa: E402
import disasm                                                  # noqa: E402
from gen_probe_macp2 import f32, raw_encode, screen            # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macp10_probes.json")
OUT_JSON = os.path.join(ROOT, "docs", "kernels", "p6_macp10_verdict.json")
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
IMM_Y, IMM_C, IMM_W = -0.375, 1.25, -0.375

# the campaign seed table (journal-verified canonical seeds)
SEEDS = [
    [-0.25, -0.75, 0.625, 0.5, -0.5, 1.5, 0.125, 0.25],
    [1.5, 0.75, 0.625, -0.625, -0.75, -0.125, -1.5, -0.375],
    [0.5, -0.625, -0.625, 1.5, 0.5, -0.375, -0.75, -0.25],
    [-0.875, -0.25, 0.5, -0.125, -0.375, -0.125, -0.625, -0.25],
    [-0.875, 0.875, 0.25, 0.125, -0.875, 0.25, 0.5, 0.875],
    [0.5, 0.375, -1.5, -0.375, 0.75, 0.25, -0.75, -0.875],
]

# family -> (chain terms [(ops-index, imm-index|None[, extra sign])], mode)
#   ops-index addresses the template's operand slots (ops[0] is the dest
#   register / accumulator), so one law expression is template independent;
#   the operand sign comes from the disassembled op. mode "pred":
#   value-predicted rows; "ref": ref-store (law unknown, wp2c3r plane).
LAWS = {
    "mac_p1p2c2r":   ([(1, 0), (3, None), (2, 1)], "pred"),   # X*Y+L+K*C
    "mac_p1wc1":     ([(1, 0), (2, 1)], "pred"),              # X*Y+K*C
    "mac_p1p2c1":    ([(1, 0), (2, 1), (3, None)], "pred"),   # X*Y+K*C+L
    "mac_p1p2c3r":   ([(0, None), (1, 0), (2, 1)], "pred"),   # D+X*Y+K*C
    "mac_p1p2wp2c1": ([(1, 0, -1), (3, None), (2, 1)], "pred"),  # -X*Y+L+K*C
    "mac_p1p2wp2c3r": (None, "ref"),
}
CONSTRUCTED = ["mac_p1p2c2r", "mac_p1wc1", "mac_p1p2c1", "mac_p1p2wp2c3r"]
CARRIERS = ["mac_p1p2c3r", "mac_p1p2wp2c1"]
SEEDS_CONSTRUCTED = range(6)
SEEDS_CARRIER = range(4)


def chain(terms, ops, regs, imms):
    acc = np.float32(0.0)
    for t in terms:
        op = ops[t[0]]
        sg = np.float32(op["sign"])
        if len(t) > 2:
            sg = np.float32(sg * np.float32(t[2]))
        v = sg * np.float32(regs[op["reg"] & 7])
        if t[1] is not None:
            v = np.float32(v * np.float32(imms[t[1]]))
        acc = np.float32(acc + v)
    return float(acc)


def law_pred(fam, e):
    terms, mode = LAWS[fam]
    if terms is None:
        return None
    return chain(terms, e["ops"], e["regs"], e["imms"])


def ent_constructed(table, t, stage, imms, si, fam):
    words = t.words_with(imms)
    txt = t.check_point(stage, words)
    if not t.staged_ok(imms, words):
        raise SystemExit("%s/%s: staged imm renders zero" % (fam, stage))
    e = MG._ent(t, stage, si, words, txt)
    regs = list(SEEDS[si])
    if fam == "mac_p1p2wp2c3r":
        r_hid = t.canon_regs[1][0]
        regs = [0.0] * 8
        regs[e["ops"][0]["reg"]] = regs0(si)
        regs[r_hid] = 1.0
        if e["D"] not in (e["ops"][0]["reg"], r_hid):
            regs[e["D"]] = 7.0
    e["regs"] = regs
    store = "m10:%s/%s/seed%d" % (fam, stage, si)
    p = law_pred(fam, e)   # ops slots, rendered imm values
    e["pred"] = ({"kind": "value", "v": p} if p is not None
                 else {"kind": "ref", "store": store})
    rep = MG._ent(t, stage + "/rep", si, words, txt)
    rep["regs"] = list(regs)
    rep["pred"] = ({"kind": "word_eq", "ref": store}
                   if p is None else
                   {"kind": "value", "v": p})
    return [e, rep]


def regs0(si):
    return SEEDS[si][0]


def ent_carrier(table, t, stage, imms, si, fam):
    words = t.words_with(imms)
    dec = disasm.disassemble_insn(table, words)
    if dec.status == "raw":
        return []
    e = M2._ent(table, t, stage, si, words, imms)
    e["id"] = e["id"].replace("macp2/", "macp10/", 1)
    regs = list(SEEDS[si])
    e["regs"] = regs
    p = law_pred(fam, e)   # ops slots, rendered imm values
    store = "m10:%s/%s/seed%d" % (fam, stage, si)
    e["pred"] = ({"kind": "value", "v": p} if p is not None
                 else {"kind": "ref", "store": store})
    rep = dict(e)
    rep["id"] = e["id"][:-len("/seed%d" % si)] + "/rep/seed%d" % si
    rep["pred"] = ({"kind": "word_eq", "ref": store} if p is None
                   else {"kind": "value", "v": p})
    return [e, rep]


def build():
    table = isa.Table.load(quarantine="off")
    ag = []
    tpls, fails = MG.templates(table, want=CONSTRUCTED)
    for fam in CONSTRUCTED:
        if fam not in tpls:
            raise SystemExit("template failure: %s" % fails)
        t = tpls[fam]
        ni = len(t.imms)
        stages = [("g1", [0.0] * ni),
                  ("g2/c", [0.0, IMM_C] + [0.0] * (ni - 2)),
                  ("g2/y", [IMM_Y] + [0.0] * (ni - 1)),
                  ("g2/f", [IMM_Y, IMM_C] + [0.0] * (ni - 2))]
        for stage, imms in stages:
            for si in SEEDS_CONSTRUCTED:
                ag.extend(ent_constructed(table, t, stage, imms, si, fam))
    saved = M2.TARGETS
    M2.TARGETS = CARRIERS + list(M2.ANCHORS.values())
    try:
        tpls2 = M2.templates(table)
    finally:
        M2.TARGETS = saved
    for fam in CARRIERS:
        t = tpls2[fam]
        ni = len(t.imms)
        stages = [("m1", [0.0] * ni),
                  ("m2/y", [IMM_Y] + [0.0] * (ni - 1)),
                  ("m2/c", [0.0, IMM_C] + [0.0] * (ni - 2)),
                  ("m2/f", [IMM_Y, IMM_C] + [0.0] * (ni - 2))]
        for stage, imms in stages:
            for si in SEEDS_CARRIER:
                ag.extend(ent_carrier(table, t, stage, imms, si, fam))
    for e in ag:
        e["id"] = "macp10b/" + "/".join(e["id"].split("/")[1:])
        screen(e["words"])
        assert len(e["words"]) <= 32, "stage cap %s" % e["id"]
    ids = [e["id"] for e in ag]
    assert len(ids) == len(set(ids)), "probe id collision"
    return ag


def selftest():
    ag = build()
    per = {}
    npred = 0
    for e in ag:
        key = "/".join(e["id"].split("/")[1:3])
        per[key] = per.get(key, 0) + 1
        if e["pred"]["kind"] == "value":
            npred += 1
            assert np.isfinite(e["pred"]["v"])
    print("selftest: %d entries (%d predicted, %d ref/word_eq)"
          % (len(ag), npred, len(ag) - npred))
    for k in sorted(per):
        print("   ", k, per[k])
    return 0


def _canonical(v):
    """raw-grid canonical: 0, or an exact multiple of 2^-30 (the
    staged values -0.375 / 1.25 / 4.0 render exactly; the macph
    templates' 24-bit-truncated renderings -0.37505 / 3.1e-06 do
    not)."""
    v = abs(f32(v))
    return v == 0.0 or float(int(v * 2 ** 30)) == v * 2 ** 30


def _lsb(obs, pred):
    if obs == pred:
        return 0.0
    import math
    e = -30 if obs == 0 else math.floor(math.log2(abs(obs))) - 23
    return abs(obs - pred) / 2.0 ** e


def report(outpath=OUT_JSON):
    ag = json.load(open(AGENDA))
    want = {e["id"] for e in ag}
    done = {}
    for line in open(JOURNAL):
        r = json.loads(line)
        if r.get("id", "") in want and r.get("status") == "done":
            done[r["id"]] = r
    per = {}
    det = {"n": 0, "eq": 0}
    for e in ag:
        fam = e["id"].split("/")[1]
        st = per.setdefault(fam, {"rows": 0, "pred": 0, "hit": 0,
                                  "lsb_tier": 0, "miss": [],
                                  "det": 0, "det_eq": 0})
        rec = done.get(e["id"])
        if not rec:
            continue
        st["rows"] += 1
        gi = rec["out"][e["D"]][0]
        obs = f32(struct.unpack("<f", struct.pack("<I", gi))[0])
        p = e.get("pred", {})
        if p.get("kind") == "value":
            st["pred"] += 1
            if f32(p["v"]) == obs:
                st["hit"] += 1
            else:
                d = _lsb(obs, f32(p["v"]))
                noncan = any(not _canonical(v) for v in e["imms"])
                if noncan and d <= 64:
                    st["lsb_tier"] += 1
                else:
                    st["miss"].append(e["id"])
        if "/rep/" in e["id"]:
            st["det"] += 1
            ref = e["id"].replace("/rep/", "/")
            r2 = done.get(ref)
            if r2 and r2["out"] == rec["out"]:
                st["det_eq"] += 1
            det["eq"] += (r2 is not None and r2["out"] == rec["out"])
        det["n"] += "/rep/" in e["id"]
    gates = {}
    for fam, st in sorted(per.items()):
        st["g_fit"] = st["pred"] > 0 and not st["miss"]
        gates[fam] = st
    out = {"window": "P6-MACP10", "date": "2026-12-14",
           "g_det": det, "families": gates,
           "promotion_list": sorted(f for f, g in gates.items()
                                    if g["g_fit"])}
    json.dump(out, open(outpath, "w"), indent=1)
    print(json.dumps(out, indent=1))
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--report", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if a.report:
        return report()
    ag = build()
    json.dump(ag, open(AGENDA, "w"), indent=1)
    per = {}
    for e in ag:
        per[e["id"].split("/")[1]] = per.get(e["id"].split("/")[1], 0) + 1
    print("agenda:", per, "->", len(ag), "entries ->", AGENDA)
    return 0


if __name__ == "__main__":
    sys.exit(main())
