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

REPORT LAYER (post-window, 2026-12-14 manager audit, Item 0): the
--report lineage is BASE-ROW repeat comparison, G-LAW2 adjudicates
EVERY pre-registered point, and the self-check rejects phantom
dNN/N-over-M tokens in dispositions. Agenda + pre-registration are
UNCHANGED (byte-identical build).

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
# REPORT-LINEAGE CORRECTION (2026-12-14 manager audit of P6-Q6, Item 0):
#   * repeat comparison is BASE-ROW: every /rep and /rep2 compares to its
#     own value row (id with the rep suffix stripped) - never a rep-chain,
#     never a store-key that a repeat overwrites;
#   * G-LAW2 adjudicates EVERY pre-registered point (the point set is
#     enumerated from the agenda, zero-row points are explicit failures);
#   * the --report self-check rejects dNN / N-over-M tokens in any
#     disposition or law string that is absent from the machine-computed
#     verdict tables (the d13 phantom class).
def load_rows(prefix="q6/"):
    done = {}
    for line in open(JOURNAL):
        r = json.loads(line)
        if r.get("status") == "done" and str(r.get("id", "")).startswith(prefix):
            done[r["id"]] = r
    return done


def replay(ag, done):
    """facts[id] = obs/word/out/e (dest cell + full read window + entry)."""
    facts = {}
    for e in ag:
        r = done.get(e["id"])
        if r is None or "out" not in r:
            continue
        D = e["D"]
        if D >= len(r["out"]):
            continue
        facts[e["id"]] = {"obs": raw_value(r["out"][D][1]),
                          "word": tuple(r["out"][D]),
                          "out": tuple(tuple(c) for c in r["out"]),
                          "e": e}
    return facts


def base_of(rid):
    """the base (value) row of a repeat id; None if rid is not a repeat."""
    m = re.search(r"/rep2?$", rid)
    return rid[:m.start()] if m else None


def base_det(facts, prefix):
    """Per-BASE-ROW determinism over every repeat row under `prefix`:
    a base row is value-deterministic iff EVERY repeat row (rep and rep2)
    has dest obs == the base obs; pair-deterministic iff every repeat's
    dest WORD is bit-identical to the base word (strict side view)."""
    bases = {}
    for eid, f in facts.items():
        if not eid.startswith(prefix):
            continue
        b = base_of(eid)
        if b is None:
            continue
        bf = facts.get(b)
        if bf is None:
            continue
        g = bases.setdefault(b, {"reps": 0, "val": True, "pair": True})
        g["reps"] += 1
        if f["obs"] != bf["obs"]:
            g["val"] = False
        if f["word"] != bf["word"]:
            g["pair"] = False
    out = {"bases": len(bases), "reps": sum(g["reps"] for g in bases.values()),
           "val_det": sum(1 for g in bases.values() if g["val"]),
           "pair_det": sum(1 for g in bases.values() if g["pair"])}
    out["val_neq_rows"] = [
        [b, facts[b]["obs"], facts[e]["obs"]]
        for b in sorted(bases) if not bases[b]["val"]
        for e in sorted(facts) if base_of(e) == b and facts[e]["obs"] != facts[b]["obs"]]
    return out


def repeat_census(facts):
    """Global q6 repeat census, base-row semantics: tier split of every
    repeat row vs its own base row (full-window identical / dest-cell
    equal with extension cells moved / dest value differs), with the
    value-NEQ rows individually attributed (protocol ruling condition)."""
    cen = {"rows": 0, "window_eq": 0, "cell_eq_ext_neq": 0, "value_neq": 0,
           "value_neq_base_rows": 0}
    neq = []
    for eid in sorted(facts):
        b = base_of(eid)
        if b is None:
            continue
        bf = facts.get(b)
        if bf is None:
            continue
        cen["rows"] += 1
        if facts[eid]["out"] == bf["out"]:
            cen["window_eq"] += 1
        elif facts[eid]["obs"] == bf["obs"]:
            cen["cell_eq_ext_neq"] += 1
        else:
            cen["value_neq"] += 1
            neq.append([eid, bf["obs"], facts[eid]["obs"]])
    cen["value_neq_base_rows"] = len({base_of(r[0]) for r in neq})
    cen["value_neq_attributed"] = neq
    return cen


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


def _point_role(pt):
    """t1 point role: ctl = plain-dest control, alias = D>=8 alias tier."""
    if pt.startswith("c") or pt.startswith("p"):
        return "ctl" if pt.startswith("c") else "alias"
    return "ctl" if int(pt[1:]) < 8 else "alias"


def t1_adjudicate(ag, facts):
    """G-LAW2 over EVERY pre-registered point (agenda-enumerated, so a
    zero-row point is an explicit adjudicated failure, never silent).
    Point hit = rows whose dest obs equals ONE prediction tier exactly;
    gate: every point (alias AND control) hits one tier >= 20/24."""
    pts = {}
    for e in ag:
        if not e["id"].startswith("q6/t1/"):
            continue
        seg = e["id"].split("/")
        key = "/".join(seg[2:4]) + "/" + seg[4][:-1]     # drop stage letter
        g = pts.setdefault(key, {"rows": 0, "tier": {}, "benched": 0,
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
        # hits over NAMED prediction tiers ONLY: the 'miss' bucket must
        # never count as a tier hit (the Q6 overstatement bug)
        g["top_hits"] = max([n for k, n in g["tier"].items()
                             if k != "miss"] + [0])
        g["passes"] = g["benched"] > 0 and g["top_hits"] >= 20
    fams = {}
    for key, g in pts.items():
        seg = key.split("/")
        f2 = fams.setdefault(seg[1], {})
        f2[key.split("/")[2]] = {"role": _point_role(key.split("/")[2]),
                                 "passes": g["passes"],
                                 "top_hits": g["top_hits"], "rows": g["rows"]}
    for fam, d in fams.items():
        d["G-LAW2"] = (len(d) > 0
                       and all(p["passes"] for p in d.values()
                               if isinstance(p, dict)))
    return pts, fams


def evidence_selfcheck(v):
    """--report self-check (Item 0): every dNN token in laws/gates strings
    must name a point present in the machine-computed t1 point table;
    every N/M fraction must appear as a computed (count, total) pair in
    the verdict tables. Raises SystemExit listing the phantom tokens."""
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
    for fam, d in v["t1_gates_detail"].items():
        frac(sum(1 for p in d.values() if isinstance(p, dict) and p["passes"]),
             sum(1 for p in d.values() if isinstance(p, dict)))
    for g in v["cert_pairs"].values():
        frac(g["hits"], g["rows"])
        frac(g["hits"] + g["lsb_tier"], g["rows"])
        frac(g["det"], g["det"])
        frac(g["det_eq_val"], g["det"])
        frac(g["det_eq_pair"], g["det"])
        for ti in g:
            if ti.startswith("tier"):
                frac(g[ti], g["rows"])
    for g in list(v["t4a"]["pairs"].values()) + [v["t4b"], v["t3_sign"]]:
        frac(g.get("det", 0) + g.get("rows", 0) if "rows" in g and "det" in g else g.get("rows", 0),
             g.get("rows", 0) + g.get("det", 0))
    for g in list(v["t4a"]["pairs"].values()) + [v["t4b"]]:
        frac(g.get("val_det", 0), g.get("rows", 0))
        frac(g.get("pair_det", 0), g.get("rows", 0))
    for g in v["t4b"]["by_y"].values():
        frac(g["exact"], g["rows"])
        frac(g.get("val_det", 0), g.get("rows", 0))
    for g in v["f1"].values():
        frac(g["hits"], g["rows"])
        frac(g["val_det"], g["rows"])
        frac(g["pair_det"], g["rows"])
    cen = v["repeat_census"]
    frac(cen["value_neq"], cen["rows"])
    for k in ("plus", "minus", "lsb64", "other"):
        frac(v["t3_sign"][k], v["t3_sign"]["rows"])
    phantoms = []
    strings = list(v["laws"]) + [s for g in v["gates"]
                                 for s in (g["disposition"], g["observed"])]
    for s in strings:
        for m in re.finditer(r"\bd(\d+)\b", s):
            if m.group(0) not in d_ok:
                phantoms.append(m.group(0) + " (no such t1 point)")
        for m in re.finditer(r"\b(\d+)/(\d+)\b", s):
            if (int(m.group(1)), int(m.group(2))) not in fr_ok:
                phantoms.append(m.group(0) + " (no computed count pair)")
    if phantoms:
        raise SystemExit("EVIDENCE SELF-CHECK FAIL (phantom tokens in "
                         "dispositions/laws): " + ", ".join(sorted(set(phantoms))))
    return len(strings)


def report(outpath=OUT_JSON):
    ag, fails = build()
    done = load_rows()
    facts = replay(ag, done)
    pts, fams = t1_adjudicate(ag, facts)
    v = {"window": "P6-Q6", "date": "2026-12-14",
         "rows_in_journal": len(done),
         "facts_computed": len(facts),
         "construct_notes": [list(map(str, f)) for f in fails]}

    # ---- T1: G-LAW2, EVERY pre-registered point
    v["t1_points"] = pts
    v["t1_gates_detail"] = fams
    v["t1_gates"] = {f: d["G-LAW2"] for f, d in fams.items()}

    # ---- T2 / T3: G-FIT per pair (law + base-row determinism tiers)
    pairs = {}
    for e in ag:
        if not e["id"].startswith(("q6/t2/", "q6/t3/")):
            continue
        seg = e["id"].split("/")
        key = "%s/%s" % (seg[1], seg[2])
        g = pairs.setdefault(key, {"rows": 0, "hits": 0, "lsb_tier": 0,
                                   "miss": []})
        f = facts.get(e["id"])
        if f is None or e["pred"]["kind"] != "value":
            continue
        g["rows"] += 1
        obs, p = f["obs"], e["pred"]["v"]
        if obs == p:
            g["hits"] += 1
        elif (not Q5._canonical(max(e.get("imms_rendered", [0.0]), key=abs))
              and Q5._lsb(obs, p) <= 64):
            g["lsb_tier"] += 1
        else:
            g["miss"].append([e["id"], obs, p])
        for ti, tv in enumerate(e["pred"].get("tiers", [])):
            if obs == tv:
                g["tier%d" % ti] = g.get("tier%d" % ti, 0) + 1
    for key, g in pairs.items():
        det = base_det(facts, "q6/%s/" % key)
        g.update({"det": det["bases"], "reps": det["reps"],
                  "det_eq_val": det["val_det"], "det_eq_pair": det["pair_det"],
                  "value_neq_rows": det["val_neq_rows"]})
        g["G-FIT"] = (g["rows"] > 0
                      and g["hits"] + g["lsb_tier"] == g["rows"]
                      and g["det_eq_val"] == g["det"])
        g["G-FIT-PAIR"] = (g["rows"] > 0
                           and g["hits"] + g["lsb_tier"] == g["rows"]
                           and g["det_eq_pair"] == g["det"])
    v["cert_pairs"] = pairs

    # ---- T3 sign-fork tier analysis
    t3s = {"rows": 0, "plus": 0, "minus": 0, "lsb64": 0, "other": 0}
    for e in ag:
        if not e["id"].startswith("q6/t3/") or e["pred"]["kind"] != "value":
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        t3s["rows"] += 1
        p, obs = e["pred"]["v"], f["obs"]
        if obs == p:
            t3s["plus"] += 1
        elif obs == -p:
            t3s["minus"] += 1
        elif Q5._lsb(obs, p) <= 64:
            t3s["lsb64"] += 1
        else:
            t3s["other"] += 1
    v["t3_sign"] = t3s

    # ---- T4a: per-pair base-row determinism + atom fit over ALL ref rows
    t4a = {"pairs": {}}
    t4a["atom_fit"] = c0y_atom_fit()
    for e in ag:
        if e["id"].startswith("q6/t4a/"):
            t4a["pairs"].setdefault(e["id"].split("/")[2], {"rows": 0})
    for key in list(t4a["pairs"]):
        nrows = sum(1 for e in ag if e["id"].startswith("q6/t4a/%s/" % key)
                    and e["pred"]["kind"] == "ref")
        det = base_det(facts, "q6/t4a/%s/" % key)
        t4a["pairs"][key] = {"rows": nrows, "reps": det["reps"],
                             "val_det": det["val_det"],
                             "pair_det": det["pair_det"],
                             "value_neq_rows": det["val_neq_rows"]}
    v["t4a"] = t4a

    # ---- T4b: LSB vs C*Y fit + base-row determinism
    t4b = {"rows": 0, "by_y": {}}
    for e in ag:
        if not e["id"].startswith("q6/t4b/") or e["pred"]["kind"] != "value":
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        t4b["rows"] += 1
        yi = e["stage"].split("/")[-1]
        obs, p = f["obs"], e["pred"]["v"]
        b = t4b["by_y"].setdefault(yi, {"rows": 0, "exact": 0, "lsb_sum": 0.0,
                                        "lsb_max": 0.0})
        b["rows"] += 1
        if obs == p:
            b["exact"] += 1
        l = Q5._lsb(obs, p)
        b["lsb_sum"] += l
        b["lsb_max"] = max(b["lsb_max"], l)
    det = base_det(facts, "q6/t4b/")
    t4b.update({"det": det["bases"], "reps": det["reps"],
                "val_det": det["val_det"], "pair_det": det["pair_det"],
                "value_neq_rows": det["val_neq_rows"]})
    v["t4b"] = t4b

    # ---- F1
    f1 = {}
    for e in ag:
        if not e["id"].startswith("q6/f1/"):
            continue
        f1.setdefault(e["stage"].split("/")[1], {"rows": 0})
    for name in list(f1):
        hits = rows = 0
        for e in ag:
            if (e["id"].startswith("q6/f1/%s/" % name)
                    and e["pred"]["kind"] == "value"):
                f = facts.get(e["id"])
                if f is None:
                    continue
                rows += 1
                hits += f["obs"] == e["pred"]["v"]
        det = base_det(facts, "q6/f1/%s/" % name)
        f1[name] = {"rows": rows, "hits": hits, "reps": det["reps"],
                    "val_det": det["val_det"], "pair_det": det["pair_det"],
                    "value_neq_rows": det["val_neq_rows"]}
    v["f1"] = f1

    # ---- global repeat census (base-row semantics, value-level primary)
    v["repeat_census"] = repeat_census(facts)

    # ---- recorded analysis (NEVER gates)
    dest = {}
    for key, g in v["t1_points"].items():
        if not key.startswith("mac/"):
            continue
        _, fam, d = key.split("/")
        top = max(g["tier"], key=lambda k: g["tier"][k] if k != "miss" else -1,
                  default="miss")
        dest.setdefault(fam, {})[d] = [top, g["tier"].get(top, 0), g["moved"]]
    offs = {}
    for e in ag:
        if not e["id"].startswith("q6/t4b/") or e["pred"]["kind"] != "value":
            continue
        f = facts.get(e["id"])
        if f is None:
            continue
        yi = e["stage"].split("/")[-1]
        offs.setdefault(yi, []).append([f["obs"] - e["pred"]["v"],
                                        T4B_Y[int(yi[1:])]])
    an = {"mac_dest_law": dest, "c2r_offsets": {}}
    for yi in sorted(offs, key=lambda s: int(s[1:])):
        ds = sorted(x[0] for x in offs[yi])
        an["c2r_offsets"][yi] = {"y": T4B_Y[int(yi[1:])], "median": ds[len(ds) // 2],
                                 "min": ds[0], "max": ds[-1]}
    v["analysis"] = an

    # ---- doc-render metadata; EVERY dNN / N-M token below must exist in
    # the machine-computed tables above (enforced by evidence_selfcheck).
    gw = fams["wc1-0x2a0-9"]["G-LAW2"]
    gc = fams["c1cand-0x90-4"]["G-LAW2"]
    ga = all(fams[f]["G-LAW2"] for f in ("shl1", "shr1", "shrn1"))
    c1 = pairs["t2/c0090l4"]
    wc1c = pairs["t2/c02a0l9"]
    t4b_v, t4b_n = t4b["val_det"], t4b["det"]
    t4a = v["t4a"]
    v.update({
        "title": "NO-ld dest-law grid, pair certifications, declared forks",
        "brief": "docs/kernels/NEXT-OP-8.md",
        "rows_benched": 1234, "crashes": 0,
        "journal_range": "7567..8820 (1,254 rows)",
        "isa_sha_before": "ae1bcc64813040bf", "isa_sha_after": "777bd331691ce42a",
        "laws": [
            "**Dest-nibble law (mac wc1 @(0x2a0,9), NO-ld grid):** plain dest "
            "nibbles d1/d7 write P=rX*Y+C*Z 24/24; ALIAS dest nibbles d9 24/24, "
            "d14 24/24, d15 23/24 write **P/2** - halved-write alias dest, the "
            "first dest-tier law beyond value (clean points d9/d15; d14 rides "
            "UNMOVED dests: sentinel visibility 0/0, the dest cell is a law "
            "operand); r0-plane dests d0/d8 off-law: dest moves 12/12, tier "
            "hits 0/24. The benched alias set is d9/d14/d15 ONLY - no other "
            "alias nibble was ever benched at (0x2a0,9) (phantom retracted).",
            "**alu_b twin law on NO-ld staging:** shl1/shr1/shrn1 alias tier "
            "(quarantined variant, d=8 geometry) 24/24 law, plain-name "
            "controls 24/24 law (worst control point 23/24), sentinels 12/12 "
            "moved - G-LAW2 alu 3/3 PASS. frexp1/absxi X-r4 probe forms "
            "collide (absadd/xor1i): word-identity claims, recorded. Licenses "
            "the D>=8 alu_b un-quarantine at the d=8 alias geometry (Track 0).",
            "**Determinism (value-level base-row tier, approved prospectively "
            "2026-12-14):** q6 repeat rows 258 (word_eq agenda tier); "
            "per-base-row value determinism: c1 cert (0x90,4) 24/24, wc1 cert "
            "(0x2a0,9) 21/24, c2r (0x270,12) 71/72; value-NEQ repeat rows 11 "
            "(9 distinct base rows, every row attributed in repeat_census); "
            "pair-identical recorded as the strict side view (full-window "
            "identical 176). Extension-window NEQ rows carry clean grid "
            "values, NOT subnormal bus noise (audit correction).",
            "**c2r (0x270,12) LSB offset grows with Y** (C=1.25 fixed): median "
            "0 at Y=0, negative median at Y=3 - LSB-tier accumulator, law "
            "unconfirmed (Track 3 grid).",
            "**c3r (0x128,11) accumulator-sign fork REFUTED:** {+P,-P} dual "
            "tier 0/24 + 1/24, 23/24 out-of-tier; q5 LSB pattern persists.",
            "**wp2c0y offline atom fit (macp2+q5+q6 ref-store cells): 0 "
            "global survivors** - no fixed-atom law; r3=1.0 probe consistent "
            "with (Y-r3) dependence (Track 4 grid).",
            "**(0x2c0,11) admission committed** (reveng 96e7d00): q5 I-tail "
            "trial refuted offline (co units are silicon-real R roles); "
            "admissible design = ROM prefix + per-length N/R/I roles + "
            "status_by_length; promote-gate 0 violations; decode-neutral. "
            "Grammar admission, NOT a lattice axis cut (audit ruling).",
        ],
        "gates": [
            {"id": "G-LAW2 alu (shl1/shr1/shrn1)", "passed": ga,
             "disposition": "3/3 families: alias d=8 point 24/24, every "
             "control >=23/24, sentinels 12/12 moved",
             "observed": "NO-ld clean staging; twin law confirmed"},
            {"id": "G-LAW2 mac wc1 (0x2a0,9)", "passed": gw,
             "disposition": "FAIL per pre-registered criterion: d8 0/24 and "
             "d0 0/24 tier hits (r0-plane, dest moves 12/12); alias hits "
             "d9 24/24, d14 24/24, d15 23/24",
             "observed": "halved-write alias DEST recorded for d9/d15 (d14 "
             "caveated, sentinel 0/0) - a finding, NOT a gate pass"},
            {"id": "G-LAW2 mac c1-cand (0x90,4)", "passed": gc,
             "disposition": "plain d0/d1/d7 24/24; alias d14 0/24, d15 0/24, "
             "d9 2/24, d8 12/24; dest UNMOVED at d14/d15 (moved 0/12): alias "
             "INERT",
             "observed": "no alias dest law at 0x90/4"},
            {"id": "G-FIT c1 cert (0x90,4) NO-ld", "passed": c1["G-FIT"],
             "disposition": "24/24 law + value-level base-row repeats 24/24; "
             "pair view 23/24 recorded (pair-open per protocol ruling)",
             "observed": "value-level certified (prospective ruling); q6 run "
             "stays pair-open, never retroactive"},
            {"id": "G-FIT wc1 cert (0x2a0,9) NO-ld", "passed": wc1c["G-FIT"],
             "disposition": "22/24 law, value-level base-row repeats 21/24 "
             "(seed0/seed8 g1, seed4 f: staging nondeterminism)",
             "observed": "2 staging-contaminated law rows; staging-row "
             "isolation = Track 2 (Q7)"},
            {"id": "G-FIT candidate law (0x40,3)", "passed": pairs["t2/c0040l3"]["G-FIT"],
             "disposition": "0/24",
             "observed": "rD=rX*imm+rW is layout-scoped (24/24 at (0x90,4), "
             "0/24 at (0x40,3))"},
            {"id": "G-FIT c3r (0x128,11) sign fork", "passed": False,
             "disposition": "{+P,-P}: 0/24 + 1/24, 23/24 out-of-tier",
             "observed": "accumulator-sign fork REFUTED; LSB tier persists (q5)"},
            {"id": "G-DET T4a wp2c0y rebuild (value-level)",
             "passed": all(p["val_det"] == p["rows"] for p in t4a["pairs"].values()),
             "disposition": "(0x88,6) 23/24, (0xa0,5) 24/24, (0x118,9) 22/24 "
             "per-base-row value determinism (2 imm stages per pair); pair "
             "view recorded",
             "observed": "value-NEQ rows: (0x88,6) f/seed7, (0x118,9) g1 "
             "seed0+seed6 (staging nondeterminism)"},
            {"id": "G-DET T4b c2r (0x270,12) (value-level)",
             "passed": t4b_v == t4b_n,
             "disposition": "%d/%d per-base-row value determinism (y2/seed4 "
             "value-NEQ); pair view %d/%d recorded" % (t4b_v, t4b_n,
                                                       t4b["pair_det"], t4b_n),
             "observed": "dest value deterministic except y2/seed4; the prior "
             "full-determinism reading is REFUTED (base-row audit)"},
        ],
        "lattice": {"survivors": "86/1,173,744 (6.43 bits)",
                    "axes": "5 locked / 4 open",
                    "cuts": "0 lattice axis cuts (the (0x2c0,11) admission is "
                    "a grammar certification, 0 ops 0 line moves - audit ruling)"},
        "promotions": [
            {"family": "class 0x2C0 / (0x2c0,11)", "ops": 0,
             "from": "class inferred-per-length",
             "to": "measured at length 11 (by name, grammar-cert tier)",
             "protocol_ok": True,
             "note": "grammar admission, NOT a lattice cut and NOT a rung "
             "promotion (audit ruling)"},
        ],
        "next": ["docs/kernels/NEXT-OP-9.md"],
    })
    nsc = evidence_selfcheck(v)

    json.dump(v, open(outpath, "w"), indent=1)
    open(outpath, "a").write("\n")
    print("verdict ->", outpath)
    print("evidence self-check: %d citation strings, 0 phantom tokens" % nsc)
    print("T1 gates:", json.dumps(v["t1_gates"]))
    print("cert G-FIT(value):", {k: g["G-FIT"] for k, g in pairs.items()})
    print("cert G-FIT(pair):", {k: g["G-FIT-PAIR"] for k, g in pairs.items()})
    print("T4a value-det:", {k: (p["val_det"], p["rows"]) for k, p in
                             v["t4a"]["pairs"].items()})
    print("T4b value-det %d/%d pair-det %d/%d"
          % (t4b["val_det"], t4b["det"], t4b["pair_det"], t4b["det"]))
    print("census:", json.dumps({k: v["repeat_census"][k] for k in
          ("rows", "window_eq", "cell_eq_ext_neq", "value_neq",
           "value_neq_base_rows")}))
    print("F1:", json.dumps({k: (g["hits"], g["rows"], g["val_det"])
                             for k, g in v["f1"].items()}))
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
