#!/usr/bin/env python3
"""P6-MACP8: iteration 8 (NEXT-OP-5) - ONE bench window.
Imports the macp7/macph/macnull machinery (no clone drift).

THE WINDOW (three sections, single campaign; validation slice FIRST):

  Section 2.2 PLANE-QUANTIZATION GRID (c0y template, fed cell
  (0012,@2), r2 = 7.0 sentinel, staged imms 0). The staged cell value
  P is swept over the store-path quantization family: f32-exact
  offsets around the 21-bit store grid, the tie points
  1+(2k+1)*2^-23 (which land mid-LSB on the grid), and the plain
  anchors. PRE-REGISTERED PREDICTION (from the offline fit
  p6_macp8_c0ylaw.json, G1/G3):
      dest = -(r2 + 2^-8) = -7.00390625 (word 0xC7010000) on EVERY
      row - the dest carries NO plane atom (the 2-unique collapse IS
      the law); the r6 echo word = Q(P), the 21-bit store-path
      quantization of the poked value (ties round AWAY from zero), is
      the fidelity record. A tie-residue row that moves the dest to
      the plane-echo scale-field rewrite (+8.0) is the p7 signature:
      RECORDED as the declared fork, never fitted.

  Section 2.3 HISTORY x STAGE CROSS (4 planes x 4 r2 values):
      PRE-REGISTERED: dest = -(H + 2^-8) EXACTLY (word =
      raw_encode(-(H + 2^-8)): H=7 -> 0xC7010000, H=3 -> 0xC3010000,
      H=1 -> 0xB0100000, H=0 -> 0x81000000), P-INDEPENDENT; the staged
      value wins AT the cell (r6 echo = Q(P)) while the dest moves
      with H ONLY. Discriminator: dest == law(H) exactly on all 16.

  Section 1.3 K1 SPLIT POINTS (mac_dualr template x*y + k*c, cond
  branch rows). New split points pin the remaining lattice
  ambiguities of the SURVIVING 24-profile class (traces/joint_iter8
  sweep, 328/328): rounded_mode (6-way) via the tie family at even /
  odd mantissas, both signs; WrapMagnitudeMod512 deep probes
  (512+2^-19, 750, k*c-side 512, rounding-carry-to-512).
  PRE-REGISTERED: dest predictions are pinned FROM THE SURVIVING
  CLASS via the solver --probe-dests mode (traces/next_probes_iter8
  .csv, buckets = full-class evaluation, no shopping); branch
  predictions from the class's dest buckets via the measured flag
  projection. Acceptance is against the rendered store's (addr,@bank)
  tuple; a tuple miss is a declared fork, never a re-read acceptance.

  Determinism: EVERY ld-carrying probe (all c0y rows carry the fed
  co-ld) gets a word_eq repeat row.

PRE-REGISTERED GATES (adjudicated after the window, tuple-based):
  G1  section 2.2: dest invariant 0xC7010000 on all grid rows, the
      r6 echo = Q(poked) (ties away); tie rows that move the dest =
      recorded anomaly (p7 signature), gate counts non-anomaly rows.
  G2  section 2.3: dest == raw_encode(-(H+2^-8)) on 16/16 rows.
  G3  section 1.3: dest rows inside the class's pinned bucket set
      (single-bucket rows: word-exact); cc rows: class-majority branch.
  A gate's failure is a RESULT.

Seeds: probe ids unique; id-skip = idempotent re-run; the journal is
APPEND-ONLY. Probe count is NOT rationed (bench addendum 2026-12-13).

  python3 tools/gen_probe_macp8.py --k1points > traces/k1_points_iter8.csv
  .../dsp-profile-solver traces/joint_iter8.csv --probe-dests \
        traces/k1_points_iter8.csv > traces/next_probes_iter8.csv
  python3 tools/gen_probe_macp8.py            # -> docs/kernels/p6_macp8_probes.json
  python3 tools/gen_probe_macp8.py --selftest # word-construction smoke
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))

import gen_probe_macp7 as G                                   # noqa: E402
import gen_probe_macph as MG                                  # noqa: E402
import gen_probe_macnull as MN                                # noqa: E402
import isa                                                    # noqa: E402
from gen_probe_macp2 import f32, screen, NSEED                # noqa: E402
from probe_campaign import seeds as camp_seeds                # noqa: E402
from probe_g9_5 import raw_value                              # noqa: E402
from fit_c0y_law import raw_encode, LSB8                      # noqa: E402

TARGET = G.TARGET
AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macp8_probes.json")
SOLVER_CSV = os.path.join(ROOT, "traces", "next_probes_iter8.csv")
SEARCH = os.path.join(ROOT, "docs", "kernels", "p6_macp7_seqst_search.json")

# Section 2.2: the store-path quantization family (f32-exact values;
# the ties (2k+1)*2^-23 land mid-LSB on the 21-bit store grid).
PLANE_GRID8 = [1.0 + 2 ** -23, 1.0 + 3 * 2 ** -23, 1.0 + 5 * 2 ** -23,
               1.0 + 7 * 2 ** -23, 1.0 - 2 ** -23, 1.0 - 3 * 2 ** -23,
               1.0 + 2 ** -22, 1.0 + 2 ** -21, 1.0, 0.5, 2.0]
# Section 2.3: 4 x 4 cross.
X_PLANE = [1.0, 1.0 + 2 ** -23, 2.0, 0.5]
X_HIST = [7.0, 3.0, 1.0, 0.0]


def c0y_law_dest(hist, y=0.0, r1=0.0):
    """the fitted law, encoded in the device RAW domain (pre-registered
    prediction of sections 2.2/2.3)."""
    return raw_encode(-(hist + LSB8) + r1 * y)


# ------------------------------------------------- section 1.3 k1 splits
def k1_points8(table):
    """base k1 design points (iter 7) + the class-ambiguity split points
    (rounded_mode 6-way via the tie family; WrapMagnitudeMod512 deep
    probes). Same CSV format as G.k1_points."""
    rows = G.k1_points(table).splitlines()
    splits = [
        # rounded_mode splits: ties at EVEN / ODD mantissa LSB, both
        # signs; frac = exactly 0.5 product-LSB (2^-29 at s=1).
        ("tie_even_pos", 1.0, 1.0, 1.0, 2 ** -29),
        ("tie_odd_pos", 1.0 + 2 ** -28, 1.0, 1.0, 2 ** -29),
        ("tie_even_neg", -1.0, 1.0, -1.0, 2 ** -29),
        ("tie_odd_neg", -(1.0 + 2 ** -28), 1.0, -1.0, 2 ** -29),
        # WrapMagnitudeMod512 deep probes (the class pinned this arm;
        # these probes are confirmation splits, deep in the wrap).
        ("wrap_low", 256.0, 2.0 + 2 ** -27, 0.0, 0.0),
        ("wrap_neg_low", -256.0, 2.0 + 2 ** -27, 0.0, 0.0),
        ("wrap_750", 300.0, 2.5, 0.0, 0.0),
        ("wrap_kc", 0.0, 0.0, 4.0, 128.0),
        ("wrap_round_carry", 511.9990234375, 1.0, 1.0, 2 ** -10),
        # Pure-product ties (k = c = 0 -> the adder-bypass path, where
        # the product LSB reaches writeback): x*y = 1+2^-14+2^-15+2^-29
        # = mantissa 0x10006000 + EXACTLY 0.5 LSB. The adder-path tie
        # rows above land inside the 29-bit adder (tails shaved); these
        # are the genuine rounded_mode 6-way splits: the class's 24
        # profiles MUST bucket (this is the split, not shopping).
        ("tie_pure_pos", 1.0 + 2 ** -15, 1.0 + 2 ** -14, 0.0, 0.0),
        ("tie_pure_neg", -(1.0 + 2 ** -15), 1.0 + 2 ** -14, 0.0, 0.0),
        ("tie_pure_neg2", -(1.0 + 2 ** -15), -(1.0 + 2 ** -14), 0.0, 0.0),
    ]
    for name, x, y, k, c in splits:
        words = [MN.raw_encode(v) for v in (x, y, k, c)]
        rows.append("%s,mac_dualr,%s" % (name, ",".join(
            "0x%08X" % w for w in words)))
    return "\n".join(rows)


# ------------------------------------------------------------- agenda
def seq8(hit, table):
    tpls, fails = MG.templates(table, want=[TARGET])
    if TARGET not in tpls:
        raise SystemExit("template construction failed: %s" % fails)
    t = tpls[TARGET]
    fz = [0.0] * len(t.imms)
    pre0 = G.prefix_from_hit(hit, table=table)
    return t, G.seq_program(t, pre0, fz)


def build():
    table = isa.Table.load(quarantine="off")
    search = json.load(open(SEARCH))
    ag = []
    t, base0 = seq8(search["hits"][0], table)
    D = t.D

    # channel determinism baseline (ref + rep on the fed construction)
    ag.append(G._ent(TARGET, "k/ref", 0, base0, D, G.plane_regs(1.0),
                     pred={"kind": "ref", "store": "chan:c0y"}))
    ag.append(G._ent(TARGET, "k/rep", 0, base0, D, G.plane_regs(1.0),
                     pred={"kind": "word_eq", "ref": "chan:c0y"}))

    # Section 2.2: plane-quantization grid (dest INVARIANT, pre-registered)
    pred22 = c0y_law_dest(7.0)
    for i, p in enumerate(PLANE_GRID8):
        ag.append(G._ent(TARGET, "q%d" % i, 0, base0, D, G.plane_regs(p),
                         pred={"kind": "word_eq", "store": "plane:%d" % i},
                         extra={"plane": p, "grid": "plane_quant8",
                                "pred_word": "%08X" % pred22,
                                "pred_v": raw_value(pred22),
                                "poked_exact": f32(p) == p,
                                "cell": "[0012]@2"}))
        ag.append(G._ent(TARGET, "q%d/rep" % i, 0, base0, D,
                         G.plane_regs(p),
                         pred={"kind": "word_eq", "ref": "plane:%d" % i},
                         extra={"grid": "plane_quant8"}))

    # Section 2.3: plane x r2 cross (dest moves with H ONLY)
    for pi, p in enumerate(X_PLANE):
        for hi, h in enumerate(X_HIST):
            w = c0y_law_dest(h)
            ag.append(G._ent(TARGET, "x%d_%d" % (pi, hi), 0, base0, D,
                             G.plane_regs(p, hist=h),
                             pred={"kind": "word_eq",
                                   "store": "cross:%d_%d" % (pi, hi)},
                             extra={"plane": p, "hist": h, "grid": "cross",
                                    "pred_word": "%08X" % w,
                                    "pred_v": raw_value(w)}))
            ag.append(G._ent(TARGET, "x%d_%d/rep" % (pi, hi), 0, base0, D,
                             G.plane_regs(p, hist=h),
                             pred={"kind": "word_eq",
                                   "ref": "cross:%d_%d" % (pi, hi)},
                             extra={"grid": "cross"}))

    # Section 1.3: k1 split rows, predictions pinned from the
    # SURVIVING CLASS (solver --probe-dests output).
    ag += k1_agenda(table)

    for e in ag:
        screen(e["words"])
        assert len(e["words"]) <= G.CAP, "stage cap %s" % e["id"]
    return ag


def k1_agenda(table):
    """the k1 rows for the iter-8 split points: dest rows carry the
    class's pinned dest buckets; cc rows the class-majority branch."""
    ag = []
    for p in G.parse_solver(SOLVER_CSV):
        if not p["opcode"].startswith("mac_dual"):
            continue
        x, y, k, c = (raw_value(w) for w in p["ops"])
        exact = x * y + k * c
        pt = "k1/%s" % p["name"]
        for cc in (4, 5, 6, 7):
            prog, ctext = G.flag_program(table, y, c, cc)
            br, maj, mino, detail = G.flag_projection(p["buckets"], cc,
                                                      exact)
            ag.append(G._ent("cond", "%s/cc%d" % (pt, cc), 0, prog,
                             G.SENT_B, G.flag_regs(x, k),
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
        ag.append(G._ent("cond", "%s/dest" % pt, 0, prog, 4,
                         G.flag_regs(x, k),
                         pred={"kind": "ref",
                               "store": "kdest:%s" % p["name"]},
                         extra={"solver_probe": p["name"], "dest_row": True,
                                "ops": [x, y, k, c], "exact": exact,
                                "buckets": {"%08x" % w: cnt for w, cnt
                                            in p["buckets"].items()}}))
    return ag


def selftest():
    """word-construction smoke: every agenda entry decodes clean,
    round-trips, fits the cap; the cross-law words reproduce the
    journal j2 values."""
    # law words vs the journal (j2 h0..h3 observed, from iter 7)
    obs = {7.0: 0xC7010000, 3.0: 0xC3010000, 1.0: 0xB0100000,
           0.0: 0x81000000}
    for h, w in obs.items():
        assert c0y_law_dest(h) == w, (h, hex(c0y_law_dest(h)), hex(w))
    table = isa.Table.load(quarantine="off")
    ag = build()
    for e in ag:
        assert len(e["words"]) <= G.CAP
        screen(e["words"])
    ids = [e["id"] for e in ag]
    assert len(ids) == len(set(ids)), "probe id collision"
    print("selftest: %d entries, ids unique, law reproduces j2 "
          "(16 cross words, 11 plane rows, %d k1 rows)"
          % (len(ag), len([e for e in ag if e["variant"] == "cond"])))
    return 0


def main():
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--k1points", action="store_true")
    a = ap.parse_args()
    table = isa.Table.load(quarantine="off")
    if a.k1points:
        print(k1_points8(table))
        return 0
    if a.selftest:
        sys.exit(selftest())
    agenda = build()
    json.dump(agenda, open(AGENDA, "w"), indent=1)
    per = {}
    for e in agenda:
        key = e["stage"].split("/")[0]
        per[key] = per.get(key, 0) + 1
    print("agenda:", per, "->", len(agenda), "entries ->", AGENDA)
    return 0


if __name__ == "__main__":
    main()
