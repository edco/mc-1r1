# NEXT-OP-4 — iteration 7 handoff (seeded 2026-12-13 from P6-MACP6 + the fresh cohort)

Loop: `docs/OPCODE-TO-EVIDENCE-PLAYBOOK.md` (governing constitution;
the 2026-12-13 bench addendum is binding: agendas sized by
INFORMATION VALUE, probe count NOT rationed, recovery registry cures,
operator needed only for a failed-recovery power-cycle). Data:
`tools/softop_report.py` -> `docs/kernels/softop_cohort.json`
(evidence view, isa `4de978dcbc245dba`, REGENERATED + byte-stable
2026-12-13 post-macp6 — verify, never inherit),
`docs/kernels/p6_macph6_verdict.json` (the 6-item `next`),
`docs/kernels/p6_macp6_stagesearch.json` (the channel census),
`docs/kernels/kernel_stats.json` (stats_ver 2, BOTH views: word level
235,223 exact / 56,096 measured / 10,088 inferred / 35,771 raw per
decoded unit — fresh-verified; instruction floors for line-level
honesty).

This file is the live brief for the executing agent: execute, then
APPEND your window results and dispositions below (append-only from
here on).

## 0. What iteration 6 settled (read this first, it retires designs)

- **The data-bank staging instrument is NOT built** (record
  corrected, ISA-GAPS 2026-12-13 P6-MACP6 correction): the sole
  census channel `mac_p1p2c2r` slot-1 retarget
  `st r0,[0012]@1 | ld r6,[0012]@2` is BANK-MISMATCHED to its own
  load (cell identity = (addr,bank)) and its store target is a
  harness store-back cell. VERIFIED: renders fully constructed,
  executes in slot order, dest deterministic (i0 ref/rep). NOT
  verified: staging any value into the loaded cell. The strict
  pre-registered gate answer was FORK B (no acceptance-conforming
  hit); no census class (27) stages the cell its own ld reads (the
  wc2r/wc3r store-before-load candidates render st AFTER the ld:
  order-rejected).
- **The hidden-plane hypothesis is DEAD for the p1p2 targets** - on
  the FIT, not on the staging attempt (the staged cell was bank-
  mismatched; zero-surface at i3 discriminates nothing). The
  load-bearing argument: iteration 5 measured the c2r cell value
  VARYING with probe history (repeat flips), and the dest law fits
  ACROSS those varying rows with zero cell term. c2r law FITTED
  (45/46 rows): `dest = f32(f32(r0*Yr) + f32(r3*C)) + r2` — X, K, and
  the 4th operand are ALL rendered registers (K = r3 = the r-suffix
  coefficient-source register; 4th = r2); the co ld/st pair is a
  side-effect (r6 clobber). 26/46 rows WORD bit-exact (ieee+raw);
  residuals = C-proportional LSB leaks (0 at C in {0,1}; 0.01-16 RAW
  quanta at C = 1.25/2/4; plane=300 saturation) + ONE anomaly row
  (i2/seed6: dest = the co mov-imm base value). Measured gate FAILED
  as pre-registered (intersection 0: the leak exceeds single-round/
  chain rounding) => RECORDED, no promotion.
- **c0y RECORDED, bounded-opaque** (no channel in the in-word
  constructed space: 24/24 Vc render the single co `[ld]`; the one
  non-staging slot word sweeps 64 K empty; refit: family-form 0/298,
  term-map grid 10/298 = chance => law carries an unobserved term).
  "Permanent" NOT established: §2b (sequence-st) adjudicates final
  closure-by-exhaustion.
  wp2c0y: class not constructible (untestable by construction). c1:
  canonical co = stores only (no ld plane), K-sweep closed: permanent
  record. **The p1p2 district (9,067 fresh-verified: c0y 3,674 + c2r
  3,618 + c3r 773 + c1 450 + wp2c0y 552) is CLOSED as a target**
  (scoped: no route among the searched designs; c0y's final closure
  is adjudicated by §2b, the one unscanned route).
- **r-suffix at the dest: INERT (fitted) / VOID (formal).** wc3/wc3r
  clean-pair: formal (d) — 1/28 repeat-divergent (the wc3r ld reads
  cell 0x0011 = the harness store-back cell; UNSTAGEABLE: the pair is
  permanently contaminated). Fitted: every deterministic divergence =
  dY_base * X exactly (law(dests) = rX*Y_base + r1*C on BOTH sides,
  zero residual). The round axis lives in the LATTICE (rounded_mode
  6-valued, round_flag_scope, round_overflow), not at dest WORDs.
- **Construction-tier facts (recorded, bind future generators):**
  (a) on c2r/wc3r-class templates the staged Y@6 landing bytes and the
  rendered Y bytes are DISJOINT: staging that imm is INERT — decode
  the RENDER site before staging any immediate (the C@coefreg byte-8
  site stages live, proven WORD-exact at C = 0.5/1/2/4); (b) co cells
  0x0010..0x0017 are the harness store-back cells (DT40[0x10+i] =
  r_i): any probe with an `ld` from a scratch cell reads HARNESS state
  — determinism repeat controls are MANDATORY on ld-carrying
  constructions (the macp6 m9 flip is the signature); (c) ALL-ONES:
  kvals is EMPTY on c2r/c0y/wc3r N-spaces: no K15 repoints to carve
  out there.

## 1. PRIMARY: the MEASURED -> EXACT tier, family `cond` (7,126 ops)

Fresh cohort (66,184 targetable): the top of the tally is the MEASURED
tier — cond 7,126 / setflags 5,737 / ph_clamp 4,027 / sum8 3,876 /
ph_wrap 3,317 / cmp 3,212 (all fresh-verified 2026-12-13). Expression
laws are settled; the exact gate dies at the DATAPATH rung (rounding/
quantization/overflow) — the lattice owns those axes (joint bridge:
77,286 shared bit-exact profiles, 313 vectors, two opcodes; rounded_mode
6-valued, round_flag_scope 2-valued, round_overflow 2-valued = the open
datapath questions).

Design (per NEXT-OP-3 §2, unchanged): LSB/unity/half-way grids on the
constructed word (macph b4/c3 pattern), pre-registered predictions
FROM THE SURVIVING JOINT-BRIDGE PROFILE CLASS (single-round-f64 vs
RNE-f32-chain vs quantized-product — predictions from the profile
class, not from shopping), then the exact gate = intersection nonempty
AND one surviving profile reproduces every dest WORD bit-exact
(representation axis included). Family-split promotion; full protocol
(census 1,561 byte-identical, partition selftest, collisions, asm
suite, `make test`, golden zero-diff quarantine-off). Predictions must
be pinned from the profile class in CLEAN HEADSPACE (the c2 bound-
carrier lesson).

## 2. SECOND (zero-bench, feeds 1): lattice growth

- c2r into the joint bridge: add the fitted-law map to
  `tools/journal_to_vectors.py`/`tools/joint_bridge.py` (c2r: op0 =
  r0 preload, op2 = r3 preload, op1 = C, op3 = Yr; ~46 fresh vectors
  with the rX*Y + rK*C form at NEW cell roles) -> sweep (free) -> the
  C-proportional LSB-leak axis: which surviving profiles reproduce the
  26/46 WORD-exact rows AND locate the leak (0.01-16 quanta at
  C=1.25/2/4, zero at C=0/1, plane=300 saturation)?
- Solver queue: acc_per_product_quant_f40 (dest 0.0, benched) +
  mac_tie_neg_odd_r (benched prior window) into the trace CSV;
  re-run `dsp-profile-solver` -> next probe CSV -> agenda
  (`tools/solver_probes_to_agenda.py`, fidelity flags).

## 2b. PARALLEL TRACK (runs FIRST, gates itself; co-scheduled with §1)

**Sequence-st plane injection: the last unscanned route to the last
live unknown.** Promoted from filler per the c0y refit audit
(ISA-GAPS 2026-12-13): c0y's opacity is BOUNDED (unidentifiable
under the rig's current degrees of freedom: family-form transfer
0/298, term-map grid best 10/298 = chance), NOT permanent. The
kernel corpus gives the semantic prior: 114/345 carrier segs store
INTO the cell c0y's ld reads.

- STEP 1 (first act of the session, zero-bench): constructibility
  search for a fully constructed store-bearing word (st-form class;
  corpus proves co cell-stores exist - 89 store->fed-cell segments
  in bank_feeds.json) prepended to the c0y mac word inside the
  32-word cap, co-staging (0012,2), mac decode INVARIANT. Record
  acceptance adjudication per the channel-gate rule (tuple + order).
- STEP 2 (if constructed; same bench session as §1, ~10 probes):
  PRE-REGISTERED discriminator - staged rV grid; dest tracks rV =>
  CHANNEL + PLANE CONFIRMED (c0y opens; stage the law grid for the
  3,674-op floor); dest tracks the history/store-back value =>
  harness wins the race at that cell, c0y opacity ESTABLISHED BY
  EXHAUSTION (closure earned, p1p2 district final).
- Prior honestly stated: the channel may fail to construct, and
  (0012,2) is a store-back cell (macp6 evidence: harness value
  dominates what the ld sees). Both outcomes close a door with
  evidence; that is the point. c2r is NOT re-opened (plane dead by
  fit) - a positive result confirms mechanics and scopes to c0y.

## 3. Free offline (filler for any session)

- **Staged-vs-render imm-site census** (zero-bench): per imm-bearing
  template class, decode the STAGE site vs the RENDER site
  (construction tier) and tabulate disjoint sites. The c2r/wc3r
  Y@6 staging-inertness is a construction-tier trait, not a device
  quirk - it likely governs `mac_p1wc1` (851 ops) and the
  imm-past-instruction queue; decode RENDER sites BEFORE staging
  any immediate in a generator.
- Structural zero-bench queue: imm-past-instruction family (~629
  lines), sdram1 descriptor, `mac_p1wc1` clean template (851 ops,
  518 segs).
- K=7 special mode decode (macnull m5: 10/24 deviate, coefficient =
  POST-WRITE r7): documented carve-out, recorded-only.
- The i2/seed6 anomaly (c2r dest = 0.0003357 = the co mov-imm base
  value): one row, recorded; investigate offline (journal row +
  word-level decode) — do NOT bench without a pre-registered design.

## 4. Standing constraints (binding, unchanged)

- Journal `docs/kernels/probe_journal.jsonl` APPEND-ONLY (3,740 rows
  post-macp6); probe ids unique, id-skip = idempotent re-run.
- Pre-register every prediction into the generator docstring / agenda
  BEFORE the first bench call; mismatches recorded + fitted offline,
  never patched.
- Lattice/fit match = law-fit, never understanding; silicon
  assumptions carry VERIFY-ON-SILICON.
- Cohort/census claims recomputed fresh, never quoted from this brief.
- ALL-ONES probes: carve-outs, recorded, never gated. Determinism
  repeat controls mandatory on ld-carrying constructions (§0(b)).
- Crashes: journal `crash` -> recovery -> continue only if healed.
  Preflight `tools/recover.py` before the first live probe.
- Promotion ONLY via the full protocol; family-split promotion is the
  rule; a pre-registered gate's failure is a RESULT.
- Docs append-only with dated addenda (this file: execute-then-append).

---

## 5. RESULTS 2026-12-13 (executed; append-only addendum) — P6-MACP7 window

Generator `tools/gen_probe_macp7.py` (all predictions pre-registered in
its docstring before the first bench call). Files: search
`p6_macp7_seqst_search.json`, agenda `p6_macp7_probes.json` (195 rows),
verdict `p6_macp7_verdict.json`; solver gained `--probe-dests`
(predicted dest buckets of the SURVIVING joint class — 18,018 profiles
fresh-swept over `traces/joint_iter7.csv` 314 vectors — predictions
pinned from the class, not shopped: `traces/k1_points_iter7.csv` ->
`traces/next_probes_iter7.csv`). Bench: 195/195 rows, 0 crashes,
0 duplicate ids (journal 3,935).

**Track A (§2b) — c0y CHANNEL OPEN.** STEP 1 gate (zero bench): 11
T-first classes x lengths x registers x alias modes enumerated; 88
VALID hits (class `0x60` measured, len 5, `st rV, [0012]@2` at the fed
cell's exact (addr,@slot) TUPLE, store-before-mac order, mac decode
INVARIANT, program fully decoded, round-trip asserted) -> **FORK A**.
STEP 2 (one window): j0 determinism EQ (repeat control passed);
j1 staged-plane grid: dest MOVES with the staged plane -> pre-registered
branch **(a) CHANNEL + PLANE CONFIRMED** (2 unique dest words over 11
planes: the staged value quantizes through the slot's 24-bit path);
j2 history grid: dest moves with r2 (4/4 unique) -> the store-back
history term is live at the cell (coexistence with (a): staged-before-
mac wins for staged rows); j3/c control (store at NON-fed (0013,@2)):
dest == baseline (the store instruction itself is inert); j4 12-seed
law-grid rows benched for the offline fit. **c0y (3,674 soft ops) is
the first big family reached through a constructed sequence-store
channel.** The 2-unique collapse + the history coexistence are fit
tasks (journal rows), not gates.

**Track B (§1) — cond family flag law EXACT at the pinned pins; the
joint class is PRUNED (this is the designed information).**
k0 cond-law controls **54/54** (conds 4g+b = !Z/!N/!V/(N|Z) over dest
pins {+1,0,-1}, groups 1, constant conds 0..3 = 0111 / 24..31 = true,
negation flips) — bit-exact. k2 group mapping **24/24** (X = g+8).
k1 lattice-pinned rows: branch projection **54/56**, dest-in-class
buckets **11/14** — the ONLY diverges are the saturation rows: the
device wraps at writeback (300x2 -> -88, 256x2 -> 0.0: magnitude mod
512, sign kept — the measured A-op wrap law, spec §8) while every
surviving profile saturates; the sat_edge flags are device-consistent
(512 -> Z TRUE). Folding the 14 observed k1 dest vectors into the joint
bridge: 328 vectors, shared class **18,018 -> 0** (closest near-miss
4/328, all mac_dualr: saturation + lsb_plus rounding direction).
`cond_exact_candidate` = false BY THE PRE-REGISTERED GATE (k1 dest
buckets not all in class) — recorded, never patched; the gate failure
IS the axis-cut result: the lattice lacks a **WrapModulo512 writeback**
accumulator arm.

**Dispositions:** Track A: c0y promoted from bounded-opaque to
channel-open; closure-by-exhaustion SUPERSEDED (FORK A). Track B: cond
law evidence (flag table + group mapping) is EXACT tier (the family's
measured->exact step is law-complete on the flag rung; the remaining
floor is the datapath writeback, shared with the mac lattice). No
ISA-table promotion this window (promotion requires the full protocol;
the law evidence lives in this file + verdict JSONs).

**Next (seeded to NEXT-OP-5.md):** c0y law fit from the benched j4
grid + a plane-quantization grid (model the 2-unique collapse and the
r2-history coexistence); solver WrapModulo512 accumulator axis +
truncating-writeback direction from lsb_plus; re-pin cond predictions
from the NEW surviving class and re-run the promotion gate; k3 latency
rows (obs 2.0/2.0) recorded = distance-0 reads the OLD flags
(rig-law consistent).
