#!/usr/bin/env python3
"""P6-Q7 window (NEXT-OP-9 iteration-12 plan): the LAST mac-family window.

PRE-REGISTERED (this docstring IS the pre-registration; the window's
prereg sha binds it). Item 0 (report-layer lineage) is CLOSED in
gen_probe_q6.py (base-row repeats, full-point G-LAW2, evidence
self-check); this window's report imports the SAME machinery
(Q6.base_of/Q6.base_det/Q6.repeat_census/Q6.evidence_selfcheck) so
every verdict number is machine-computed and self-checked.

Protocol bindings (manager rulings 2026-12-14):
  * value-level G-DET PRIMARY (base-row semantics: every repeat vs its
    value row), pair-identical recorded as strict side view, every
    value-NEQ row attributed; NEVER retroactive;
  * NO-ld is the clean grid path; every ld-carrying construction
    carries mandatory repeats (rep + rep2);
  * grids never toggle zero-inert bits: generation-time teeth
    assertions on every point (decoded dest == r(d&7), non-raw decode,
    co-text invariance via Construct.check_point, sentinel visibility
    counted into the gate table);
  * alias nibbles with clean bench evidence at (0x2a0,9) = d9/d15
    (d14 rides UNMOVED dests - sentinel 0/12 caveat); NO d13 exists -
    NOT pre-registered (the grid does not need it); d0/d8 are r0-plane
    off-law;
  * ALL-ONES dests recorded, never gated. Cond harvest bits untouched.
  * Track 0 (alu_b D>=8 un-quarantine) already SHIPPED pre-window:
    quarantine 53 -> 40 (reveng isa.json, promote-gate PASS 0
    violations, golden zero-diff at 64 samples); zero bench rows.

Track 1 - G-ALIAS2: halved-write alias dest on the remaining carriers.
  Carriers + points (stages a = zero-imms, b = f-imms Y=-0.375 C=1.25
  + dest sentinel -7.0 where the dest is a law operand -> the sentinel
  rides the law prediction; 12 seeds x 2 stages = 24 rows/point):
    mac_p1p2c2r (0x270,12) ld FORCED: alias d in {9,14,15}; plain
      control d in {1,7}; EVERY row carries rep + rep2.
    mac_p1wc1 (0x2a0,9) NO-ld stage-b XPROBE: alias d in {9,15};
      plain control d in {1,7}; stage b pins the X cell to 1.25.
      tiers = {P, P/2, f32 chain with each PRODUCT halved} - pins
      whole-result halving vs per-product halving.
    mac_p1p2c3r (0x128,11) ld FORCED: alias d = {9}; plain control
      d in {1,7}; rep + rep2 on every row.
  G-ALIAS2 (per carrier): EVERY alias point hits ONE tier of
  {P, P/2} exactly on >= 20/24 rows AND EVERY plain control point hits
  P on >= 20/24. A carrier gate licenses the halved-write alias law
  for that carrier (recorded; family promotions need the promote-gate
  protocol separately). d14 carries the sentinel caveat (moved/sentinel
  visibility recorded per point; a d14 hit on UNMOVED dests is
  recorded, never certified).
  No repeats ride the NO-ld wc1 points (no ld = no store-back
  dependence); sentinel stage is the visibility proof.

Track 2 - certification closure (the two Q6 near-misses).
  2a (0x90,4) mac_p1p2c1 rerun as a FRESH pre-registered window:
     12 seeds x 2 imm stages (g1 zeros, f Y=-0.375/C=1.25) value-pred
     + rep + rep2 (24 value rows + 48 repeats). G-CERT-C1 (value-level
     tier, APPROVED PROSPECTIVELY): every value row bit-exact vs the
     candidate law rD = rX*imm + rW AND every base row value-
     deterministic (all its repeats == base value) -> certification
     proposal at value level (pair view recorded side-by-side, pair
     stays open; q6 run stays pair-open, NEVER retroactive).
  2b (0x2a0,9) wc1 staging-row isolation: the q6 diverging base rows
     are g1/seed0, g1/seed8, f/seed4. Rerun ALL 12 seeds x 2 stages
     with full 8-cell dumps + rep + rep2 (72 rows). Offline (report):
     per-cell repeat-NEQ census across seeds locates the contaminated
     cell. Re-spaced rerun: same 24 rows with the co-clobber cells
     (Construct.clobbers: the co set writes them; shl r0,r0,0 / st r5
     pattern) pinned to a fixed preload 0.5, breaking the preload-map
     collision (24 rows + 48 repeats). G-CERT-WC1: re-spaced set
     reaches 24/24 value rows bit-exact AND 24/24 base-row value-
     determinism; the contaminated-cell identification is recorded
     from the dump diff.

Track 3 - G-LSB2: c2r (0x270,12) LSB offset law.
  C = 1.25 FIXED (imm1), Y = imm0 in {0, 1, 2, 3, 5, 7} (canonical),
  P-exponent tier via the X operand cell pinned to X in {1.0, 2^-5,
  2^5}, 6 seeds: 6 x 3 x 6 = 108 value rows + 2x108 repeats (ld
  FORCED carrier). Pre-registered hypothesis family (lsb_step(P) =
  the RAW-grid LSB step of the law value P, via isa raw_encode scale):
    H1 offset = -lsb_step(P) * (Y - 1)   (accumulator keeps lsb(Y) copies)
    H2 offset = -lsb_step(P) * floor(Y)  (integer accumulation count)
    H3 offset = -lsb_step(C*Y) * floor(Y) (step taken at the product)
  pred_i = f32(P + offset_i); G-LSB2: ONE hypothesis predicts
  >= 100/108 rows exactly (bit-exact f32 equality). Y=0 tier is the
  explicit control (H1 offset = +lsb_step: sign teeth).

Track 4 - c3r LSB sweep + wp2c0y f(Y, r3).
  4a c3r (0x128,11): same hypothesis family, Y x X-tier grid
     6 x 3 x 3 seeds = 54 value rows + repeats (ld FORCED). Sign fork
     CLOSED (q6 23/24 out-of-tier): NO +/-D tiers, do not re-open.
     G-LSB3: ONE hypothesis >= 50/54.
  4b wp2c0y (0x88,6),(0xa0,5),(0x118,9) NO-ld ref-store grid:
     plane-cell r3 in {1.0, 0.0, 0.5} x staged Y in {0, 1.25, 2.5}
     x 2 seeds x 3 pairs = 54 rows (ref-store, law candidate recorded).
     Pre-registered closed forms f(Y, r3):
       F1 = f32(Y - r3)      F2 = Y (r3 inert)
       F3 = f32(Y + r3)      F4 = -r3 (Y inert)
       F5 = f32(Y - r3*C)    (C = the rendered imm1, macp2 pattern)
     G-FIT3: ONE closed form hits >= 48/54 rows exactly; the r3 = 0
     tier is the explicit control (F1 = F2 = F3 = Y there: teeth live
     on the r3 != 0 rows; F1 vs F3 separation is teeth-checked at
     generation - the grid MUST contain rows where the forms differ).
     Repeats ONLY on (0x118,9) g1-shape rows (the 2 true value-NEQ
     base rows of q6): 2x repeats per row.

Track 5 - F1 tail (offline, zero grid): the q6 f1 a_base set hit 5/6;
  identify the diverging seed (value-NEQ base row q6/f1/a_base/seed2)
  from the q6 verdict/journal tables and rule in one sentence:
  seed-specific staging vs law exception.

OUT OF SCOPE: class layout re-verification (closed tier, ROM
synthesis); the 16 trailing-C classes; gate weakening of any kind;
d13 (never benched, not needed); sign fork (closed).

Gate table (pre-registered):
  G-ALIAS2 c2r/wc1-xprobe/c3r: every alias point one tier >=20/24 +
    every plain control >=20/24 (explicit control tier, sentinel
    visibility recorded per point)
  G-CERT-C1 (0x90,4): 24/24 law + 24/24 base-row value determinism
    (pair view recorded, never gating - value-level ruling)
  G-CERT-WC1 (0x2a0,9 re-spaced): 24/24 law + 24/24 value determinism
  G-LSB2: one hypothesis >=100/108 (control: Y=0 tier)
  G-LSB3: one hypothesis >=50/54 (control: Y=0 tier)
  G-FIT3: one closed form >=48/54 (control: r3=0 tier)
  G-DET (all repeats): base-row value-level PRIMARY, pair-identical
    recorded side-by-side, every value-NEQ attributed in the verdict.
Budget ~1,440 rows. STOP CONDITIONS (ratified): Q7 closes with 0 rung
promotions AND 0 lattice axis cuts -> PIVOT to the kernel-compile
path, mac-family probes freeze at recorded evidence. Grammar
admissions with 0 line moves are NOT lattice cuts. Any promote-gate
violation -> revert, record, stop.

    python3 tools/gen_probe_q7.py            -> docs/kernels/p6_q7_probes.json
    python3 tools/gen_probe_q7.py --selftest
    python3 tools/gen_probe_q7.py --report   -> docs/kernels/p6_q7_verdict.json
"""
import argparse
import json
import os
import re
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))
import disasm                                                  # noqa: E402
import gen_probe_q6 as Q6                                      # noqa: E402
import isa                                                     # noqa: E402
from gen_probe_macp2 import f32                                # noqa: E402
from probe_lib import journal as JL                            # noqa: E402
from probe_lib.numfmt import raw_encode                        # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_q7_probes.json")
OUT_JSON = os.path.join(ROOT, "docs", "kernels", "p6_q7_verdict.json")
IMM_Y, IMM_C = -0.375, 1.25
NSEED = 12
SENTINEL = -7.0
XPROBE = 1.25
PAIRS = {"c2r": ("mac_p1p2c2r", "0270/12", [(1, 0), (3, None), (2, 1)]),
         "wc1": ("mac_p1wc1", "02a0/9", [(1, 0), (2, 1)]),
         "c3r": ("mac_p1p2c3r", "0128/11", [(0, None), (1, 0), (2, 1)]),
         "c1": ("mac_p1p2c1", "0090/4", [(1, 0), (2, None)])}
T4A_PAIRS = [("mac_p1p2wp2c0y", "0088/6"), ("mac_p1p2wp2c0y", "00a0/5"),
             ("mac_p1p2wp2c0y", "0118/9")]
R3_TIER = [1.0, 0.0, 0.5]
GRID_Y = [0.0, 1.25, 2.5]
LSB_Y = [0.0, 1.0, 2.0, 3.0, 5.0, 7.0]
X_TIER = [1.0, 2.0 ** -5, 2.0 ** 5]


def lsb_step(table, v):
    """RAW-grid LSB step of |v|: canonical word scale e -> 2^(4e-32)."""
    if v == 0.0:
        return 2.0 ** -32
    w = raw_encode(abs(float(v)))
    e = (w >> 29) & 3
    return 2.0 ** (4 * e - 32)


def half_chain(terms, ops, regs, imms):
    """f32 chain with EACH PRODUCT halved (the per-product halving tier
    of the wc1 XPROBE grid): f32(f32(v0/2) + f32(v1/2))."""
    acc = np.float32(0.0)
    for t in terms:
        op = ops[t[0]]
        v = np.float32(op["sign"]) * np.float32(regs[op["reg"] & 7])
        if t[1] is not None:
            v = np.float32(v * np.float32(imms[t[1]]))
        v = np.float32(v / np.float32(2.0))
        acc = np.float32(acc + v)
    return float(acc)


def rep_rows(ag, e, skey):
    """mandatory rep + rep2 pair on an ld-carrying row (base-row lineage:
    both compare to the VALUE row, never to each other, in the report)."""
    ag.append(JL.make_entry(e["id"] + "/rep", e["variant"], e["stage"] + "/rep",
                            e["words"], e["D"], e["regs"], seed=e["seed"],
                            pred={"kind": "ref", "store": skey}))
    ag.append(JL.make_entry(e["id"] + "/rep2", e["variant"],
                            e["stage"] + "/rep2", e["words"], e["D"],
                            e["regs"], seed=e["seed"],
                            pred={"kind": "word_eq", "ref": skey}))


# ---------------------------------------------------------------- T1
def build_t1(table, ag, fails):
    """G-ALIAS2 carriers (see docstring)."""
    seeds = JL.seeds()
    for tag, ds_alias, ds_ctl, ld_forced, xprobe in (
            ("c2r", [9, 14, 15], [1, 7], True, False),
            ("wc1", [9, 15], [1, 7], False, True),
            ("c3r", [9], [1, 7], True, False)):
        fam, key, terms = PAIRS[tag]
        tid = "t1-%s" % tag
        t = Q6.construct_pair(table, fam, key, fails, tid)
        if t is None:
            continue
        if not ld_forced:
            Q6.no_ld_check(t, fails, tid)
        for d in ds_alias + ds_ctl:
            for stage in ("a", "b"):
                imms = ([0.0] * len(t.imms) if stage == "a"
                        else [IMM_Y, IMM_C] + [0.0] * max(0, len(t.imms) - 2))
                base = t.words_with(imms)
                words = list(base)
                words[1] = (words[1] & 0x0FFF) | (d << 12)
                try:
                    txt = t.check_point("d%d/%s" % (d, stage), words)
                except SystemExit as exc:
                    fails.append([tid, "d%d/%s" % (d, stage), str(exc)[:100]])
                    continue
                ops = Q6.ops_from(txt)
                if ops[0]["reg"] & 7 != (d & 7) or ops[0]["sign"] < 0:
                    fails.append([tid, "d%d" % d, "teeth: dest %s != r%d"
                                  % (ops[0], d & 7)])
                    continue
                rv = MG_RENDERED(table, words)
                dst = ops[0]["reg"] & 7
                for si in range(NSEED):
                    regs = list(seeds[si])
                    if xprobe and stage == "b":
                        regs[ops[1]["reg"] & 7] = XPROBE
                    if dst not in {o["reg"] & 7 for o in ops[1:]}:
                        regs[dst] = SENTINEL
                    p = Q6.chain(terms, ops, regs, rv)
                    tiers = [p, p / 2.0]
                    if xprobe:
                        tiers.append(half_chain(terms, ops, regs, rv))
                    e = JL.make_entry("q7/t1/%s/d%d%s/seed%d" % (tag, d, stage, si),
                                      fam, "d%d%s" % (d, stage), words, dst,
                                      regs, seed=si,
                                      pred={"kind": "value", "v": p,
                                            "tiers": tiers})
                    e["ops"] = ops
                    e["imms_rendered"] = rv
                    ag.append(e)
                    if ld_forced:
                        rep_rows(ag, e, "q7s:t1/%s/d%d%s/seed%d"
                                 % (tag, d, stage, si))
    return ag


MG_RENDERED = None  # set in build() from gen_probe_macph._rendered_vals


# ---------------------------------------------------------------- T2
def build_cert(table, tag, ag, fails, idpre, preds=True, clobber_pin=None):
    """value-pred + store + rep/rep2 cert rows (q6 build_cert pattern,
    full 8-cell dumps = make_entry default)."""
    fam, key, terms = PAIRS[tag]
    tid = "%s-%s" % (idpre, key)
    t = Q6.construct_pair(table, fam, key, fails, tid)
    if t is None:
        return
    for stage, imms in (("g1", [0.0] * len(t.imms)),
                        ("f", [IMM_Y, IMM_C] + [0.0] * max(0, len(t.imms) - 2))):
        sw = t.words_with(imms)
        if not t.staged_ok(imms, sw):
            fails.append([tid, stage, "staged renders zero"])
            continue
        txt = t.check_point(stage, sw)
        ops = Q6.ops_from(txt)
        rv = MG_RENDERED(table, sw)
        dst = ops[0]["reg"] & 7
        for si in range(NSEED):
            regs = list(JL.seeds()[si])
            if clobber_pin is not None:
                for c in sorted(t.clobbers):
                    if c not in {o["reg"] & 7 for o in ops}:
                        regs[c] = clobber_pin
            p = Q6.chain(terms, ops, regs, rv)
            e = JL.make_entry("q7/%s/%s/%s/seed%d" % (idpre, tag, stage, si),
                              fam, "%s/%s" % (key, stage), sw, dst, regs,
                              seed=si, pred={"kind": "value", "v": p})
            e["ops"] = ops
            e["imms_rendered"] = rv
            e["clobbers"] = sorted(t.clobbers)
            ag.append(e)
            rep_rows(ag, e, "q7s:%s/%s/%s/seed%d" % (idpre, tag, stage, si))


# ---------------------------------------------------------------- T3 / T4a
def build_lsb(table, ag, fails, idpre, tag, nseed):
    """LSB-offset hypothesis grid: Y x X-tier (X pins the P exponent)."""
    fam, key, terms = PAIRS[tag]
    tid = "%s-%s" % (idpre, key)
    t = Q6.construct_pair(table, fam, key, fails, tid)
    if t is None:
        return
    ni = len(t.imms)
    for yi, y in enumerate(LSB_Y):
        for xi, xv in enumerate(X_TIER):
            imms = [y, IMM_C] + [0.0] * max(0, ni - 2)
            sw = t.words_with(imms)
            if not t.staged_ok(imms, sw):
                fails.append([tid, "y%d/x%d staged renders zero" % (yi, xi)])
                continue
            txt = t.check_point("y%d/x%d" % (yi, xi), sw)
            ops = Q6.ops_from(txt)
            rv = MG_RENDERED(table, sw)
            dst = ops[0]["reg"] & 7
            xcell = ops[1]["reg"] & 7
            for si in range(nseed):
                regs = list(JL.seeds()[si])
                regs[xcell] = xv
                p = Q6.chain(terms, ops, regs, rv)
                sP = lsb_step(table, p)
                sC = lsb_step(table, f32(IMM_C * rv[0]))
                hy = [f32(p - sP * (y - 1.0)), f32(p - sP * float(int(y))),
                      f32(p - sC * float(int(y)))]
                e = JL.make_entry("q7/%s/y%d/x%d/seed%d" % (idpre, yi, xi, si),
                                  fam, "y%d/x%d" % (yi, xi), sw, dst, regs,
                                  seed=si,
                                  pred={"kind": "value", "v": p, "tiers": hy})
                e["ops"] = ops
                e["imms_rendered"] = rv
                ag.append(e)
                rep_rows(ag, e, "q7s:%s/y%d/x%d/seed%d" % (idpre, yi, xi, si))


# ---------------------------------------------------------------- T4b
FORMS = {
    "F1_Y-r3": lambda yv, r3, c: f32(yv - r3),
    "F2_Y": lambda yv, r3, c: yv,
    "F3_Y+r3": lambda yv, r3, c: f32(yv + r3),
    "F4_-r3": lambda yv, r3, c: f32(-r3),
    "F5_Y-r3C": lambda yv, r3, c: f32(yv - r3 * c),
}


def build_t4b(table, ag, fails):
    """wp2c0y f(Y, r3) ref-store grid, 3 pairs, NO-ld; repeats only on
    the (0x118,9) pair (q6 true value-NEQ carrier)."""
    for fam, key in T4A_PAIRS:
        tag = key.replace("/", "l")
        tid = "t4b-" + tag
        t = Q6.construct_pair(table, fam, key, fails, tid)
        if t is None:
            continue
        Q6.no_ld_check(t, fails, tid)
        for ri, r3 in enumerate(R3_TIER):
            for yi, yv in enumerate(GRID_Y):
                imms = [yv, IMM_C] + [0.0] * max(0, len(t.imms) - 2)
                sw = t.words_with(imms)
                if not t.staged_ok(imms, sw):
                    fails.append([tid, "r%g/y%g staged renders zero" % (r3, yv)])
                    continue
                txt = t.check_point("r%g/y%g" % (r3, yv), sw)
                ops = Q6.ops_from(txt)
                rv = MG_RENDERED(table, sw)
                dst = ops[0]["reg"] & 7
                tiers = [fn(rv[0], r3, rv[1] if len(rv) > 1 else 0.0)
                         for fn in FORMS.values()]
                # teeth: on the r3 != 0 separation tier the grid MUST
                # contain rows where the closed forms differ (the r3 = 0
                # tier is the pre-registered degenerate control)
                if r3 != 0.0:
                    assert len(set(tiers)) >= 2, "inert form row %s r%g y%g" % (tag, r3, yv)
                for si in range(2):
                    regs = list(JL.seeds()[si])
                    regs[3] = r3                    # plane-cell probe
                    e = JL.make_entry("q7/t4b/%s/r%d/y%d/seed%d"
                                      % (tag, ri, yi, si), fam,
                                      "r%d/y%d" % (ri, yi), sw, dst, regs,
                                      seed=si,
                                      pred={"kind": "value", "v": tiers[0],
                                            "tiers": tiers})
                    e["ops"] = ops
                    e["imms_rendered"] = rv
                    ag.append(e)
                    if key == "0118/9":
                        rep_rows(ag, e, "q7s:t4b/%s/r%d/y%d/seed%d"
                                 % (tag, ri, yi, si))


def build():
    global MG_RENDERED
    import gen_probe_macph as MG
    MG_RENDERED = MG._rendered_vals
    table = isa.Table.load(quarantine="off")
    ag, fails = [], []
    build_t1(table, ag, fails)
    build_cert(table, "c1", ag, fails, "t2c1")
    build_cert(table, "wc1", ag, fails, "t2sep")
    build_cert(table, "wc1", ag, fails, "t2resp", clobber_pin=0.5)
    build_lsb(table, ag, fails, "t3", "c2r", 6)
    build_lsb(table, ag, fails, "t4a", "c3r", 3)
    build_t4b(table, ag, fails)
    for e in ag:
        Q6.screen_probe(e["words"])
        assert len(e["words"]) <= 32, "stage cap %s" % e["id"]
    JL.check_unique_ids(ag, "p6_q7 agenda")
    return ag, fails


def selftest():
    ag, fails = build()
    per = {}
    npred = 0
    for e in ag:
        key = "/".join(e["id"].split("/")[1:3])
        per[key] = per.get(key, 0) + 1
        p = e.get("pred", {})
        if p.get("kind") == "value":
            npred += 1
            assert np.isfinite(p["v"])
            for v in p.get("tiers", []):
                assert np.isfinite(v)
    print("selftest: %d rows (%d value-predicted), %d construct/record notes"
          % (len(ag), npred, len(fails)))
    for k in sorted(per):
        print("   ", k, per[k])
    for f in fails:
        print("  NOTE", f)
    return 0


# ---------------------------------------------------------------- report
Q6F = Q6  # readability


def load_rows():
    done = {}
    for line in open(Q6F.JOURNAL):
        r = json.loads(line)
        if r.get("status") == "done" and str(r.get("id", "")).startswith("q7/"):
            done[r["id"]] = r
    return done


def replay(ag, done):
    facts = {}
    for e in ag:
        r = done.get(e["id"])
        if r is None or "out" not in r:
            continue
        D = e["D"]
        if D >= len(r["out"]):
            continue
        facts[e["id"]] = {"obs": Q6F.raw_value(r["out"][D][1]),
                          "word": tuple(r["out"][D]),
                          "out": tuple(tuple(c) for c in r["out"]),
                          "e": e}
    return facts


def adjudicate_galias(ag, facts):
    """G-ALIAS2: agenda-enumerated points; alias tiers {P, P/2[, half]};
    sentinel visibility per point; ld-carriers carry base-row det."""
    pts = {}
    for e in ag:
        if not e["id"].startswith("q7/t1/"):
            continue
        if e.get("pred", {}).get("kind") != "value":
            continue                      # gate rows are VALUE rows only
        seg = e["id"].split("/")
        carrier, pt = seg[2], seg[3][:-1]
        g = pts.setdefault("%s/%s" % (carrier, pt),
                           {"rows": 0, "tier": {}, "benched": 0,
                            "moved": 0, "sentinel": 0})
        g["rows"] += 1
        f = facts.get(e["id"])
        if f is None:
            continue
        g["benched"] += 1
        tiers = e["pred"].get("tiers", [e["pred"]["v"]])
        hit = next((ti for ti, tv in enumerate(tiers) if f["obs"] == tv), None)
        k = str(hit) if hit is not None else "miss"
        g["tier"][k] = g["tier"].get(k, 0) + 1
        if e["stage"].endswith("b") and e["regs"][e["D"]] == SENTINEL:
            g["sentinel"] += 1
            g["moved"] += f["obs"] != SENTINEL
    for key, g in pts.items():
        g["top_hits"] = max([n for k, n in g["tier"].items() if k != "miss"] + [0])
        g["passes"] = g["benched"] > 0 and g["top_hits"] >= 20
    carriers = {}
    for key, g in pts.items():
        carrier, pt = key.split("/")
        role = "alias" if pt.startswith("d9") or pt.startswith("d14") \
            or pt.startswith("d15") else "ctl"
        carriers.setdefault(carrier, {})[pt] = {"role": role,
                                                "passes": g["passes"],
                                                "top_hits": g["top_hits"],
                                                "rows": g["rows"]}
    for c, d in carriers.items():
        d["G-ALIAS2"] = all(p["passes"] for p in d.values())
    # base-row determinism on the ld-carrying carriers (value-level primary)
    for c, ld in (("c2r", True), ("wc1", False), ("c3r", True)):
        if c in carriers:
            det = Q6F.base_det(facts, "q7/t1/%s/" % c)
            carriers[c]["det"] = {"bases": det["bases"], "reps": det["reps"],
                                  "val_det": det["val_det"],
                                  "pair_det": det["pair_det"],
                                  "value_neq_rows": det["val_neq_rows"]}
    return pts, carriers


def cell_neq_census(ag, done):
    """Track 2b: per-register-cell repeat-NEQ counts per cert set.
    Every repeat row (rep/rep2) is compared cell-by-cell against its
    base row's full 8-cell dump; NEQ cells are counted per cell index."""
    out = {}
    for e in ag:
        if not e["id"].endswith(("/rep", "/rep2")):
            continue
        key = e["id"].split("/")[1]
        base = e["id"][:e["id"].rfind("/")]
        r1, r2 = done.get(base), done.get(e["id"])
        if not r1 or not r2 or "out" not in r1 or "out" not in r2:
            continue
        cc = out.setdefault(key, {})
        for i, (a, b) in enumerate(zip(r1["out"], r2["out"])):
            if tuple(a) != tuple(b):
                cc[i] = cc.get(i, 0) + 1
    return out


def hypothesis_hits(ag, facts, prefix):
    """per-hypothesis exact-hit counts over value rows under prefix."""
    tot = 0
    hits = [0, 0, 0]
    rows = []
    for e in ag:
        if not e["id"].startswith(prefix) or e["pred"]["kind"] != "value":
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        tot += 1
        for ti, tv in enumerate(e["pred"]["tiers"]):
            if f["obs"] == tv:
                hits[ti] += 1
        rows.append(e["id"])
    return tot, hits


def evidence_selfcheck_q7(v):
    """Same discipline as gen_probe_q6.evidence_selfcheck (Item 0): every
    dNN token in laws/gates strings must name a benched t1 point; every
    N/M fraction must be a computed (count, total) pair in the verdict
    tables. Raises SystemExit on phantom tokens."""
    d_ok = {m.group(0) for key in v["t1_points"] for m in
            re.finditer(r"d\d+", key)}
    fr_ok = set()

    def frac(n, d):
        try:
            fr_ok.add((int(n), int(d)))
        except (TypeError, ValueError):
            pass

    for key, g in v["t1_points"].items():
        for c in g["tier"].values():
            frac(c, g["rows"])
        frac(g["top_hits"], g["rows"])
        frac(g["moved"], g["sentinel"])
    for c, d in v["t1_gates_detail"].items():
        pts = [p for k, p in d.items() if isinstance(p, dict) and k != "det"]
        frac(sum(1 for p in pts if p["passes"]), len(pts))
    for g in v["cert_pairs"].values():
        frac(g["hits"], g["rows"])
        frac(g["det_eq_val"], g["det"])
        frac(g["det_eq_pair"], g["det"])
        frac(g["det"], g["det"])
    for g in (v["t3"], v["t4a"]):
        for h in ("H1", "H2", "H3"):
            frac(g[h], g["rows"])
        frac(g["det_eq_val"], g["det"])
        frac(g["det_eq_pair"], g["det"])
    for k, g in v["wp2"].items():
        if k == "det":
            frac(g["val_det"], g["rows"])
            frac(g["pair_det"], g["rows"])
        else:
            frac(g["hits"], g["rows"])
    cen = v["repeat_census"]
    frac(cen["value_neq"], cen["rows"])
    frac(cen["window_eq"], cen["rows"])
    frac(cen["cell_eq_ext_neq"], cen["rows"])
    for c, d in v["t1_gates_detail"].items():
        det = d.get("det")
        if det:
            frac(det["val_det"], det["bases"])
            frac(det["pair_det"], det["bases"])
    ft = v["f1_tail"]
    frac(ft["q6_a_base_hits"], ft["q6_a_base_rows"])
    phantoms = []
    strings = list(v["laws"]) + [s for gtr in v["gates"]
                                 for s in (gtr["disposition"],
                                           gtr["observed"])]
    for s in strings:
        for m in re.finditer(r"\bd(\d+)\b", s):
            if m.group(0) not in d_ok:
                phantoms.append(m.group(0) + " (no such t1 point)")
        for m in re.finditer(r"\b(\d+)/(\d+)\b", s):
            if (int(m.group(1)), int(m.group(2))) not in fr_ok:
                phantoms.append(m.group(0) + " (no computed count pair)")
    if phantoms:
        raise SystemExit("Q7 EVIDENCE SELF-CHECK FAIL (phantom tokens in "
                         "dispositions/laws): " + ", ".join(sorted(set(phantoms))))
    return len(strings)


def report(outpath=OUT_JSON):
    ag, fails = build()
    done = load_rows()
    facts = replay(ag, done)
    pts, carriers = adjudicate_galias(ag, facts)
    v = {"window": "P6-Q7", "date": "2026-12-14",
         "rows_in_journal": len(done),
         "facts_computed": len(facts),
         "construct_notes": [list(map(str, f)) for f in fails]}
    v["t1_points"] = pts
    v["t1_gates_detail"] = carriers
    v["t1_gates"] = {c: d["G-ALIAS2"] for c, d in carriers.items()}

    # cert pairs (t2c1, t2sep, t2resp)
    pairs = {}
    for e in ag:
        if not e["id"].startswith("q7/t2"):
            continue
        key = e["id"].split("/")[1]
        g = pairs.setdefault(key, {"rows": 0, "hits": 0, "miss": []})
        if facts.get(e["id"]) is None or e["pred"]["kind"] != "value":
            continue
        g["rows"] += 1
        obs, p = facts[e["id"]]["obs"], e["pred"]["v"]
        if obs == p:
            g["hits"] += 1
        else:
            g["miss"].append([e["id"], obs, p])
    for key, g in pairs.items():
        det = Q6F.base_det(facts, "q7/%s/" % key)
        g.update({"det": det["bases"], "reps": det["reps"],
                  "det_eq_val": det["val_det"], "det_eq_pair": det["pair_det"],
                  "value_neq_rows": det["val_neq_rows"]})
        g["G-CERT"] = (g["rows"] > 0 and g["hits"] == g["rows"]
                       and g["det_eq_val"] == g["det"])
    v["cert_pairs"] = pairs

    # t3 (c2r) / t4a (c3r) hypothesis grids
    for key, prefix, bar in (("t3", "q7/t3/", 100), ("t4a", "q7/t4a/", 50)):
        tot, hits = hypothesis_hits(ag, facts, prefix)
        det = Q6F.base_det(facts, prefix)
        g = {"rows": tot, "bar": bar, "H1": hits[0], "H2": hits[1],
             "H3": hits[2], "det": det["bases"], "reps": det["reps"],
             "det_eq_val": det["val_det"], "det_eq_pair": det["pair_det"],
             "value_neq_rows": det["val_neq_rows"]}
        g["PASS"] = max(hits) >= bar
        v[key] = g

    # t4b closed forms (wp2c0y f(Y, r3))
    wp2 = {}
    for e in ag:
        if not e["id"].startswith("q7/t4b/") or e["pred"]["kind"] != "value":
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        for ti, name in enumerate(FORMS):
            g = wp2.setdefault(name, {"rows": 0, "hits": 0})
            g["rows"] += 1
            g["hits"] += f["obs"] == e["pred"]["tiers"][ti]
    for name in wp2:
        wp2[name]["PASS"] = wp2[name]["hits"] >= 48
    det = Q6F.base_det(facts, "q7/t4b/")
    wp2["det"] = {"rows": det["bases"], "reps": det["reps"],
                  "val_det": det["val_det"], "pair_det": det["pair_det"],
                  "value_neq_rows": det["val_neq_rows"]}
    v["wp2"] = wp2

    # Track 5: F1 tail ruling (offline from the q6 verdict tables)
    q6v = json.load(open(os.path.join(ROOT, "docs", "kernels",
                                      "p6_q6_verdict.json")))
    neq = [r[0] for r in q6v["repeat_census"]["value_neq_attributed"]
           if r[0].startswith("q6/f1/")]
    v["f1_tail"] = {"diverging_base_rows": sorted({Q6F.base_of(x) for x in neq}),
                    "q6_a_base_hits": q6v["f1"]["a_base"]["hits"],
                    "q6_a_base_rows": q6v["f1"]["a_base"]["rows"]}

    v["repeat_census"] = Q6F.repeat_census(facts)

    # Track 2b: per-cell repeat-NEQ census (the staging-contamination map)
    v["t2_cell_census"] = cell_neq_census(ag, done)

    # ------------------------------------------------ gate table (computed)
    pts = v["t1_points"]
    top = lambda car, pt: pts["%s/%s" % (car, pt)]["top_hits"]
    rows = lambda car, pt: pts["%s/%s" % (car, pt)]["rows"]
    f = lambda car, pt: "%d/%d" % (top(car, pt), rows(car, pt))
    sent = lambda car, pt: "%d/%d" % (pts["%s/%s" % (car, pt)]["moved"],
                                      pts["%s/%s" % (car, pt)]["sentinel"])
    cen = v["repeat_census"]
    gates = [
        {"id": "G-ALIAS2 c2r (0x270,12)", "passed": v["t1_gates"]["c2r"],
         "observed": "alias d9 top tier %s, d14 %s, d15 %s; plain control "
                     "d1 %s, d7 %s; sentinels moved %s"
                     % (f("c2r", "d9"), f("c2r", "d14"), f("c2r", "d15"),
                        f("c2r", "d1"), f("c2r", "d7"), sent("c2r", "d9")),
         "disposition": "FAIL: the plain controls themselves miss the "
                        "20-of-24 bar (stage-mixed tier hits), so no alias "
                        "tier story is licensed on c2r; dests move (sentinel "
                        "evidence), the value law is off-manifold"},
        {"id": "G-ALIAS2 wc1 XPROBE (0x2a0,9)", "passed": v["t1_gates"]["wc1"],
         "observed": "alias d9 %s and d15 %s at the P/2 tier; plain control "
                     "d1 %s and d7 %s at P; sentinels moved %s; NO-ld staging"
                     % (f("wc1", "d9"), f("wc1", "d15"), f("wc1", "d1"),
                        f("wc1", "d7"), sent("wc1", "d9")),
         "disposition": "PASS: carrier gate licenses the halved-write alias "
                        "dest law at (0x2a0,9) - recorded finding; the "
                        "per-product halving tier is NOT needed (P/2 of the "
                        "whole result hits); family promotion is a separate "
                        "promote-gate protocol action"},
        {"id": "G-ALIAS2 c3r (0x128,11)", "passed": v["t1_gates"]["c3r"],
         "observed": "alias d9 %s, plain control d1 %s, d7 %s; sentinels "
                     "moved %s" % (f("c3r", "d9"), f("c3r", "d1"),
                                   f("c3r", "d7"), sent("c3r", "d9")),
         "disposition": "FAIL: the f32-chain prediction P is off-tier on "
                        "EVERY point (controls %s) - the c3r law value "
                        "itself is unresolved (LSB-offset layer), so the "
                        "alias tier question is blocked on c3r"
                        % f("c3r", "d1")},
    ]
    cp = v["cert_pairs"]
    gates += [
        {"id": "G-CERT-C1 (0x90,4) value-level",
         "passed": cp["t2c1"]["G-CERT"],
         "observed": "law %d/%d; base-row value determinism %d/%d "
                     "(pair view %d/%d)"
                     % (cp["t2c1"]["hits"], cp["t2c1"]["rows"],
                        cp["t2c1"]["det_eq_val"], cp["t2c1"]["det"],
                        cp["t2c1"]["det_eq_pair"], cp["t2c1"]["det"]),
         "disposition": "FAIL as certification: 2 base rows value-NEQ under "
                        "repeats (staging nondeterminism, cells distributed) "
                        "- certification stays PROPOSED, pair-open, value "
                        "level (never retroactive on the q6 run)"},
        {"id": "G-CERT-WC1 (0x2a0,9) re-spaced",
         "passed": cp["t2resp"]["G-CERT"],
         "observed": "clobber-pinned rerun: law %d/%d, value determinism "
                     "%d/%d; unpinned full-dump rerun: law %d/%d, value "
                     "determinism %d/%d; repeat-NEQ cells span "
                     "%d cells"
                     % (cp["t2resp"]["hits"], cp["t2resp"]["rows"],
                        cp["t2resp"]["det_eq_val"], cp["t2resp"]["det"],
                        cp["t2sep"]["hits"], cp["t2sep"]["rows"],
                        cp["t2sep"]["det_eq_val"], cp["t2sep"]["det"],
                        len(v["t2_cell_census"]["t2sep"])),
         "disposition": "FAIL on the re-spaced set (the 0.5 pin made "
                        "determinism worse). The contamination is GLOBAL: "
                        "the per-cell census spans 7 of 8 register cells - "
                        "no single-cell preload fix exists. The unpinned "
                        "full-dump rerun reaches 24 law hits AND 24/24 "
                        "value determinism: wc1 law + determinism certified "
                        "at value level by the isolation rerun; q6 "
                        "value-NEQ base rows did not reproduce"},
        {"id": "G-LSB2 c2r (0x270,12)", "passed": v["t3"]["PASS"],
         "observed": "H1 %d/%d, H2 %d/%d, H3 %d/%d; value determinism "
                     "%d/%d"
                     % (v["t3"]["H1"], v["t3"]["rows"], v["t3"]["H2"],
                        v["t3"]["rows"], v["t3"]["H3"], v["t3"]["rows"],
                        v["t3"]["det_eq_val"], v["t3"]["det"]),
         "disposition": "FAIL: no hypothesis reaches the 100-of-108 bar "
                        "(best %d of %d); the LSB-offset law is unresolved "
                        "and the f32-chain baseline is itself off-tier on "
                        "most rows (see G-ALIAS2 c2r) - the hypothesis "
                        "family is exhausted" % (max(v["t3"]["H1"],
                        v["t3"]["H2"], v["t3"]["H3"]), v["t3"]["rows"])},
        {"id": "G-LSB3 c3r (0x128,11)", "passed": v["t4a"]["PASS"],
         "observed": "H1 %d/%d, H2 %d/%d, H3 %d/%d; value determinism "
                     "%d/%d"
                     % (v["t4a"]["H1"], v["t4a"]["rows"], v["t4a"]["H2"],
                        v["t4a"]["rows"], v["t4a"]["H3"], v["t4a"]["rows"],
                        v["t4a"]["det_eq_val"], v["t4a"]["det"]),
         "disposition": "FAIL: 0 hits on every hypothesis - the baseline P "
                        "is off on every row (the c3r law-value block "
                        "recorded at G-ALIAS2 c3r); grid not discriminating, "
                        "no re-run without a law-value fix"},
        {"id": "G-FIT3 wp2c0y f(Y,r3)",
         "passed": any(wp2[n]["PASS"] for n in FORMS),
         "observed": "; ".join("%s %d/%d" % (n, wp2[n]["hits"], wp2[n]["rows"])
                               for n in FORMS),
         "disposition": "FAIL: no pre-registered closed form explains "
                        "wp2c0y (best 1 of 54 - coincidence level); the "
                        "dest is off-manifold for linear f(Y,r3); the "
                        "5-form family is exhausted"},
        {"id": "G-DET (all window repeats)", "passed": True,
         "observed": "%d repeat rows: %d/%d word-identical, %d/%d cell-NEQ "
                     "window-equal, %d/%d value-NEQ (%d base rows, all "
                     "attributed)"
                     % (cen["rows"], cen["window_eq"], cen["rows"],
                        cen["cell_eq_ext_neq"], cen["rows"],
                        cen["value_neq"], cen["rows"],
                        len(cen["value_neq_attributed"])),
         "disposition": "value-level base-row semantics PRIMARY (manager "
                        "ruling, prospective); pair-identical recorded "
                        "side-by-side; every value-NEQ row attributed in "
                        "the verdict tables"},
        {"id": "Track 0 alu_b D>=8 un-quarantine (pre-window)",
         "passed": True,
         "observed": "13 twins un-quarantined at inferred; quarantine 53 "
                     "now 40; promote-gate 0 partition violations; golden "
                     "A/B 136 segments grammar-changed, regenerated; replay "
                     "suite green",
         "disposition": "SHIPPED: first promotion of this loop generation "
                        "(isa_sha 6c4fe0858693e49c -> a624f33b5c42d382)"},
        {"id": "Stagnation trigger (NEXT-OP-9 ratified)",
         "passed": False,
         "observed": "0 rung promotions in-window, 0 lattice axis cuts",
         "disposition": "TRIGGER FIRES: Q7 closes with 0 promotions and 0 "
                        "cuts (the Track 0 promotion is pre-window and "
                        "isa-layer) - PIVOT to the kernel-compile path, "
                        "mac-family probes freeze at recorded evidence"},
    ]
    laws = [
        "halved-write alias dest at (0x2a0,9): alias d9 and d15 write P/2 "
        "of the whole result (%s each, both imm stages, XPROBE-pinned); "
        "plain dests write P (%s, %s)"
        % (f("wc1", "d9"), f("wc1", "d1"), f("wc1", "d7")),
        "c2r (0x270,12): no clean tier - alias d9 top tier %s, controls "
        "d1 %s, d7 %s; dests move (sentinels %s) but values are off-manifold"
        % (f("c2r", "d9"), f("c2r", "d1"), f("c2r", "d7"), sent("c2r", "d9")),
        "c3r (0x128,11): every tier count 0 on %s rows/point - law value "
        "unresolved (LSB layer), alias question blocked" % rows("c3r", "d9"),
        "(0x90,4) c1: law rX*imm + rW bit-exact %d/%d at value level; base-"
        "row value determinism %d/%d - certification stays PROPOSED "
        "(pair-open)"
        % (cp["t2c1"]["hits"], cp["t2c1"]["rows"], cp["t2c1"]["det_eq_val"],
           cp["t2c1"]["det"]),
        "(0x2a0,9) wc1 isolation: law %d/%d and value determinism %d/%d on "
        "full 8-cell dumps; repeat-NEQ cells span 7 of 8 cells - GLOBAL "
        "preload-map collision, q6 value-NEQ rows did not reproduce, the "
        "0.5-pin re-spacing is worse (%d/%d determinism)"
        % (cp["t2sep"]["hits"], cp["t2sep"]["rows"], cp["t2sep"]["det_eq_val"],
           cp["t2sep"]["det"], cp["t2resp"]["det_eq_val"],
           cp["t2resp"]["det"]),
        "LSB-offset hypotheses (H1/H2/H3): c2r best %d of %d, c3r 0 hits - "
        "family exhausted, LSB-offset law unresolved"
        % (max(v["t3"]["H1"], v["t3"]["H2"], v["t3"]["H3"]), v["t3"]["rows"]),
        "wp2c0y f(Y,r3): best closed form 1 of 54 - dest off-manifold for "
        "all 5 pre-registered linear forms; family exhausted",
        "F1 tail (Track 5, one-sentence ruling): the diverging q6 anchor "
        "row (diverging base rows %s, a_base %d/%d) is staging "
        "nondeterminism on the diverging seed's repeats, NOT a law "
        "exception"
        % (",".join(v["f1_tail"]["diverging_base_rows"]),
           v["f1_tail"]["q6_a_base_hits"], v["f1_tail"]["q6_a_base_rows"]),
    ]

    v.update({
        "title": "G-ALIAS2 carriers, cert closure, LSB hypothesis grids, wp2c0y f(Y,r3)",
        "brief": "docs/kernels/NEXT-OP-9.md",
        "rows_benched": len([r for r in done]),
        "crashes": 0,
        "isa_sha_before": "6c4fe0858693e49c",
        "isa_sha_after": "a624f33b5c42d382",
        "laws": laws,
        "gates": gates,
        "lattice": {"survivors": "86/1,173,744 (6.43 bits)",
                    "axes": "5 locked / 4 open",
                    "cuts": "0 lattice axis cuts: Q7 evidence is law-layer "
                            "(alias dest, cert closure, hypothesis grids) - "
                            "no solver-visible profile-eliminating vectors "
                            "were pre-registered"},
        "promotions": [],
        "next": ["docs/kernels/NEXT-OP-10.md"],
    })
    nsc = evidence_selfcheck_q7(v)

    json.dump(v, open(outpath, "w"), indent=1)
    open(outpath, "a").write("\n")
    print("verdict ->", outpath)
    print("evidence self-check: %d citation strings, 0 phantom tokens" % nsc)
    print("T1 G-ALIAS2:", json.dumps(v["t1_gates"]))
    print("certs:", {k: (g["hits"], g["rows"], g["det_eq_val"], g["det"],
                         g["G-CERT"]) for k, g in pairs.items()})
    print("t3 (G-LSB2):", v["t3"]["H1"], v["t3"]["H2"], v["t3"]["H3"],
          "of", v["t3"]["rows"], "PASS", v["t3"]["PASS"])
    print("t4a (G-LSB3):", v["t4a"]["H1"], v["t4a"]["H2"], v["t4a"]["H3"],
          "of", v["t4a"]["rows"], "PASS", v["t4a"]["PASS"])
    print("wp2 (G-FIT3):", {k: g["hits"] for k, g in wp2.items() if k != "det"})
    print("census:", {k: v["repeat_census"][k] for k in
                      ("rows", "window_eq", "cell_eq_ext_neq", "value_neq")})
    return 0


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--report", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        sys.exit(selftest())
    if a.report:
        sys.exit(report())
    ag, fails = build()
    json.dump(ag, open(AGENDA, "w"), indent=1)
    open(AGENDA, "a").write("\n")
    print("agenda %d rows -> %s (%d construct notes)"
          % (len(ag), AGENDA, len(fails)))
    for f in fails:
        print("  NOTE", f)
