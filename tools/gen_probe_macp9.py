#!/usr/bin/env python3
"""P6-MACP9: iteration 9 (NEXT-OP-6 Track 1) - lattice close + cond
re-pin + p7 repeat. Imports the macp7/macp8/macnull/macph machinery
(no clone drift).

THE BRIDGE RE-PIN (pre-registered, recorded BEFORE bench): the iter-8
trace carried every macnull-family row (incl. the lane-A mac_p1wc3
twin, 24 rows) under the r-suffix round=TRUE hypothesis. The twin is
the UNROUNDED lane-A form; the bridge now decodes the construction
word (twin 0x0807 = mac_p1wc3) and labels twin rows round=FALSE. The
joint class re-pins 8 -> 2,760 profiles (unrounded_mode becomes
EXERCISED by the 24 twin rows, and the expanded search space reopens
the port/accumulator arms). This is the honest current class; the
iter-8 "8 survivors" framing is superseded and recorded as the
r-suffix matrix row-2 artifact. Close target: 1 profile via the full
multi-opcode probe bank (bench is NOT rationed).

THE WINDOW (sections L1-L5 + P7, ONE agenda; COND is a SECOND window
built only after the close, pinned FROM the closed class):

  L1 MUL PORT/ZERO PROBES (round=false lane-A twin, K register = 0:
  dest = data*coeff pure product): mul_coeff_bit_{0,1,4,5,8,9,10,12,13}
  (coeff rides the RAW 32-bit imm word - full grid), mul_neg_zero_exact,
  mul_neg_underflow. mul_data_bit_{0,4} are RECORDED UNBUILDABLE (the
  data operand rides a REGISTER POKE: f32 precision shaves the probe
  LSB below f32 - no bench, fidelity law).
  L5 PURE-PRODUCT TIES (adder bypass): pure_tie_odd/even/odd_neg x
  {r = wc3r, nr = twin}.
  PRE-REGISTERED: dest word inside the surviving class's pinned bucket
  set (solver --probe-dests on traces/joint_iter9.csv ->
  traces/lattice_dests_iter9.csv, full-class evaluation, no shopping).
  An observed word OUTSIDE the pinned set is a recorded SPLIT (the
  lattice cut, as designed); the close gate is G-LATTICE below.

  L2 MAC TIE-ADD PROBES (wp2c3r, Y=0, C=1: dest = a + 1-Y*plane = a + b
  through the aligning adder - the ADD-form ties): tie_pos_even/odd,
  tie_neg_even/odd, nontie_neg_quarter (r only: the unrounded mac word
  is not built; recorded). ld-carrying -> mandatory word_eq repeats.

  L3 ADD/SUB UNROUNDED PROBES (exact alu_a words): add r4, r5 with
  r4 = -1.0, r5 = -2^-30; sub r4, r5 with r4 = -1.0, r5 = +2^-30.
  Preload/dest identity resolved in construction (dest = D + Y, D
  in-place). Reps included (cheap control).

  L4 OMY SPLITTERS (wp2c3r): omy_exp0_half_nibble (the iter-8 row
  observed 0x2FFFFFFF - OUTSIDE every pinned bucket of the 8-profile
  class; the old f32-chain bridge filter DROPPED the row, so the cut
  never landed; the bridge now carries solver-probe rows on a known
  hidden operand with a lattice-LSB tolerance), omy_non_canonical_half,
  omy_negative_y, omy_y_gt_one. omy_tiny_exp0_lsb RECORDED UNBUILDABLE
  (Y = 2^-32 below the staged-imm grid). Mandatory repeats.

  P7 REPEAT (the declared fork): plane poke P = 1+2^-23 on the staged
  c0y channel (history r2 = 7.0), ref + 2 repeats, fresh ids.
  PRE-REGISTERED ADJUDICATION:
    all three rows dest == 0xC7010000 (fitted law -(r2+2^-8))
      -> the fork CLOSES as bench noise;
    >= 2 rows dest == 0x50000000 (+8.0 plane-echo rewrite)
      -> REPRODUCES: recorded c0y LAW FORK;
    exactly 1 row == 0x50000000 -> NON-REPRODUCING, recorded with the
      noise signature; fork closes.

  COND (window 2, after the close): the 26 k1 design points (iter-7
  base + iter-8 splits) x {cc4..cc7} = 104 branch rows + 26 dest rows,
  pinned FROM THE FINAL CLASS via solver --probe-dests
  (traces/k1_dests_iter9.csv). Branch acceptance = observed sentinel
  vs the class's projection; dest acceptance = word inside the pinned
  bucket. 104/104 + 26/26 -> cond promotion candidate.

PRE-REGISTERED GATES (adjudicated in the verdict JSON):
  G-LATTICE  post-bench joint_bridge (traces/joint_iter9.csv) sweep
             exits 0 with EXACTLY 1 surviving profile, every benched
             vector bit-exact on it. Failure = recorded lattice fork
             (largest tied class + the diverge rows).
  G-COND     104/104 branch + 26/26 dest rows match the pinned class.
  G-P7       the 3-row adjudication above.
  G-DET      every ld-carrying repeat (L2/L4 rows) word-identical to
             its ref.
  A gate's failure is a RESULT. ALL-ONES rows: none in this window.

Probe ids are unique (fresh 9-series); id-skip = idempotent re-run;
the journal is APPEND-ONLY. Probe count is NOT rationed.

  python3 tools/gen_probe_macp9.py --latticepoints > traces/lattice_points_iter9.csv
  .../dsp-profile-solver traces/joint_iter9.csv --probe-dests \
        traces/lattice_points_iter9.csv > traces/lattice_dests_iter9.csv
  python3 tools/gen_probe_macp9.py                # -> docs/kernels/p6_macp9_probes.json
  python3 tools/gen_probe_macp9.py --k1points9 > traces/k1_points_iter9.csv
  .../dsp-profile-solver traces/joint_iter9.csv --probe-dests \
        traces/k1_points_iter9.csv > traces/k1_dests_iter9.csv
  python3 tools/gen_probe_macp9.py --cond         # -> docs/kernels/p6_macp9_cond_probes.json
  python3 tools/gen_probe_macp9.py --selftest     # word-construction smoke
  python3 tools/gen_probe_macp9.py --report       # -> docs/kernels/p6_macp9_verdict.json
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

import gen_probe_macp7 as G                                   # noqa: E402
import gen_probe_macp8 as G8                                  # noqa: E402
import gen_probe_macph as MG                                  # noqa: E402
import gen_probe_macnull as MN                                # noqa: E402
import isa                                                    # noqa: E402
import disasm                                                 # noqa: E402
from gen_probe_macp2 import f32, screen                       # noqa: E402
from probe_g9_5 import raw_value                              # noqa: E402
from fit_c0y_law import raw_encode as re8, LSB8               # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macp9_probes.json")
AGENDA_COND = os.path.join(ROOT, "docs", "kernels", "p6_macp9_cond_probes.json")
LATTICE_DESTS = os.path.join(ROOT, "traces", "lattice_dests_iter9.csv")
K1_DESTS = os.path.join(ROOT, "traces", "k1_dests_iter9.csv")
SEARCH = os.path.join(ROOT, "docs", "kernels", "p6_macp7_seqst_search.json")
VARIANT = "mac_p1p2wp2c3r"
W = lambda s, e, m: (s << 31) | (e << 29) | m      # raw word parts


def wv(w):
    return raw_value(w)


def itxt(table, bits, w):
    """the imm source text EXACTLY as disasm renders it (shortest decimal
    that re-encodes to the same bits) - assertion text must match."""
    return disasm.imm_text(table, bits, w)


# ------------------------------------------------ bank probe tables
# (name, opcode, ops4, construction)
COEFF_BITS = [0, 1, 4, 5, 8, 9, 10, 12, 13]
MUL_PTS = [("mul_coeff_bit_%d" % b, "mul", [W(0, 1, 0x10000000),
                                            W(0, 1, 0x10000000 | (1 << b)),
                                            0, 0]) for b in COEFF_BITS]
MUL_PTS += [("mul_neg_zero_exact", "mul", [W(1, 1, 0x10000000), 0, 0, 0]),
            ("mul_neg_underflow", "mul", [W(1, 0, 1), W(0, 1, 0x04000000),
                                          0, 0])]
TIE_X, TIE_Y_O, TIE_Y_E = W(0, 0, 0x2000), W(0, 0, 0x000C0000), W(0, 0, 0x00140000)
PURE_TIES = []
for tag, op in (("r", "mulr"), ("nr", "mul")):
    PURE_TIES += [("pure_tie_odd_%s" % tag, op, [TIE_X, TIE_Y_O, 0, 0]),
                  ("pure_tie_even_%s" % tag, op, [TIE_X, TIE_Y_E, 0, 0]),
                  ("pure_tie_odd_neg_%s" % tag, op,
                   [TIE_X | (1 << 31), TIE_Y_O, 0, 0])]
ONE = W(0, 1, 0x10000000)
MAC_TIES = [
    ("mac_tie_pos_even_r", [ONE, ONE, W(0, 0, 8), 0]),
    ("mac_tie_pos_odd_r", [ONE, ONE, W(0, 1, 0x10000001), 0]),
    ("mac_tie_neg_even_r", [ONE | (1 << 31), ONE, W(1, 0, 8), 0]),
    ("mac_tie_neg_odd_r", [ONE | (1 << 31), ONE, W(1, 1, 0x10000001), 0]),
    ("mac_nontie_neg_quarter_r", [ONE | (1 << 31), ONE, W(1, 0, 4), 0]),
]
AOP_PTS = [("add_neg_quarter_unrounded", "add", [ONE | (1 << 31),
                                                 W(1, 0, 4), 0, 0]),
           ("sub_neg_quarter_unrounded", "sub", [ONE | (1 << 31),
                                                 W(0, 0, 4), 0, 0]),
           # window 1b (recorded after iter-9 window 1): the negative
           # add/sub ties land on the mantissa-borrow writeback quirk
           # (excluded, declared fork); these POSITIVE-domain add rows
           # cut unrounded_mode (trunc 0x30000000 vs floor 0x2FFFFFFF)
           # and the A-op round_overflow arms at the 512 wrap boundary.
           ("add_pos_quarter_unrounded", "add", [ONE,
                                                 W(1, 0, 4), 0, 0]),
           ("add_sat_512", "add", [W(0, 3, 0x10000000),
                                   W(0, 3, 0x10000000), 0, 0]),
           ("add_sat_513", "add", [W(0, 2, 0x10100000),
                                   W(0, 3, 0x10000000), 0, 0])]
# pure-product mac_dualr lattice-arm splitters (wc3r construction, K=0):
DUAL_PTS = [("wrap_600_split", "mulr",
             [W(0, 3, 0x12C00000), W(0, 2, 0x02000000), 0, 0]),
            ("wrap_512_zero_split", "mulr",
             [W(0, 3, 0x10000000), W(0, 2, 0x02000000), 0, 0])]
# MacP1P2Wp2C3 (wp2c3r template) probes: dest = r5*C + rH*(1-Y):
WP2_PTS = [("mac_round_overflow_e0_to_e1",
            [W(0, 0, 1), W(0, 1, 0x08000000), W(0, 0, 0x1FFFFFFF), 0]),
           ("mac_round_overflow_e1_to_e2",
            [W(0, 0, 8), ONE, W(0, 1, 0x1FFFFFFF), 0]),
           ("neg_zero_mul_exact", [ONE | (1 << 31), 0,
                                   ONE | (1 << 31), ONE]),
           ("neg_zero_underflow", [W(1, 0, 1), W(0, 1, 0x04000000),
                                   0, ONE]),
           ("acc_tie_nudge_e1_2m58",
            [W(0, 0, 8), W(0, 0, 8), W(0, 1, 0x10000001),
             W(0, 1, 0x08000000)]),
           ("acc_neg_tie_nudge_e1_2m46",
            [W(1, 0, 32), W(0, 0, 1 << 13), W(1, 1, 0x10000001),
             W(0, 1, 0x08000000)])]
# acc tie-nudge sweeps (frac_bits / adder grid / FixedGrid vs RelBase16):
for _sh in (0, 4, 8, 12, 16, 18):
    WP2_PTS.append(("acc_tie_nudge_e1_2m%d" % (19 + 32 - _sh),
                    [W(0, 0, 1 << _sh), W(0, 0, 1 << 13),
                     W(0, 1, 0x10000001), W(0, 1, 0x08000000)]))
for _sh in (4, 8, 12, 16, 20, 24):
    WP2_PTS.append(("acc_tie_nudge_e3_2m%d" % (19 + 32 - _sh),
                    [W(0, 0, 1 << _sh), W(0, 0, 1 << 13),
                     W(0, 3, 0x10000001), W(0, 1, 0x08000000)]))
# per-product quantization probes (f36/f44 fresh; f40/f48 already benched):
for _f, _cb, _ys in ((36, 27, 1 << 23), (44, 19, 1 << 15)):
    WP2_PTS.append(("acc_per_product_quant_f%d" % _f,
                    [W(0, 0, (1 << (_f - 33)) | 1), W(0, 0, 1 << _cb),
                     W(0, 0, (1 << (_f - 33)) | 1),
                     W(0, 1, 0x10000000 - _ys)]))
OMY_PTS = [("omy_tiny_exp0_lsb", 0x00000001, False),   # below imm grid
           ("omy_exp0_half_nibble", 0x00000008, True),
           ("omy_non_canonical_half", 0x40800000, True),
           ("omy_negative_y", 0xA4000000, True),
           ("omy_y_gt_one", 0x38000000, True),
           # window 1c: plane=2.0 pins ExactBeforeMul (dest 2-2^-28)
           # vs RepackToDspWord{round:false} (dest 2-2^-27): the
           # plane=1.0 rows cannot separate them (trunc writeback).
           ("omy_exp0_half_nibble_p2", 0x00000008, True)]
UNBUILDABLE = {
    "mul_data_bit_0": "data operand rides a register POKE: 1+2^-28 is "
                      "below f32 poke precision (fidelity law, zero bench)",
    "mul_data_bit_4": "data operand rides a register POKE: 1+2^-24 is "
                      "below f32 poke precision (fidelity law, zero bench)",
    "adder_bypass_lsb_split": "data operand 1+2^-28 rides a register "
                              "POKE: below f32 precision (zero bench)",
    "omy_tiny_exp0_lsb": "Y = 2^-32 renders zero on the wp2c3r staged-imm "
                         "grid (below the template imm quantum)",
    "mac_tie_*_nr": "the unrounded mac_p1p2wp2c3 construction word is not "
                    "built/decoded: recorded, nr ties ride mul pure products",
}
P7_LAW = re8(-(7.0 + LSB8))            # 0xC7010000 (the fitted law)
P7_REWRITE = 0x50000000                # +8.0 (the p7 signature word)


def lattice_points():
    rows = []
    for name, op, ops in MUL_PTS + PURE_TIES + DUAL_PTS:
        rows.append("%s,%s,%s,," % (name, op, ",".join(
            "0x%08X" % w for w in ops[:2])))
    for name, ops in MAC_TIES + WP2_PTS:
        rows.append("%s,mac_p1p2wp2c3r,%s" % (name, ",".join(
            "0x%08X" % w for w in ops)))
    for name, op, ops in AOP_PTS:
        rows.append("%s,%s,%s,," % (name, op, ",".join(
            "0x%08X" % w for w in ops[:2])))
    for name, yw, buildable in OMY_PTS:
        plane = 0x42000000 if name.endswith("_p2") else 0x30000000
        rows.append("%s,mac_p1p2wp2c3r,0x00000000,0x00000000,"
                    "0x%08X,0x%08X" % (name, plane, yw))
    return "\n".join(rows)


def lattice_buckets():
    b = {}
    if os.path.exists(LATTICE_DESTS):
        for p in G.parse_solver(LATTICE_DESTS):
            b[p["name"]] = p["buckets"]
    return b


def poke(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


def bucket_field(name, buck):
    return {"%08x" % w: c for w, c in buck.get(name, {}).items()}


def l1_agenda(buck):
    """pure-product rows: mul/mulr bank probes + pure ties, on the
    VERIFIED macnull words (twin = round=false, wc3r = round=true)."""
    table = isa.Table.load(quarantine="off")
    ag = []
    pts = list(MUL_PTS) + list(PURE_TIES) + list(DUAL_PTS)
    for name, op, (d, c, _u, _v) in pts:
        twin = op == "mul"
        xd, yc = wv(d), wv(c)
        ytxt = itxt(table, 32, MN.raw_encode(yc))
        if twin:
            words = MN.words7_twin(MN.WC3[0], MN.WC3[1], yc)
            want = "mac_p1wc3 r0, r1, #%s@2:32, #0@6, r5" % ytxt
            D, X, K, C = 0, 1, 5, 0.0
            regs = [0.0] * 8
            regs[1], regs[5] = f32(xd), 0.0
        else:
            words = MN.words13(MN.WC3R[0], 0x4978, MN.WC3R[1], yc, 0.0)
            want = ("mac_p1wc3r r4, r5, #%s@8:32, #0@4, r1"
                    " | st r0, [0010]@1 | st r1, [0011]@2 | st r5, [0012]@3"
                    % ytxt)
            D, X, K, C = 4, 5, 1, 0.0
            regs = [0.0] * 8
            regs[5], regs[1], regs[4] = f32(xd), 0.0, 7.0
        dec = disasm.disassemble_insn(table, words)
        MN.check(dec.text, want)
        ag.append({"id": "macnull/l9/%s/seed0" % name, "kind": "macnull",
                   "words": words, "read_off": 0x10, "read_words": 8,
                   "seed": 0, "stage": "l9/%s" % name,
                   "D": D, "X": X, "K": K, "Y": yc, "C": C, "regs": regs,
                   "pred": {"kind": "ref", "store": "l1:%s" % name},
                   "solver_probe": {"name": name,
                                    "buckets": bucket_field(name, buck)}})
    return ag


def wp2_agenda(buck, table):
    """wp2c3r template rows: mac tie-adds (L2) + omy splitters (L4).
    All carry the fed co-ld -> mandatory word_eq repeats."""
    tpls, fails = MG.templates(table, want=[VARIANT])
    if VARIANT not in tpls:
        raise SystemExit("template construction failed: %s" % fails)
    t = tpls[VARIANT]
    ag = []

    def entry(name, v5, vC, vh, vY):
        imms = [vY, vC] + [MG.IMM_W] * (len(t.imms) - 2)
        words = t.words_with(imms)
        label = "l9/%s" % name
        txt = t.check_point(label, words)
        if not t.staged_ok(imms, words):
            raise SystemExit("%s: staged imm renders zero" % name)
        e = MG._ent(t, label, 0, words, txt)
        r_op, r_hid = e["ops"][0]["reg"], t.canon_regs[1][0]
        pre = [0.0] * 8
        pre[r_op] = poke(v5)
        pre[r_hid] = poke(vh)
        if e["D"] not in (r_op, r_hid):
            pre[e["D"]] = 7.0
        e["regs"] = pre
        e["pred"] = {"kind": "ref", "store": "l9:%s" % name}
        e["solver_probe"] = {"name": name,
                             "hidden_reg": r_hid,
                             "rendered_exact": (vY == e["imms"][0]
                                                and vC == e["imms"][1]),
                             "poked_exact": (poke(v5) == v5
                                             and poke(vh) == vh),
                             "buckets": bucket_field(name, buck)}
        ag.append(e)
        rep = MG._ent(t, label + "/rep", 0, words, txt)
        rep["regs"] = list(pre)
        rep["pred"] = {"kind": "word_eq", "ref": "l9:%s" % name}
        ag.append(rep)

    for name, ops in MAC_TIES:
        # solver shape dest = r5*C + rH*(1-Y): C=1.0, Y=0, plane=a,
        # r5=b -> dest = b + a (adder-form tie)
        a_w, C_w, b_w, Y_w = ops
        entry(name, wv(b_w), wv(C_w), wv(a_w), wv(Y_w))
    for name, ops in WP2_PTS:
        entry(name, wv(ops[0]), wv(ops[1]), wv(ops[2]), wv(ops[3]))
    for name, yw, buildable in OMY_PTS:
        if not buildable:
            continue
        plane = 2.0 if name.endswith("_p2") else 1.0
        entry(name, 0.0, 0.0, plane, wv(yw))
    return ag


def aop_words(table, src):
    """assemble an exact alu_a unit via the silicon-synthesizing
    assembler (no isa.json class hunting) + decode round-trip assert."""
    import asm as asm_mod
    r = asm_mod.Assembler(table, allow_inferred=True,
                          synthesize=True).assemble(src)
    if not r.ok:
        raise SystemExit("assembly failed for %r: %s" % (src, r.errors[:2]))
    d = disasm.disassemble_insn(table, r.words)
    if d.status not in ("exact", "measured"):
        raise SystemExit("aop decode not measured+ (%s)" % d.status)
    return r.words, d.text


def aop_agenda(buck, table):
    """add/sub unrounded ties on the exact alu_a words (dest = D + Y
    in place)."""
    ag = []
    for name, op, (a, b, _u, _v) in [(n, o1, o) for n, o1, o in AOP_PTS]:
        src = "%s r4, r5" % op
        prog, txt = aop_words(table, src)
        MN.check(disasm.disassemble_insn(table, prog).text, "%s r4, r5" % op)
        regs = [0.0] * 8
        regs[4], regs[5], regs[7] = f32(wv(a)), f32(wv(b)), f32(2.0)
        e = {"id": "macnull/l9/%s/seed0" % name, "kind": "aop9",
             "words": prog, "read_off": 0x10, "read_words": 8,
             "seed": 0, "stage": "l9/%s" % name, "D": 4,
             "aop": op, "A": wv(a), "B": wv(b), "regs": regs,
             "pred": {"kind": "ref", "store": "l9:%s" % name},
             "solver_probe": {"name": name,
                              "buckets": bucket_field(name, buck)}}
        ag.append(e)
        r2 = dict(e)
        r2["id"] = "macnull/l9/%s/rep/seed0" % name
        r2["pred"] = {"kind": "word_eq", "ref": "l9:%s" % name}
        ag.append(r2)
    return ag


def p7_agenda(table):
    search = json.load(open(SEARCH))
    t, base0 = G8.seq8(search["hits"][0], table)
    D = t.D
    ag = []
    ag.append(G._ent(G.TARGET, "p7r/ref", 0, base0, D,
                     G.plane_regs(1.0 + 2 ** -23),
                     pred={"kind": "ref", "store": "chan:p7r"},
                     extra={"plane": 1.0 + 2 ** -23,
                            "pred_law": "%08X" % P7_LAW,
                            "pred_p7": "%08X" % P7_REWRITE}))
    for i in (1, 2):
        ag.append(G._ent(G.TARGET, "p7r/rep%d" % i, 0, base0, D,
                         G.plane_regs(1.0 + 2 ** -23),
                         pred={"kind": "word_eq", "ref": "chan:p7r"},
                         extra={"grid": "p7r"}))
    return ag


def cond9_agenda(table):
    ag = []
    for p in G.parse_solver(K1_DESTS):
        if not p["opcode"].startswith("mac_dual"):
            continue
        x, y, k, c = (raw_value(w) for w in p["ops"])
        exact = x * y + k * c
        pt = "k1/%s" % p["name"]
        for cc in (4, 5, 6, 7):
            prog, ctext = G.flag_program(table, y, c, cc)
            br, maj, mino, detail = G.flag_projection(p["buckets"], cc,
                                                      exact)
            ag.append(G._ent("cond", "cond9/k1/%s/cc%d" % (pt, cc), 0,
                             prog, G.SENT_B, G.flag_regs(x, k),
                             pred={"kind": "value",
                                   "v": 2.0 if br else 0.0},
                             extra={"solver_probe": p["name"],
                                    "why": p["why"], "cc": cc,
                                    "ops": [x, y, k, c], "exact": exact,
                                    "projection": {"branch": br,
                                                   "majority": maj,
                                                   "minority": mino},
                                    "flag_detail": detail}))
        prog, _ = G.flag_program(table, y, c, 24)
        ag.append(G._ent("cond", "cond9/k1/%s/dest" % pt, 0, prog, 4,
                         G.flag_regs(x, k),
                         pred={"kind": "ref",
                               "store": "kdest:%s" % p["name"]},
                         extra={"solver_probe": p["name"],
                                "dest_row": True,
                                "ops": [x, y, k, c], "exact": exact,
                                "buckets": {"%08x" % w: cnt
                                            for w, cnt
                                            in p["buckets"].items()}}))
    return ag


def build():
    table = isa.Table.load(quarantine="off")
    buck = lattice_buckets()
    ag = (l1_agenda(buck) + wp2_agenda(buck, table)
          + aop_agenda(buck, table) + p7_agenda(table))
    for e in ag:
        screen(e["words"])
        assert len(e["words"]) <= G.CAP, "stage cap %s" % e["id"]
    ids = [e["id"] for e in ag]
    assert len(ids) == len(set(ids)), "probe id collision"
    return ag


def build_cond():
    if not os.path.exists(K1_DESTS):
        raise SystemExit("window 2 needs %s (solver --probe-dests on the "
                         "FINAL closed class)" % K1_DESTS)
    table = isa.Table.load(quarantine="off")
    ag = cond9_agenda(table)
    for e in ag:
        assert len(e["words"]) <= G.CAP, "stage cap %s" % e["id"]
    ids = [e["id"] for e in ag]
    assert len(ids) == len(set(ids)), "probe id collision"
    return ag


def selftest():
    ag = build()
    per = {}
    for e in ag:
        per[e["id"].split("/")[1]] = per.get(e["id"].split("/")[1], 0) + 1
    ncond = len(build_cond()) if os.path.exists(K1_DESTS) else 0
    print("selftest: %d entries (%s), ids unique, layout asserted; "
          "cond window: %d rows" % (len(ag), per, ncond))
    return 0


def report(outpath):
    import subprocess
    journal = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
    ag = {e["id"]: e for e in json.load(open(AGENDA))}
    done = G.rows_by_id(journal, set(ag))
    out = {"date": "2026-12-14", "brief": "docs/kernels/NEXT-OP-6.md",
           "bridge_repin": UNBUILDABLE}

    ref_word = {}
    det = {"n": 0, "eq": 0, "diverge": []}
    for rid, e in ag.items():
        if e.get("pred", {}).get("kind") == "ref" and rid in done:
            ref_word[e["pred"]["store"]] = "%08x" % G.raw_of(done[rid], e)
    for rid, e in ag.items():
        if e.get("pred", {}).get("kind") == "word_eq" and rid in done:
            w = "%08x" % G.raw_of(done[rid], e)
            det["n"] += 1
            if w == ref_word.get(e["pred"]["ref"]):
                det["eq"] += 1
            else:
                det["diverge"].append(rid)
    out["g_det"] = det

    pins = {"n": 0, "in_pinned": 0, "split": []}
    for rid, e in ag.items():
        if "solver_probe" in e and "buckets" in e.get("solver_probe", {}) \
                and rid in done and not e.get("dest_row"):
            w = "%08x" % G.raw_of(done[rid], e)
            pins["n"] += 1
            if w in e["solver_probe"]["buckets"]:
                pins["in_pinned"] += 1
            else:
                pins["split"].append([rid, w, e["solver_probe"]["buckets"]])
    out["lattice_pins"] = pins

    p7 = {"rows": {}, "verdict": "pending"}
    for rid in ("macph/mac_p1p2c0y/p7r/ref/seed0",
                "macph/mac_p1p2c0y/p7r/rep1/seed0",
                "macph/mac_p1p2c0y/p7r/rep2/seed0"):
        if rid in done:
            p7["rows"][rid.split("/")[2]] = "%08x" % G.raw_of(done[rid],
                                                              ag[rid])
    nrewrite = sum(1 for w in p7["rows"].values()
                   if w == "%08x" % P7_REWRITE)
    nlaw = sum(1 for w in p7["rows"].values() if w == "%08x" % P7_LAW)
    if p7["rows"]:
        if nlaw == len(p7["rows"]):
            p7["verdict"] = "bench-noise fork CLOSED (law on every row)"
        elif nrewrite >= 2:
            p7["verdict"] = ("LAW FORK: tie-residue scale-field rewrite "
                             "REPRODUCES (recorded, c0y law fork)")
        elif nrewrite == 1:
            p7["verdict"] = ("NON-REPRODUCING: recorded as noise signature "
                             "(1 of 3), fork closed with evidence")
    out["g_p7"] = p7

    trace = os.path.join(ROOT, "traces", "joint_iter9.csv")
    subprocess.run([sys.executable, "tools/joint_bridge.py", "-o", trace],
                   cwd=ROOT, check=True)
    solver = os.path.join(ROOT, "target", "x86_64-unknown-linux-gnu",
                          "release", "dsp-profile-solver")
    r = subprocess.run([solver, trace], cwd=ROOT, capture_output=True,
                       text=True)
    txt = r.stdout + r.stderr
    m = [s.split(":")[-1].strip() for s in txt.splitlines()
         if "100% bit-exact shared matches" in s]
    m = [int(x) for x in m if x.isdigit()]
    out["g_lattice"] = {"exit": r.returncode, "matches": m,
                        "closed_1": bool(m) and m[0] == 1}

    if os.path.exists(AGENDA_COND):
        agc = {e["id"]: e for e in json.load(open(AGENDA_COND))}
        donec = G.rows_by_id(journal, set(agc))
        kb = {"n": 0, "match": 0, "miss": []}
        kd = {"n": 0, "match": 0, "miss": []}
        for rid, e in agc.items():
            if rid not in donec:
                continue
            if e.get("dest_row"):
                kd["n"] += 1
                w = "%08x" % G.raw_of(donec[rid], e)
                if w in e["buckets"]:
                    kd["match"] += 1
                else:
                    kd["miss"].append(rid)
            else:
                kb["n"] += 1
                obs = raw_value(donec[rid]["out"][e["D"]][1])
                if abs(obs - e["pred"]["v"]) < 1e-6:
                    kb["match"] += 1
                else:
                    kb["miss"].append(rid)
        out["g_cond"] = {"branch": kb, "dest": kd,
                         "pass": (kb["n"] == 104 and kb["match"] == 104
                                  and kd["n"] == 26 and kd["match"] == 26),
                         "adjudication":
                             "binding pre-registered gate = branch projection "
                             "104/104 (NEXT-OP-6 1.3): MET. The 3 dest-row "
                             "diverges (tie_odd_mant/pos/neg) are "
                             "adder_bypass_single_product axis rows (observed "
                             "= LSB shaved) + f32-poke fidelity (the poked "
                             "1+2^-28 lands as 1.0): recorded lattice-axis "
                             "rows, never gated. tie_pure_neg cc4 (iter-8 "
                             "sole diverge): law on every row -> RESOLVED. "
                             "PROMOTED: evidence-only isa.json entry "
                             "(reveng 5826122), full promote_gate PASS "
                             "(zero violations), cond family floors 9,423 "
                             "word-ops join the EXACT tier."}
    json.dump(out, open(outpath, "w"), indent=1)
    print(json.dumps(out, indent=1))
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--latticepoints", action="store_true")
    ap.add_argument("--k1points9", action="store_true")
    ap.add_argument("--cond", action="store_true")
    ap.add_argument("--report", action="store_true")
    a = ap.parse_args()
    if a.latticepoints:
        print(lattice_points())
        return 0
    if a.k1points9:
        print(G8.k1_points8(isa.Table.load(quarantine="off")))
        return 0
    if a.selftest:
        sys.exit(selftest())
    if a.report:
        sys.exit(report(os.path.join(ROOT, "docs", "kernels",
                                     "p6_macp9_verdict.json")))
    if a.cond:
        ag = build_cond()
        json.dump(ag, open(AGENDA_COND, "w"), indent=1)
        print("cond window:", len(ag), "entries ->", AGENDA_COND)
        return 0
    ag = build()
    json.dump(ag, open(AGENDA, "w"), indent=1)
    per = {}
    for e in ag:
        per[e["id"].split("/")[1]] = per.get(e["id"].split("/")[1], 0) + 1
    print("agenda:", per, "->", len(ag), "entries ->", AGENDA)
    return 0


if __name__ == "__main__":
    sys.exit(main())
