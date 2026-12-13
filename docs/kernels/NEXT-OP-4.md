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
