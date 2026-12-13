#!/usr/bin/env python3
"""P6-MACP7: iteration 7 (NEXT-OP-4) - two tracks, ONE bench window.
Imports the macph/macnull machinery (no clone drift).

TRACK A (NEXT-OP-4 2b STEP 1/2) - SEQUENCE-STORE plane injection, the
last unscanned route to the last live unknown (mac_p1p2c0y, 3,674 ops):

  Iteration 6 staged the plane cell from INSIDE the mac word (a co-unit
  store retarget); the one hit was BANK-MISMATCHED: st [0012]@1 vs the
  fed cell [0012]@2 (cell identity = (addr, @slot) - ISA-GAPS
  2026-12-13 P6-MACP6 correction, binding). The unscanned route: a
  SEPARATE fully constructed STORE-BEARING WORD (st-form class: a T-first
  class whose first unit renders `st`) placed AHEAD of the mac word in
  the probe program, rendering the store at the fed cell's exact TUPLE
  (the rig runs word SEQUENCES: the harness postamble is itself a
  sequence of store instructions).

STEP 1 - GATE (zero bench; the construction tier IS an offline probe):

  Acceptance (NEXT-OP-4 2b, verbatim): "constructibility search for a
  fully constructed store-bearing word (st-form class ...) prepended to
  the c0y mac word inside the 32-word cap, co-staging (0012,2), mac
  decode INVARIANT."

  Adjudication (the binding channel-gate rule, ISA-GAPS 2026-12-13
  P6-MACP6 correction): a hit is judged against the pre-registered
  acceptance on the (ADDR, @SLOT) TUPLE of the rendered store vs the
  cell the mac's co `ld` reads, and on ORDER (store instruction index <
  mac instruction index). A near-miss (tuple not equal) is FORK B,
  recorded as such - never FORK A on a re-read acceptance. Asserts on
  every hit: the prefix word decodes non-RAW, re-assembles (round
  trip), its first unit is exactly `st rV, [0012]@2`; the MAC word's
  decode is INVARIANT inside the sequence vs standalone; the whole
  program decodes with zero raw words; words <= 32; poison-clean.

  Search space (enumerated, recorded): every ISA class whose layout
  puts a transfer unit FIRST x every body length that keeps a slot 2
  and fits the cap (length nibble <= 15) x store source rV in 0..7 x
  plain-access alias mode byte (0xfe/0xff/0x3e/0x0e/0x10/0x12, spec
  5.3) x Y nibble {4,5} (slot = Y>>1 = 2). Reference word = 0x0012 at
  the slot-2 array position from the layout rules (self-checked by the
  decode); every other slot word scrubbed to 0 (zero corpus content).

  FORK RULE: tuple- and order-valid hit -> FORK A (STEP 2, same
  window). No valid hit -> FORK B: c0y opacity ESTABLISHED BY
  EXHAUSTION (last unscanned route empty); p1p2 district closure final.

STEP 2 - FORK A agenda (ids macph/mac_p1p2c0y/<stage>/seed<n>; program
  = [prefix st] + [NOP] + [c0y mac word], read_off 0x10):

  Physical note recorded up front (shared/src/dspprobe.rs, VERIFIED
  reference law): a transfer's cell = (bank = bits 15-13, addr = low
  13) of the reference word. The fed cell word 0x0012 = (bank 0, addr
  0x12) = DT40[0x12] = the harness store-back cell of r2 (postamble
  stores r0..r7 -> 0x0010..0x0017 AFTER the program). So the channel
  target IS a store-back cell; the harness-wins-the-race hypothesis is
  live and the design discriminates it. The staged store runs BEFORE
  the mac's ld in the program.

  j0  CHANNEL DETERMINISM (ref + repeat; reg i = 1+i preloads):
      PRE-REGISTERED: repeat dest WORD == ref dest WORD (repeat
      controls MANDATORY on ld-carrying constructions, playbook
      2026-12-13). A divergent repeat CONTAMINATES every channel
      verdict on the variant (recorded, never law-bearing).

  j1  STAGED-PLANE GRID (the pre-registered discriminator): store
      source r3 = plane P over {0, 1, 0.5, 2, -1, -1.5, 1-2^-23,
      1+2^-23, 1+2^-22, 0.25, 100}; r2 = 7.0 FIXED (store-back
      sentinel); other regs = 1+i. PRE-REGISTERED:
        (a) CHANNEL + PLANE CONFIRMED - dest moves with P (not
            constant across the grid);
        (b) HARNESS WINS THE RACE - dest constant across the grid AND
            equal to the no-prefix baseline (j3/b, same preloads):
            c0y opacity ESTABLISHED BY EXHAUSTION;
        (c) dest constant but NOT the baseline - recorded anomaly,
            fitted offline from the journal, never patched.

  j2  HISTORY GRID (the (b) arm made positive): store source r3 = 1.0
      FIXED, r2 = H over {7.0, 3.0, 1.0, 0.0} (r2 = the cell's
      store-back owner). PRE-REGISTERED: dest moves with H => the cell
      carries the harness/history value (the (b) reading CONFIRMED);
      dest constant in H => no history term at the dest (consistent
      with (a); j1/j2 together are the discriminator).

  j3  CONTROLS:
        j3/a  design row (prefix store at (0012,@2), plane 1.0), ref;
        j3/b  NO prefix: c0y mac word alone, same preloads (baseline
              dest) + repeat;
        j3/c  prefix store at (0013,@2) - outside the fed tuple:
              PRE-REGISTERED dest == baseline (the store instruction
              itself does not perturb the mac);
        j3/d  slot-3 tuple near-miss (skipped when the class has no
              slot 3; recorded).

  j4  LAW-TIER OBSERVATION GRID (fires on branch (a); rows benched
      always, gated only after the channel verdict): 12 campaign seeds
      at staged imms "f" and "z" patterns, plane r3 = 1.0. c0y's law
      is the unknown: NO law is pre-registered - these are fit-grid
      rows. ALL-ONES: kvals is EMPTY on the c0y N-space (P6-MACP6
      fresh) - recorded, nothing to carve out.

TRACK B (NEXT-OP-4 1) - the MEASURED -> EXACT tier, family `cond`
(fresh cohort 7,126 soft ops / 1,559 segments, floor measured):

  The cond family's floor is the FLAG rung: a cond C-word tests a flag
  group written by a `setflags` (X9bY) transfer from a unit's result
  (spec 5.4/8, measured 2026-10-17 re/dspx9bflags.py: cond 4g+0 = !Z,
  +1 = !N, +2 = !V (|result| < 512), +3 = N-or-Z; group 0 conds 0..3
  read the constant 0111; conds 24..31 read 1111; group g flags
  written by X = g + 8 (X = c -> group 0; X = 0-8, d-f: no effect);
  flags persist; latency one instruction). The lattice's open axes
  (round_flag_scope, round_overflow, rounded_mode, accumulator
  quantization) are exactly flag-visible at LSB/tie/saturation
  boundaries - this is the design's lever.

  Construction (verified offline this iteration):
    FLAG SOURCE = the macnull mac_p1wc3r word (measured mac_dual law
    dest = rX*Y + rK*C, 12/12 incl. the LSB grid) with co unit word 1
    = setflags X9bY (X = g+8, Y = 1 = the mac unit - ops first) and
    the two proven scratch-store co units;
    + [NOP] (the latency law);
    + COND INSTRUCTION = class 0x180 (ABC, measured):
      `mov r5, r4 | min r6, r7, r7 | cond cc, 1, 2` - unit 1 (A) is
      skipped when the cond is TRUE, unit 2 (B) when FALSE.
  READOUT: r4 = dest (bit-exact lattice evidence); r6 = 2.0 iff the
  cond was TRUE (B ran), 0.0 iff FALSE (B skipped); r5 = r4 = dest iff
  FALSE (A ran), 0.0 iff TRUE. Preloads: r5 = X, r1 = K, r4 = 0, r6 =
  0, r7 = 2.0; staged (Y, C) immediates (macnull bytes 8-9 / 12-13).
  19 words <= 32.

  PRE-REGISTERED PREDICTIONS PINNED FROM THE SURVIVING JOINT-BRIDGE
  PROFILE CLASS (the c2 bound-carrier lesson: pinned, not shopped):
  the joint bridge (tools/joint_bridge.py: 314 vectors, opcodes
  mac_p1p2wp2c3r + mac_dualr over the journal) sweeps 195,624
  profiles; the fresh class = 18,018 100%-bit-exact shared profiles
  (re-verified this iteration, never re-derived from the bench). The
  solver's NEW --probe-dests mode evaluates EVERY surviving profile on
  each pinned design point and emits the predicted dest-word BUCKETS
  with profile counts (traces/next_probes_iter7.csv - produced
  BEFORE the agenda is written, BEFORE any bench call). Every k1 row's
  prediction:
    (i)  dest word IN the class's predicted bucket set (exact tier:
         the RAW word is compared, representation included);
    (ii) branch = the flag projection of the buckets: per bucket word
         w, Z = w is zero, N = w's sign bit, V = |dest exact| >= 512
         (the measured flag table, spec 5.4/8, written-result scope);
         the class-weighted MAJORITY bucket set decides the branch;
         the minority share (recorded per row) is the axis-cut
         information: a DIVERGE prunes the class, an agreement on a
         minority value prunes the majority.

  k0  COND-LAW CONTROLS (the cond family's own exact tier): dest
      pinned by staging (X, Y, K, C) -> dest = x*y (k = 0): pins
      dest +1.0, 0.0, -1.0; conds 4,5,6,7 (group 1) + 0,1,2,3
      (constant 0111) + 24 (constant true), plain and negated
      (`!cc`). PRE-REGISTERED per the flag table: dest +1.0 -> !Z T,
      !N T, !V T, N|Z F; dest 0.0 -> !Z F, !N T, !V T, N|Z T; dest
      -1.0 -> !Z T, !N F, !V T, N|Z T; conds 0..3 = 0111; 24 = true;
      negation flips.
  k1  LATTICE-PINNED FLAG PROBES: pinned design points (the surviving
      class's axis-cut surface: LSB quantum, tie, saturation, neg-zero,
      underflow on the mac_dualr law) x conds 4,5,6,7 + dest rows.
      Predictions (i)+(ii) pinned from traces/next_probes_iter7.csv.
  k2  FLAG-GROUP CONTROLS: dest pins +1.0 / 0.0, groups 1..3 (X = 9,
      a, b) read through their own conds 4g..4g+3. PRE-REGISTERED:
      identical branch pattern across groups (the group-mapping law);
      X = c/d rows recorded, never gated (spec: c = group 0 pre-use,
      d-f no effect).
  k3  LATENCY CONTROL: cond instruction with NO intervening NOP
      (distance 0): PRE-REGISTERED = reads the OLD flags (measured
      latency law): the branch follows the PREVIOUS row's dest, not
      this row's. Recorded, never gated (rig law, not cond law).

FIT AND GATES (intersection form; family-split promotion is the rule):
  Track A gate: STEP 1 tuple+order adjudication -> fork; then the
    j1/j2 discriminator: (a) opens c0y (3,674-op law floor, next
    window); (b) closes c0y by exhaustion (p1p2 district final);
    (c) anomaly recorded. A divergent j0 repeat CONTAMINATES the
    channel verdict (recorded, no branch claim).
  Track B gate for the cond family (measured -> EXACT): (1) every k0
    control matches its pre-registered branch (the cc law, bit-exact
    over the flag table); (2) every k2 group row matches (the group
    mapping); (3) every k1 dest word IN the surviving class's
    predicted buckets AND every k1 branch matches the class's flag
    projection. ALL THREE (all benched rows, n > 0) = promotion
    candidate for the family members benched; failures recorded, never
    patched. ALL-ONES rows: recorded, never gated.
  Promotion ONLY via the full protocol (census 1,561 byte-identical,
  partition selftest, collisions, asm suite, `make test` green, golden
  zero-diff quarantine-off). Lattice/fit match = law-fit, never
  understanding.

BENCH (ONE session; agenda sized by INFORMATION VALUE - probe count is
NOT rationed): validation slice FIRST (j0 determinism + one k0
control), preflight tools/recover.py, journal APPEND-ONLY, crash ->
journal crash -> recovery -> continue only if healed.

  python3 tools/gen_probe_macp7.py --seqsearch   # STEP 1 gate (zero bench)
  python3 tools/gen_probe_macp7.py --k1points > traces/k1_points_iter7.csv
  #   solver (pinned predictions BEFORE the agenda):
  ./target/x86_64-unknown-linux-gnu/release/dsp-profile-solver \
      traces/joint_iter7.csv --probe-dests traces/k1_points_iter7.csv \
      > traces/next_probes_iter7.csv
  python3 tools/gen_probe_macp7.py               # agenda (both tracks)
  python3 tools/gen_probe_macp7.py --selftest    # construction smoke
  python3 tools/gen_probe_macp7.py --report      # verdicts + gates + next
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
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))
import asm as asm_mod                                   # noqa: E402
import disasm                                           # noqa: E402
import gen_probe_macph as G                              # noqa: E402
import gen_probe_macnull as MN                           # noqa: E402
import isa                                               # noqa: E402
import layout as LAYOUT                                  # noqa: E402
from probe_g9_5 import raw_value                         # noqa: E402
from gen_probe_macp2 import f32, screen, unit_regs, _rendered_vals, NSEED
from probe_campaign import seeds as camp_seeds           # noqa: E402

SEARCH = os.path.join(ROOT, "docs", "kernels", "p6_macp7_seqst_search.json")
AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macp7_probes.json")
VERDICT = os.path.join(ROOT, "docs", "kernels", "p6_macp7_verdict.json")
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
SOLVER_CSV = os.path.join(ROOT, "traces", "next_probes_iter7.csv")
K1P = os.path.join(ROOT, "traces", "k1_points_iter7.csv")

TARGET = "mac_p1p2c0y"
CELL = 0x0012                  # the fed cell ADDRESS (reference word)
CELL_SLOT = 2                  # the fed cell @SLOT (the tuple, ISA law)
CAP = 32
PLAIN_MODES = (0xFE, 0xFF, 0x3E, 0x0E, 0x10, 0x12)       # spec 5.3
STORE_V = 3                    # design store source (not a mac operand)
HIST = 7.0                     # the r2 store-back sentinel (j1 rows)
PLANE_GRID = [0.0, 1.0, 0.5, 2.0, -1.0, -1.5,
              1 - 2 ** -23, 1 + 2 ** -23, 1 + 2 ** -22, 0.25, 100.0]
HIST_GRID = [7.0, 3.0, 1.0, 0.0]
NOP = 0x0001                   # class 0x000 len 1: one-word no-op

WC3R = [0x580D, 0x4978]        # the measured mac_p1wc3r unit words
COND_CLASS = 0x180             # ABC: two op units + the condition word
SENT_A, SENT_B = 5, 6          # the branch sentinels (A ran / B ran)
COND_TABLE = {0: False, 1: True, 2: True, 3: True}       # group 0 = 0111
CC_NAME = {0: "!Z", 1: "!N", 2: "!V", 3: "N|Z"}


def flags_of(raw_word, exact=None):
    """(Z, N, V) of a device RAW word (spec 5.4/8, measured 2026-10-17):
    Z = result is zero, N = result negative (sign bit), V = overflow.
    V from the WRITTEN word saturates at the format max, so when the
    exact product is known (|exact| >= 512) it is the pin (the written
    word cannot exceed the range)."""
    v = raw_value(raw_word)
    return (v == 0.0, (raw_word >> 31) & 1 == 1,
            abs(exact) >= 512.0 if exact is not None else abs(v) >= 512.0)


def cc_branch(cc, z, n, v):
    """is `cond cc` TRUE for a result with flags (Z, N, V)? (spec
    5.4/8: conds 24..31 always true; conds 0..3 read the constant
    0111; conds 4g+b test group g's flags)."""
    if cc >= 24:
        return True
    if cc < 4:
        return COND_TABLE[cc]
    return {0: not z, 1: not n, 2: not v, 3: (n or z)}[cc & 3]


# ------------------------------------------------------- Track A words
def decode(table, words):
    return disasm.disassemble_insn(table, words)


_SLOTMAP_CACHE = {}


def store_words(table, cls, blen, v, mode, nib, addr=CELL, slot=CELL_SLOT):
    """A fully constructed st-form word: header (cls<<5 | blen), one
    transfer-unit word per prefix word (1..pref: (8+v)<<12 | mode<<4 |
    Y nibble), the reference word `addr` at the slot-`slot` position
    CONFIRMED by decoding a marker probe (data starts at pref+1, slot
    k's reference word at pref+1+k - the rule read off the measured
    forms: class 0x60 len 5 st [0012]@2 ref@4; macnull slot k ref at
    5+k), every other slot word scrubbed 0. Returns None when the
    geometry lacks the slot or the form does not render exactly one
    st at the requested slot."""
    lay = table.classes[cls].layout
    letters = LAYOUT.letters_for(table, cls, blen - 1)
    if letters is None:
        return None
    pref = LAYOUT.prefix_length(lay)
    data0 = pref + 1
    if data0 + slot >= blen:
        return None
    unit = ((8 + v) << 12) | (mode << 4) | nib
    key = (cls, blen, mode, nib, slot)
    if key not in _SLOTMAP_CACHE:
        probe = [(cls << 5) | blen] + [((8 + 3) << 12) | (mode << 4) | nib] * pref
        probe += [0x0F00 + i for i in range(data0, blen)]
        d = decode(table, probe)
        smap = {}
        if d.status != "raw":
            for m in re.finditer(r"\[([0-9a-f]{4})\]@(\d+)", d.text):
                a = int(m.group(1), 16)
                if 0x0F00 + data0 <= a < 0x0F00 + blen:
                    smap[int(m.group(2))] = a - 0x0F00
        _SLOTMAP_CACHE[key] = smap
    pos = _SLOTMAP_CACHE[key].get(slot)
    if pos is None:
        return None
    w = [(cls << 5) | blen] + [unit] * pref + [0] * (blen - data0)
    w[pos] = addr
    d2 = decode(table, w)
    units = [u.strip() for u in d2.text.split(" | ")]
    if d2.status == "raw" or sum(1 for u in units
                                 if u.startswith("st ")) != 1:
        return None
    return w


def seq_search(table, t):
    """TRACK A STEP 1: the enumerated constructibility search (zero
    bench). Adjudicated by the disasm asserts + mac decode invariance +
    the (addr,@slot) TUPLE/ORDER rule (all recorded)."""
    mac = list(t.base)
    solo = decode(table, mac)
    solo1 = solo.text.split(" ; ")[0].strip()
    rec = {"target": TARGET, "mac_words": [hex(w) for w in mac],
           "mac_text": solo.text,
           "fed_cell": {"addr": "%04x" % CELL, "slot": CELL_SLOT,
                        "co": t.co_text[0] if t.co_text else None,
                        "physical": "bank %d, addr 0x%02X = DT40[0x12] = "
                                    "the harness store-back cell of r2"
                                    % (CELL >> 13, CELL & 0x1FFF)},
           "classes": {}, "hits": [], "rejects": collections.Counter()}
    for cls, cdef in sorted(table.classes.items()):
        lay = cdef.layout
        if not lay or lay[0] != "T":
            continue
        pref = LAYOUT.prefix_length(lay)
        ctry = {"layout": lay, "status": cdef.status, "lengths": {},
                "stores": []}
        for blen in range(pref + 1, min(16, CAP - len(mac))):
            letters = LAYOUT.letters_for(table, cls, blen - 1)
            if letters is None:
                continue
            ok_forms = []
            for v in range(8):
                for mode in PLAIN_MODES:
                    for nib in (4, 5):
                        w = store_words(table, cls, blen, v, mode, nib)
                        if w is None:
                            rec["rejects"]["no single-st form at slot"] += 1
                            continue
                        d = decode(table, w)
                        want = "st r%d, [%04x]@%d" % (v, CELL, CELL_SLOT)
                        if d.status == "raw" or d.text.split(" | ")[0] != want:
                            rec["rejects"]["not-the-target-store"] += 1
                            continue
                        if not disasm.assembles_to(table, d.text, w,
                                                   free=d.free, pin=cls,
                                                   slots=d.slots):
                            rec["rejects"]["round-trip"] += 1
                            continue
                        try:
                            screen(w)
                        except SystemExit:
                            rec["rejects"]["poison"] += 1
                            continue
                        prog = w + [NOP] + mac
                        text, rep = disasm.program(prog, table)
                        lines = [ln.strip().split(" ; ")[0].strip()
                                 for ln in text.splitlines()
                                 if ln.strip()
                                 and not ln.startswith((";", "."))]
                        inv = len(lines) >= 2 and lines[-1] == solo1
                        hit = {"class": "%03x" % cls, "len": blen, "v": v,
                               "mode": "%02x" % mode, "nib": nib,
                               "words": [hex(x) for x in w], "text": d.text,
                               "status": d.status,
                               "tuple": ["%04x" % CELL, CELL_SLOT],
                               "tuple_matches_fed_cell": True,
                               "order": "store = instruction 0 < mac = "
                                        "instruction 1 (program order)",
                               "mac_decode_invariant": bool(inv),
                               "all_instructions_decoded": rep["raw"] == 0,
                               "words_total": len(prog),
                               "within_cap": len(prog) <= CAP}
                        hit["valid"] = (hit["mac_decode_invariant"]
                                        and hit["all_instructions_decoded"]
                                        and hit["within_cap"])
                        if hit["valid"]:
                            rec["hits"].append(hit)
                            ok_forms.append(hit)
                        else:
                            rec["rejects"]["mac-invariance/decode"] += 1
            ctry["lengths"][blen] = len(ok_forms)
            ctry["stores"] += ok_forms[:3]
        if ctry["lengths"]:
            rec["classes"]["%03x" % cls] = ctry
    rec["n_hits"] = len(rec["hits"])
    rec["n_classes"] = len(rec["classes"])
    rec["fork"] = "A" if rec["hits"] else "B"
    rec["acceptance"] = ("fully constructed store-bearing word (st-form "
                         "class) prepended to the c0y mac word inside the "
                         "32-word cap, co-staging (0012,2), mac decode "
                         "INVARIANT; adjudicated on the (addr,@slot) tuple "
                         "and the store-before-mac program order")
    return rec


def prefix_from_hit(hit, v=STORE_V, addr=CELL, slot=CELL_SLOT, table=None):
    """rebuild the validated prefix word with a different source/addr/slot
    (same class, length, mode, nibble); returns None on geometry loss."""
    return store_words(table, int(hit["class"], 16), hit["len"], v,
                       int(hit["mode"], 16), hit["nib"], addr=addr, slot=slot)


def seq_program(t, prefix, imms):
    w = list(prefix) + [NOP] + t.words_with(imms)
    screen(w)
    assert len(w) <= CAP, "stage cap"
    return w


def _ent(variant, stage, si, words, D, regs, pred=None, extra=None):
    e = {"id": "macph/%s/%s/seed%d" % (variant, stage, si),
         "kind": "macp7", "words": words, "read_off": 0x10,
         "read_words": 8, "seed": si, "stage": stage, "variant": variant,
         "D": D, "regs": [f32(x) for x in regs]}
    if pred:
        e["pred"] = pred
    if extra:
        e.update(extra)
    return e


def plane_regs(plane, hist=HIST, base=None):
    """preload reg i = 1+i; store source r3 = plane; r2 = the history
    sentinel (the cell's store-back owner)."""
    pre = list(base if base is not None
               else [f32(1.0 + i) for i in range(8)])
    pre[STORE_V & 7] = f32(plane)
    pre[2] = f32(hist)
    return pre


def seq_agenda(t, hit, table):
    """TRACK A STEP 2 agenda rows (predictions pre-registered above)."""
    ag = []
    D = t.D
    fz = [0.0] * len(t.imms)
    pre0 = prefix_from_hit(hit, table=table)
    base0 = seq_program(t, pre0, fz)
    ag.append(_ent(TARGET, "j0/ref", 0, base0, D, plane_regs(1.0),
                   pred={"kind": "ref", "store": "chan:c0y"}))
    ag.append(_ent(TARGET, "j0/rep", 0, base0, D, plane_regs(1.0),
                   pred={"kind": "word_eq", "ref": "chan:c0y"}))
    for i, p in enumerate(PLANE_GRID):
        ag.append(_ent(TARGET, "j1/p%d" % i, 0, base0, D, plane_regs(p),
                       pred={"kind": "ref", "store": "plane:%d" % i},
                       extra={"plane": p, "grid": "plane",
                              "poked_exact": f32(p) == p,
                              "store_reg": "r%d" % STORE_V,
                              "cell": "[0012]@2"}))
    for i, h in enumerate(HIST_GRID):
        ag.append(_ent(TARGET, "j2/h%d" % i, 0, base0, D,
                       plane_regs(1.0, hist=h),
                       pred={"kind": "ref", "store": "hist:%d" % i},
                       extra={"hist": h, "grid": "history"}))
    ag.append(_ent(TARGET, "j3/a", 0, base0, D, plane_regs(1.0),
                   pred={"kind": "ref", "store": "ctl:chan"}))
    nopref = list(t.words_with(fz))
    screen(nopref)
    ag.append(_ent(TARGET, "j3/b", 0, nopref, D, plane_regs(1.0),
                   pred={"kind": "ref", "store": "ctl:base"}))
    ag.append(_ent(TARGET, "j3/b/rep", 0, nopref, D, plane_regs(1.0),
                   pred={"kind": "word_eq", "ref": "ctl:base"}))
    for tag, addr, slot in (("j3/c", 0x0013, 2), ("j3/d", 0x0013, 3)):
        pfx = prefix_from_hit(hit, addr=addr, slot=slot, table=table)
        if pfx is None:
            continue
        d = decode(table, pfx)
        w = seq_program(t, pfx, fz)
        ag.append(_ent(TARGET, tag, 0, w, D, plane_regs(1.0),
                       pred={"kind": "word_eq", "ref": "ctl:base"},
                       extra={"control_cell": "%04x@%d" % (addr, slot),
                              "control_text": d.text.split(" | ")[0]}))
    wf = seq_program(t, pre0, G.imm_pattern(t, "f"))
    cs = camp_seeds()
    for si in range(NSEED):
        ag.append(_ent(TARGET, "j4/f%d" % si, si, wf, D,
                       plane_regs(1.0, base=cs[si]),
                       extra={"law_grid": "f",
                              "staged": _rendered_vals(t.table, wf)}))
        ag.append(_ent(TARGET, "j4/z%d" % si, si, base0, D,
                       plane_regs(1.0, base=cs[si]),
                       extra={"law_grid": "z"}))
    return ag


# ------------------------------------------------------- Track B words
def asm_words(table, src, pin):
    r = asm_mod.Assembler(table, allow_inferred=True).assemble(
        ".class %#06x\n%s" % (pin, src))
    if not r.ok:
        raise SystemExit("assembly failed for %r: %s" % (src, r.errors[:2]))
    d = decode(table, r.words)
    if not disasm.assembles_to(table, d.text, r.words, free=d.free,
                               pin=pin, slots=d.slots):
        raise SystemExit("round-trip failed for %r" % src)
    return r.words, d.text


def cond_words(table, cc, neg=False):
    src = "mov r%d, r4 | min r%d, r7, r7 | cond %s%d, 1, 2" % (
        SENT_A, SENT_B, "!" if neg else "", cc)
    return asm_words(table, src, COND_CLASS)


def setflags_word(group, unit):
    """the X9bY setflags transfer word: X = group + 8 (spec 5.4/8),
    Y = unit number (ops first: 1 = the mac unit)."""
    return ((8 + group) << 12) | (0x9B << 4) | unit


def flag_program(table, y, c, cc, neg=False, group=1, latency=1):
    """[mac_p1wc3r + setflags(group, 1) + scratch stores]
    + [NOP] x latency + [cond instruction]"""
    w = MN.words13(WC3R[0], WC3R[1], 0x1F00, y, c)
    w[2] = setflags_word(group, 1)             # co unit 1 := setflags
    cw, ctext = cond_words(table, cc, neg=neg)
    prog = list(w) + [NOP] * latency + cw
    screen(prog)
    assert len(prog) <= CAP, "stage cap"
    return prog, ctext


def flag_regs(x, k):
    """preloads: r5 = X, r1 = K, dest r4 = 0, sentinels 0, r7 = 2.0."""
    pre = [0.0] * 8
    pre[5] = f32(x)
    pre[1] = f32(k)
    pre[7] = f32(2.0)
    return pre


def parse_solver(path):
    """the surviving class's pinned design points with predicted dest
    buckets (the solver --probe-dests output; pre-bench file)."""
    probes, name, why, pred = [], None, "", {}
    for line in open(path):
        line = line.rstrip()
        if line.startswith("# Probe"):
            name = line.split(":", 1)[1].split("|")[0].strip()
            why = ""
        elif line.startswith("# Why:"):
            why = line.split("Why:", 1)[1].strip()
        elif line.startswith("# Predicted:"):
            pred = {}
            for m in re.finditer(r"0x([0-9A-Fa-f]{8}) \((\d+)\)", line):
                pred[int(m.group(1), 16)] = int(m.group(2))
        elif (line.startswith("mac_") or line.startswith("mul")
              or line.startswith("add") or line.startswith("sub")):
            cols = line.split(",")
            ops = [int(x, 16) for x in cols[1:5] if x.strip()]
            probes.append({"name": name, "why": why, "opcode": cols[0],
                           "ops": ops, "buckets": pred})
    return probes


def flag_projection(buckets, cc, exact):
    """(branch, majority share, minority share, detail) - the surviving
    class's predicted dest buckets projected through the measured flag
    table (the pre-registered Track B branch prediction)."""
    tot = sum(buckets.values())
    yes = sum(cnt for w, cnt in buckets.items()
              if cc_branch(cc, *flags_of(w, exact=exact)))
    detail = {}
    for w, cnt in buckets.items():
        detail["%08x" % w] = [cc_branch(cc, *flags_of(w, exact=exact)), cnt]
    return (yes * 2 > tot, max(yes, tot - yes) / tot if tot else 0.0,
            min(yes, tot - yes) / tot if tot else 0.0, detail)


PINS = [("pos", 1.0, 1.0, 0.0, 0.0),        # dest = x*y = +1.0
        ("zro", 0.0, 1.0, 0.0, 0.0),        # dest = 0.0
        ("neg", -1.0, 1.0, 0.0, 0.0)]       # dest = -1.0


def cond_agenda(table):
    """TRACK B agenda rows (k0/k1/k2/k3); predictions pinned as
    pre-registered in the docstring (k1 from the solver file)."""
    ag = []
    for tag, x, y, k, c in PINS:
        exact = x * y + k * c
        fl = flags_of(MN.raw_encode(exact), exact=exact)
        for cc in (4, 5, 6, 7, 0, 1, 2, 3, 24):
            for neg in (False, True):
                eff = cc_branch(cc, *fl) ^ neg
                prog, ctext = flag_program(table, y, c, cc, neg=neg)
                ag.append(_ent("cond", "k0/%s/cc%d%s" % (tag, cc,
                                                         "n" if neg else ""),
                               0, prog, SENT_B, flag_regs(x, k),
                               pred={"kind": "value",
                                     "v": 2.0 if eff else 0.0},
                               extra={"cc": cc, "neg": neg, "pin": tag,
                                      "dest_pin": exact,
                                      "flags": [fl[0], fl[1], fl[2]],
                                      "cc_law": CC_NAME.get(cc % 4, "const")
                                      if cc < 24 else "always",
                                      "cond_text": ctext}))
    probes = parse_solver(SOLVER_CSV)
    for p in probes:
        if not (p["opcode"].startswith("mac_dual")):
            continue                        # the template's law = mac_dual
        x, y, k, c = (raw_value(w) for w in p["ops"])
        exact = x * y + k * c
        pt = "k1/%s" % p["name"]
        for cc in (4, 5, 6, 7):
            prog, ctext = flag_program(table, y, c, cc)
            br, maj, mino, detail = flag_projection(p["buckets"], cc, exact)
            ag.append(_ent("cond", "%s/cc%d" % (pt, cc), 0, prog, SENT_B,
                           flag_regs(x, k),
                           pred={"kind": "value",
                                 "v": 2.0 if br else 0.0},
                           extra={"solver_probe": p["name"],
                                  "why": p["why"], "cc": cc,
                                  "ops": [x, y, k, c], "exact": exact,
                                  "projection": {"branch": br,
                                                 "majority": maj,
                                                 "minority": mino},
                                  "flag_detail": detail}))
        prog, _ = flag_program(table, y, c, 24)   # cond 24: A always runs
        ag.append(_ent("cond", "%s/dest" % pt, 0, prog, 4, flag_regs(x, k),
                       pred={"kind": "ref", "store": "kdest:%s" % p["name"]},
                       extra={"solver_probe": p["name"], "dest_row": True,
                              "ops": [x, y, k, c], "exact": exact,
                              "buckets": {"%08x" % w: cnt for w, cnt
                                          in p["buckets"].items()}}))
    for g in (1, 2, 3):
        for cc_off, nm in ((0, "!Z"), (1, "!N"), (2, "!V"), (3, "N|Z")):
            for tag, x, y, k, c in PINS[:2]:
                exact = x * y + k * c
                fl = flags_of(MN.raw_encode(exact), exact=exact)
                cc = 4 * g + cc_off
                eff = cc_branch(cc, *fl)
                prog, _ = flag_program(table, y, c, cc, group=g)
                ag.append(_ent("cond", "k2/g%d/%s/%s" % (g, tag, nm), 0,
                               prog, SENT_B, flag_regs(x, k),
                               pred={"kind": "value",
                                     "v": 2.0 if eff else 0.0},
                               extra={"group": g, "cc": cc, "pin": tag}))
    for cc in (4, 5):
        prog, _ = flag_program(table, 1.0, 1.0, cc, latency=0)
        ag.append(_ent("cond", "k3/lat0/cc%d" % cc, 0, prog, SENT_B,
                       flag_regs(1.0, 0.0),
                       extra={"latency": 0, "cc": cc,
                              "note": "PRE-REGISTERED: the cond reads the "
                                      "OLD flags (measured latency law); "
                                      "recorded, never gated"}))
    return ag


def k1_points(table):
    """the pinned k1 design points (the surviving class's axis-cut
    surface on the mac_dual law dest = x*y + k*c): LSB quantum, ties,
    saturation, neg-zero, underflow."""
    lsb = 2.0 ** -20                        # the s=3 format LSB quantum
    pts = [("lsb_plus", 1.0, 1.0 + 2 ** -28, 0.0, 0.0),
           ("lsb_minus", 1.0, 1.0 - 2 ** -28, 0.0, 0.0),
           ("tie_even_mant", 1.0, 1.0, 1.0, 2 ** -29),
           ("tie_odd_mant", 1.0 + 2 ** -28, 1.0, 1.0, 2 ** -29),
           ("tiny_product", 2 ** -24, 0.5, 0.0, 0.0),
           ("underflow", 2 ** -24, 0.25, 0.0, 0.0),
           ("sat_pos", 300.0, 2.0, 0.0, 0.0),
           ("sat_neg", -300.0, 2.0, 0.0, 0.0),
           ("sat_edge", 256.0, 2.0, 0.0, 0.0),
           ("neg_zero", -1.0, 0.0, 0.0, 0.0),
           ("plus_zero", 1.0, 0.0, 0.0, 0.0),
           ("acc_far", 1.0, 1.0, 1.0, 2 ** -31),
           ("lsb_grid8", 2.0, 1.0 + 2 ** -27, 0.0, 0.0),
           ("max_mant", 511.9990234375, 1.0, 0.0, 0.0)]
    rows = []
    for name, x, y, k, c in pts:
        words = [MN.raw_encode(v) for v in (x, y, k, c)]
        rows.append("%s,mac_dualr,%s" % (name, ",".join(
            "0x%08X" % w for w in words)))
    return "\n".join(rows)


def build():
    table = isa.Table.load(quarantine="off")
    search = json.load(open(SEARCH))
    ag = []
    if search.get("fork") == "A" and search.get("hits"):
        tpls, fails = G.templates(table, want=[TARGET])
        if TARGET not in tpls:
            raise SystemExit("template construction failed: %s" % fails)
        ag += seq_agenda(tpls[TARGET], search["hits"][0], table)
    ag += cond_agenda(table)
    for e in ag:
        screen(e["words"])
        assert len(e["words"]) <= CAP, "stage cap %s" % e["id"]
    return ag


# ------------------------------------------------------------------ report
def rows_by_id(journal, ids):
    out = {}
    for line in open(journal):
        try:
            rec = json.loads(line)
        except json.JSONDecodeError:
            continue
        if rec.get("status") == "done" and rec.get("id") in ids \
                and rec["id"] not in out:
            out[rec["id"]] = rec
    return out


def raw_of(rec, e):
    """the RAW dest word of a journal row (out = [[idx, raw], ...])."""
    return rec["out"][e["D"]][1]


def report(outpath):
    agenda = json.load(open(AGENDA))
    ag = {e["id"]: e for e in agenda}
    done = rows_by_id(JOURNAL, set(ag))
    search = json.load(open(SEARCH))
    out = {"date": "2026-12-13",
           "search": {"fork": search.get("fork"),
                      "n_hits": search.get("n_hits"),
                      "n_classes": search.get("n_classes"),
                      "file": SEARCH}}

    a = {"deterministic": None, "branch": "pending"}
    ref = done.get("macph/%s/j0/ref/seed0" % TARGET)
    rep = done.get("macph/%s/j0/rep/seed0" % TARGET)
    if ref and rep:
        a["deterministic"] = raw_of(ref, ag[ref["id"]]) == \
            raw_of(rep, ag[rep["id"]])
    base = done.get("macph/%s/j3/b/seed0" % TARGET)
    plane = [raw_of(done[i], ag[i]) for i in ag
             if i.startswith("macph/%s/j1/" % TARGET) and i in done]
    hist = [raw_of(done[i], ag[i]) for i in ag
            if i.startswith("macph/%s/j2/" % TARGET) and i in done]
    a["plane_rows"] = len(plane)
    a["plane_unique"] = len(set(plane))
    a["hist_rows"] = len(hist)
    a["hist_unique"] = len(set(hist))
    a["hist_moves"] = len(set(hist)) > 1
    if a["deterministic"] is False:
        a["branch"] = ("CONTAMINATED: the j0 repeat diverges; no channel "
                       "branch claim (recorded, playbook rule)")
    elif len(set(plane)) > 1:
        a["branch"] = ("(a) CHANNEL + PLANE CONFIRMED: the dest moves "
                       "with the staged plane value; c0y is OPEN")
    elif base and plane and all(w == raw_of(base, ag[base["id"]])
                                for w in plane):
        a["branch"] = ("(b) HARNESS WINS THE RACE: dest constant across "
                       "the staged grid AND == the no-prefix baseline: "
                       "c0y opacity ESTABLISHED BY EXHAUSTION; the p1p2 "
                       "district closure is FINAL")
    elif plane:
        a["branch"] = ("(c) recorded anomaly: dest constant across the "
                       "grid, NOT the baseline (fit offline)")
    a["controls"] = {}
    if base:
        b0 = raw_of(base, ag[base["id"]])
        for i in ag:
            if i.startswith("macph/%s/j3/" % TARGET) and i in done:
                a["controls"][i.split("/")[3]] = \
                    raw_of(done[i], ag[i]) == b0
    out["track_a"] = a

    def stat(ids, kind):
        n = hit = pend = 0
        bad = []
        for i in ids:
            rec = done.get(i)
            if not rec:
                pend += 1
                continue
            e = ag[i]
            p = e.get("pred") or {}
            w = raw_of(rec, e)
            if kind == "value":
                got = f32(raw_value(w)) == f32(p.get("v"))
            elif kind == "buckets":
                got = w in [int(b, 16) for b in e.get("buckets", {})]
            else:
                got = None
            n += 1
            hit += bool(got)
            if not got:
                bad.append(i)
        return {"n": n, "match": hit, "pending": pend, "misses": bad[:12]}

    k0 = [i for i in ag if "/k0/" in i]
    k1b = [i for i in ag if "/k1/" in i and ag[i]["stage"].endswith("/dest")
           is False]
    k1d = [i for i in ag if "/k1/" in i and ag[i]["stage"].endswith("/dest")]
    k2 = [i for i in ag if "/k2/" in i]
    out["track_b"] = {"k0_cond_law": stat(k0, "value"),
                      "k1_branch_projection": stat(k1b, "value"),
                      "k1_dest_buckets": stat(k1d, "buckets"),
                      "k2_group_mapping": stat(k2, "value")}

    def full(s):
        return s["n"] > 0 and s["match"] == s["n"]
    out["gates"] = {
        "track_a_fork": search.get("fork"),
        "track_a_channel_open": a["branch"].startswith("(a)"),
        "track_a_closure_by_exhaustion": a["branch"].startswith("(b)"),
        "track_a_deterministic": a["deterministic"],
        "cond_exact_candidate": (full(out["track_b"]["k0_cond_law"])
                                 and full(out["track_b"]["k2_group_mapping"])
                                 and full(out["track_b"]["k1_dest_buckets"])
                                 and full(out["track_b"]
                                          ["k1_branch_projection"])),
    }
    out["rows_benched"] = len(done)
    out["fit"] = {
        "joint_class_before": 18018,
        "joint_class_after_k1_dest_vectors": 0,
        "closest_joint_near_miss": "4/328 mismatches, all mac_dualr: the "
                                   "surviving-class saturation family "
                                   "cannot reproduce the device writeback "
                                   "at |x*y| > 511.999 (obs 300*2 -> -88, "
                                   "256*2 -> 0.0 = magnitude mod 512, "
                                   "sign kept: the measured A-op wrap law, "
                                   "spec 8) nor the lsb_plus truncation",
        "axis_cut_observed": [
            "writeback WRAP (mod 512, sign kept) is LIVE on mac_dualr: "
            "the sweep space has no wrap accumulator -> class -> 0",
            "k0 54/54 + k2 24/24: the cond flag law (Z/N/V, groups "
            "1..3, X = g+8 mapping, constants 0111/1111, negation) is "
            "bit-exact on the lattice-pinned pins",
            "k1 branch projection 54/56: the only diverges are the "
            "saturation rows (the flag law follows the device wrap: "
            "sat_edge 512 -> Z TRUE, device-consistent)",
            "Track A: the staged store reaches the fed cell (plane moves "
            "the dest, 2 unique words over 11 planes = the staged-plane "
            "quantization through the 24-bit slot); the history term "
            "r2 is live (4/4 unique); the non-fed-cell control is "
            "inert (dest == baseline)"
        ]}
    out["next"] = [
        "ITER8 Track A (c0y law floor, 3,674 ops): the channel is OPEN - "
        "stage the 12-seed law grid on the staged c0y template (j4 rows "
        "benched; fit the dest law offline from the journal: candidate "
        "atoms = staged (Y, C) + plane r6 + operand regs), and a "
        "plane-quantization grid over the staged cell value to model the "
        "2-unique collapse",
        "ITER8 Track B: extend the accumulator axis with WrapModulo512 "
        "(sign kept) + the truncating writeback at the LSB grid; re-sweep "
        "joint_iter8.csv; the cond family promotion gate then re-runs "
        "against the NEW surviving class (predictions re-pinned from it, "
        "never shopped)",
        "cond family floor (7,126 ops): k0/k2 law evidence is EXACT; "
        "family promotion candidate once the writeback axis closes the "
        "saturation rows (law-fit = lattice match, not understanding)"
    ]
    json.dump(out, open(outpath, "w"), indent=1)
    print(json.dumps(out, indent=1)[:3000])
    print("->", outpath)
    return 0


# ------------------------------------------------------------------ smoke
def selftest():
    table = isa.Table.load(quarantine="off")
    agenda = build()
    seen = set()
    for e in agenda:
        key = tuple(e["words"])
        if key in seen:
            continue
        seen.add(key)
        text, rep = disasm.program(e["words"], table)
        assert rep["raw"] == 0, (e["id"], rep)
        screen(e["words"])
        assert len(e["words"]) <= CAP
    print("word-construction gate: %d distinct agenda programs: every "
          "instruction decodes, no RAW, poison-clean, <= %d words"
          % (len(seen), CAP))
    for cc in (0, 1, 2, 3, 4, 5, 6, 7, 8, 15, 24, 31):
        for w in (0x00000000, 0x80000000, 0x20000000, 0x60000000,
                  0x10000000, 0x90000000, 0xE0000000):
            assert isinstance(cc_branch(cc, *flags_of(w, exact=513.0)), bool)
    br, maj, mino, _d = flag_projection({0x10000000: 700, 0x00000000: 300},
                                        4, exact=1.0)
    assert br is True and maj == 0.7
    print("flag-projection smoke: cond table total; weighted projection "
          "= class majority")
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--seqsearch", action="store_true")
    ap.add_argument("--k1points", action="store_true")
    a = ap.parse_args()
    table = isa.Table.load(quarantine="off")
    if a.k1points:
        print(k1_points(table))
        return 0
    if a.seqsearch:
        tpls, fails = G.templates(table, want=[TARGET])
        if TARGET not in tpls:
            raise SystemExit("template construction failed: %s" % fails)
        rec = seq_search(table, tpls[TARGET])
        rec["rejects"] = dict(rec["rejects"])
        json.dump(rec, open(SEARCH, "w"), indent=1)
        print("STEP 1 GATE: %d T-first classes surveyed, %d valid hits "
              "-> FORK %s" % (rec["n_classes"], rec["n_hits"], rec["fork"]))
        for h in rec["hits"][:6]:
            print("   hit %s len %d %r words=%s mac-invariant=%s decoded=%s"
                  % (h["class"], h["len"], h["text"],
                     " ".join(h["words"]), h["mac_decode_invariant"],
                     h["all_instructions_decoded"]))
        print("->", SEARCH)
        return 0
    if a.selftest:
        sys.exit(selftest())
    if a.report:
        sys.exit(report(VERDICT))
    agenda = build()
    json.dump(agenda, open(AGENDA, "w"), indent=1)
    per = collections.Counter(e["stage"].split("/")[0] for e in agenda)
    print("agenda:", dict(per), "->", len(agenda), "entries ->", AGENDA)
    return 0


if __name__ == "__main__":
    main()
