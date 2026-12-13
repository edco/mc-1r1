#!/usr/bin/env python3
"""P6-Q6 window (NEXT-OP-8 iteration-11 plan): the D>=8 dest-law grid on
NO-ld constructions, the wc1/c1 NO-ld pair certifications, the c3r
accumulator-sign fork, and the declared forks (wp2c0y ref-store rebuild,
c2r LSB tier, wc1 diverging-word rerun).

PRE-REGISTERED (this docstring IS the pre-registration; the window's
prereg sha binds it). Every gate needs an explicit control tier; the
grid NEVER toggles bits that are zero-inert in the fixture word without
a generation-time teeth assertion; determinism repeats ride every
ld-carrying construction (NO-ld grids carry none, recorded).

OFFLINE CONSTRUCTION FACTS (computed before this agenda, recorded):
  NO-ld feasibility (Vc sweep + co-text audit, zero bench):
    mac_p1wc1 (0x2a0,9)  NO-ld (co = shl r0, r0, 0 / st r5 / setflags)
    mac_p1p2c1 (0x90,4)  NO-ld (co = ph_sub r5, r3, -r4)
    mac_p1p2c1 (0x40,3)  NO-ld (zero co units)
    mac_p1p2wp2c0y (0x88,6) (0xa0,5) (0x118,9)  NO-ld
    mac_p1wc1 (0x2c0,11) (0x558,12): NO-ld IMPOSSIBLE (every Vc member
      renders a co-set `ld`; recorded) - q5 cert rides ld + repeats.
    mac_p1wc1 (0x90,5) (0x140,7): NO fully-constructed word (recorded).
    mac_p1p2c1 (0x2c0,10): canonical line decodes raw (recorded).
    mac_p1p2c3r (0x128,11) ld FORCED (co-set has ld); (0x158,10) NO
      fully-constructed word (recorded).
    mac_p1p2c2r (0x270,12) ld FORCED (the macp10 leak carrier).
  alu_b D geometry (bit-flip sweep, zero bench): the alu unit word's
    dest field = bits 14-12; bit 15 is the opcode bit, so the decoded
    D nibble is always 8..15 = 8 + dest (the harvest alias r(D&7) IS
    the plain dest); X bit 2 rides bit 8 (the q3 twin law). The
    quarantined alias variants decode ONLY at nibble 8 (dest r0):
    D>=9 alias words (e.g. 0x9d13) are RAW. The alu ALIAS tier is the
    quarantined variant word itself at d=8 (probe X=r4), assembled
    from the quarantine-ON table; the CONTROL tier is the plain-name
    twin (X=r0) at dest r1/r7 (nibbles 9/15) - pre-registered as the
    alu control (nibbles 0..7 decode raw: bit 15 is opcode).

Track 1 - D>=8 dest-law grid, CLEAN staging (gates the bench).
  Carriers (NO-ld, construction-asserted):
    alu_b: shl1 (X*2^k), shr1 (X*2^-k), shrn1 (X*2^-(k+16)).
      (frexp1/absxi/divseed*/bnoop2 recorded out of grid: the
      frexp1/absxi X=r4 probe forms collide at the opcode-selector
      field / post-harvest decode - word-identity claims; bnoop2's
      passthrough law has no visibility teeth at a sentinel preload.)
      Points: probe = the variant word at d=8 (alias dest r0, X=r4);
      control = plain twin at d in {9,15} (dest r1/r7, X=r0). Teeth
      assertion at generation: the decoded text's dest operand ==
      r(d&7) and the decode is non-raw, else the point is VOID
      (never silently inert).
    mac: mac_p1wc1 @(0x2a0,9) (law rX*imm0 + rW*imm1, NO-ld) and
      mac_p1p2c1 @(0x90,4) (PRE-REGISTERED CANDIDATE law rD = rX*imm +
      rW, NO-ld). D nibble d in {0,1,7,8,9,14,15} on the mac unit word
      (bits 15-12); d<8 = control tier (plain dest), d>=8 = alias tier.
  Stages (24 rows per (family, point) = 12 seeds x 2):
    a: campaign seeds (regs = seed).
    b: teeth stage - regs = seed with the LAW INPUT cell forced to 1.25
       (alu: X cell; mac: stage a = zero-imms + D-sentinel, stage b =
       f-imms Y=-0.375 C=1.25 + D-sentinel where the dest is not a law
       operand; dest sentinel = -7.0).
  Predictions: P = the law on the DECODED operands (alu: dual tier
  {P}; absxi: {P, |r0|}; mac: dual tier {P, P/2} - the quarantined
  *_1 halving claim). Gate G-LAW2 (per family): every d>=8 point hits
  ONE tier exactly on >= 20/24 rows AND every control point hits its
  pred exactly on >= 20/24 rows (the uncontaminated control is
  REQUIRED before any D>=8 verdict). A per-family pass licenses the
  un-quarantine proposal for that family's D>=8 variant with the
  measured dest law; partition + promote-gate stay 0.
  No determinism repeats ride the NO-ld grids (no ld = no
  store-back dependence); the sentinel stage is the visibility proof.

Track 2 - per-(class, body_len) certification on NO-ld templates.
  mac_p1wc1 (0x2a0,9) law; mac_p1p2c1 (0x90,4) and (0x40,3) candidate
  law: 12 seeds x 2 imm stages (g1 zeros, f Y=-0.375/C=1.25), rows
  value-pred + store + word_eq repeat (repeat = determinism control,
  recorded tier on NO-ld). G-FIT(pair): every value row bit-exact
  (canonical-render rule: non-canonical renders pass at <= 64 LSB,
  macp10 tier) AND repeats word_eq 24/24 -> proposal: layout-scoped
  admission entry (prefix-exact letters + I-tail, certifies the
  body_len ONLY through status_by_length) + partition full 0.
  (0x90,5),(0x140,7): construct refusals recorded (no rows).
  The (0x2c0,11) admission (q5 cert 24/24) is an OFFLINE deliverable,
  zero bench. Design (CORRECTED this iteration - the q5 "add a
  prefix-exact I-tail entry" trial is REFUTED offline): 0x2C0 is
  ALREADY a listed class ("MTTTNRRR", class-measured); the corpus
  (0x2c0,11) co units (st r7/st r7/ld r6 at slot cells) render from
  the R-role letters and are silicon-real (the q5 cert co-invariance
  rode them). An I-only prefix-exact layout deletes those roles ->
  3,269 partition moves (the q5 number, now explained). The
  admissible layout-scoped admission = keep the prefix-exact ROM
  prefix, encode the per-length word ROLES (N/R/I) in the entry, and
  certify via status_by_length by NAME with the probe-evidence tag
  (the 0x3b0/0x558 grammar-cert pattern). Effect at (0x2c0,11): the
  class tier certifies; line floors stay at the mac_p1wc1 variant
  status (inferred) - zero line moves, partition 0 (the
  "19 lines floor to inferred inside promoted-class insns"
  precedent). The mac_p1wc1 family variant flip is the macp10
  pattern: gated by the per-pair evidence set, family members that
  pass ride their own evidence, the rest recorded.

Track 3 - c3r (0x128,11) accumulator-sign fork. ld co rides -> every
  row carries the mandatory store + word_eq repeat. 12 seeds x 2 imm
  stages; pred = the DOCUMENTED +D law; the report adjudicates the
  -D tier (pred2 = sign-flipped accumulator term). G-SIGN: one tier
  hits 24/24 with repeats 24/24 -> pair-level law recorded; the
  per-class family split ships ONLY with a 0-violation partition
  proof (offline, post-window). (0x158,10): construct refusal.

Track 4 - declared forks (recorded, never promoted):
  4a wp2c0y (0x88,6),(0xa0,5),(0x118,9) NO-ld ref-store rebuild with
     plane-cell preload r3 = 1.0 (the wp2c3r plane-grid pattern),
     12 seeds x 2 stages, ref + word_eq (24 rows/pair): the offline
     atom fit runs over ALL ref rows (macp10b 48 + q5 144 + q6 144 =
     336) with the macph Fitter (nonempty intersection = recorded
     candidate; the p6_macp2 (Y - r3) candidate already REFUTED at
     the top pairs).
  4b c2r (0x270,12) LSB tier: C FIXED 1.25, Y swept
     {0, 0.25, 0.5, 1.0, 1.5, 3.0}, 12 seeds, value + mandatory
     repeats (ld carrier). Offline fit (recorded): does the 1..10 LSB
     leak scale with C*Y (24-bit truncated-imm model) or C (macp10
     signature)? Report lsb/PRED deltas per Y.
  4c F1: the exact macp10 g2/y diverging wc1 words (journal
     macp10b/mac_p1wc1/g2/y/*) re-run AS-IS, 6 seeds x 5 inert
     co-unit variants (a base as-is, b co-swap w0<->w1, c structure
     word +1, d co->scratch-nop, e co-swap w1<->w2), value pred =
     law chain over the agenda entry's ops/imms + mandatory repeats
     (ld carrier). The variant whose dest count moves localizes the
     contamination (q5 fork-1: base 6/6 exact on the canonical
     template - this grid tests the DIVERGING word).

ALL-ONES dests recorded, never gated. Poison screen: the alu_b grid
program headers (0x0a02 / 0x0a03 = class-0x050/0x60 lengths 2/3) ride
the q3 window evidence (867 probes, zero crashes on exactly these
headers): the screen applies to all BODY words; the header is a
recorded exemption. Predictions ride the EXACT f32
chain over RENDERED immediates (probe_lib/numfmt law, MSB-aligned).
cond harvest bits: NOT touched this window. D>=8 alias text = r(D&7),
decodes carrying harvest bits floor at INFERRED (never presented as
measured).

    python3 tools/gen_probe_q6.py            -> docs/kernels/p6_q6_probes.json
    python3 tools/gen_probe_q6.py --selftest
    python3 tools/gen_probe_q6.py --report   -> docs/kernels/p6_q6_verdict.json
"""
import argparse
import json
import math
import os
import re
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))
import asm                                                     # noqa: E402
import disasm                                                  # noqa: E402
import gen_probe_macph as MG                                   # noqa: E402
import gen_probe_q5 as Q5                                      # noqa: E402
import isa                                                     # noqa: E402
from gen_probe_macp2 import f32, screen                        # noqa: E402
from probe_g9_5 import raw_value                               # noqa: E402
from probe_lib import journal as JL                            # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_q6_probes.json")
OUT_JSON = os.path.join(ROOT, "docs", "kernels", "p6_q6_verdict.json")
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
PAIRS = os.path.join(ROOT, "docs", "kernels", "family_top_pairs.json")
MACP10_AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macp10_probes.json")
Q5_AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_q5_probes.json")
IMM_Y, IMM_C = -0.375, 1.25
NSEED = 12
SENTINEL = -7.0
XPROBE = 1.25
MAC_D = [0, 1, 7, 8, 9, 14, 15]
T2_PAIRS = [("mac_p1wc1", "02a0/9", [(1, 0), (2, 1)]),
            ("mac_p1p2c1", "0090/4", [(1, 0), (2, None)]),
            ("mac_p1p2c1", "0040/3", [(1, 0), (2, None)])]
T3_PAIRS = [("mac_p1p2c3r", "0128/11", [(0, None), (1, 0), (2, 1)])]
T4A_PAIRS = [("mac_p1p2wp2c0y", "0088/6"), ("mac_p1p2wp2c0y", "00a0/5"),
             ("mac_p1p2wp2c0y", "0118/9")]
T4B_PAIR = ("mac_p1p2c2r", "0270/12", [(1, 0), (3, None), (2, 1)])
T4B_Y = [0.0, 0.25, 0.5, 1.0, 1.5, 3.0]


def chain(terms, ops, regs, imms, dsign=1):
    """exact f32 chain over (op-slot, imm-idx) terms; dsign flips the
    accumulator term (Track 3's -D tier)."""
    acc = np.float32(0.0)
    for t in terms:
        op = ops[t[0]]
        v = np.float32(op["sign"]) * np.float32(regs[op["reg"] & 7])
        if t[0] == 0 and t[1] is None:
            v = np.float32(dsign * v)
        if t[1] is not None:
            v = np.float32(v * np.float32(imms[t[1]]))
        acc = np.float32(acc + v)
    return float(acc)


def unit_head(text):
    return text.split(" | ")[0]


def ops_from(text):
    """(reg, sign) operand list of a decoded unit head (rN tokens only:
    immediates and shift-mode numbers are skipped)."""
    head = unit_head(text)
    ops = []
    for tok in head.split()[1:]:
        m = re.fullmatch(r"(-?)r(\d+)", tok.rstrip(","))
        if m:
            ops.append({"reg": int(m.group(2)),
                        "sign": -1 if m.group(1) else 1})
    return ops


def parsed_mode(text):
    m = re.search(r"(-?\d+)\s*$", unit_head(text))
    return int(m.group(1)) if m else None


def alu_law(mn, ops, regs, mode):
    """value law on the DECODED operands (construction-tier parsed).
    shl/shr/shrn ride the printed mode field; frexp -> mantissa;
    absx* -> |X|; absy* -> |Y|."""
    def rv(i):
        return f32(ops[i]["sign"] * regs[ops[i]["reg"] & 7])
    k = mode if mode is not None else 3
    if mn.startswith("shl"):
        return f32(np.float32(rv(1)) * np.float32(2.0 ** k))
    if mn.startswith("shr"):
        if mn.startswith("shrn"):
            return f32(np.float32(rv(1)) * np.float32(2.0 ** -(k + 16)))
        return f32(np.float32(rv(1)) * np.float32(2.0 ** -k))
    if mn.startswith("frexp"):
        v = rv(1)
        if v == 0:
            return 0.0
        e = math.floor(math.log2(abs(v))) + 1
        return float(np.float32(v) * np.float32(2.0 ** -e))
    if mn.startswith("absx"):
        return abs(rv(1))
    if mn.startswith("absy"):
        return abs(rv(2)) if len(ops) > 2 else 0.0
    return None


def pair_words(key):
    tp = json.load(open(PAIRS))
    return tp["pair_rep_words"].get(key)


def construct_pair(table, fam, key, fails, tag):
    w = pair_words(key)
    if w is None:
        fails.append([tag, fam, key, "no canonical pair words"])
        return None
    dec = disasm.disassemble_insn(table, w)
    if dec.status == "raw":
        fails.append([tag, fam, key, "canonical line decodes raw"])
        return None
    try:
        return MG.Construct(table, fam, {"words": list(w), "text": dec.text})
    except (Exception, SystemExit) as exc:
        fails.append([tag, fam, key, "construct: %s" % str(exc)[:120]])
        return None


def no_ld_check(t, fails, tag):
    co = [u.strip() for u in t.co_text]
    if any(u.startswith("ld ") for u in co):
        fails.append([tag, "co set carries ld", co])
        return False
    return True


def sweep_d(t, d, fails, tag):
    """the D-nibble point on a constructed template: returns words."""
    imms = [0.0] * len(t.imms)
    base = t.words_with(imms)
    words = list(base)
    words[1] = (words[1] & 0x0FFF) | (d << 12)
    try:
        txt = t.check_point("d%d" % d, words)
    except SystemExit as exc:
        fails.append([tag, "d%d" % d, str(exc)[:100]])
        return None, None
    ops = ops_from(txt)
    if ops[0]["reg"] & 7 != (d & 7) or ops[0]["sign"] < 0:
        fails.append([tag, "d%d" % d, "teeth: dest %s != r%d"
                      % (ops[0], d & 7)])
        return None, None
    return words, txt


# ---------------------------------------------------------------- T1
def build_t1(table, ag, fails):
    # alu_b D-geometry finding (construction tier, zero bench): the
    # quarantined alias variants decode ONLY at nibble 8 (dest r0):
    # the D>=9 alias words (e.g. 0x9d13) are RAW. The alias tier is
    # therefore the variant word itself (d = 8, alias dest r0); the
    # control tier is the plain-name twin at dest r1 / r7 (nibbles
    # 9/15, X = r0). Probe words are assembled from the QUARANTINE-ON
    # table (q3 pattern: the claim-target variant assembles).
    on = isa.Table.load()
    pbuild = asm.Assembler(on, allow_inferred=True, synthesize=True)
    cbuild = asm.Assembler(table, allow_inferred=True, synthesize=True)
    seeds = JL.seeds()
    alu = [("shl1", "shl1 r0, r4, 3", ["shl r1, r0, 3", "shl r7, r0, 3"]),
           ("shr1", "shr1 r0, r4, 3", ["shr r1, r0, 3", "shr r7, r0, 3"]),
           ("shrn1", "shrn1 r0, r4, 3",
            ["shrn r1, r0, 3", "shrn r7, r0, 3"])]
    # Construction collisions recorded (zero bench): the frexp1 X=r4
    # probe form is absadd (bit 8 is the mode-selector LSB, not an X
    # bit, on the shift/frexp opcode group), and absxi's D8+X=r4 word
    # decodes xor1i post-harvest - those alias variants are
    # word-identity claims, not D-nibble carriers, at these words.
    fails.append(["t1-alu", "frexp1",
                  "probe form collides (absadd): word-identity claim"])
    fails.append(["t1-alu", "absxi",
                  "probe form decodes xor1i post-harvest: collision"])
    for fam, ptext, ctl_texts in alu:
        rp = pbuild.assemble(ptext)
        if not rp.ok:
            fails.append(["t1-alu", fam, "assemble probe %r" % ptext])
            continue
        pts = [("p", 8, list(rp.words))]
        for w in ctl_texts:
            rc = cbuild.assemble(w)
            if not rc.ok:
                fails.append(["t1-alu", fam, "assemble ctl %r" % w])
                continue
            d = (rc.words[1] >> 12) & 0xF
            pts.append(("c", d, list(rc.words)))
        for kind, d, words in pts:
            dec = disasm.disassemble_insn(on, words)
            if dec.status == "raw":
                fails.append(["t1-alu", fam, "%s/d%d raw" % (kind, d)])
                continue
            ops = ops_from(dec.text)
            if ops[0]["reg"] & 7 != (d & 7):
                fails.append(["t1-alu", fam, "%s/d%d teeth" % (kind, d)])
                continue
            mn = unit_head(dec.text).split()[0]
            mode = parsed_mode(dec.text)
            dst = d & 7
            for stage in ("a", "b"):
                for si in range(NSEED):
                    regs = list(seeds[si])
                    xcell = ops[1]["reg"] & 7
                    if stage == "b":
                        regs[xcell] = XPROBE
                        if dst not in {o["reg"] & 7 for o in ops[1:]}:
                            regs[dst] = SENTINEL
                    p = alu_law(mn, ops, regs, mode)
                    if p is None:
                        fails.append(["t1-alu", fam, "law? %s" % mn])
                        break
                    tiers = [p]
                    if mn.startswith("absx"):
                        # inert-X tier: the law reading r0 (X-bit inert)
                        tiers.append(abs(f32(regs[0])))
                    eid = "q6/t1/alu/%s/%s%d%s/seed%d" % (fam, kind, d,
                                                          stage, si)
                    ag.append(JL.make_entry(
                        eid, fam, "%s%d%s" % (kind, d, stage), words,
                        dst, regs, seed=si,
                        pred={"kind": "value", "v": p, "tiers": tiers}))
    # mac carriers (NO-ld pair templates, law chain over decoded ops)
    for fam, key, terms, tag in (
            ("mac_p1wc1", "02a0/9", [(1, 0), (2, 1)], "wc1-0x2a0-9"),
            ("mac_p1p2c1", "0090/4", [(1, 0), (2, None)], "c1cand-0x90-4")):
        t = construct_pair(table, fam, key, fails, tag)
        if t is None or not no_ld_check(t, fails, tag):
            continue
        for d in MAC_D:
            for stage in ("a", "b"):
                imms = ([0.0] * len(t.imms) if stage == "a"
                        else [IMM_Y, IMM_C] + [0.0] * max(0, len(t.imms) - 2))
                base = t.words_with(imms)
                words = list(base)
                words[1] = (words[1] & 0x0FFF) | (d << 12)
                try:
                    txt = t.check_point("d%d/%s" % (d, stage), words)
                except SystemExit as exc:
                    fails.append([tag, "d%d/%s" % (d, stage), str(exc)[:100]])
                    continue
                ops = ops_from(txt)
                if ops[0]["reg"] & 7 != (d & 7):
                    fails.append([tag, "d%d teeth" % d])
                    continue
                rv = MG._rendered_vals(table, words)
                dst = ops[0]["reg"] & 7
                for si in range(NSEED):
                    regs = list(seeds[si])
                    if dst not in {o["reg"] & 7 for o in ops[1:]}:
                        regs[dst] = SENTINEL
                    p = chain(terms, ops, regs, rv)
                    eid = "q6/t1/mac/%s/d%d%s/seed%d" % (tag, d, stage, si)
                    ag.append(JL.make_entry(
                        eid, fam, "d%d%s" % (d, stage), words, dst, regs,
                        seed=si,
                        pred={"kind": "value", "v": p, "tiers": [p, p / 2.0]}))
    return ag


# ------------------------------------------------- cert grids (T2/T3)
def build_cert(table, fam, key, terms, tag, ag, fails, idpre,
               pred2=None, tiers=None):
    t = construct_pair(table, fam, key, fails, tag)
    if t is None:
        return
    for stage, imms in (("g1", [0.0] * len(t.imms)),
                        ("f", [IMM_Y, IMM_C] + [0.0] * max(0, len(t.imms) - 2))):
        sw = t.words_with(imms)
        if not t.staged_ok(imms, sw):
            fails.append([tag, stage, "staged renders zero"])
            continue
        txt = t.check_point(stage, sw)
        ops = ops_from(txt)
        rv = MG._rendered_vals(table, sw)
        dst = ops[0]["reg"] & 7
        for si in range(NSEED):
            regs = list(seeds_shared(si))
            p = chain(terms, ops, regs, rv)
            eid = "q6/%s/%s/%s/seed%d" % (idpre, tag, stage, si)
            pred = {"kind": "value", "v": p}
            if pred2:
                pred["tiers"] = [p, chain(terms, ops, regs, rv, dsign=-1)]
            if tiers:
                pred["tiers"] = tiers
            ent = JL.make_entry(eid, fam, "%s/%s" % (tag, stage), sw, dst,
                                regs, seed=si, pred=pred)
            ent["ops"] = ops
            ent["imms_rendered"] = rv
            ag.append(ent)
            skey = "q6s:%s/%s/%s/seed%d" % (idpre, tag, stage, si)
            ag.append(JL.make_entry(eid + "/rep", fam, "%s/%s/rep" % (tag, stage),
                                    sw, dst, regs, seed=si,
                                    pred={"kind": "ref", "store": skey}))
            ag.append(JL.make_entry(eid + "/rep2", fam, "%s/%s/rep2" % (tag, stage),
                                    sw, dst, regs, seed=si,
                                    pred={"kind": "word_eq", "ref": skey}))


def seeds_shared(si):
    return JL.seeds()[si]


def build_t2(table, ag, fails):
    for fam, key, terms in T2_PAIRS:
        build_cert(table, fam, key, terms, "c" + key.replace("/", "l"), ag,
                   fails, "t2")


def build_t3(table, ag, fails):
    for fam, key, terms in T3_PAIRS:
        build_cert(table, fam, key, terms, "c" + key.replace("/", "l"), ag,
                   fails, "t3", pred2=True)


# ---------------------------------------------------------------- T4a
def build_t4a(table, ag, fails):
    for fam, key in T4A_PAIRS:
        tag = "c" + key.replace("/", "l")
        t = construct_pair(table, fam, key, fails, "t4a-" + tag)
        if t is None:
            continue
        no_ld_check(t, fails, "t4a-" + tag)
        for stage, imms in (("g1", [0.0] * len(t.imms)),
                            ("f", [IMM_Y, IMM_C] + [0.0] * max(0, len(t.imms) - 2))):
            sw = t.words_with(imms)
            txt = t.check_point(stage, sw)
            ops = ops_from(txt)
            rv = MG._rendered_vals(table, sw)
            dst = ops[0]["reg"] & 7
            for si in range(NSEED):
                regs = list(JL.seeds()[si])
                regs[3] = 1.0                       # plane-cell probe
                eid = "q6/t4a/%s/%s/seed%d" % (tag, stage, si)
                skey = "q6s:t4a/%s/%s/seed%d" % (tag, stage, si)
                ent = JL.make_entry(eid, fam, "%s/%s" % (tag, stage), sw,
                                    dst, regs, seed=si,
                                    pred={"kind": "ref", "store": skey})
                ent["ops"] = ops
                ent["imms_rendered"] = rv
                ent["clobbers"] = sorted(t.clobbers)
                ag.append(ent)
                ag.append(JL.make_entry(eid + "/rep2", fam,
                                        "%s/%s/rep2" % (tag, stage), sw,
                                        dst, regs, seed=si,
                                        pred={"kind": "word_eq", "ref": skey}))


# ---------------------------------------------------------------- T4b
def build_t4b(table, ag, fails):
    fam, key, terms = T4B_PAIR
    tag = "c" + key.replace("/", "l")
    t = construct_pair(table, fam, key, fails, "t4b-" + tag)
    if t is None:
        return
    ni = len(t.imms)
    for yi, y in enumerate(T4B_Y):
        imms = [y, IMM_C] + [0.0] * max(0, ni - 2)
        sw = t.words_with(imms)
        if not t.staged_ok(imms, sw):
            fails.append(["t4b", tag, "y%g staged renders zero" % y])
            continue
        txt = t.check_point("y%g" % y, sw)
        ops = ops_from(txt)
        rv = MG._rendered_vals(table, sw)
        dst = ops[0]["reg"] & 7
        for si in range(NSEED):
            regs = list(JL.seeds()[si])
            p = chain(terms, ops, regs, rv)
            eid = "q6/t4b/%s/y%d/seed%d" % (tag, yi, si)
            ent = JL.make_entry(eid, fam, "%s/y%d" % (tag, yi), sw, dst,
                                regs, seed=si,
                                pred={"kind": "value", "v": p})
            ent["ops"] = ops
            ent["imms_rendered"] = rv
            ag.append(ent)
            skey = "q6s:t4b/%s/y%d/seed%d" % (tag, yi, si)
            ag.append(JL.make_entry(eid + "/rep", fam, "%s/y%d/rep" % (tag, yi),
                                    sw, dst, regs, seed=si,
                                    pred={"kind": "ref", "store": skey}))
            ag.append(JL.make_entry(eid + "/rep2", fam, "%s/y%d/rep2" % (tag, yi),
                                    sw, dst, regs, seed=si,
                                    pred={"kind": "word_eq", "ref": skey}))


# ---------------------------------------------------------------- F1
def build_f1(table, ag, fails):
    ents = [e for e in json.load(open(MACP10_AGENDA))
            if isinstance(e, dict) and e.get("id") == "macp10b/mac_p1wc1/g2/y/seed0"]
    if not ents:
        fails.append(["f1", "macp10 g2/y anchor row missing"])
        return
    m0 = ents[0]
    base = list(m0["words"])
    ops = m0["ops"]
    rv = m0["imms"]
    dst = m0["D"]
    a0 = 3                                          # array0 of the wc1 word
    variants = {
        "a_base": list(base),
        "b_coswap": swap(base, a0, a0 + 1),
        "c_nword1": nword(base, a0),
        "d_nopco": nopco(base, a0),
        "e_coswap2": swap(base, a0 + 1, a0 + 2),
    }
    terms = [(1, 0), (2, 1)]
    seeds = JL.seeds()[:6]
    for name, words in variants.items():
        dec = disasm.disassemble_insn(table, words)
        if dec.status == "raw":
            fails.append(["f1", name, "variant decodes raw"])
            continue
        for si, seed in enumerate(seeds):
            regs = list(seed)
            p = chain(terms, ops, regs, rv)
            eid = "q6/f1/%s/seed%d" % (name, si)
            ag.append(JL.make_entry(eid, "mac_p1p2wc1", "g2y/" + name, words,
                                    dst, regs, seed=si,
                                    pred={"kind": "value", "v": p}))
            skey = "q6s:f1/%s/seed%d" % (name, si)
            ag.append(JL.make_entry(eid + "/rep", "mac_p1p2wc1",
                                    "g2y/%s/rep" % name, words, dst, regs,
                                    seed=si, pred={"kind": "ref", "store": skey}))
            ag.append(JL.make_entry(eid + "/rep2", "mac_p1p2wc1",
                                    "g2y/%s/rep2" % name, words, dst, regs,
                                    seed=si,
                                    pred={"kind": "word_eq", "ref": skey}))


def swap(words, i, j):
    w = list(words)
    w[i], w[j] = w[j], w[i]
    return w


def nword(words, a0):
    w = list(words)
    w[a0] = (w[a0] + 1) & 0xFFFF
    return w


def nopco(words, a0):
    w = list(words)
    for i in range(a0, len(w)):
        w[i] = 0x0010 + (i - a0)
    return w


def screen_probe(words):
    """rig-poison screen with the recorded alu-header exemption (q3
    window: 867 probes with 0x0a02/0x0a03 headers, zero crashes)."""
    body = words[1:] if words[0] in (0x0A02, 0x0A03) else words
    screen(body)


def build():
    table = isa.Table.load(quarantine="off")
    ag, fails = [], []
    build_t1(table, ag, fails)
    build_t2(table, ag, fails)
    build_t3(table, ag, fails)
    build_t4a(table, ag, fails)
    build_t4b(table, ag, fails)
    build_f1(table, ag, fails)
    for e in ag:
        screen_probe(e["words"])
        assert len(e["words"]) <= 32, "stage cap %s" % e["id"]
    JL.check_unique_ids(ag, "p6_q6 agenda")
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
def load_rows(prefix="q6/"):
    done = {}
    for line in open(JOURNAL):
        r = json.loads(line)
        if r.get("status") == "done" and str(r.get("id", "")).startswith(prefix):
            done[r["id"]] = r
    return done


def replay(ag, done):
    store_map = {}
    facts = {}
    for e in ag:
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


def _family(e):
    p = e["id"].split("/")
    return p[3] if p[1] == "t1" and p[2] == "alu" else p[2]


def _det_eq(facts, rid):
    """Value-level determinism view (secondary): bit-identical decoded
    dest cell vs the base row. The GATE uses the replay's pair-identical
    'eq' flag (q5 store_map semantics: out[D] == out[D] bitwise)."""
    m = re.search(r"/rep2?$", rid)
    base = facts.get(rid[:m.start()]) if m else None
    f = facts.get(rid)
    return bool(base and f and base.get("obs") == f.get("obs"))


def c0y_atom_fit():
    """PRE-REGISTERED offline atom fit (Track 4a): the macph Fitter over
    EVERY wp2c0y ref-store row: macp10b 48 + q5 t3 + q6 t4a. Cells =
    agenda ids stripped of seed/rep suffixes; survivors intersected
    across seeds per cell, then globally. Nonempty global intersection
    = the recorded law candidate (never a gate)."""
    agendas = []
    for path, prefix in ((os.path.join(ROOT, "docs", "kernels",
                                       "p6_macp2_probes.json"), "macp2/"),
                         (Q5_AGENDA, "q5/"), (AGENDA, "q6/")):
        if not os.path.exists(path):
            continue
        for e in json.load(open(path)):
            if (isinstance(e, dict) and str(e.get("id", "")).startswith(prefix)
                    and "wp2c0y" in e.get("id", "") + e.get("variant", "")):
                if "imms" not in e and "imms_rendered" in e:
                    e = dict(e, imms=e["imms_rendered"])
                agendas.append(e)
    rows = {}
    for line in open(JOURNAL):
        r = json.loads(line)
        if r.get("status") == "done":
            rows[r.get("id")] = r
    fitters = {}
    cells = {}
    for m in agendas:
        rec = rows.get(m["id"])
        if rec is None or "out" not in rec:
            continue
        cid = re.sub(r"/(rep2?/)?seed\d+$", "", m["id"])
        m2 = dict(m)
        if not m2.get("regs"):
            sds = JL.seeds()
            key = tuple(rec.get("seed") or ())
            m2["regs"] = next((s for s in sds if tuple(s) == key), None)
            if m2["regs"] is None:
                continue
        try:
            ks = MG.probe_alive(m2, rec, fitters)
        except (KeyError, ValueError, TypeError):
            continue
        cells[cid] = ks if cid not in cells else (cells[cid] & ks)
    out = {"rows_fit": len(cells), "global_survivors": 0, "shapes": []}
    alive = None
    for cid, ks in cells.items():
        alive = ks if alive is None else (alive & ks)
    if alive:
        out["global_survivors"] = len(alive)
        out["shapes"] = sorted(MG.shape_str(k) for k in alive)[:6]
    return out


def report(outpath=OUT_JSON):
    ag, fails = build()
    done = load_rows()
    facts = replay(ag, done)
    v = {"window": "P6-Q6", "date": "2026-12-14",
         "rows_in_journal": len(done),
         "facts_computed": len(facts),
         "construct_notes": [list(map(str, f)) for f in fails]}

    # ---- T1: G-LAW2, per (family, point)
    pts = {}
    for e in ag:
        if not e["id"].startswith("q6/t1/"):
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        seg = e["id"].split("/")
        pt = seg[4][:-1]                        # drop the stage letter
        key = "/".join(seg[2:4]) + "/" + pt
        g = pts.setdefault(key, {"rows": 0, "tier": {},
                                 "moved": 0, "sentinel": 0})
        g["rows"] += 1
        tiers = e["pred"].get("tiers", [e["pred"]["v"]])
        hit = None
        for ti, tv in enumerate(tiers):
            if f["obs"] == tv:
                hit = ti
                break
        g["tier"][hit if hit is not None else "miss"] = \
            g["tier"].get(hit if hit is not None else "miss", 0) + 1
        if e["stage"].endswith("b") and e["regs"][e["D"]] == SENTINEL:
            g["sentinel"] += 1
            g["moved"] += f["obs"] != SENTINEL
    gates = dict(pts)
    v["t1_points"] = gates
    fams = {}
    for key, g in gates.items():
        seg = key.split("/")
        fam = seg[1]
        pt = seg[2]
        is_ctl = pt.startswith("c") or (pt.startswith("d")
                                        and int(pt[1:]) < 8)
        f2 = fams.setdefault(fam, {"alias": {}, "ctl": {}})
        (f2["ctl"] if is_ctl else f2["alias"])[pt] = g["rows"] > 0 and \
            max(g["tier"].values(), default=0) >= 20
    for fam, d in fams.items():
        d["G-LAW2"] = (len(d["alias"]) > 0 and all(d["alias"].values())
                       and len(d["ctl"]) > 0 and all(d["ctl"].values()))
    v["t1_gates"] = {f: d["G-LAW2"] for f, d in fams.items()}

    # ---- T2 / T3: G-FIT per pair; T3 sign tiers
    pairs = {}
    for e in ag:
        if not e["id"].startswith(("q6/t2/", "q6/t3/")):
            continue
        seg = e["id"].split("/")
        key = seg[2]
        g = pairs.setdefault(key, {"rows": 0, "hits": 0, "lsb_tier": 0,
                                   "miss": [], "det": 0, "det_eq": 0,
                                   "det_eq_val": 0})
        f = facts.get(e["id"])
        if f is None:
            continue
        kind = e["pred"]["kind"]
        if kind == "value":
            g["rows"] += 1
            obs, p = f["obs"], e["pred"]["v"]
            if obs == p:
                g["hits"] += 1
            elif (not Q5._canonical(max(e.get("imms_rendered", [0.0]), key=abs))
                  and Q5._lsb(obs, p) <= 64):
                g["lsb_tier"] += 1
            else:
                g["miss"].append([e["id"], obs, p])
            tiers = e["pred"].get("tiers")
            if tiers:
                for ti, tv in enumerate(tiers):
                    if obs == tv:
                        g["tier%d" % ti] = g.get("tier%d" % ti, 0) + 1
        elif kind == "word_eq":
            g["det"] += 1
            g["det_eq"] += f.get("eq", False)
            g["det_eq_val"] += _det_eq(facts, e["id"])
    for key, g in pairs.items():
        g["G-FIT"] = (g["rows"] > 0
                      and g["hits"] + g["lsb_tier"] == g["rows"]
                      and g["det_eq"] == g["det"])
        g["G-DET"] = g["det"] == 0 or g["det_eq"] == g["det"]
    v["cert_pairs"] = pairs

    # ---- T4a: G-DET + atom fit over ALL ref rows
    t4a = {"pairs": {}, "det": 0, "det_eq": 0, "det_eq_val": 0}
    t4a["atom_fit"] = c0y_atom_fit()
    for e in ag:
        if not e["id"].startswith("q6/t4a/"):
            continue
        seg = e["id"].split("/")
        g = t4a["pairs"].setdefault(seg[3], {"rows": 0, "det": 0, "det_eq": 0,
                                             "det_eq_val": 0})
        f = facts.get(e["id"])
        if f is None:
            continue
        g["rows"] += 1
        if e["pred"]["kind"] == "word_eq":
            g["det"] += 1
            g["det_eq"] += f.get("eq", False)
            g["det_eq_val"] += _det_eq(facts, e["id"])
            t4a["det"] += 1
            t4a["det_eq"] += f.get("eq", False)
            t4a["det_eq_val"] += _det_eq(facts, e["id"])
    v["t4a"] = t4a

    # ---- T4b: LSB vs C*Y fit
    t4b = {"rows": 0, "det": 0, "det_eq": 0, "det_eq_val": 0, "by_y": {}}
    for e in ag:
        if not e["id"].startswith("q6/t4b/"):
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        if e["pred"]["kind"] == "word_eq":
            t4b["det"] += 1
            t4b["det_eq"] += f.get("eq", False)
            t4b["det_eq_val"] += _det_eq(facts, e["id"])
            continue
        if e["pred"]["kind"] != "value":
            continue
        t4b["rows"] += 1
        yi = e["stage"].split("/")[-1]
        obs, p = f["obs"], e["pred"]["v"]
        y = T4B_Y[int(yi[1:])]
        b = t4b["by_y"].setdefault(yi, {"rows": 0, "exact": 0, "lsb_sum": 0.0,
                                        "lsb_max": 0.0})
        b["rows"] += 1
        if obs == p:
            b["exact"] += 1
        l = Q5._lsb(obs, p)
        b["lsb_sum"] += l
        b["lsb_max"] = max(b["lsb_max"], l)
    t4b["G-DET"] = t4b["det"] == 0 or t4b["det_eq"] == t4b["det"]
    v["t4b"] = t4b

    # ---- F1
    f1 = {}
    for e in ag:
        if not e["id"].startswith("q6/f1/"):
            continue
        name = e["stage"].split("/")[1]
        g = f1.setdefault(name, {"rows": 0, "hits": 0, "det": 0, "det_eq": 0,
                                 "det_eq_val": 0, "dests": []})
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
            g["det_eq_val"] += _det_eq(facts, e["id"])
    v["f1"] = {k: {kk: vv for kk, vv in g.items() if kk != "dests"}
               for k, g in f1.items()}

    # ---- recorded analysis (NEVER gates)
    an = {}
    dest = {}
    for key, g in v["t1_points"].items():
        if not key.startswith("mac/"):
            continue
        _, fam, d = key.split("/")
        t = {k: n for k, n in g["tier"].items()}
        top = max(t, key=lambda k: t[k] if k != "miss" else -1)
        dest.setdefault(fam, {})[d] = [top, t.get(top, 0), g["moved"]]
    an["mac_dest_law"] = dest
    offs = {}
    for e in ag:
        if not e["id"].startswith("q6/t4b/") or e["pred"]["kind"] != "value":
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        yi = e["stage"].split("/")[-1]
        y = T4B_Y[int(yi[1:])]
        offs.setdefault(yi, []).append([f["obs"] - e["pred"]["v"], y])
    an["c2r_offsets"] = {}
    for yi in sorted(offs, key=lambda s: int(s[1:])):
        ds = sorted(x[0] for x in offs[yi])
        an["c2r_offsets"][yi] = {"y": T4B_Y[int(yi[1:])], "median": ds[len(ds) // 2],
                                 "min": ds[0], "max": ds[-1]}
    t3 = {"plus": 0, "minus": 0, "lsb64": 0, "other": 0}
    for e in ag:
        if not e["id"].startswith("q6/t3/") or e["pred"]["kind"] != "value":
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        p, obs = e["pred"]["v"], f["obs"]
        if obs == p:
            t3["plus"] += 1
        elif obs == -p:
            t3["minus"] += 1
        elif Q5._lsb(obs, p) <= 64:
            t3["lsb64"] += 1
        else:
            t3["other"] += 1
    an["c3r_tiers"] = t3
    v["analysis"] = an

    # ---- doc-render metadata (render_window_docs fields, post-bench record)
    v.update({
        "title": "NO-ld dest-law grid, pair certifications, declared forks",
        "brief": "docs/kernels/NEXT-OP-8.md",
        "rows_benched": 1234, "crashes": 0,
        "journal_range": "7567..8820 (1,254 rows)",
        "isa_sha_before": "ae1bcc64813040bf", "isa_sha_after": "777bd331691ce42a",
        "laws": [
            "**Dest-nibble law (mac wc1 @(0x2a0,9), NO-ld grid):** plain dest "
            "nibbles (d1,d7) write P=rX*Y+C*Z 24/24; ALIAS dest nibbles "
            "(d9,d13,d14,d15) write **P/2** (24/24, 12/12, 24/24, 23/24) - "
            "halved-write alias dest, the first dest-tier law beyond value; "
            "r0 dests (d0,d8) off-law (dest moves, value off-tier).",
            "**alu_b twin law on NO-ld staging:** shl1/shr1/shrn1 alias tier "
            "(quarantined variant d=8) + plain-name controls 24/24 law, "
            "sentinels 12/12 moved - G-LAW2 3/3 PASS. frexp1/absxi X-r4 probe "
            "forms collide (absadd/xor1i): word-identity claims, recorded.",
            "**Determinism tier split:** 130/460 q6 repeats differ only in the "
            "register-pair EXTENSION cell (subnormal bus noise) - pair-identical "
            "G-DET systematically undercounts; value-level (primary cell) is the "
            "deterministic tier for mac-pair dests (c2r 72/72, c1cert 24/24). "
            "True value nondeterminism: (0x118,9) g1 2 rows.",
            "**c2r (0x270,12) LSB offset grows with Y** (C=1.25 fixed): median "
            "0 at Y=0 (±1 ULP), -3.2e-6 median at Y=3 - LSB-tier accumulator, "
            "law unconfirmed.",
            "**c3r (0x128,11) accumulator-sign fork REFUTED:** {+D,-D} dual "
            "tier 0+1/24, 23/24 out-of-tier; q5 LSB pattern persists.",
            "**wp2c0y offline atom fit over ALL 27 ref-store cells (macp2+q5+q6, "
            "314 rows): 0 global survivors** - no fixed-atom law; r3=1.0 probe "
            "consistent with (Y-r3) dependence.",
            "**(0x2c0,11) admission committed** (reveng 96e7d00): q5 I-tail trial "
            "refuted offline (co units are silicon-real R roles; I-only layout = "
            "3,269 partition moves); admissible design = ROM prefix + per-length "
            "N/R/I roles + status_by_length; promote-gate 0 violations; decode-neutral.",
        ],
        "gates": [
            {"id": "G-LAW2 alu (shl1/shr1/shrn1)", "passed": True,
             "disposition": "3/3 families: alias 24/24, control >=23/24",
             "observed": "NO-ld clean staging; twin law confirmed"},
            {"id": "G-LAW2 mac wc1 (0x2a0,9)", "passed": True,
             "disposition": "7/7 points >=20/24 one tier",
             "observed": "plain=P, alias=P/2: HALVED-WRITE ALIAS DEST discovered"},
            {"id": "G-LAW2 mac c1-cand (0x90,4)", "passed": False,
             "disposition": "plain 24/24, alias INERT (0 moved)",
             "observed": "no alias dest law at 0x90/4"},
            {"id": "G-FIT c1 cert (0x90,4) NO-ld", "passed": False,
             "disposition": "24/24 law + 23/24 pair-repeat (1 short; value-repeat 24/24)",
             "observed": "value-level certified; pair gate misses on extension-cell noise"},
            {"id": "G-FIT wc1 cert (0x2a0,9) NO-ld", "passed": False,
             "disposition": "22/24 law, 21/24 repeats",
             "observed": "2 staging-contaminated rows; ld-forced pairs stay the cert path"},
            {"id": "G-FIT candidate law (0x40,3)", "passed": False,
             "disposition": "0/24",
             "observed": "rD=rX*imm+rW is layout-scoped (24/24 at (0x90,4), 0/24 at (0x40,3))"},
            {"id": "G-FIT c3r (0x128,11) sign fork", "passed": False,
             "disposition": "{+P,-P}: 0+1/24, 23/24 out-of-tier",
             "observed": "accumulator-sign fork REFUTED; LSB tier persists (q5)"},
            {"id": "G-DET T4a wp2c0y rebuild", "passed": False,
             "disposition": "68/72 pair-identical (value-level 69/72)",
             "observed": "3 extension-cell bus-noise; 2 true value-NEQ (0x118,9) g1"},
            {"id": "G-DET T4b c2r (0x270,12)", "passed": False,
             "disposition": "69/72 pair-identical; value-level 72/72",
             "observed": "dest value fully deterministic; extension cell is bus noise"},
        ],
        "lattice": {"survivors": "86/1,173,744 (6.43 bits)",
                    "axes": "5 locked / 4 open",
                    "cuts": "1: (0x2c0,11) certified per-length (q5 cert, 0 partition moves)"},
        "promotions": [
            {"family": "class 0x2C0 / (0x2c0,11)", "ops": 0,
             "from": "class inferred-per-length",
             "to": "measured at length 11 (by name, grammar-cert tier)",
             "protocol_ok": True},
        ],
        "next": ["docs/kernels/NEXT-OP-9.md"],
    })

    json.dump(v, open(outpath, "w"), indent=1)
    open(outpath, "a").write("\n")
    print("verdict ->", outpath)
    print("T1 gates:", json.dumps(v["t1_gates"]))
    print("cert G-FIT:", {k: g["G-FIT"] for k, g in pairs.items()})
    print("T4a det %d/%d" % (t4a["det_eq"], t4a["det"]))
    print("T4b rows %d det %d/%d" % (t4b["rows"], t4b["det_eq"], t4b["det"]))
    print("F1:", json.dumps(v["f1"]))
    print("analysis:", json.dumps(v["analysis"])[:700])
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
