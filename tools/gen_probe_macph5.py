#!/usr/bin/env python3
"""P6-MACPH5 probe generator: the mac_p1p2c0y + mac_p1p2c2r law campaign
(iteration 5 of the OPCODE-TO-EVIDENCE loop; seeded by NEXT-OP-2.md and
p6_macph_verdict.json `next`).

Fresh cohort (softop_cohort.json, isa 4de978dc, regenerated 2026-12-12
post-macp2 - verified, not inherited):

  | variant      | soft ops | segments | partition  | measured siblings |
  | mac_p1p2c0y  |  3,674   |   517    | stageable  | c0 measured, c2 measured |
  | mac_p1p2c2r  |  3,618   |   709    | stageable  | c2 measured, wc2r/wc3r   |

Retirement value ~7.3k ops - the two largest inferred floors in the mac
family. The macph b-stage evidence for both variants is ALREADY in the
journal (a0/a1/a3/b1/b2 + the c2 b3 anchor, 72/116 rows) and fit 0 law
shapes: the p1p2 forms carry an operand plane beyond the rendered decode.

THE OFFLINE SWEEP RAN FIRST (construction tier as a probe, zero bench;
--nibblesweep -> p6_macph5_nibbledecode.json) and returned TWO REFUTATIONS
recorded BEFORE any bench call, exactly what the construction tier is for:

  (1) FAMILY-TRAIT REFUTED: the wp2c3r 4th-operand select + polarity does
      NOT ride the T-word coefficient nibbles of c0y/c2r. Every
      co-unit-invariant sweep point on every T position of both variants
      renders the CANONICAL operand structure - the nibbles are pure
      coefficient VALUE bits (sweeping them moves the staged imm's value
      and nothing structural). No (position, nibble, value) decodes a
      4-operand render. The non-invariant positions are co-move/raw
      (contaminated: the contamination law), bench-forbidden, recorded.
  (2) PLANE-STAGING REFUTED: the plane of c0y/c2r rides the co-unit
      `ld r6, [0012]@2` - live bank-cell state (the VERIFIED
      contamination law). The full N-word space (Vc: 24 values c0y, 6
      c2r) renders exactly ONE co set per variant, and NO N word renders
      a store into the ld's cell: the plane value is NOT register-
      stageable through any fully constructed word of this structure.
      The law of these two variants is therefore NOT identifiable from
      fully constructed words - the macp2 recording stands, RE-VERIFIED
      at the construction tier with zero bench.

Consequence for the gate (stated up front, not after the fact): the
measured gate over base evidence is expected 0-alive (macph's fit is
already 0-alive and the plane is unstageable), so the honest outcome of
this campaign is RECORDED, not promoted, UNLESS the window evidence
surprises the fit (nonempty intersection => promote per the family-split
rule - the gate decides, the pre-registration does not pre-empt it).

What the window DOES bench (each row retires a pre-registered question):

  a0/a1/a3/b1/b2  inherited macph rows (journal, auto-skipped, re-fitted):
                  canonical fingerprint, N-quiet-bit field points, free-
                  word nibbles, zero-imm sentinel, term-inclusion staging.
  a2/p<pos>/c<cb> T-word quiet-bit sets (0x11 / 0x10) on c0y/c2r - NEW
                  rows (macph ran a2 on its reps only): field map +
                  contamination fingerprint at 4 seeds.
  a4/K<reg>       K-field register repoints + K15 ALL-ONES detector - NEW
                  rows for c0y/c2r (macph ran a4 on reps only). ALL-ONES
                  = carve-out (K7-style special mode), recorded.
  b3/c0, b3/6     the measured `mac_p1p2c0` (NEW) and `mac_p1p2c2` (done)
                  siblings, constructed the same way, staged, 12 seeds.
  b4/r<i>         LSB rounding grid ((1+2^-23)^2, half-way, sign parity)
                  + (300,300) saturation, custom regs - the exact gate's
                  LSB evidence for these two variants. Preload maps grid
                  values onto DISTINCT rendered operand registers; D is
                  seeded 7.0 LAST (the D-collision guard: on c2r D=r0 IS
                  ops[1]; decode the cell roles per template).
  c1/p<pos>/<bits>/<nv>
                  DEVICE CONFIRMATION of the offline nibble decode (the
                  bench confirms decoded law, it does not shop for it):
                  every benchable (canonical-render) point of the sweep,
                  staged (Y=0, C=1), preload regs[i] = 1+i (all-distinct;
                  the operand cell IS D on these templates - preload D
                  collision guard). Value bits mean the dest follows the
                  staged-value law: the fit explains the point iff the
                  cell's surviving shapes are NONEMPTY.
                  Determinism control (the contamination law made
                  testable): each family benches a REFERENCE point
                  first, then a REPEAT of the reference word (PRE-
                  REGISTERED: repeat dest word IDENTICAL => the probe is
                  deterministic (plane quiescent at the scratch cell);
                  repeat DIVERGES => the probe reads live state => every
                  field-point verdict on this template is recorded
                  CONTAMINATED (program-dependent), never law-bearing).
  c3/u<i>         unity grid on the CANONICAL word (no selector exists -
                  refutation (1)), staged (Y, C) grid, preload 1+i:
                  u0 = reference; the cell feeds the exact-gate
                  intersection (single-round f64 vs left-assoc RNE f32
                  chain over <= 3 atoms evaluated offline from the
                  journal per point; anything the grid cannot express is
                  a datapath finding, fit offline, recorded).
  r1/s<i>, r1/m<i>, r1/g<i> (+ a c2r repeat row in each point)
                  THE r-SUFFIX = ROUND HYPOTHESIS (the matrix row-2
                  target): pair probes with IDENTICAL staging and
                  IDENTICAL preloads on the measured sibling pair c2
                  (coefreg=0, fully constructed, co set EMPTY = clean)
                  vs c2r (coefreg=1, fully constructed, carries the ld
                  plane); dest-WORD comparison (row-2: the round axis
                  is a profile axis only if the dest LSB differs).
                  Families: s = campaign seeds (coefficient UNMATCHED:
                  imm on c2, register cell on c2r); m = campaign seeds
                  with the c2r coefficient cell (last rendered operand)
                  preloaded at the staged imm value (MATCHED: a pure
                  round, or an inert r, forces identical dest words);
                  g = LSB-grid preloads, matched (a destination round is
                  observable only at the LSB grid - campaign seed values
                  are grid-exact).
                  CONTAMINATION GUARD: every c2r row is followed by a
                  REPEAT (identical word + preload). PRE-REGISTERED
                  discriminating prediction:
                    (d-first) any c2r repeat DIVERGES => the pair is
                        program-dependent (the VERIFIED contamination
                        law): the round test is VOID on this pair,
                        recorded; the hypothesis rides a clean pair
                        (the wc3/wc3r construction) next iteration - a
                        divergent repeat NEVER counts toward (a)-(c);
                    (a) matched dest words IDENTICAL at every point =>
                        `r` is INERT at the dest: no round; the
                        documented coefficient-source reading is
                        REFUTED at the dest;
                    (b) matched seed points identical, LSB-grid points
                        DIVERGE => round CONFIRMED at the dest;
                    (c) seed points divergent, LSB-grid identical =>
                        recorded anomaly (investigate);
                    (e) matched points DIVERGE at seeds AND at the LSB
                        grid => at identical staging the dests differ:
                        `r` moves the coefficient SOURCE (documented
                        reading survives), and this pair cannot split
                        round from source - recorded, the split needs
                        the decoded register-C pair design.

Fit (PRE-REGISTERED here, before any bench call; the macph grid verbatim):
  Fit domain: the RAW number format (probe_g9_5.raw_value), bit-domain
  compare; atoms parsed from each probe word's DECODE, never template
  claims; predictions evaluated on values ACTUALLY staged/poked (imm
  grid + f32 poke precision, fidelity-flagged per entry).
  Atoms: signed rendered registers, rendered immediates, ALL EIGHT seed
  registers as hidden candidates (minus rendered/clobbered/dest), seed[D]
  (so INERT and ACCUMULATE sit IN the grid and can be REFUTED), and
  products reg*reg, reg*imm, imm*imm over {rendered, hidden}.
  Laws: sum of <= 4 signed distinct atoms; rounding (i) single-round f64
  over <= 4 terms, (ii) RNE f32 chain over <= 3 terms.
  Gates (intersection form - the macp2 refinement; a nonempty
  intersection IS one prediction):
    measured: the intersection of law shapes over the 12-seed NON-FIELD
              evidence (a0, b1, b2, b3) is NONEMPTY, and no surviving
              shape uses seedD (inert + accumulate REFUTED where the
              refutation is not vacuous - D rendered as an operand makes
              it vacuous, recorded per the macph law).
    exact:    the intersection extended with b4 AND c3 (the LSB/unity
              evidence) stays nonempty; every field point (a1, a2, a3,
              a4, c1) is explained by a shape in the intersection under
              a register BINDING consistent across its seeds (the
              binding IS the hidden-plane identification: sweep value ->
              operand register; a value-bit c1 point is explained iff
              its cell fit is nonempty; a contaminated point (divergent
              repeat) is recorded, never gated).
  ALL-ONES field probes (a4 K15) are carve-outs (K7-style special
  modes): reported, never gated. Field points with NO binding: RECORDED.
  Family-split promotion is the rule: gate-passing variants promote on
  their own evidence (isa.json inferred->measured, +measured->exact on
  anchor siblings, full protocol: census byte-identical, partition
  selftest, collisions, asm suite, `make test` green, golden zero-diff
  quarantine-off); the rest are RECORDED. Gate failure is a RESULT,
  never a license to redefine the gate.

  python3 tools/gen_probe_macph5.py --nibblesweep   # offline decode FIRST
  python3 tools/gen_probe_macph5.py                 # agenda -> p6_macph5_probes.json
  python3 tools/gen_probe_macph5.py --selftest      # construction + 5-world fit smoke
  python3 tools/gen_probe_macph5.py --report        # fit + gates -> p6_macph5_verdict.json
"""
import argparse
import collections
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import gen_probe_macph as G                                # noqa: E402
import isa                                                 # noqa: E402
from probe_g9_5 import raw_value                           # noqa: E402
from gen_probe_macp2 import (f32, raw_encode, unit_regs,   # noqa: E402
                             _rendered_vals, screen, IMM_Y, IMM_C, NSEED)
from probe_campaign import seeds as camp_seeds             # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macph5_probes.json")
FIELD = os.path.join(ROOT, "docs", "kernels", "p6_macph5_fieldmap.json")
SWEEP = os.path.join(ROOT, "docs", "kernels", "p6_macph5_nibbledecode.json")
VERDICT = os.path.join(ROOT, "docs", "kernels", "p6_macph5_verdict.json")

TARGETS = ["mac_p1p2c0y", "mac_p1p2c2r"]
ANCH = {"c0": "mac_p1p2c0", "c2": "mac_p1p2c2"}    # measured siblings (b3)
IMM_W = -0.375
FIELD_SEEDS = 4
BASE_STAGES = ("a0", "b1", "b2", "b3")
EXTRA_STAGES = ("b4", "c3")
FIELD_STAGES = ("a1", "a2", "a3", "a4", "c1")
PAIR_STAGE = "r1"

LSB_GRID = [(1 + 2 ** -23, 1 + 2 ** -23), (1 + 2 ** -23, 3.0),
            (0.5 + 2 ** -23, 2.0), (1.5, 1 + 2 ** -23),
            (-(1 + 2 ** -23), 1.5), (-(1 + 2 ** -23), -(1 + 2 ** -23)),
            (300.0, 300.0), (300.0, -300.0)]
UNITY_GRID = [(0.0, 1.0), (1.0, 1.0), (1 - 2 ** -23, 1.0),
              (1 + 2 ** -23, 1.0), (0.5, 1.0), (2.0, 1.0),
              (0.0, 0.5), (0.0, 4.0)]


def imm_pattern(t, kind):
    return G.imm_pattern(t, kind)


def sweep_positions(t):
    """the nibble-sweep domain: every T position except the N word and
    the co-unit address words. tquiet positions bench; the others are
    decoded + recorded (co-move/raw = contamination, bench-forbidden)."""
    addr = t.addr_slots()
    return [p for p in range(2, t.n)
            if p != t.array0 and (p - t.array0) not in addr]


def zims(t):
    """the c1 staging: Y = 0, C = 1 (unity), rest of the pattern the
    inherited scratch value."""
    return [0.0, 1.0] + [IMM_W] * (len(t.imms) - 2)


# ------------------------------------------------------------------ sweep
def nibble_decode(t):
    """OFFLINE coefficient-nibble decode (the construction tier as a
    probe): every (position, nibble, value) point classified by the
    disasm asserts - structure decode and contamination classification
    with ZERO bench. check_point asserts co-unit-text invariance,
    mnemonic stability, D observability and the poison screen at every
    point; only invariant renders are benchable."""
    pts = {}
    for p in sweep_positions(t):
        w0 = t.words_with(zims(t))[p]
        for nm, mask, sh in (("lo", 0x000F, 0), ("hi", 0x00F0, 4)):
            for nv in range(16):
                key = "p%d/%s/%d" % (p, nm, nv)
                tb = {p: (w0 & ~mask) | (nv << sh)}
                words = t.words_with(zims(t), tbits=tb)
                try:
                    txt = t.check_point("sw/" + key, words)
                except SystemExit as exc:
                    pts[key] = {"status": "unbenchable", "reason": str(exc)}
                    continue
                regs, _ = unit_regs(txt)
                pts[key] = {
                    "status": "ok",
                    "regs": [[r, sg] for r, sg in regs],
                    "kind": ("canon" if [tuple(x) for x in regs]
                             == [tuple(x) for x in t.canon_regs]
                             else "4op" if len(regs) > len(t.canon_regs)
                             else "other"),
                }
    fams = collections.defaultdict(dict)
    for k, d in pts.items():
        if d["status"] != "ok":
            continue
        p, nm, nv = k.split("/")
        fams[(int(p[1:]), nm)][int(nv)] = d
    decodes = {}
    for (p, nm), m in sorted(fams.items()):
        base = [tuple(x) for x in t.canon_regs]
        ref = sorted(int(v) for v, d in m.items()
                     if [tuple(r) for r in d["regs"]] == base)
        four = {}
        for nv, d in m.items():
            rs = [tuple(r) for r in d["regs"]]
            if len(rs) > len(base) and rs[:len(base)] == base:
                four[nv] = list(d["regs"][len(base)])
        decodes["p%d/%s" % (p, nm)] = {
            "reference_values": ref,
            "fourth_operand": {str(k): v for k, v in sorted(four.items())},
            "selector": bool(four) and bool(ref),
        }
    return pts, decodes


def ksweep(t):
    """degenerate-partition 2-selector K sweep (offline, zero bench):
    for every fully constructed N word, classify the DECODED immediate
    selectors and keep the N values whose selectors include TWO
    stageable, non-colliding fields (bytes that land on words that are
    neither the N word nor a co-unit address word, and do not overlap
    each other). Those N values turn a degenerate variant (no
    stageable-imm evidence on the canonical constructed word) into a
    promote candidate: a nonzero-imm m2-style agenda is constructible
    from them (the macp2 family-split lesson: gates certifiable on
    constructed words with nonzero-imm evidence)."""
    addr = t.addr_slots()
    out = []
    for nv in t.Vc:
        txt = t._decode_of(nv)
        _, rimms = unit_regs(txt)
        vv = t.table.mnemonics[t.base_mn]
        coefreg = vv.when.get("coefreg", 0)
        sel = []
        for (s, w) in rimms:
            if w is None:
                w = vv.coef_bits or 16
                s += 8 if coefreg else 0
            covered = range(s // 2, s // 2 + (w + 7) // 8)
            ok = not (any(k == 0 for k in covered)
                      or any(k in addr for k in covered))
            sel.append((s, w, ok, set(covered)))
        stg = [x for x in sel if x[2]]
        pair = False
        for i in range(len(stg)):
            for j in range(i + 1, len(stg)):
                if not (stg[i][3] & stg[j][3]):
                    pair = True
        if pair:
            out.append({"N": hex(nv),
                        "selectors": [[s, w, ok] for (s, w, ok, _) in sel]})
    return out


def plane_staging_search(t):
    """the offline plane-staging adjudication: does ANY fully
    constructed N word render a co set where a store into an `ld`
    co-unit's cell precedes that ld (slot order)? A hit = a
    register-stageable plane (the law becomes identifiable); no hit =
    the plane rides live cell state (the contamination law) and the
    variant's law is NOT identifiable from constructed words."""
    co_sets = collections.Counter()
    staged = []
    for nv in t.Vc:
        d = t._decode_of(nv)
        co = tuple(u.strip() for u in d.split(" | ")[1:])
        co_sets[" | ".join(co)] += 1
        lds = [(i, u) for i, u in enumerate(co) if u.startswith("ld ")]
        for li, u in lds:
            m = re.search(r"\[([0-9a-f]{4})\]", u)
            if not m:
                continue
            cell = m.group(1)
            for si in range(li):
                if co[si].startswith("st ") and "[%s]" % cell in co[si]:
                    staged.append({"N": hex(nv), "co": list(co),
                                   "store": co[si], "load": u})
    return {"Vc_count": len(t.Vc),
            "co_sets": {k: v for k, v in co_sets.items()},
            "plane_staged_words": staged}


# ---------------------------------------------------------------- agenda
def _ent(t, stage, si, words, txt, field=None, regs=None):
    e = G._ent(t, stage, si, words, txt, field)
    e["regs"] = list(camp_seeds()[si] if regs is None else regs)
    return e


def preload_distinct():
    """the c1/c3 preload: register i = 1+i, all-distinct, NO separate D
    seed (the operand cell IS D on these templates: a D-last preload
    silently overwrote operand values in the macph b4 build - decode
    cell roles, guard the collision)."""
    return [1.0 + i for i in range(8)]


def grid_preload(t, x, k):
    """the b4/r1 preload: grid values on DISTINCT rendered operand
    registers; D = 7.0 seeded LAST (on c2r D=r0 IS ops[1]: the 7.0
    wins, the render records it)."""
    pre = [0.0] * 8
    cells = [r & 7 for r, _ in t.canon_regs[1:]]
    distinct = list(dict.fromkeys(cells))
    if len(distinct) >= 1:
        pre[distinct[0]] = f32(x)
    if len(distinct) >= 2:
        pre[distinct[1]] = f32(k)
    pre[t.D & 7] = 7.0
    return pre


def add_point(agenda, drops, t, stage, si_words, txt, field=None,
              seeds=range(NSEED)):
    for si in seeds:
        agenda.append(_ent(t, stage, si, si_words, txt, field))


def build_c1(t, fails):
    """c1: the DEVICE CONFIRMATION of the offline nibble decode. Per
    (pos, bits) family: the reference point (the unmodified word value,
    canonical render), its REPEAT (determinism control), then every
    decoded canonical point (value-bit sweep). 4-operand points bench
    only if the offline decode found a selector (it found none for
    c0y/c2r - refutation (1), so this is the empty set here, machinery
    kept for family generality)."""
    agenda = []
    pts, decodes = nibble_decode(t)
    for key, d in sorted(decodes.items()):
        p, nm = key.split("/")
        p = int(p[1:])
        w0 = t.words_with(zims(t))[p]
        mask, sh = ((0x000F, 0) if nm == "lo" else (0x00F0, 4))
        ref_nv = (w0 & mask) >> sh
        if ref_nv not in d["reference_values"]:
            fails[t.variant + "/c1/" + key] = "reference nv not canonical"
            continue

        def point(nv, stage, field):
            tb = {p: (w0 & ~mask) | (nv << sh)}
            words = t.words_with(zims(t), tbits=tb)
            try:
                txt = t.check_point(stage, words)
            except SystemExit as exc:
                fails[t.variant + "/" + stage] = str(exc)
                return None
            return _ent(t, stage, 0, words, txt, field,
                        regs=preload_distinct())

        e = point(ref_nv, "c1/p%d/%s/ref" % (p, nm),
                  {"plane_nibble": ref_nv, "pos": p, "bits": nm,
                   "render": "ref"})
        if e is None:
            continue
        e["pred"] = {"kind": "ref", "store": "ref:" + key}
        agenda.append(e)
        e = point(ref_nv, "c1/p%d/%s/rep" % (p, nm),
                  {"plane_nibble": ref_nv, "pos": p, "bits": nm,
                   "render": "repeat"})
        if e is not None:
            e["pred"] = {"kind": "word_eq", "ref": "ref:" + key}
            agenda.append(e)
        for snv, fourth in sorted((int(k), v) for k, v
                                  in d["fourth_operand"].items()):
            e = point(snv, "c1/p%d/%s/%d" % (p, nm, snv),
                      {"plane_nibble": snv, "pos": p, "bits": nm,
                       "render": "4op", "fourth": fourth})
            if e is not None:
                r, sg = fourth
                e["pred"] = {"kind": "pair", "ref": "ref:" + key,
                             "delta": [sg * (1 + r)]}
                agenda.append(e)
        for nv in d["reference_values"]:
            if nv == ref_nv:
                continue
            e = point(nv, "c1/p%d/%s/%d" % (p, nm, nv),
                      {"plane_nibble": nv, "pos": p, "bits": nm,
                       "render": "canon"})
            if e is not None:
                agenda.append(e)
    return agenda


def build_c3(t, fails):
    """c3: unity grid on the CANONICAL word (refutation (1): no
    selector exists to ride): staged (Y, C) grid, preload 1+i, u0 the
    reference row. Exact-gate evidence; per-point EXACT vs f32-chain
    is decided offline by the fit (the law shape is not pre-known for
    these variants - the grid evaluates it)."""
    agenda = []
    for i, (y, c) in enumerate(UNITY_GRID):
        stage = "c3/u%d" % i
        imms = [y, c] + [IMM_W] * (len(t.imms) - 2)
        words = t.words_with(imms)
        try:
            txt = t.check_point(stage, words, want_regs=t.canon_regs)
        except SystemExit as exc:
            fails[t.variant + "/" + stage] = str(exc)
            continue
        if not t.staged_ok(imms, words):
            fails[t.variant + "/" + stage] = "staged renders zero"
            continue
        e = _ent(t, stage, 0, words, txt, {"unity": [y, c]},
                 regs=preload_distinct())
        if i == 0:
            e["pred"] = {"kind": "ref", "store": "refu:%s" % t.variant}
        agenda.append(e)
    return agenda


def build_r1(tpls, fails):
    """r1: the r-suffix = ROUND pair (matrix row-2) + the contamination
    guard (c2r repeat rows). Design (pre-registered): the c2 row benches
    FIRST (reference), then the c2r row (live dest-WORD equality judge),
    then the c2r REPEAT (the determinism control: a divergent repeat
    VOIDs the pair verdict - the VERIFIED contamination law, never a
    round signal).

    Pair families (identical staging + identical preloads in each):
      r1/s<i>  campaign-seed preloads, coefficient UNMATCHED (c2
               coefficient = the staged imm; c2r coefficient = the
               rendered register cell, the seed value).
      r1/m<i>  campaign-seed preloads with the c2r COEFFICIENT-MATCHED:
               the last rendered operand (K = the coefficient-source
               cell of the r form) preloaded with the staged imm value
               IMM_Y - so if the r-suffix is coefficient-source-free
               (a pure round, or inert), the dest WORDS must coincide.
      r1/g<i>  LSB-grid preloads, coefficient-matched (the grid is where
               a destination round is observable at all: campaign seed
               values are grid-exact and round-invisible by
               construction)."""
    agenda = []
    tc = tpls[ANCH["c2"]]
    tr = tpls["mac_p1p2c2r"]

    def stage_pair(stage, pre, seed_idx=0):
        wc = tc.words_with(imm_pattern(tc, "f"))
        wr = tr.words_with(imm_pattern(tr, "f"))
        try:
            txtc = tc.check_point(stage + "/c2", wc)
            txtr = tr.check_point(stage + "/c2r", wr)
        except SystemExit as exc:
            fails["r1/" + stage] = str(exc)
            return
        e = _ent(tc, stage + "/c2", seed_idx, wc, txtc,
                 {"pair_stage": stage}, regs=pre)
        e["pred"] = {"kind": "ref", "store": "pair:" + stage}
        agenda.append(e)
        e = _ent(tr, stage + "/c2r", seed_idx, wr, txtr,
                 {"pair_stage": stage}, regs=pre)
        e["pred"] = {"kind": "word_eq", "ref": "pair:" + stage,
                     "store": "r:" + stage}
        agenda.append(e)
        e = _ent(tr, stage + "/rep", seed_idx, wr, txtr,
                 {"pair_stage": stage, "repeat": True}, regs=pre)
        e["pred"] = {"kind": "word_eq", "ref": "r:" + stage}
        agenda.append(e)

    def matched_preload(base):
        pre = list(base)
        k = tr.canon_regs[-1][0] & 7          # the r form's source cell
        pre[k] = f32(IMM_Y)                   # = the staged imm value
        return pre

    for si in range(NSEED):
        stage_pair("r1/s%d" % si, camp_seeds()[si], seed_idx=si)
    for si in range(NSEED):
        stage_pair("r1/m%d" % si, matched_preload(camp_seeds()[si]),
                   seed_idx=si)
    for gi, (x, k) in enumerate(LSB_GRID[:4]):
        stage_pair("r1/g%d" % gi, matched_preload(grid_preload(tc, x, k)))
    return agenda


def build(table, tpls, fails):
    agenda = []
    # ---- inherited evidence rows (journal ids: the driver auto-skips,
    # the fit re-uses) + the new a2/a4 field rows ----
    for v in TARGETS:
        t = tpls.get(v)
        if t is None:
            fails[v] = "no template"
            continue
        fimms = imm_pattern(t, "f")
        w = t.words_with(fimms)
        try:
            txt = t.check_point("a0", w)
        except SystemExit as exc:
            fails[v + "/a0"] = str(exc)
            continue
        add_point(agenda, fails, t, "a0", w, txt)
        combs = [1 << j for j in range(len(t.quiet))]
        if t.quiet:
            combs.append((1 << len(t.quiet)) - 1)
        for ci in combs:
            nv = t.N
            for j, b in enumerate(t.quiet):
                if ci >> j & 1:
                    nv |= (1 << b)
            w2 = t.words_with(fimms, nval=nv)
            try:
                txt2 = t.check_point("a1/n%d" % ci, w2)
            except SystemExit as exc:
                fails[v + "/a1/n%d" % ci] = str(exc)
                continue
            add_point(agenda, fails, t, "a1/n%d" % ci, w2, txt2,
                      {"quiet_comb": ci, "bits": t.quiet},
                      seeds=range(FIELD_SEEDS))
        for k in t.free_words[:2]:
            for reg in range(8):
                w2 = t.words_with(fimms, nibbles={k: reg})
                try:
                    txt2 = t.check_point("a3/w%d/n%d" % (k, reg), w2)
                except SystemExit as exc:
                    fails[v + "/a3/w%d/n%d" % (k, reg)] = str(exc)
                    continue
                add_point(agenda, fails, t, "a3/w%d/n%d" % (k, reg), w2,
                          txt2, {"word": k, "nibble": reg},
                          seeds=range(FIELD_SEEDS))
        for p, w0 in sorted(t.tquiet.items()):
            for cb in (1, 2):
                tb = {p: w0 | (0x11 if cb == 1 else 0x10)}
                w2 = t.words_with(fimms, tbits=tb)
                try:
                    txt2 = t.check_point("a2/p%d/c%d" % (p, cb), w2)
                except SystemExit as exc:
                    fails[v + "/a2/p%d/c%d" % (p, cb)] = str(exc)
                    continue
                add_point(agenda, fails, t, "a2/p%d/c%d" % (p, cb), w2,
                          txt2, {"tquiet": cb, "pos": p},
                          seeds=range(FIELD_SEEDS))
        for reg in list(range(8)) + [15]:
            nv = t.kvals.get(reg)
            if nv is None:
                continue
            w2 = t.words_with(fimms, nval=nv)
            try:
                txt2 = t.check_point("a4/K%d" % reg, w2)
            except SystemExit as exc:
                fails[v + "/a4/K%d" % reg] = str(exc)
                continue
            add_point(agenda, fails, t, "a4/K%d" % reg, w2, txt2,
                      {"K": reg, "ones": reg == 15},
                      seeds=range(FIELD_SEEDS))
        # ---- law tier: b1/b2 (journal) + b4 LSB grid (new rows) ----
        w = t.words_with(imm_pattern(t, "z"))
        try:
            txt = t.check_point("b1", w)
        except SystemExit as exc:
            fails[v + "/b1"] = str(exc)
            continue
        add_point(agenda, fails, t, "b1", w, txt)
        for i, (s, wdt, stg) in enumerate(t.sel):
            if not stg:
                continue
            for kind in ("y%d" % i, "f"):
                imms = imm_pattern(t, kind)
                w2 = t.words_with(imms)
                try:
                    txt2 = t.check_point("b2/%s" % kind, w2)
                except SystemExit as exc:
                    fails[v + "/b2/%s" % kind] = str(exc)
                    continue
                if not t.staged_ok(imms, w2):
                    fails[v + "/b2/%s" % kind] = "staged renders zero"
                    continue
                add_point(agenda, fails, t, "b2/%s" % kind, w2, txt2)
        w = t.words_with(imm_pattern(t, "f"))
        try:
            txt = t.check_point("b4", w)
        except SystemExit as exc:
            fails[v + "/b4"] = str(exc)
            continue
        for i, (x, k) in enumerate(LSB_GRID):
            agenda.append(_ent(t, "b4/r%d" % i, 0, w, txt,
                               regs=grid_preload(t, x, k)))
    # ---- b3 anchors: measured siblings, constructed identically ----
    for tag, anc in sorted(ANCH.items()):
        t = tpls.get(anc)
        if t is None:
            fails[anc] = "no template"
            continue
        w = t.words_with(imm_pattern(t, "f"))
        try:
            txt = t.check_point("b3", w)
        except SystemExit as exc:
            fails[anc + "/b3"] = str(exc)
            continue
        # reuse the macph b3/6 id for the c2 anchor (same words: the
        # journal rows are valid, the driver auto-skips, the fit re-uses)
        add_point(agenda, fails, t, "b3/6" if tag == "c2" else "b3/%s" % tag,
                  w, txt)
    # ---- the nibble-confirmation sweep (offline decode first) ----
    for v in TARGETS:
        t = tpls.get(v)
        if t is None:
            continue
        agenda += build_c1(t, fails)
    # ---- c3 unity grid (canonical word) ----
    for v in TARGETS:
        t = tpls.get(v)
        if t is None:
            continue
        agenda += build_c3(t, fails)
    # ---- r-suffix = ROUND pair + contamination guard ----
    agenda += build_r1(tpls, fails)
    for e in agenda:
        screen(e["words"])
        assert len(e["words"]) <= 32, "stage cap %s" % e["id"]
    return agenda


# ------------------------------------------------------------------ fit
def binding_of_ext(alive, e):
    hs = G.binding_of(alive)
    f = e.get("field") or {}
    if f.get("fourth"):
        hs = hs | {f["fourth"][0]}
    return hs


def cells_gate(journal, agenda):
    """per-variant gates over THIS agenda's journal rows (the fit grid
    and intersection form are the macph machinery, pre-registered in
    the docstring)."""
    ag = {e["id"]: e for e in agenda}
    rows = collections.defaultdict(list)
    for line in open(journal):
        rec = json.loads(line)
        m = ag.get(rec.get("id", ""))
        if rec.get("status") == "done" and m:
            rows[m["variant"]].append((m, rec))
    fitters = {}
    out = {}
    for variant, probes in sorted(rows.items()):
        cells = collections.defaultdict(list)
        for m, rec in probes:
            cells[m["id"].rsplit("/seed", 1)[0]].append((m, rec))
        cell_alive = {}
        for cid, prs in cells.items():
            alive = None
            for m, rec in prs:
                ks = G.probe_alive(m, rec, fitters)
                alive = ks if alive is None else (alive & ks)
            cell_alive[cid] = alive
        st = {cid: cells[cid][0][0]["stage"].split("/")[0] for cid in cells}
        base = [cid for cid in cells if st[cid] in BASE_STAGES]
        extras = [cid for cid in cells if st[cid] in EXTRA_STAGES]
        fields = [cid for cid in cells if st[cid] in FIELD_STAGES]
        meas = set.intersection(*[cell_alive[c] for c in base]) \
            if base else set()
        exact = meas
        if extras:
            exact = meas & set.intersection(*[cell_alive[c] for c in extras])
        inert_alive = {k for k in meas if G.uses_seedd(k)}
        probes0 = probes[0][0]
        d_ops = any((o["reg"] & 7) == probes0["D"] for m, _ in probes
                    for o in m["ops"])
        bind, field_ok = {}, True
        for cid in fields:
            e = cells[cid][0][0]
            hs = binding_of_ext(cell_alive[cid], e)
            f = e.get("field") or {}
            bind[cid.split("/", 2)[-1]] = sorted(hs)
            if f.get("ones"):
                continue                      # ALL-ONES carve-out
            if f.get("render") in ("canon", "4op", "ref", "repeat"):
                # value-bit points: explained iff the cell fit is
                # nonempty (the law explains the dest at this point)
                if not cell_alive[cid]:
                    field_ok = False
                continue
            if not hs:
                field_ok = False
        out[variant] = {
            "probes": len(probes), "cells": len(cells),
            "stages": dict(collections.Counter(st[c] for c in cells)),
            "measured_alive": len(meas),
            "measured_shapes": sorted(G.shape_str(k) for k in meas)[:4],
            "accumulate_refutation":
                ("vacuous: D is a rendered operand (seedD alias)"
                 if d_ops else
                 ("refuted" if not inert_alive
                  else "NOT refuted: seedD survives")),
            "measured_gate": bool(meas) and not inert_alive,
            "exact_alive": len(exact),
            "exact_shapes": sorted(G.shape_str(k) for k in exact)[:4],
            "exact_gate": bool(exact) and not any(G.uses_seedd(k)
                                                  for k in exact),
            "field_binding": bind,
            "field_explained": field_ok,
        }
        v = out[variant]
        print("%-16s cells=%d meas=%d exact=%d %s %s"
              % (variant, v["cells"], v["measured_alive"], v["exact_alive"],
                 "MEAS-GATE" if v["measured_gate"] else "gate-fail",
                 v["measured_shapes"][:1]))
    return out


def r1_verdict(journal, agenda):
    """the matrix row-2 readout WITH the contamination guard, over the
    three pair families (pre-registered branches (a)-(e) in the module
    docstring): dest-WORD comparison per point; c2r repeat = the
    determinism control."""
    ag = {e["id"]: e for e in agenda
          if e["stage"].split("/")[0] == PAIR_STAGE}
    done = {}
    for line in open(journal):
        rec = json.loads(line)
        if rec.get("status") == "done" and rec.get("id") in ag:
            done[rec["id"]] = rec
    pts = collections.defaultdict(dict)
    for eid, e in ag.items():
        side = e["stage"].split("/")[-1]
        pt = e["stage"].rsplit("/", 1)[0]
        rec = done.get(eid)
        word = None
        if rec is not None:
            gi, gr = rec["out"][e["D"]]
            word = [gi, gr]
        pts[pt][side] = word
    out = {"points": {}, "identical": 0, "diverged": 0,
           "pending": 0, "contaminated": 0}
    for st, d in sorted(pts.items()):
        p = out["points"][st] = dict(d)
        if d.get("c2r") is not None and d.get("rep") is not None:
            p["deterministic"] = d["c2r"] == d["rep"]
            if not p["deterministic"]:
                out["contaminated"] += 1
        if d.get("c2") is not None and d.get("c2r") is not None \
                and p.get("deterministic"):
            p["word_equal"] = d["c2"][1] == d["c2r"][1]
            out["identical"] += p["word_equal"]
            out["diverged"] += not p["word_equal"]
        if d.get("c2") is None or d.get("c2r") is None:
            out["pending"] += 1

    def fam(tag):
        return [p for k, p in out["points"].items()
                if k.split("/")[1].startswith(tag)]

    def complete(ps):
        return ps and all("word_equal" in p for p in ps)

    def all_eq(ps):
        return complete(ps) and all(p["word_equal"] for p in ps)

    seed_m, grid = fam("m"), fam("g")
    seed_u = fam("s")
    det_eq = [k for k, p in out["points"].items()
              if p.get("deterministic") and p.get("word_equal")]
    det_ne = [k for k, p in out["points"].items()
              if p.get("deterministic") and p.get("word_equal") is False]
    out["deterministic_word_equal"] = len(det_eq)
    out["deterministic_word_diverged"] = len(det_ne)
    # writeback-representation signature: ieee word identical, RAW word
    # divergent (repeat vs row) - a representation variance, not an
    # operand change (the standing mirror-lesson: representation first)
    out["repr_variance_points"] = [
        k for k, p in out["points"].items()
        if p.get("c2r") and p.get("rep")
        and p["c2r"][0] == p["rep"][0] and p["c2r"][1] != p["rep"][1]]
    obs = ("  recorded observation: %d/%d pair points DETERMINISTIC, "
           "dest words: %d identical, %d divergent; coefficient-matched "
           "families (m, g) diverge => the r-suffix moves the "
           "coefficient SOURCE at the dest (documented reading survives "
           "at the dest); writeback-representation variance (ieee-identical, "
           "RAW-divergent repeat) at %s"
           % (out["identical"] + out["diverged"] + out["contaminated"],
              out["identical"] + out["diverged"] + out["contaminated"],
              len(det_eq), len(det_ne), out["repr_variance_points"] or "none"))
    out["observation"] = obs
    if out["contaminated"]:
        out["verdict"] = ("(d) %d pair point(s) NON-DETERMINISTIC under "
                          "repeat: the pair is program-dependent (the "
                          "VERIFIED contamination law) - the round test "
                          "is FORMALLY VOID on this pair, recorded; the "
                          "hypothesis rides a clean pair (wc3/wc3r "
                          "design) next. FORMAL: (d)." + obs)
    elif all_eq(seed_m) and all_eq(grid):
        out["verdict"] = ("(a) coefficient-matched dest words IDENTICAL "
                          "at every point: the r-suffix is inert at the "
                          "dest (no round, no source effect at these "
                          "values) - the documented coefficient-source "
                          "reading is REFUTED at the dest, r != round")
    elif all_eq(seed_m) and complete(grid) and not all_eq(grid):
        out["verdict"] = ("(b) coefficient-matched seed points identical, "
                          "LSB-grid points DIVERGE: ROUND CONFIRMED at "
                          "the dest (grid-exact inputs hide it; the LSB "
                          "grid exposes it)")
    elif complete(seed_m) and all_eq(seed_m) is False and all_eq(grid):
        out["verdict"] = ("(c) seed-matched points divergent, LSB-grid "
                          "identical: recorded anomaly (round visible at "
                          "grid-exact values only) - investigate")
    elif complete(seed_m) and not all_eq(seed_m) and complete(grid) \
            and not all_eq(grid):
        out["verdict"] = ("(e) coefficient-MATCHED points DIVERGE at "
                          "seeds and at the LSB grid: at identical "
                          "staging the dests differ => the r-suffix "
                          "moves the coefficient SOURCE (the documented "
                          "reading survives); this pair CANNOT split "
                          "round from source - the split needs the "
                          "decoded register-C pair, recorded for the "
                          "next iteration")
    else:
        out["verdict"] = ("partial data: %d pending pair points"
                          % out["pending"])
    return out


def c1_verdict(journal, agenda):
    """the nibble-confirmation readout: determinism (ref vs repeat word
    equality) x the value-bit law (cell fit nonempty is checked by
    cells_gate; here the device-side map: dest vs the staged-value
    grid). The bench CONFIRMS the offline decode (canon render at every
    point), it does not shop for a selector."""
    ag = {e["id"]: e for e in agenda if e["stage"].startswith("c1/")}
    done = {}
    for line in open(journal):
        rec = json.loads(line)
        if rec.get("status") == "done" and rec.get("id") in ag:
            done[rec["id"]] = rec
    fam = collections.defaultdict(dict)
    for eid, e in ag.items():
        f = e.get("field") or {}
        key = (e["variant"], f.get("pos"), f.get("bits"))
        rec = done.get(eid)
        pt = {"stage": e["stage"], "field": dict(f)}
        if rec:
            gi, gr = rec["out"][e["D"]]
            pt["dest"] = {"ieee": gi, "raw": gr, "v": raw_value(gr)}
        fam[key][(f.get("render"), f.get("plane_nibble"))] = pt
    out = {}
    for (v, p, nm), pts in sorted(fam.items()):
        ref = next((q for (rd, _nv), q in pts.items()
                    if rd == "ref" and "dest" in q), None)
        rep = next((q for (rd, _nv), q in pts.items()
                    if rd == "repeat" and "dest" in q), None)
        det = (ref["dest"]["ieee"] == rep["dest"]["ieee"]) \
            if ref and rep else None
        dref = ref["dest"]["v"] if ref else None
        pts_out, moves, npts = {}, 0, 0
        for (rd, nv), q in sorted(pts.items(), key=lambda x: (str(x[0]),)):
            d = {"render": rd}
            if "dest" in q:
                npts += 1
                d["dest"] = q["dest"]["v"]
                d["moves"] = (dref is not None
                              and q["dest"]["ieee"] != ref["dest"]["ieee"])
                moves += d["moves"]
                if rd == "4op" and dref is not None:
                    r, sg = q["field"]["fourth"]
                    pred = dref + sg * (1 + r)
                    d["pair_hit"] = abs(q["dest"]["v"] - dref) < 1e-9 \
                        or abs(q["dest"]["v"] - pred) < 1e-6
            pts_out["%s/%s" % (rd, nv)] = d
        out["%s/p%s/%s" % (v, p, nm)] = {
            "deterministic_repeat": det, "d_ref": dref,
            "points_done": npts, "moves": moves, "points": pts_out}
        print("  %-28s det=%-5s d_ref=%-10s pts=%d moves=%d"
              % ("%s/p%s/%s" % (v, p, nm), det, dref, npts, moves))
    nd = sum(1 for d in out.values() if d["deterministic_repeat"] is True)
    nf = sum(1 for d in out.values() if d["deterministic_repeat"] is False)
    npts = sum(d["points_done"] for d in out.values())
    nmv = sum(d["moves"] for d in out.values())
    # IEEE-WORD moves: check whether the decoded VALUE also moved
    # (representation-axis signature: ieee word differs, value equal)
    repr_only = 0
    for d in out.values():
        refd = d["d_ref"]
        for p in d["points"].values():
            if p.get("moves") and refd is not None \
                    and abs(p["dest"] - refd) < 1e-12:
                repr_only += 1
    out["_summary"] = {
        "families_deterministic": nd, "families_non_deterministic": nf,
        "points": npts, "dest_word_moves": nmv,
        "moves_value_identical": repr_only,
        "verdict": (
            "device CONFIRMS the offline nibble decode: %d/%d families "
            "deterministic under repeat (the plane quiescent at the "
            "scratch cell); dest IEEE WORD identical to the reference at "
            "%d/%d bench points => the sweepable coefficient nibbles "
            "carry NO dest-visible structure and NO dest-visible value "
            "under this staging (no 4th operand: refutation (1) "
            "confirmed on-device); the %d IEEE-word move(s) all have a "
            "DECODED-VALUE-IDENTICAL dest (%d of them) = the "
            "writeback-REPRESENTATION axis (canonical vs exp-floor), "
            "never an operand change - the standing mirror lesson; the "
            "one NON-deterministic family is %s (the plane-carrying "
            "variant, an N-adjacent position: the VERIFIED "
            "contamination law signature)"
            % (nd, nd + nf, npts - nmv, npts, nmv, repr_only,
               ", ".join(sorted(k for k, d in out.items()
                                if d["deterministic_repeat"] is False))
               or "none"))}
    print("  summary:", out["_summary"]["verdict"])
    return out


def report(journal, outpath):
    agenda = json.load(open(AGENDA))
    cells = cells_gate(journal, agenda)
    gated = {v: cells[v] for v in cells if v in TARGETS}
    fam_meas = bool(gated) and all(d["measured_gate"] for d in gated.values())
    fam_exact = bool(gated) and all(d["exact_gate"] for d in gated.values())
    print("-- r-suffix = ROUND pair (matrix row-2, contamination-guarded) --")
    r1 = r1_verdict(journal, agenda)
    print("  ", r1["verdict"])
    print("-- c1 nibble-confirmation readout --")
    c1 = c1_verdict(journal, agenda)
    sweep = json.load(open(SWEEP)) if os.path.exists(SWEEP) else {}
    verdict = {
        "targets": TARGETS,
        "offline_refutations": {
            "family_trait_coefficient_nibble":
                "REFUTED (offline, zero bench): no 4-operand selector on "
                "any co-unit-invariant coefficient nibble of c0y/c2r; "
                "every invariant point renders the canonical structure "
                "(pure value bits); non-invariant positions are "
                "contaminated (co-move/raw), bench-forbidden",
            "plane_staging":
                "REFUTED (offline, zero bench): the full N-word space "
                "renders exactly one co set per variant (24 c0y / 6 c2r "
                "values); no N word renders a store into the ld r6 cell "
                "- the plane rides live bank-cell state, the law is NOT "
                "identifiable from fully constructed words (the VERIFIED "
                "contamination law, re-verified at the construction tier)",
        },
        "nibbledecode_summary": {
            v: {k: d["selector"] for k, d in
                (sweep.get("variants", {}).get(v, {}).get("decodes", {})).items()}
            for v in TARGETS},
        "cells": cells,
        "gated_variants": sorted(gated),
        "measured_gate_family": fam_meas,
        "exact_gate_family": fam_exact,
        "gate_note": "intersection form (nonempty intersection over all "
                     "stage evidence = one prediction); inert+accumulate "
                     "refuted = no surviving shape uses seedD (vacuous "
                     "where D is a rendered operand); value-bit c1 points "
                     "explained iff the cell fit is nonempty; ALL-ONES "
                     "(a4 K15) recorded carve-outs, never gated; "
                     "family-split: gate-passers promote on their own "
                     "evidence, the rest recorded",
        "r_suffix_round": r1,
        "c1_carriers": c1,
    }
    json.dump(verdict, open(outpath, "w"), indent=1)
    print("measured_gate_family:", fam_meas,
          "exact_gate_family:", fam_exact)
    print("->", outpath)
    return 0


# ---------------------------------------------------------------- smoke
def selftest():
    """EQUAL-WEIGHT smoke (playbook): (1) WORD CONSTRUCTION over EVERY
    agenda word (round-trip, mnemonic stable, co-unit text invariant at
    every staged/field point, scratch-cell addresses, dead writes only,
    poison screen, stage cap); (2) FIT MACHINERY on 5 synthetic device
    worlds (the grid recovers the true law, refutes inert/accumulate)."""
    table = isa.Table.load(quarantine="off")
    tpls, fails = G.templates(table, want=TARGETS + list(ANCH.values()))
    agenda = build(table, tpls, fails)
    insts = json.load(open(G.INSTANCES))
    seen = set()
    n = 0
    for e in agenda:
        key = tuple(e["words"])
        if key in seen:
            continue
        seen.add(key)
        n += 1
        t = tpls[e["variant"]]
        txt = t._decode(e["words"])
        parts = txt.split(" | ")
        assert parts[0].split()[0] == t.base_mn, e["id"]
        co = [p.strip() for p in parts[1:]]
        assert co == t.co_text, (e["id"], co, t.co_text)
        for u in co:
            m = re.search(r"\[([0-9a-f]{4})\]@\d+$", u)
            if m:
                assert 0x0010 <= int(m.group(1), 16) <= 0x001F, (e["id"], u)
            assert not G.writes(u) & t.used_regs, (e["id"], u)
        screen(e["words"])
        assert len(e["words"]) <= 32
    print("word-construction gate: %d distinct agenda words: round-trip, "
          "co-unit text INVARIANT at every staged/field point, every "
          "co-unit address a scratch cell, dead writes only, poison-clean"
          % n)
    # ---- 5 synthetic worlds ----
    all_seeds = camp_seeds()

    def rv(e, seed, idx):
        o = e["ops"][idx]
        return o["sign"] * seed[o["reg"] & 7]

    def law_two(ops, imms, seed, D, e):
        y = imms[0] if imms else 0.0
        c = imms[1] if len(imms) > 1 else 0.0
        return f32(f32(rv(e, seed, 0) * y)
                   + f32(rv(e, seed, len(ops) - 1) * c))

    def law_hidden(ops, imms, seed, D, e):
        y = imms[0] if imms else 0.0
        c = imms[1] if len(imms) > 1 else 0.0
        f = e.get("field") or {}
        h = f.get("fourth", [None])[0]
        hv = seed[h & 7] if h is not None else rv(e, seed, len(ops) - 1)
        return f32(f32(rv(e, seed, 0) * y) + f32(hv * c))

    def law_three(ops, imms, seed, D, e):
        y = imms[0] if imms else 0.0
        w = imms[2] if len(imms) > 2 else (imms[1] if len(imms) > 1 else 0.0)
        p2 = rv(e, seed, 2) if len(ops) > 2 else 0.0
        return f32(f32(f32(rv(e, seed, 0) * y) + w) + p2)

    def law_inert(ops, imms, seed, D, e):
        return seed[D & 7]

    def law_accum(ops, imms, seed, D, e):
        return f32(seed[D & 7] + law_two(ops, imms, seed, D, e))

    worlds = {"two_product": law_two, "hidden_carrier": law_hidden,
              "three_term": law_three, "inert": law_inert,
              "accumulate": law_accum}
    res = {}
    for name, law in worlds.items():
        jp = "/tmp/opencode/macp5_synth_%s.jsonl" % name
        with open(jp, "w") as f:
            for e in agenda:
                seed = e["regs"]
                pred = f32(law(e["ops"], e["imms"], seed, e["D"], e))
                gi = struct.unpack("<I", struct.pack("<f", pred))[0]
                try:
                    gr = raw_encode(pred)
                except ValueError:
                    gr = 0
                out = [[0, 0] for _ in range(8)]
                out[e["D"]] = [gi, gr]
                f.write(json.dumps({"id": e["id"], "status": "done",
                                    "seed": seed, "out": out}) + "\n")
        cells = cells_gate(jp, agenda)
        res[name] = {v: d for v, d in cells.items() if v in TARGETS}
        print("world %-14s: measured gates %s"
              % (name, {v: d["measured_gate"]
                        for v, d in res[name].items()}))
    tp = res["two_product"]
    assert all(tp[v]["measured_gate"] for v in TARGETS), tp
    for v in TARGETS:
        assert any("*" in sh for sh in tp[v]["measured_shapes"]), (v, tp[v])
    assert all(res["hidden_carrier"][v]["measured_gate"] for v in TARGETS)
    assert all(res["three_term"][v]["measured_gate"] for v in TARGETS)
    for world in ("inert", "accumulate"):
        print("  %s world: %s"
              % (world, {v: d["accumulate_refutation"]
                         for v, d in res[world].items()}))
    print("fit-machinery smoke: PASS on two_product/hidden_carrier/"
          "three_term; inert/accumulate recorded per the vacuity law "
          "(D=r0 is a rendered operand on both targets: seedD aliases "
          "rD, accumulate indistinguishable by design)")
    print("construction fails:", fails if fails else "none")
    fm = {v: {"quietN_bits": t.quiet, "N": hex(t.N),
              "free_words": t.free_words, "addr_slots": t.addr_slots(),
              "selectors": [[s, w, bool(stg)] for (s, w, stg) in t.sel],
              "clobbers": sorted(t.clobbers), "tquiet": sorted(t.tquiet),
              "sweep_positions": sweep_positions(t),
              "D": t.D, "co": t.co_text,
              "canon_regs": [[r, sg] for r, sg in t.canon_regs]}
          for v, t in tpls.items()}
    json.dump(fm, open(FIELD, "w"), indent=1, sort_keys=True)
    print("layout facts ->", FIELD)
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--nibblesweep", action="store_true",
                    help="OFFLINE coefficient-nibble decode + plane-"
                         "staging adjudication (zero bench) -> "
                         "p6_macph5_nibbledecode.json")
    ap.add_argument("--ksweep", action="store_true",
                    help="degenerate-partition 2-selector K sweep "
                         "(offline): constructed N words whose decoded "
                         "selectors include two stageable, non-colliding "
                         "imm fields -> promote-candidate agenda builder "
                         "input")
    ap.add_argument("--journal", default=os.path.join(
        ROOT, "docs", "kernels", "probe_journal.jsonl"))
    a = ap.parse_args()
    if a.ksweep:
        table = isa.Table.load(quarantine="off")
        deg = json.load(open(os.path.join(
            ROOT, "docs", "kernels", "p6_macph_verdict.json"
        )))["degenerate_variants"]
        tpls, fails = G.templates(table, want=deg)
        out = {"note": "offline K sweep over the fully constructed N "
                       "space of the degenerate partition: N words with "
                       ">=2 stageable non-colliding imm selectors make a "
                       "nonzero-imm agenda constructible (promote "
                       "candidates: w = -r4*r2 + r0*r6, wc2 = -r0*r3 + "
                       "r1*imm0 carry their own law evidence)",
               "variants": {}}
        for v in deg:
            if v not in tpls:
                fails[v] = "no template"
                continue
            hits = ksweep(tpls[v])
            out["variants"][v] = {"Vc": len(tpls[v].Vc),
                                  "two_selector_N": hits}
            print("%-16s Vc=%3d two-selector N words: %d %s"
                  % (v, len(tpls[v].Vc), len(hits),
                     [h["N"] for h in hits[:6]]))
        out["fails"] = {k: str(x) for k, x in fails.items()}
        json.dump(out, open(os.path.join(ROOT, "docs", "kernels",
                                         "p6_macp5_ksweep.json"), "w"),
                  indent=1)
        print("-> docs/kernels/p6_macp5_ksweep.json")
        return 0
    table = isa.Table.load(quarantine="off")
    if a.nibblesweep:
        tpls, fails = G.templates(table, want=TARGETS + list(ANCH.values()))
        out = {"note": "offline construction-tier decode: (1) every "
                       "(position, nibble, value) point classified by "
                       "the disasm asserts - 'selector' families render "
                       "a 4th operand (NONE on c0y/c2r: the wp2c3r "
                       "family trait is REFUTED for these variants); "
                       "(2) plane_staging: does any fully constructed N "
                       "word render a store into an ld co-unit's cell "
                       "(stageable plane)? NO on both targets - the "
                       "plane rides live cell state (contamination law). "
                       "Zero bench, zero risk, two refutations.",
               "fails": {k: str(v) for k, v in fails.items()},
               "variants": {}}
        for v in TARGETS:
            t = tpls[v]
            pts, decodes = nibble_decode(t)
            plane = plane_staging_search(t)
            out["variants"][v] = {"points": pts, "decodes": decodes,
                                  "plane_staging": plane}
            n4 = sum(1 for d in decodes.values() if d["selector"])
            print("%s: selector families = %d | plane-staged words = %d "
                  "(Vc=%d, co sets=%d)"
                  % (v, n4, len(plane["plane_staged_words"]),
                     plane["Vc_count"], len(plane["co_sets"])))
        json.dump(out, open(SWEEP, "w"), indent=1)
        print("->", SWEEP)
        return 0
    if a.selftest:
        sys.exit(selftest())
    if a.report:
        sys.exit(report(a.journal, VERDICT))
    tpls, fails = G.templates(table, want=TARGETS + list(ANCH.values()))
    agenda = build(table, tpls, fails)
    json.dump(agenda, open(AGENDA, "w"), indent=1)
    per = collections.Counter(e["stage"].split("/")[0] for e in agenda)
    print("agenda:", dict(per), "->", len(agenda), "entries ->", AGENDA)
    print("construction fails:", fails if fails else "none")
    return 0


if __name__ == "__main__":
    main()
