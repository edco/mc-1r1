#!/usr/bin/env python3
"""P6-MACP6: the dedicated PLANE-INJECTION run (iteration 6, NEXT-OP-3 §1).
Imports the macph5/macph construction + fit machinery (no clone drift).

TARGET: the plane of mac_p1p2c0y / mac_p1p2c2r rides the co-unit
`ld r6, [0012]@2` = live bank-cell state (VERIFIED contamination law,
iteration 5). 7,292 soft ops sit at inferred behind that cell. The rig
so far has NO data-bank staging channel. This run searches (offline)
for one, and if found, INJECTS the plane cell with a constructed
store-then-load and measures the law.

================================ PRE-REGISTRATION ========================
(written here, BEFORE any bench call; mismatches are recorded + fitted
offline, never patched)

STEP 1 — GATE (zero bench; the construction tier IS an offline probe):

  Acceptance (verbatim, NEXT-OP-3 §1): "constructible = at least one
  fully constructed word sequence (<= 32 words) renders co
  `st rV,[0012]@2` ahead of the mac word with the mac word's decode
  INVARIANT (co set, operand drift)."

  Interpretation recorded up front: the `@2` suffix names the LOAD's
  slot (the co text `ld r6, [0012]@2`); a store text `st rV,[0012]@2`
  is not renderable (one co unit per slot). The check is therefore the
  macp5 plane_staging_search check generalized: a store co unit whose
  CELL equals the ld's cell (0x0012), at co/slot index BEFORE the ld,
  with the mac unit's decode invariant (mnemonic, rendered operands,
  D) and the staged co set invariant across every agenda point
  (check_point). Search space, enumerated over the FULL census of
  mac variant classes (docs/kernels/mac_variant_words.json), not just
  the two targets:
    (a) natural Vc co sets (the macp5 check, verbatim);
    (b) retarget of an EXISTING store co unit's address word (the
        store's cell := word value, so retargeting to the ld cell is
        the sweep point v == ld cell);
    (c) a non-co array word swept over all 64 K values rendering a
        NEW store co unit at the ld's cell.
  Candidate words: store-address words (retarget) + words that render
  NOTHING (new unit). EXCLUDED: the ld's own address word (moving it
  moves the plane cell, not stages it), co words that are not stores,
  and words covered by stageable immediate selectors (staging bytes
  must never overlap the channel word: an imm-dependent channel
  address is program-dependent, the contamination-law lesson).
  Adjudication is the disasm asserts: decode not RAW, mac structure
  invariant, rendered operands invariant, all cell addresses scratch
  (0x0010..0x001F), no co unit writes a rendered register, poison
  screen, stage cap.

  FORK RULE (pre-registered): a target hit -> FORK A (injection run
  below; the gate is PER-VARIANT - family-split is the rule, a hit on
  c2r alone opens the channel for c2r). No hit on a target -> FORK B:
  c0y/c2r recorded PERMANENTLY (no injection channel; law not
  identifiable from constructed words), this run pivots to the
  zero-bench structural queue (NEXT-OP-3 §3).

STEP 2 — FORK A predictions (each rides the staged template ts = the
target Construct with the channel word set; ids macph/<variant>/...):

  i0  INJECTION CHANNEL TEST (ref + repeat, preload reg i = 1+i):
      the staged probe decodes `st rV,[0012]@k | ld r6,[0012]@2`.
      PRE-REGISTERED: the repeat row's dest WORD == the ref row's
      dest WORD (the channel stages the cell deterministically from
      the preload; co units execute in slot order - the VERIFIED
      macp2 slot-order law, VERIFY-ON-SILICON). Divergent repeat =>
      the probe still reads live cell state (slot order refuted at
      this cell): every i*/channel verdict on the variant is
      recorded CONTAMINATED, never law-bearing.

  i1  law-tier base evidence, 12 campaign seeds, staged imms f
      (Y=-0.375, C=1.25) + i2 all-zero imms (sentinel): the law-grid
      intersection (macp5 fit grid verbatim: atoms = signed rendered
      registers, rendered imms, hidden registers, seedD alias rule,
      products; rounding single-round f64 / RNE f32 chain).
      PRE-REGISTERED INJECTION LAW: dest tracks rV of the staged
      store - the plane = the staged cell = preload(rV) (the
      contamination law INVERTS into a preload channel): the
      surviving shapes of the intersection must carry a term using
      rV as the coefficient factor (dest = rX*Y + rV*C for the c2r
      form), and the staged-coefficient reading (imm*C, the c2-imm
      hypothesis) must be REFUTED by the plane grid rows below.

  i3  LAW GRID OVER THE STAGED CELL (drivable now):
      u: plane unity+sign grid (plane = preload rV in
         {0, 1, 1-2^-23, 1+2^-23, 0.5, 2, -1, -1.5}) staged Y=0, C=1.
         PRE-REGISTERED: dest = plane value exactly (single product
         by 1.0: exact under BOTH rounding modes - the prediction is
         rounding-independent). Live MATCH/DIVERGE per row.
      l: plane LSB grid (LSB_GRID x-values on the plane register,
         poked f32 precision): dest = the POKED plane value exactly.
      c: C-grid (plane = 1.0, staged C in {0.5, 1, 2, 4}, Y=0):
         dest = plane*C exactly (power-of-2: rounding-independent).
      D-collision guard (preload mapping law): on BOTH targets the
      store source rV = r0 IS the rendered operand and D (seedD
      alias) - plane == r0 == seedD, recorded per entry; the fit
      evaluates on values ACTUALLY staged/poked (fidelity flags).

  i4  ALL-ONES (K15) field rows where the N space offers them:
      carve-outs, RECORDED, never gated.

  q1  THE r-SUFFIX ROUND QUESTION ON THE CLEAN PAIR (the design item
      0 retired as "the clean design exists"): macnull's measured
      `mac_p1wc3` (two_product dest = rX*Y + rK*C, 12/12 incl LSB
      grid, co set EMPTY = fully clean) vs `mac_p1wc3r` (its r-
      sibling, fully constructed). Cell roles decoded from the
      templates (the preload mapping law): wc3 = (D=r0, X=r0, K=r1)
      with the coefficient at the BASE (non-stageable) 32-bit imm;
      wc3r = (D=r0, X=r3, K=r1) with the coefficient at the
      STAGEABLE byte-8 imm (+ the ld/st co pair, r2 clobbered). The
      r-suffix rides the coefficient LOCATION. MATCHED staging
      (families m, g): the wc3r coefficient imm staged AT THE wc3
      RENDERED coefficient value (fidelity-flagged) AND the wc3r X
      cell preloaded at the wc3 X value (pre[r3] = pre[r0]); K = r1
      is the same register in both. Families: s = 12 campaign seeds
      UNMATCHED (informational), m = 12 seeds matched, g = LSB grid
      matched (the grid rides K = r1; the D-last convention lands
      X = 7.0, exact under the staged Y). dest-WORD compare (the
      device-validated macp5 r1 pattern). Every wc3r row is
      followed by a REPEAT (the determinism control).
      PRE-REGISTERED branches:
        (d-first) ANY divergent repeat => pair program-dependent
            (contamination law): round test FORMALLY VOID on the
            pair, recorded; divergent repeats never count toward
            (a)-(c);
        (a) matched dest WORDS identical at every deterministic
            point => `r` is NOT a round at the dest (source-select
            reading survives; the round axis stays shared-mode);
        (b) matched seed points identical, LSB-grid points DIVERGE
            => ROUND CONFIRMED (new profile axis: lattice
            `rounded_mode` collapses 6 -> 1);
        (c) divergence at the RAW words is representation-only
            (IEEE-identical, RAW-divergent) => writeback-form axis,
            recorded (the standing mirror lesson: representation
            before device quirk).
      wc3/wc3r carry NO ld into the staged cell - pair cleanliness
      rides the repeat control, judged from the journal, not claimed.

  Solver rows (the joint-bridge axis cutters):
  `traces/next_probes_joint3.csv` via tools/solver_probes_to_agenda.py
  (top gain 2.09 bits: omy_exp0_half_nibble, mac_tie_neg_odd_r,
  acc_per_product_quant_f40, omy_non_canonical_half; the mulr rows
  have no mac template here: recorded SKIPPED). Built agenda rows are
  word-identical to prior windows where the words coincide (the
  idempotent journal skip retires word-identical rows free).

BENCH (one session, agenda sized by INFORMATION VALUE - the 2026-12-13
addendum: probe count is NOT rationed; recovery registry cures):
preflight tools/recover.py; validation slice FIRST (i0 channel rows);
then the full agenda via tools/run_agenda_bench.py (idempotent id-
skip, crash -> journal `crash` -> recovery -> continue ONLY if
healed). ALL-ONES rows recorded, never gated. Journal APPEND-ONLY.

GATES (intersection form, the macp2 refinement - a nonempty
intersection IS one prediction):
  measured (per staged variant): the intersection of law shapes over
    the 12-seed NON-field i0/i1/i2 evidence is NONEMPTY, no surviving
    shape uses seedD (refutation recorded VACUOUS where D is a
    rendered operand - true on both targets, the seedD-alias guard),
    the determinism control (i0 repeat) is CLEAN, and the surviving
    shapes carry the plane-source atom rV (injection law).
  exact: the intersection extended with i3 (the staged-cell grid)
    stays nonempty and every i3 unity/LSB/C prediction MATCHED at
    the poked/staged values (single-product rows are rounding-
    independent, so a DIVERGE there is a datapath finding: recorded,
    fit offline).
  Family-split promotion is the rule: gate-passers promote on their
  own evidence via the FULL protocol (census 1,561 byte-identical,
  partition selftest, collisions, asm suite, `make test` green,
  golden zero-diff quarantine-off); the rest RECORDED. A pre-
  registered gate's failure is a RESULT, never a license to redefine
  the gate. Lattice/fit match = law-fit, never understanding.

  python3 tools/gen_probe_macph6.py --stagesearch  # GATE, zero bench
  python3 tools/gen_probe_macph6.py                # agenda (Fork A)
  python3 tools/gen_probe_macph6.py --selftest     # construction + fit smoke
  python3 tools/gen_probe_macph6.py --report       # fit + gates + next
"""
import argparse
import collections
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import gen_probe_macph as G                                # noqa: E402
import gen_probe_macph5 as M5                              # noqa: E402
import isa                                                 # noqa: E402
from probe_g9_5 import raw_value                           # noqa: E402
from gen_probe_macp2 import (f32, screen, unit_regs, _rendered_vals,      # noqa: E402
                             IMM_Y, IMM_C, NSEED)
from probe_campaign import seeds as camp_seeds             # noqa: E402

STAGES = os.path.join(ROOT, "docs", "kernels", "p6_macp6_stagesearch.json")
AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macph6_probes.json")
SOLVER_AGENDA = os.path.join(ROOT, "docs", "kernels",
                             "p6_macph_matrix3_probes.json")
SOLVER_CSV = os.path.join(ROOT, "traces", "next_probes_joint3.csv")
VERDICT = os.path.join(ROOT, "docs", "kernels", "p6_macph6_verdict.json")
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")

def f3(x):
    return f32(x)


TARGETS = M5.TARGETS                      # mac_p1p2c0y, mac_p1p2c2r
PAIR = ("mac_p1wc3", "mac_p1wc3r")        # the clean r-suffix pair
LSB_CELL = "0012"                         # the plane cell of both targets

ACCEPTANCE = ("constructible = at least one fully constructed word "
              "sequence (<= 32 words) renders co `st rV,[0012]@2` "
              "ahead of the mac word with the mac word's decode "
              "INVARIANT (co set, operand drift)")

U_GRID = [0.0, 1.0, 1 - 2 ** -23, 1 + 2 ** -23, 0.5, 2.0, -1.0, -1.5]
C_GRID = [0.5, 1.0, 2.0, 4.0]
PLANE_LSB = [x for x, _k in M5.LSB_GRID]


def co_units(txt):
    return [u.strip() for u in txt.split(" | ")[1:]]


def ld_slots(co):
    """(slot, cell, unit) of every ld co unit: (slot, cell) of every ld co unit."""
    out = []
    for i, u in enumerate(co):
        if u.startswith("ld "):
            m = re.search(r"\[([0-9a-f]{4})\]@(\d+)", u)
            if m:
                out.append((int(m.group(2)), m.group(1), u))
    return out


def staged_pair(co, cell):
    """(store index, load index, store text) if a store of `cell`
    precedes a load of `cell` (slot order)."""
    for li, u in enumerate(co):
        if u.startswith("ld ") and "[%s]" % cell in u:
            for si in range(li):
                if co[si].startswith("st ") and "[%s]" % cell in co[si]:
                    return si, li, co[si]
    return None


def scratch_addrs(co, used_regs):
    for u in co:
        m = re.search(r"\[([0-9a-f]{4})\]", u)
        if m and not 0x0010 <= int(m.group(1), 16) < 0x0020:
            return False
        if G.writes(u) & used_regs:
            return False
    return True


# ------------------------------------------------------------------ GATE
def plane_staging_search6(t):
    """the extended construction-tier search (PRE-REGISTERED acceptance
    above): (a) natural Vc co sets; (b/c) channel sweep over
    candidate words: store-address words (retarget) and words that
    render nothing (new unit). Adjudicated by the disasm asserts."""
    rec = {"Vc_count": len(t.Vc), "base_co": list(t.co_text),
           "natural_co_sets": {}, "channel_hits": [], "candidates": []}
    co_sets = collections.Counter()
    for nv in t.Vc:
        co_sets[" | ".join(co_units(t._decode_of(nv)))] += 1
    rec["natural_co_sets"] = dict(co_sets)

    lds = ld_slots(t.co_text)
    if not lds:
        rec["no_ld"] = "co set carries no ld: no plane to stage"
        return rec
    ld_slot, cell, _l = lds[0]
    st_slots = set()
    for u in t.co_text:
        if u.startswith("st "):
            m = re.search(r"@(\d+)$", u)
            if m:
                st_slots.add(int(m.group(1)))
    covered = set()
    for (s, w, stg) in t.sel:
        if stg:
            covered.update(range(s // 2, s // 2 + (w + 7) // 8))
    for k in range(1, t.n - t.array0):
        if k == ld_slot:
            continue            # the ld's own address word: never swept
        if k in covered:
            continue            # staging bytes: channel must not move
        # sweep every other slot word: store-address words (retarget),
        # words rendering NOTHING (new unit), co slots (self-reject:
        # the co-invariance asserts kill every point: a survey sweep)
        rec["candidates"].append(
            {"slot": k, "word": t.array0 + k, "role":
             ("store-retarget" if k in st_slots else "new-unit-sweep"),
             "ld_cell": cell})
        hits = []
        for v in range(0x10000):
            if v in (0x0A02, 0xFF71, 0x8F60):
                continue
            w = list(t.base)
            w[t.array0 + k] = v
            d = t._try(w)
            if d is None:
                continue
            if G.mac_struct(d) != t.mac_struct:
                continue
            co = co_units(d)
            regs, _ = unit_regs(d)
            if [tuple(x) for x in regs] != [tuple(x) for x in t.canon_regs]:
                continue
            sp = staged_pair(co, cell)
            if sp is None or not scratch_addrs(co, t.used_regs):
                continue
            hits.append({"word_value": hex(v), "co": co,
                         "store": sp[2], "st_index": sp[0],
                         "ld_index": sp[1]})
            if len(hits) >= 16:
                break                               # survey, not census
        rec["channel_hits"].append({"slot": k, "hits": hits})
    return rec


def stagesearch(journal_free_out):
    """FULL census search, zero bench."""
    table = isa.Table.load(quarantine="off")
    insts = json.load(open(G.INSTANCES))
    out = {"date": "2026-12-13",
           "note": "iteration-6 GATE: store-then-load constructibility "
                   "search over the full mac variant census "
                   "(construction tier = offline probe, zero bench). "
                   "Interpretation: the store must render the ld's CELL "
                   "(0x0012); the ld's own slot word is never swept "
                   "(moving the ld is not staging).",
           "acceptance": ACCEPTANCE,
           "fork_rule": "target hit -> FORK A (per-variant family "
                        "split); no target hit -> FORK B (permanent "
                        "record + structural queue pivot)",
           "classes": {}, "fails": {}, "target_hits": {},
           "fork": None}
    for v in sorted(insts):
        tpls, fails = G.templates(table, want=[v])
        if v not in tpls:
            out["fails"][v] = str(fails.get(v, "no template"))
            print("%-16s NO TEMPLATE: %s" % (v, out["fails"][v][:70]))
            continue
        t = tpls[v]
        rec = plane_staging_search6(t)
        n = sum(len(e["hits"]) for e in rec["channel_hits"])
        out["classes"][v] = rec
        hits = [h for e in rec["channel_hits"] for h in e["hits"]]
        out["target_hits"][v] = hits
        print("%-16s Vc=%3d co=%s channel hits: %d %s"
              % (v, len(t.Vc), " | ".join(t.co_text)[:58], n,
                 [h["store"] for h in hits[:2]]))
    targets_ok = sorted(v for v in TARGETS if out["target_hits"].get(v))
    out["fork"] = "A" if targets_ok else "B"
    out["fork_targets"] = targets_ok
    json.dump(out, open(journal_free_out, "w"), indent=1)
    print("-> %s\nFORK %s (targets with a channel: %s)"
          % (journal_free_out, out["fork"], targets_ok or "none"))
    return out


# ------------------------------------------------------------ staged template
def staged_clone(t, hit_slot, cell):
    """the injection template: Construct clone with the channel word set
    to stage `cell`; acceptance asserts AT BUILD (the GATE wording): mac
    structure + rendered operands INVARIANT, st-before-ld on the ld's
    cell, scratch addresses, stage cap."""
    ts = type(t).__new__(type(t))
    ts.__dict__.update(t.__dict__)
    ts.base = list(t.base)
    ts.base[t.array0 + hit_slot] = int(cell, 16)
    txt = ts._decode(ts.base)
    if G.mac_struct(txt) != t.mac_struct:
        raise SystemExit("channel moves the mac structure")
    regs, _ = unit_regs(txt)
    if [tuple(x) for x in regs] != [tuple(x) for x in t.canon_regs]:
        raise SystemExit("channel moves the rendered operands")
    co = co_units(txt)
    if staged_pair(co, cell) is None:
        raise SystemExit("channel does not render st-before-ld")
    ts.co_text = co
    screen(ts.base)
    return ts


def st_source(ts, cell):
    """the store source register rV of the staged channel."""
    sp = staged_pair(ts.co_text, cell)
    m = re.match(r"st\s+(-?)r(\d+)", sp[2])
    return int(m.group(2))


def plane_preload(ts, v):
    """preload reg i = 1+i, plane cell rV = v LAST (the plane value
    wins over every seed: the seedD alias guard - plane == rV == D is
    RECORDED per template, never patched)."""
    rv = st_source(ts, LSB_CELL)
    pre = M5.preload_distinct()
    pre[rv & 7] = f32(v)
    return pre


# ---------------------------------------------------------------- agenda
def build_stage(t, stage, words, txt, field=None, regs=None, pred=None,
                seeds=range(NSEED)):
    agenda = []
    for si in seeds:
        st = stage % si if "%d" in stage else stage
        e = M5._ent(t, st, si, words, txt, field)
        if regs is not None:
            e["regs"] = list(regs)
        if pred:
            e["pred"] = pred
        agenda.append(e)
    return agenda


def build_channel(t):
    """i0-i4 rows on a staged template (channel word = t.channel_slot)."""
    ts = staged_clone(t, t.channel_slot, LSB_CELL)
    rv = st_source(ts, LSB_CELL)
    agenda = []
    fimms = G.imm_pattern(ts, "f")
    w = ts.words_with(fimms)
    txt = ts.check_point("i0", w, want_regs=ts.canon_regs)
    # i0: channel determinism (ref + repeat)
    agenda += build_stage(ts, "i0/ref", w, txt,
                          {"channel": True}, regs=M5.preload_distinct(),
                          seeds=[0],
                          pred={"kind": "ref", "store": "chan:" + t.variant})
    agenda += build_stage(ts, "i0/rep", w, txt,
                          {"channel": True, "repeat": True},
                          regs=M5.preload_distinct(), seeds=[0],
                          pred={"kind": "word_eq",
                                "ref": "chan:" + t.variant})
    # i1: law tier, campaign seeds
    if ts.staged_ok(fimms, w):
        agenda += build_stage(ts, "i1/s%d", w, txt, {"law_base": True})
    wz = ts.words_with(G.imm_pattern(ts, "z"))
    txtz = ts.check_point("i2", wz, want_regs=ts.canon_regs)
    agenda += build_stage(ts, "i2", wz, txtz, {"zero_imm": True})
    # i3: law grid over the staged cell
    zims = [0.0, 1.0] + [M5.IMM_W] * (len(ts.imms) - 2)
    wu = ts.words_with(zims)
    txtu = ts.check_point("i3", wu, want_regs=ts.canon_regs)
    if not ts.staged_ok(zims, wu):
        raise SystemExit("%s/i3: staged (Y=0,C=1) renders zero" % t.variant)
    for i, v in enumerate(U_GRID):
        e = build_stage(ts, "i3/u%d" % i, wu, txtu,
                        {"plane": v, "grid": "unity"},
                        regs=plane_preload(ts, v), seeds=[0])[0]
        e["pred"] = {"kind": "value", "v": f32(e["regs"][rv & 7])}
        e["fidelity"] = {"poked_exact": f32(v) == v,
                         "plane_reg": "r%d == D alias (seedD)" % rv}
        agenda.append(e)
    for i, v in enumerate(PLANE_LSB):
        e = build_stage(ts, "i3/l%d" % i, wu, txtu,
                        {"plane": v, "grid": "lsb"},
                        regs=plane_preload(ts, v), seeds=[0])[0]
        e["pred"] = {"kind": "value", "v": f32(e["regs"][rv & 7])}
        e["fidelity"] = {"poked_exact": f32(v) == v,
                         "note": "poke grid quantizes the requested LSB "
                                 "value; prediction rides the POKED value"}
        agenda.append(e)
    for i, c in enumerate(C_GRID):
        imms = [0.0, c] + [M5.IMM_W] * (len(ts.imms) - 2)
        wc = ts.words_with(imms)
        txtc = ts.check_point("i3/c%d" % i, wc, want_regs=ts.canon_regs)
        if not ts.staged_ok(imms, wc):
            raise SystemExit("%s/i3/c%d: staged C renders zero"
                             % (t.variant, i))
        e = build_stage(ts, "i3/c%d" % i, wc, txtc,
                        {"plane": 1.0, "C": c, "grid": "C"},
                        regs=plane_preload(ts, 1.0), seeds=[0])[0]
        e["pred"] = {"kind": "value",
                     "v": f32(f32(e["regs"][rv & 7]) * e["imms"][1])}
        agenda.append(e)
    # i4: ALL-ONES (K15) carve-out, recorded never gated
    nv = ts.kvals.get(15)
    if nv is not None:
        w2 = ts.words_with(fimms, nval=nv)
        txt2 = ts.check_point("i4/K15", w2)
        agenda += build_stage(ts, "i4/K15", w2, txt2,
                              {"K": 15, "ones": True},
                              regs=M5.preload_distinct(),
                              seeds=range(4))
    return agenda


def build_pair(tpls, fails):
    """q1: the r-suffix ROUND pair on the CLEAN wc3/wc3r construction.
    Cell roles decoded from the constructed templates (the preload
    mapping law, no template claims): wc3 canon = (D=r0, X=r0, K=r1),
    coefficient = the BASE (non-stageable) 32-bit imm; wc3r canon =
    (D=r0, X=r3, K=r1), coefficient = the STAGEABLE byte-8 imm. The
    r-suffix rides the coefficient LOCATION (+ the ld/st co pair).
    Pair families (K = r1 is the SAME register in both):
      s: campaign-seed preloads, "f" staging - coefficient UNMATCHED
         (wc3 = base value, wc3r = IMM_C) and X cells move (r0 vs
         r3): the informational family.
      m: seed preloads with the wc3r X cell preloaded at the wc3 X
         value (pre[r3] = pre[r0]) AND the wc3r coefficient imm
         staged AT THE wc3 RENDERED coefficient value: full
         coefficient match at equal operands.
      g: LSB-grid preloads (the grid rides K = r1: the D-last
         convention lands X = 7.0, exact under the staged Y) + the
         same coefficient match and X-cell preload.
    Every wc3r row is followed by a REPEAT (determinism control)."""
    agenda = []
    tc, tr = tpls[PAIR[0]], tpls[PAIR[1]]
    wc0 = tc.words_with(G.imm_pattern(tc, "f"))
    vals = _rendered_vals(tc.table, wc0)
    vcoef = vals[1]           # the rendered wc3 coefficient at base
    r3 = tr.canon_regs[1][0] & 7                 # wc3r X cell
    wc3_matched = [G.imm_pattern(tr, "f")[0], vcoef]

    def stage_pair(stage, pre, seed_idx=0, matched=False):
        wc = tc.words_with(G.imm_pattern(tc, "f"))
        wr = tr.words_with(list(wc3_matched) if matched
                           else G.imm_pattern(tr, "f"))
        try:
            txtc = tc.check_point(stage + "/wc3", wc)
            txtr = tr.check_point(stage + "/wc3r", wr)
        except SystemExit as exc:
            fails["q1/" + stage] = str(exc)
            return
        e = M5._ent(tc, stage + "/wc3", seed_idx, wc, txtc,
                    {"pair_stage": stage}, regs=pre)
        e["pred"] = {"kind": "ref", "store": "q:" + stage}
        agenda.append(e)
        e = M5._ent(tr, stage + "/wc3r", seed_idx, wr, txtr,
                    {"pair_stage": stage}, regs=pre)
        e["pred"] = {"kind": "word_eq", "ref": "q:" + stage,
                     "store": "qr:" + stage}
        if matched:
            rend = _rendered_vals(tr.table, wr)
            e["fidelity"] = {"coef_match_requested": vcoef,
                             "coef_match_rendered": rend[1],
                             "coef_match_exact": rend[1] == vcoef,
                             "note": "predictions ride the values "
                                     "ACTUALLY staged/poked"}
        agenda.append(e)
        e = M5._ent(tr, stage + "/rep", seed_idx, wr, txtr,
                    {"pair_stage": stage, "repeat": True}, regs=pre)
        e["pred"] = {"kind": "word_eq", "ref": "qr:" + stage}
        agenda.append(e)

    def xmatched(base):
        pre = list(base)
        pre[r3] = base[tc.canon_regs[1][0] & 7]   # wc3r X := wc3 X value
        return pre

    for si in range(NSEED):
        stage_pair("q1/s%d" % si, camp_seeds()[si], seed_idx=si)
    for si in range(NSEED):
        stage_pair("q1/m%d" % si, xmatched(camp_seeds()[si]), seed_idx=si,
                   matched=True)
    for gi, (x, k) in enumerate(M5.LSB_GRID[:4]):
        stage_pair("q1/g%d" % gi, xmatched(M5.grid_preload(tc, x, k)),
                   matched=True)
    return agenda


def attach_channels(tpls):
    """the FORK-A channels, from the recorded GATE search."""
    search = json.load(open(STAGES))
    for v in search.get("fork_targets") or []:
        if v in tpls:
            tpls[v].channel_slot = next(
                e["slot"] for e in search["classes"][v]["channel_hits"]
                if e["hits"])
    return search


def build(fails):
    table = isa.Table.load(quarantine="off")
    need = list(TARGETS) + list(PAIR) + list(M5.ANCH.values())
    tpls, tfails = G.templates(table, want=need)
    fails.update(tfails)
    search = attach_channels(tpls)
    agenda = []
    for v in TARGETS:
        if v not in tpls or not hasattr(tpls[v], "channel_slot"):
            continue                    # FORK B for this variant (recorded)
        agenda += build_channel(tpls[v])
    agenda += build_pair(tpls, fails)
    for e in agenda:
        screen(e["words"])
        assert len(e["words"]) <= 32, "stage cap %s" % e["id"]
    return agenda


# ------------------------------------------------------------------ fit
def i0_determinism(journal, agenda):
    ag = {e["id"]: e for e in agenda if e["stage"].startswith("i0/")}
    done = {}
    for line in open(journal):
        rec = json.loads(line)
        if rec.get("status") == "done" and rec.get("id") in ag:
            done[rec["id"]] = rec
    out = {}
    for eid, e in ag.items():
        v = e["variant"]
        rec = done.get(eid)
        d = out.setdefault(v, {})
        if rec:
            gi, gr = rec["out"][e["D"]]
            d[e["stage"]] = (gi, gr)
    for v, d in out.items():
        d["deterministic"] = (("i0/ref" in d and "i0/rep" in d)
                              and d["i0/ref"] == d["i0/rep"])
    return out


def i3_predictions(journal, agenda):
    ag = {e["id"]: e for e in agenda
          if e["stage"].startswith("i3/") and (e.get("pred") or {}).get(
              "kind") == "value"}
    done = {}
    for line in open(journal):
        rec = json.loads(line)
        if rec.get("status") == "done" and rec.get("id") in ag:
            done[rec["id"]] = rec
    out = {"match": 0, "diverge": 0, "pending": 0, "rows": {}}
    for eid, e in ag.items():
        rec = done.get(eid)
        if not rec:
            out["pending"] += 1
            continue
        obs = raw_value(rec["out"][e["D"]][1])
        hit = f3(obs) == f3(e["pred"]["v"])
        out["match"] += hit
        out["diverge"] += not hit
        out["rows"][eid] = {"pred": e["pred"]["v"], "obs": obs,
                            "match": hit}
    return out


def q1_verdict(journal, agenda):
    """the clean-pair readout (pre-registered branches (a)/(b)/(c) +
    (d-first) + (e) - the r1_verdict shape on the wc3/wc3r sides."""
    ag = {e["id"]: e for e in agenda
          if e["stage"].split("/")[0] == "q1"}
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
    out = {"points": {}, "identical": 0, "diverged": 0, "pending": 0,
           "contaminated": 0}
    for st, d in sorted(pts.items()):
        p = out["points"][st] = dict(d)
        if d.get("wc3r") is not None and d.get("rep") is not None:
            p["deterministic"] = d["wc3r"] == d["rep"]
            if not p["deterministic"]:
                out["contaminated"] += 1
        if d.get("wc3") is not None and d.get("wc3r") is not None \
                and p.get("deterministic"):
            p["word_equal"] = d["wc3"][1] == d["wc3r"][1]
            out["identical"] += p["word_equal"]
            out["diverged"] += not p["word_equal"]
        if d.get("wc3") is None or d.get("wc3r") is None:
            out["pending"] += 1

    def fam(tag):
        return [p for k, p in out["points"].items()
                if k.split("/")[1].startswith(tag)]

    def complete(ps):
        return ps and all("word_equal" in p for p in ps)

    def all_eq(ps):
        return complete(ps) and all(p["word_equal"] for p in ps)

    seed_m, grid, seed_u = fam("m"), fam("g"), fam("s")
    out["repr_variance_points"] = [
        k for k, p in out["points"].items()
        if p.get("wc3r") and p.get("rep")
        and p["wc3r"][0] == p["rep"][0] and p["wc3r"][1] != p["rep"][1]]
    # pair-level representation-only divergences: IEEE words equal, RAW
    # words diverge (the standing mirror lesson: representation first)
    out["pair_repr_only"] = [
        k for k, p in out["points"].items()
        if p.get("wc3") and p.get("wc3r") and p.get("deterministic")
        and p["wc3"][0] == p["wc3r"][0] and p["wc3"][1] != p["wc3r"][1]]
    if out["contaminated"]:
        out["verdict"] = ("(d) %d pair point(s) NON-DETERMINISTIC under "
                          "repeat: the pair is program-dependent (the "
                          "VERIFIED contamination law) - the round test "
                          "is FORMALLY VOID on the pair, recorded"
                          % out["contaminated"])
    elif all_eq(seed_m) and all_eq(grid):
        out["verdict"] = ("(a) matched dest WORDS identical at every "
                          "deterministic point: `r` is NOT a round at "
                          "the dest (source-select reading survives; "
                          "the round axis stays shared-mode)")
    elif all_eq(seed_m) and complete(grid) and not all_eq(grid):
        out["verdict"] = ("(b) matched seed points identical, LSB-grid "
                          "points DIVERGE: ROUND CONFIRMED (new profile "
                          "axis; lattice rounded_mode collapses 6 -> 1)")
    elif complete(seed_m) and not all_eq(seed_m) and all_eq(grid):
        out["verdict"] = ("(c-obs) seed-matched points divergent, LSB-"
                          "grid identical: recorded anomaly (investigate; "
                          "representation-only divergences: %s)"
                          % (out["pair_repr_only"] or "none"))
    elif complete(seed_m) and not all_eq(seed_m) and complete(grid) \
            and not all_eq(grid):
        src = [k for k in out["points"]
               if out["points"][k].get("word_equal") is False]
        out["verdict"] = ("(e) matched points DIVERGE at seeds AND at "
                          "the LSB grid (%d points): at identical "
                          "staging the dests differ: the r-suffix moves "
                          "the coefficient SOURCE at the dest even on "
                          "the clean pair; round remains unseparated on "
                          "this pair (representation-only divergences: "
                          "%s)" % (len(src), out["pair_repr_only"]
                                   or "none"))
    else:
        out["verdict"] = ("partial data: %d pending pair points"
                          % out["pending"])
    return out


def report(outpath):
    agenda = json.load(open(AGENDA))
    staged = json.load(open(STAGES))["fork_targets"]
    core = [e for e in agenda if not e["stage"].startswith("q1")]
    M5.BASE_STAGES = ("i0", "i1", "i2")
    M5.EXTRA_STAGES = ("i3",)
    M5.FIELD_STAGES = ("i4",)
    cells = M5.cells_gate(JOURNAL, core)
    det = i0_determinism(JOURNAL, agenda)
    i3 = i3_predictions(JOURNAL, agenda)
    gates, gated = {}, {v: cells[v] for v in cells if v in staged}
    plane_atoms = {}
    for v in staged:
        t_atoms = {"mac_p1p2c0y": "r0", "mac_p1p2c2r": "r0"}[v]
        shapes = gated.get(v, {}).get("measured_shapes", [])
        plane_atoms[v] = any(re.search(r"(^|\*)%s(\*|$)" % t_atoms, sh)
                             for sh in shapes)
        g = gated.get(v, {})
        gates[v] = {
            "deterministic": det.get(v, {}).get("deterministic"),
            "injection_shape": plane_atoms[v],
            "measured_gate": (bool(g.get("measured_gate"))
                              and det.get(v, {}).get("deterministic")
                              is True and plane_atoms[v]),
            "exact_gate": bool(g.get("exact_gate")) and i3["diverge"] == 0
                          and i3["match"] > 0,
        }
    q1 = q1_verdict(JOURNAL, agenda)
    print("-- channel determinism --", det)
    print("-- i3 staged-cell predictions --",
          {k: i3[k] for k in ("match", "diverge", "pending")})
    print("-- r-suffix clean pair --", q1["verdict"])
    verdict = {
        "targets": TARGETS, "fork_targets": staged,
        "gate": {"acceptance": ACCEPTANCE,
                 "stagesearch": STAGES},
        "cells": cells, "gates": gates,
        "i3_predictions": i3, "r_suffix_clean_pair": q1,
        "gate_note": "intersection form; seedD refutation VACUOUS where "
                     "D is a rendered operand (both targets: plane == "
                     "rV == D alias, recorded); ALL-ONES (i4) recorded "
                     "carve-outs, never gated; divergent i0 repeats "
                     "CONTAMINATE the variant's channel verdicts; "
                     "family-split promotion, full protocol",
        "next": []      # filled after the window from the fitted evidence
    }
    json.dump(verdict, open(outpath, "w"), indent=1)
    print("gates:", gates, "\n->", outpath)
    return 0


# ---------------------------------------------------------------- smoke
def selftest():
    fails = {}
    agenda = build(fails)
    seen = set()
    tpls, _ = G.templates(isa.Table.load(quarantine="off"),
                          want=list(TARGETS) + list(PAIR))
    attach_channels(tpls)
    for e in agenda:
        key = tuple(e["words"])
        if key in seen:
            continue
        seen.add(key)
        t = tpls[e["variant"]]
        if e["stage"].startswith("i"):
            t = staged_clone(t, t.channel_slot, LSB_CELL)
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
          "co-unit text INVARIANT at every point, scratch cells only, "
          "dead writes only, poison-clean" % len(seen))
    # fit smoke: synthetic two_product world over the staged rows
    import struct as _st
    jp = "/tmp/opencode/macp6_synth_two_product.jsonl"
    with open(jp, "w") as f:
        for e in agenda:
            if e["stage"].startswith("q1"):
                continue
            seed = e["regs"]
            y = e["imms"][0] if e["imms"] else 0.0
            c = e["imms"][1] if len(e["imms"]) > 1 else 0.0
            x = seed[e["ops"][0]["reg"] & 7]
            k = seed[e["ops"][-1]["reg"] & 7]
            pred = f32(f32(x * y) + f32(k * c))
            gi = _st.unpack("<I", _st.pack("<f", pred))[0]
            try:
                from gen_probe_macp2 import raw_encode
                gr = raw_encode(pred)
            except ValueError:
                gr = 0
            out = [[0, 0] for _ in range(8)]
            out[e["D"]] = [gi, gr]
            f.write(json.dumps({"id": e["id"], "status": "done",
                                "seed": seed, "out": out}) + "\n")
    M5.BASE_STAGES = ("i0", "i1", "i2")
    M5.EXTRA_STAGES = ("i3",)
    M5.FIELD_STAGES = ("i4",)
    core = [e for e in agenda if not e["stage"].startswith("q1")]
    cells = M5.cells_gate(jp, core)
    print("fit-machinery smoke (two_product world):",
          {v: d["measured_gate"] for v, d in cells.items()
           if v in TARGETS})
    print("construction fails:", fails if fails else "none")
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--stagesearch", action="store_true")
    a = ap.parse_args()
    if a.stagesearch:
        stagesearch(STAGES)
        return 0
    if a.selftest:
        sys.exit(selftest())
    if a.report:
        sys.exit(report(VERDICT))
    fails = {}
    agenda = build(fails)
    json.dump(agenda, open(AGENDA, "w"), indent=1)
    per = collections.Counter(e["stage"].split("/")[0] for e in agenda)
    print("agenda:", dict(per), "->", len(agenda), "entries ->", AGENDA)
    print("construction fails:", fails if fails else "none")
    return 0


if __name__ == "__main__":
    main()
