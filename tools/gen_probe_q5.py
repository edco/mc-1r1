#!/usr/bin/env python3
"""P6-Q5 window (NEXT-OP-7 iteration-10 plan): the D>=8 dest-visibility
grid, the 0x3b0/len6 bit-12 pair-law toggle grid, the per-(class,body_len)
mac-family certification grids, and the mac_p1p2wc1 staging-contamination
control.

PRE-REGISTERED (this docstring IS the pre-registration; the window's
prereg sha binds it).

Track 1 - D >= 8 dest visibility and dest law (grammar-harvest audit).
  Carrier: the mac_p1p2c2r constructed template (its law is EXACT 32/32,
  P6-MACP10). The template word's D nibble is set to d = 0,1,7 (controls,
  exact family) and d = 8,9,14,15 (the harvested alias nibbles; bit 15 set).
  12 canonical seeds x 2 imm stages (g1 = all-zero imms, f = Y/C staged).
  The harness read-back is DT40 0x0010..0x0017 (the LEGACY_POSTAMBLE
  r0..r7 stores), so an alias write to r(d-8) = r(d & 7) IS visible at
  cell 0x0010 + (d & 7): this grid does NOT rely on the read-window depth
  that bound P6-Q4R. Prediction for every row = the family law value P
  (chain over the law's slot map, staged regs, RENDERED immediates).
  Gates:
    G-VIS:  among the d >= 8 rows, the dest cell (d & 7) differs from the
            staged PRE value on >= 12 rows -> D >= 8 writes ARE visible
            (refutes "D >= 8 is protocol-invisible" as a general claim).
            Zero visible writes on all rows = the P6-Q4R wall, recorded.
    G-LAW:  d < 8 rows hit P exactly (control sanity). d >= 8 rows:
            all == P -> alias dest + law IDENTICAL to D < 8;
            all == P/2 -> the quarantined *_1 halving law;
            mixed/other -> recorded fork, no dest-law promotion.
  The 52 quarantined D >= 8 variants stay quarantined; a G-VIS + G-LAW
  pass licenses a follow-up UNQUARANTINE proposal, this window records.

Track 2 - 0x3b0/len6 bit-12 toggle (the P6-Q4H pair law at a certified
  length, on the certified pair itself). The pair's canonical line
  (class 0x3b0, body_len 6) is decoded under the harvest grammar; its
  cond unit word is toggled: base, clear bit 12 (the harvest bit), clear
  bits 13 / 14 (the cc operand top), clear bit 15. 12 seeds each.
  Predictions: bit-12 and bit-15 rows word_eq the base row's stored dest
  word (bits 15-12 dest-INERT); bits 13/14 rows are RECORDED (expected
  to DIFFER: cc operand, the pair law's negative control).
  Gates:
    G-PAIR12: bit-12 rows dest-equal base 12/12 -> bits 15-12 inert
              certified at (0x3b0, 6).
    G-PAIRCC: >= 10/12 of the bit-13/bit-14 rows DEST-DIFFER base (the
              toggle test has teeth; a silent program = G-PAIRCC fails).

Track 3 - per-(class, body_len) certification of the top inferred
  families. For each family the top 4 corpus pairs (by line count) at
  their catalog lengths get a 12-seed x 2-stage grid on the pair's
  canonical line under the family's confirmed law:
    mac_p1p2c2r   rD <- rX*Y + W + imm24*Z      (slot map X*Y, L, K*C)
    mac_p1p2c3r   rD <- D + rX*Y + imm32*Z
    mac_p1wc1     rD <- rX*Y + imm16*Z
    mac_p1p2c1    rD <- rX*Y + imm16*Z + W      (macp10 scored 0/48: the
                  law rides as written on its 4-op layout; pairs whose
                  operand layout is 3-op/1-imm (rD, rX, #imm16, rW) carry
                  the PRE-REGISTERED CANDIDATE law rD = rX * imm + rW
                  (fork-2 experiment); every miss is a recorded fork)
    mac_p1p2wp2c0y  NO confirmed law: REF-STORE grid (12 seeds x 2
                  stages, word_eq repeats), offline law candidate fit runs
                  post-window (the p6_macp2 dest = Y - r3 12/12 candidate).
  G-FIT(pair): every predicted row hits its value bit-exactly, with the
  macp10 documented tier: rows whose RENDERED immediates are non-canonical
  f32-grid values pass at divergence <= 64 LSB; canonical-render rows must
  hit exactly. A pair PASSES iff all its predicted rows pass. Promotion:
  status_by_length promotes ONLY the passing (class, body_len) pairs, the
  class floor stays `inferred` (promote_gate forbids class-level lifting).
  G-DET: every repeat row word_eq its per-seed store (0 tolerance).

Fork 1 - mac_p1p2wc1 staging contamination (macp10 recorded: the g2/y
  canonical-render rows lost the staged X*Y term, dest = K*C). Control
  grid on the wc1 constructed template, stage g2/y, 6 seeds x 4 staging
  variants: (a) base, (b) co-unit words swapped, (c) structure-selector
  word +1, (d) co-units replaced by the no-op word. Prediction = law P
  for every variant; DEST-COUNT of each variant recorded (the variant
  whose dest count differs from base localizes the contamination).
  No gate; recorded fork analysis.

Determinism repeats: every value row carries a word_eq repeat against a
per-seed store key. ALL-ONES dests recorded, never gated.
Predictions use the EXACT f32 chain on rendered immediates.

    python3 tools/gen_probe_q5.py            # -> p6_q5_probes.json
    python3 tools/gen_probe_q5.py --selftest
    python3 tools/gen_probe_q5.py --report   # -> p6_q5_verdict.json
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
import gen_probe_macph as MG                                    # noqa: E402
import isa                                                      # noqa: E402
import disasm                                                   # noqa: E402
from probe_lib import journal as JL                             # noqa: E402
from gen_probe_macp2 import f32, screen                         # noqa: E402
from probe_g9_5 import raw_value                                        # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_q5_probes.json")
OUT_JSON = os.path.join(ROOT, "docs", "kernels", "p6_q5_verdict.json")
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")
PAIRS = os.path.join(ROOT, "docs", "kernels", "family_top_pairs.json")
IMM_Y, IMM_C = -0.375, 1.25

# family -> law chain terms over template ops (macp10 slot map: ops[0] is
# the dest/accumulator term, imm0 -> slot 1, bare term -> slot 3, imm1 ->
# slot 2); None = no confirmed law (ref-store grid)
LAWS = {
    "mac_p1p2c2r":   ([(1, 0), (3, None), (2, 1)], "pred"),
    "mac_p1p2c3r":   ([(0, None), (1, 0), (2, 1)], "pred"),
    "mac_p1wc1":     ([(1, 0), (2, 1)], "pred"),
    "mac_p1p2c1":    ([(1, 0), (2, 1), (3, None)], "pred"),
    "mac_p1p2wp2c0y": (None, "ref"),
}
CERT_FAMS = list(LAWS)
T1_CARRIER = "mac_p1p2c2r"          # exact-law carrier for the D-nibble grid
T1_D = [0, 1, 7, 8, 9, 14, 15]
F1_FAM = "mac_p1wc1"
NSEED = 12                          # JL.seeds() length


def chain(terms, ops, regs, imms):
    acc = np.float32(0.0)
    for t in terms:
        op = ops[t[0]]
        v = np.float32(op["sign"]) * np.float32(regs[op["reg"] & 7])
        if t[1] is not None:
            v = np.float32(v * np.float32(imms[t[1]]))
        acc = np.float32(acc + v)
    return float(acc)


def _canonical(v):
    """raw-grid canonical (macp10 G-FIT tier clause)"""
    v = abs(f32(v))
    return v == 0.0 or float(int(v * 2 ** 30)) == v * 2 ** 30


def _lsb(obs, pred):
    if obs == pred:
        return 0.0
    import math
    e = -30 if obs == 0 else math.floor(math.log2(abs(obs))) - 23
    return abs(obs - pred) / 2.0 ** e


def pair_lines():
    """the certified-pair canonical lines (loader-catalog fixture, the
    same words the 0x3b0 audit selftest uses)"""
    return {(0x3b0, 6): [0x7607, 0x00D0, 0x0831, 0x1FE0, 0x0FE2, 0x2169,
                          0xA006]}


def _law_terms(fam, nops, nimms):
    """family law slot map on the PAIR's operand layout.
    Confirmed law (confirmed=True) = the macp10 map for the 4-op/2-imm
    layout. For layouts the confirmed map does not address, the family's
    LAW CANDIDATE rides when defined (pre-registered here):
      mac_p1p2c1 3-op/1-imm (rD, rX, #imm16, rW): candidate
        rD = rX * imm + rW   (the refuted 4-term law has no slot on this
        layout; this candidate is the fork-2 experiment)
    None = no prediction (ref-store rows)."""
    def fits(terms):
        mops = max(x[0] for x in terms)
        mimm = max((x[1] for x in terms if x[1] is not None), default=-1)
        return nops > mops and nimms > mimm
    base, _ = LAWS[fam]
    if base is not None and fits(base):
        return base, True
    cand = {("mac_p1p2c1", 3, 1): ([(1, 0), (2, None)], "cand_XimmW")}
    t = cand.get((fam, nops, nimms))
    return t if t else (None, None)


def top_pairs(n=4):
    """family -> top 4 pairs by line count, with canonical words"""
    tp = json.load(open(PAIRS))
    words_of = tp["pair_rep_words"]
    out = {}
    for fam in CERT_FAMS:
        rows = []
        for c, nlen, cnt in tp["top_pairs_by_family"].get(fam, []):
            key = "%04x/%d" % (c, nlen)
            w = words_of.get(key)
            if w is None:
                continue
            rows.append((c, nlen, cnt, w))
            if len(rows) >= n:
                break
        out[fam] = rows
    return out


# ---------------------------------------------------------------- T1
def build_t1(table, ag):
    """D-nibble visibility + dest-law grid on the exact c2r template"""
    insts = json.load(open(MG.INSTANCES))
    t = None
    for inst in sorted(insts[T1_CARRIER], key=lambda e: len(e["words"])):
        try:
            t = MG.Construct(table, T1_CARRIER, inst)
            break
        except (Exception, SystemExit):
            continue
    if t is None:
        raise SystemExit("T1: no c2r construct")
    seeds = JL.seeds()
    terms = LAWS[T1_CARRIER][0]
    for stage, imms in (("g1", [0.0] * len(t.imms)),
                        ("f", [IMM_Y, IMM_C] + [0.0] * (len(t.imms) - 2))):
        base_words = t.words_with(imms)
        for d in T1_D:
            words = list(base_words)
            words[0] = (words[0] & ~0xF) | d
            dec = disasm.disassemble_insn(table, words)
            if dec.status == "raw":
                ag.append({"id": "q5/t1/%s/d%d/%s/void" % (stage, d, "raw"),
                           "void": True})
                continue
            rv = MG._rendered_vals(table, words)
            for si in range(NSEED):
                regs = list(seeds[si])
                p = chain(terms, _ops(dec), regs, rv)
                dst = d & 7
                eid = "q5/t1/%s/d%d/seed%d" % (stage, d, si)
                key = "q5s:t1/%s/d%d/seed%d" % (stage, d, si)
                ag.append(JL.make_entry(
                    eid, T1_CARRIER, "%s/d%d" % (stage, d), words, dst, regs,
                    seed=si, pred={"kind": "value", "v": p}))
                ag.append(JL.make_entry(
                    eid + "/rep", T1_CARRIER, "%s/d%d/rep" % (stage, d),
                    words, dst, regs, seed=si,
                    pred={"kind": "ref", "store": key}))
                ag.append(JL.make_entry(
                    eid + "/rep2", T1_CARRIER, "%s/d%d/rep2" % (stage, d),
                    words, dst, regs, seed=si,
                    pred={"kind": "word_eq", "ref": key}))
    return ag


def _ops(dec):
    """operand ops (reg, sign) of a decoded mac line, dest first"""
    txt = dec.text.split(" | ")[0]
    regs, _ = MG.unit_regs(txt)
    return [{"reg": r, "sign": s} for r, s in regs]


# ---------------------------------------------------------------- T2
def build_t2(table, ag):
    """0x3b0/len6 bit-12 toggle pair-law grid"""
    lines = pair_lines()
    base = lines.get((0x3b0, 6))
    if base is None:
        raise SystemExit("T2: 0x3b0/6 canonical line missing")
    dec = disasm.disassemble_insn(table, base)
    if dec.status == "raw":
        raise SystemExit("T2: canonical line does not decode")
    # the cond unit word = the body word whose decoded unit text starts
    # with "cond"
    units = dec.text.split(" | ")
    ci = None
    for i, w in enumerate(base[1:], 1):
        from codec import decode
        for name in table.units["C"]:
            v, f = decode(table.forms_by_name[name], [w])
            if v is not None:
                if v.mnemonic.startswith("cond"):
                    ci = i
                break
        if ci:
            break
    if ci is None:
        raise SystemExit("T2: no cond unit in the canonical line")
    # dest register = the line's first st/ld operand register
    dest = 1
    for u in units:
        parts = u.split()
        if parts and parts[0] in ("st", "ld"):
            tok = parts[1]
            if tok.startswith("r") and len(tok) > 1 and tok[1].isdigit():
                dest = int(tok[1])
                break
    seeds = JL.seeds()
    variants = [("base", base[ci], 0),
                ("clear12", base[ci] & ~0x1000, 12),
                ("clear15", base[ci] & ~0x8000, 15),
                ("clear13", base[ci] & ~0x2000, 13),
                ("clear14", base[ci] & ~0x4000, 14)]
    for si in range(NSEED):
        regs = list(seeds[si])
        key = "q5s:t2/base/seed%d" % si
        ag.append(JL.make_entry("q5/t2/base/seed%d" % si, "0x3b0/len6",
                                "base", base, dest, regs, seed=si,
                                pred={"kind": "ref", "store": key}))
    for name, word, bit in variants[1:]:
        words = list(base)
        words[ci] = word
        d2 = disasm.disassemble_insn(table, words)
        if d2.status == "raw":
            ag.append({"id": "q5/t2/%s/void" % name, "void": True,
                       "reason": "toggle does not decode"})
            continue
        for si in range(NSEED):
            regs = list(seeds[si])
            ag.append(JL.make_entry(
                "q5/t2/%s/seed%d" % (name, si), "0x3b0/len6", name,
                words, dest, regs, seed=si,
                pred={"kind": "word_eq", "ref": "q5s:t2/base/seed%d" % si}))
    return ag


# ---------------------------------------------------------------- T3
def build_t3(table, ag):
    """per-(class, body_len) certification grids"""
    fails = []
    for fam, rows in top_pairs().items():
        base_terms, mode = LAWS[fam]
        for cls, nlen, ops, words in rows:
            dec = disasm.disassemble_insn(table, words)
            if dec.status == "raw":
                fails.append((fam, cls, nlen, "canonical line does not decode"))
                continue
            inst = {"words": list(words), "text": dec.text}
            try:
                t = MG.Construct(table, fam, inst)
            except (Exception, SystemExit) as exc:
                fails.append((fam, cls, nlen, "construct: %s" % exc))
                continue
            ni = len(t.imms)
            stages = [("g1", [0.0] * ni),
                      ("f", [IMM_Y, IMM_C] + [0.0] * max(0, ni - 2))]
            seeds = JL.seeds()
            for stage, imms in stages:
                sw = t.words_with(imms)
                if not t.staged_ok(imms, sw):
                    fails.append((fam, cls, nlen, "staged renders zero: %s"
                                  % stage))
                    continue
                txt = t.check_point(stage, sw)
                e0 = MG._ent(t, stage, 0, sw, txt)
                rv = e0["imms"]
                dst = e0["D"]
                pk = "c%04xl%d" % (cls, nlen)
                terms, lawmode = _law_terms(fam, len(e0["ops"]), len(rv))
                pk = "%s%s" % (pk, "" if lawmode in (True, None)
                               else "+" + lawmode)
                for si in range(NSEED):
                    regs = list(seeds[si])
                    p = chain(terms, e0["ops"], regs, rv) if terms else None
                    eid = "q5/t3/%s/%s/%s/seed%d" % (fam, pk, stage, si)
                    pred = ({"kind": "value", "v": p} if p is not None
                            else {"kind": "ref",
                                  "store": "q5s:%s/%s/%s/seed%d"
                                          % (fam, pk, stage, si)})
                    ent = JL.make_entry(eid, fam, "%s/%s" % (pk, stage),
                                        sw, dst, regs, seed=si, pred=pred)
                    ent["imms_rendered"] = rv
                    ent["ops"] = e0["ops"]
                    ag.append(ent)
                    skey = "q5s:t3/%s/%s/%s/seed%d" % (fam, pk, stage, si)
                    if terms is not None:
                        ag.append(JL.make_entry(
                            eid + "/rep", fam, "%s/%s/rep" % (pk, stage),
                            sw, dst, regs, seed=si,
                            pred={"kind": "ref", "store": skey}))
                        ag.append(JL.make_entry(
                            eid + "/rep2", fam, "%s/%s/rep2" % (pk, stage),
                            sw, dst, regs, seed=si,
                            pred={"kind": "word_eq", "ref": skey}))
                    else:
                        ag.append(JL.make_entry(
                            eid + "/rep", fam, "%s/%s/rep" % (pk, stage),
                            sw, dst, regs, seed=si,
                            pred={"kind": "word_eq", "ref": skey,
                                  "store": skey}))
    return ag, fails


# ---------------------------------------------------------------- F1
def build_f1(table, ag):
    """wc1 staging-contamination control grid"""
    insts = json.load(open(MG.INSTANCES))
    t = None
    for inst in sorted(insts[F1_FAM], key=lambda e: len(e["words"])):
        try:
            t = MG.Construct(table, F1_FAM, inst)
            break
        except (Exception, SystemExit):
            continue
    if t is None:
        raise SystemExit("F1: no wc1 construct")
    imms = [IMM_Y, 0.0] + [0.0] * max(0, len(t.imms) - 2)   # g2/y
    base = t.words_with(imms)
    terms = LAWS[F1_FAM][0]
    rv = MG._rendered_vals(table, base)
    e0 = MG._ent(t, "g2y", 0, base, t.check_point("g2y", base))
    a0 = t.array0
    variants = {
        "a_base": list(base),
        "b_coswap": _coswap(base, a0),
        "c_nword1": _nword(base, a0),
        "d_nopco": _nopco(base, a0, t),
    }
    seeds = JL.seeds()[:6]
    for name, words in variants.items():
        dec = disasm.disassemble_insn(table, words)
        if dec.status == "raw":
            ag.append({"id": "q5/f1/%s/void" % name, "void": True,
                       "reason": "variant does not decode"})
            continue
        for si, seed in enumerate(seeds):
            regs = list(seed)
            p = chain(terms, e0["ops"], regs, rv)
            dst = e0["D"]
            key = "q5s:f1/%s/seed%d" % (name, si)
            ag.append(JL.make_entry("q5/f1/%s/seed%d" % (name, si), F1_FAM,
                                    "g2y/" + name, words, dst, regs, seed=si,
                                    pred={"kind": "value", "v": p}))
            ag.append(JL.make_entry("q5/f1/%s/seed%d/rep" % (name, si),
                                    F1_FAM, "g2y/%s/rep" % name, words, dst,
                                    regs, seed=si,
                                    pred={"kind": "ref", "store": key}))
            ag.append(JL.make_entry("q5/f1/%s/seed%d/rep2" % (name, si),
                                    F1_FAM, "g2y/%s/rep2" % name, words, dst,
                                    regs, seed=si,
                                    pred={"kind": "word_eq", "ref": key}))
    return ag


def _coswap(words, a0):
    w = list(words)
    w[a0], w[a0 + 1] = w[a0 + 1], w[a0]
    return w


def _nword(words, a0):
    w = list(words)
    w[a0] = (w[a0] + 1) & 0xFFFF
    return w


def _nopco(words, a0, t):
    w = list(words)
    for i in range(a0, len(w)):
        w[i] = 0x0010 + (i - a0)
    return w


def build():
    table = isa.Table.load(quarantine="off")
    ag = []
    build_t1(table, ag)
    build_t2(table, ag)
    ag3, fails = build_t3(table, ag)
    build_f1(table, ag)
    for e in ag:
        if e.get("void"):
            continue
        screen(e["words"])
        assert len(e["words"]) <= 32, "stage cap %s" % e["id"]
    ids = [e["id"] for e in ag]
    assert len(ids) == len(set(ids)), "probe id collision"
    return ag, fails


def selftest():
    ag, fails = build()
    per = {}
    npred = 0
    for e in ag:
        if e.get("void"):
            continue
        key = "/".join(e["id"].split("/")[1:3])
        per[key] = per.get(key, 0) + 1
        if e.get("pred", {}).get("kind") == "value":
            npred += 1
            assert np.isfinite(e["pred"]["v"])
    print("selftest: %d rows (%d value-predicted), %d construct fails"
          % (len([e for e in ag if not e.get("void")]), npred, len(fails)))
    for k in sorted(per):
        print("   ", k, per[k])
    for f in fails:
        print("  FAIL", f)
    return 0


# ---------------------------------------------------------------- report
def load_rows():
    done = {}
    for line in open(JOURNAL):
        r = json.loads(line)
        if (r.get("status") == "done"
                and str(r.get("id", "")).startswith("q5/")):
            done[r["id"]] = r
    return done


def replay(ag, done):
    """obs + EQ facts per entry id, replaying the runner's store_map"""
    store_map = {}
    facts = {}
    for e in ag:
        if e.get("void"):
            continue
        r = done.get(e["id"])
        if r is None or "out" not in r:
            continue
        D = e["D"]
        if D >= len(r["out"]):
            continue
        w = tuple(r["out"][D])
        obs = raw_value(r["out"][D][1])
        kind = e.get("pred", {}).get("kind")
        f = {"obs": obs, "word": w}
        if kind == "ref":
            store_map[e["pred"]["store"]] = w
        elif kind == "word_eq":
            ref, skey = e["pred"]["ref"], e["pred"].get("store")
            if ref in store_map:
                f["eq"] = store_map[ref] == w
            if skey:
                store_map[skey] = w
        facts[e["id"]] = f
    return facts


def report(outpath=OUT_JSON):
    ag, fails = build()
    done = load_rows()
    facts = replay(ag, done)
    seeds = JL.seeds()
    v = {"window": "q5", "rows_in_journal": len(done),
         "facts_computed": len(facts),
         "construct_fails": [list(map(str, f)) for f in fails]}

    # ---- Track 1: D-nibble visibility + dest law
    t1 = {"control_rows": 0, "control_hits": 0, "alias_rows": 0,
          "alias_visible": 0, "alias_eqP": 0, "alias_eqPhalf": 0,
          "alias_other": [], "det": 0, "det_eq": 0, "by_d": {}}
    for e in ag:
        if e.get("void") or not e["id"].startswith("q5/t1/"):
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        d = int(__import__("re").search(r"/d(\d+)", e["stage"]).group(1))
        kind = e["pred"]["kind"]
        if kind == "word_eq":
            t1["det"] += 1
            t1["det_eq"] += f.get("eq", False)
            continue
        if kind != "value":
            continue
        p = e["pred"]["v"]
        obs = f["obs"]
        pre = e["regs"][d & 7]
        if d < 8:
            t1["control_rows"] += 1
            t1["control_hits"] += obs == p
        else:
            t1["alias_rows"] += 1
            vis = obs is not None and obs != pre
            t1["alias_visible"] += vis
            b = t1["by_d"].setdefault(d, [0, 0, 0, 0])   # rows, vis, eqP, half
            b[0] += 1
            b[1] += vis
            if obs == p:
                t1["alias_eqP"] += 1
                b[2] += 1
            elif obs is not None and f32(obs) == f32(p / 2.0):
                t1["alias_eqPhalf"] += 1
                b[3] += 1
            else:
                t1["alias_other"].append([e["id"], obs, p])
    t1["G-VIS"] = t1["alias_visible"] >= 12
    t1["G-LAW-control"] = (t1["control_rows"] > 0
                           and t1["control_hits"] == t1["control_rows"])
    t1["G-DET"] = t1["det"] > 0 and t1["det_eq"] == t1["det"]
    if t1["alias_rows"] and t1["alias_eqP"] == t1["alias_rows"]:
        t1["dest_law"] = "alias dest r(D-8), law IDENTICAL to D < 8"
    elif t1["alias_rows"] and t1["alias_eqPhalf"] == t1["alias_rows"]:
        t1["dest_law"] = "alias dest, HALVED (the *_1 quarantined law)"
    else:
        t1["dest_law"] = "mixed/recorded (no dest-law promotion)"
    v["track1"] = t1

    # ---- Track 2: 0x3b0/len6 bit-12 pair law
    t2 = {"base": 0, "clear12_rows": 0, "clear12_eq": 0,
          "clear15_rows": 0, "clear15_eq": 0, "cc_rows": 0, "cc_neq": 0}
    for e in ag:
        if e.get("void") or not e["id"].startswith("q5/t2/"):
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        st = e["stage"]
        if st == "base":
            t2["base"] += 1
        elif st == "clear12":
            t2["clear12_rows"] += 1
            t2["clear12_eq"] += f.get("eq", False)
        elif st == "clear15":
            t2["clear15_rows"] += 1
            t2["clear15_eq"] += f.get("eq", False)
        elif st in ("clear13", "clear14"):
            t2["cc_rows"] += 1
            t2["cc_neq"] += not f.get("eq", False)
    t2["G-PAIR12"] = (t2["clear12_rows"] > 0
                      and t2["clear12_eq"] == t2["clear12_rows"])
    t2["G-PAIRCC"] = (t2["cc_rows"] >= 4
                      and t2["cc_neq"] >= t2["cc_rows"] * 10 // 12)
    v["track2"] = t2

    # ---- Track 3: per-pair G-FIT / G-DET
    pairs = {}
    for e in ag:
        if e.get("void") or not e["id"].startswith("q5/t3/"):
            continue
        parts = e["id"].split("/")
        fam, pk = parts[2], parts[3]
        key = "%s/%s" % (fam, pk)
        g = pairs.setdefault(key, {"rows": 0, "hits": 0, "lsb_tier": 0,
                                   "miss": [], "det": 0, "det_eq": 0,
                                   "ref": 0, "ref_eq": 0})
        f = facts.get(e["id"])
        if f is None:
            continue
        kind = e["pred"]["kind"]
        if kind == "value":
            g["rows"] += 1
            obs, p = f["obs"], e["pred"]["v"]
            if obs == p:
                g["hits"] += 1
            elif (not _canonical(max(e.get("imms_rendered", [0.0]), key=abs))
                  and _lsb(obs, p) <= 64):
                g["lsb_tier"] += 1
            else:
                g["miss"].append([e["id"], obs, p])
        elif kind == "word_eq":
            g["det"] += 1
            g["det_eq"] += f.get("eq", False)
        elif kind == "ref":
            g["ref"] += 1
    for key, g in pairs.items():
        g["G-FIT"] = (g["rows"] > 0
                      and g["hits"] + g["lsb_tier"] == g["rows"]
                      and (g["det"] == 0 or g["det_eq"] == g["det"]))
        g["G-DET"] = g["det"] == 0 or g["det_eq"] == g["det"]
    v["track3_pairs"] = pairs
    v["track3_passing"] = sorted(k for k, g in pairs.items()
                                 if g["rows"] and g["G-FIT"])
    v["track3_refstore"] = sorted(k for k, g in pairs.items()
                                  if not g["rows"] and g["ref"])

    # ---- F1: wc1 staging control
    f1 = {}
    for e in ag:
        if e.get("void") or not e["id"].startswith("q5/f1/"):
            continue
        name = e["stage"].split("/")[1]
        g = f1.setdefault(name, {"rows": 0, "hits": 0, "det": 0, "det_eq": 0,
                                 "dests": []})
        f = facts.get(e["id"])
        if f is None:
            continue
        if e["pred"]["kind"] == "value":
            g["rows"] += 1
            g["hits"] += f["obs"] == e["pred"]["v"]
            g["dests"].append(f["obs"])
        elif e["pred"]["kind"] == "word_eq":
            g["det"] += 1
            g["det_eq"] += f.get("eq", False)
    v["fork1_wc1"] = f1
    json.dump(v, open(outpath, "w"), indent=1)
    open(outpath, "a").write("\n")
    print("verdict ->", outpath)
    print("T1:", json.dumps({k: t1[k] for k in
                             ("G-VIS", "G-LAW-control", "G-DET", "dest_law")}))
    print("T2:", json.dumps({k: t2[k] for k in ("G-PAIR12", "G-PAIRCC")}))
    print("T3 passing pairs:", len(v["track3_passing"]), "of", len(pairs),
          "refstore:", len(v["track3_refstore"]))
    print("F1:", json.dumps({k: {kk: vv for kk, vv in g.items()
                                 if kk != "dests"} for k, g in f1.items()}))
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
    json.dump([e for e in ag if not e.get("void")], open(AGENDA, "w"),
              indent=1)
    open(AGENDA, "a").write("\n")
    print("agenda %d rows (%d void) -> %s (%d construct fails)"
          % (len(ag), sum(1 for e in ag if e.get("void")), AGENDA, len(fails)))
    for f in fails:
        print("  FAIL", f)
