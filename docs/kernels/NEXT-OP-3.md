# NEXT-OP-3 — iteration 6 handoff (seeded 2026-12-13 from P6-MACPH5 + the fresh cohort)

Loop: `OPCODE-TO-EVIDENCE-PLAYBOOK.md`. Data: `tools/softop_report.py`
-> `docs/kernels/softop_cohort.json` (evidence view, isa `4de978dc`,
regenerated 2026-12-13 AFTER the macp5 window — verified, not
inherited), `docs/kernels/p6_macph5_verdict.json`,
`docs/kernels/kernel_stats.json` (stats_ver 2, BOTH status views).

## 0. What iteration 5 settled (read this first, it retires designs)

- `mac_p1p2c0y` / `mac_p1p2c2r`: **RECORDED, gate-fail as
  pre-registered** (measured_alive 0 over 144/260 cells). Their plane
  is LIVE BANK-CELL STATE (`ld r6, [0012]@2`): no constructed N word
  stages it, no invariant coefficient nibble selects a 4th operand,
  262/264 sweep points dest-invariant with 23/24 families
  deterministic. **Do not re-run template-class probes on these two:**
  the law is not identifiable from constructed words (ISA-GAPS
  2026-12-13). Only two routes exist: the plane-INJECTION design
  (item 4) or the decoded register-C pair (item 2).
- The Phase-C "coefficient nibble = 4th-operand selector" is a
  `mac_p1p2wp2c3r`-specific fact, NOT a family trait (refuted
  offline for c0y/c2r, confirmed on-device 262/264).
- The degenerate partition (c0, c1, w, wc2, wp2c0, wp2c3) has **zero**
  constructed N words with two stageable non-colliding selectors
  (`p6_macp5_ksweep.json`): no nonzero-imm agenda is constructible —
  the macp2 "promote the degenerate partition via K-sweep" route is
  CLOSED, recorded.

## 1. Primary pick: the MEASURED -> EXACT tier (the biggest mass left)

Fresh cohort soft mass (targetable 66,184): after the two recorded
p1p2 floors (3,674 + 3,618), the top of the tally is the MEASURED
tier, not inferred:

| family | soft ops | floor | segs |
|---|---|---|---|
| cond | 7,126 | measured | 1,559 |
| setflags | 5,737 | measured | 960 |
| ph_clamp | 4,027 | measured | 830 |
| sum8 | 3,876 | measured | 612 |
| ph_wrap | 3,317 | measured | 851 |
| cmp | 3,212 | measured | 844 |

31.3k ops sit at `measured`: expression laws are settled, the exact
gate dies on the DATAPATH rung (rounding / quantization / overflow) —
macp2/macph proved that, and the lattice now owns those axes
(joint bridge, item 2: 77,286 profiles explain 313 vectors of TWO
opcodes; `rounded_mode` 6-valued, `round_flag_scope` 2-valued,
`round_overflow` 2-valued = the open datapath questions).

Method: for ONE family (propose `cond`, 7,126 ops, 1-op×1,559 segs,
measured-siblings f4..f7 exist): LSB/unity/half-way grids on the
constructed word (the macph b4/c3 pattern), pre-registered
single-round-f64 vs RNE-f32-chain vs quantized-product predictions
from the SURVIVING joint-bridge profile class (the lattice pins the
candidate set offline — predictions come from the profile class, not
from shopping), then the exact gate = intersection nonempty AND one
profile in the surviving class reproduces every dest WORD
bit-exact (representation included: the 262/264 identity + the two
ieee-only moves show the representation axis is real and testable).
Family-split promotion per the playbook; full protocol (census
byte-identical, partition selftest, collisions, asm suite,
`make test`, golden zero-diff).

## 2. Bench: r-suffix = ROUND, on the CLEAN pair (matrix row-2, open)

Iteration 5 answered SOURCE, not ROUND: coefficient-matched c2/c2r
dests DIVERGE at 27/27 deterministic points (source moves), and the
pair is formally contamination-void (1 ieee-identical/RAW-divergent
repeat). The clean design exists and is measured: macnull's
`mac_p1wc3r` two_product law (`dest = rX*Y + rK*C`, 12/12 incl. the
LSB grid, `p6_macnull_verdict.json`) plus the non-r `mac_p1wc3`
twin — pair probes with identical staging/preloads, dest-WORD
comparison, pre-registered:
(a) words identical at the LSB grid ⟹ `r` is NOT round at the dest
(the wc3r LSB-grid PASS under one law then constrains the round axis
to the shared-mode reading); (b) LSB-grid divergence ⟹ round
CONFIRMED (a new profile axis: `r` selects the rounding mode, the
lattice's `rounded_mode` collapses 6 -> 1); (c) representation-only
divergence ⟹ the writeback-form axis, recorded.
Budget ~30 probes (12 seeds × 2 sides + repeat control + 4 LSB
points). Solver rows to bench from the joint bridge:
`traces/next_probes_joint3.csv` (5 rows, 2.09 bits top gain:
omy_exp0_half_nibble, mac_tie_neg_odd_r, acc_per_product_quant_f40,
omy_non_canonical_half, mac_round_overflow_e0_to_e1) — build with
`python3 tools/solver_probes_to_agenda.py traces/next_probes_joint3.csv
docs/kernels/p6_macph_matrix3_probes.json` (VARIANT constant: edit to
the CSV's opcodes; the idempotent journal skip retires any
word-identical row for free — iteration 5 skipped 6/6 that way).

## 3. Free offline (zero bench)

- **K=7 special mode decode** (macnull m5: 10/24 deviate, coefficient
  = POST-WRITE r7, observable r7 self-write): decode it in the lattice
  as a documented carve-out (recorded-only per the playbook; the
  macp5 a4 K15 ALL-ONES rows are the c0y/c2r sibling of the same
  mode — the journal has them).
- **Joint bridge growth**: `tools/joint_bridge.py` wires wp2c3r +
  mac_dualr; the macp2 journal (784 rows) + lift (276) + macph
  measured families add opcode rows the same way (each family needs
  only a `law -> op0..op3` map). The solver's `--only-opcodes` +
  joint class is the cheapest axis cutter left.
- **Structural zero-bench queue** (unchanged from NEXT-OP-2):
  imm-past-instruction family (~629 lines), sdram1 descriptor,
  `mac_p1wc1` clean template (851 ops).
- **Census view**: cite the WORD-level view from `kernel_stats.json`
  v2 (235,223 exact / 56,096 measured / 10,088 inferred / 35,771 raw
  per decoded unit) for retirement math; the instruction-floor view
  (64,406 / 39,146 / 12,468 / 4,982) for line-level honesty. Regenerate
  the cohort after every promotion (the caveat renews itself).

## 4. Deferred design (the only route to the two recorded floors)

Plane-injection probe for c0y/c2r: a co-unit pair `st rV, [0012]@k`
followed by the `ld r6, [0012]@k` in the SAME instruction (the
contamination law INVERTED into an instrument: stage the plane cell,
then read it through the op's own ld). Construction-tier preflight
FIRST: does any fully constructed word of this class render that co
pair? (macp5's plane_staging_search says NO for the constructed N
space of this template class — the design needs a DIFFERENT class
(a store-then-load template with the mac word), so the first task is
a construction-tier search over classes whose co set can carry a
store+load pair, zero bench. If that search is empty, the two floors
stay recorded permanently, and item 1 is where the mass is.

## Addendum (2026-12-13, post-triage): iteration 6 = DEDICATED RUN,
## the plane-injection thread (item 4 is the pick, not the deferral)

Policy basis: bench addendum (playbook, commit 985531d) — probe count
is sized by information value, windows run when designs are ready.
Triage basis: ISA-GAPS 2026-12-13 (late) — hypothesis corroborated
(kernels store their fed cells: c0y 114/345, c2r 228/709), sharpened
(discriminator = coefreg select, NOT bank-load presence: mac_p1
EXACT carries 16,493 bank loads). Item 1 (cond exact) is a SEPARATE
follow-up run: its predictions must be pinned from the joint-bridge
profile class in clean headspace (the c2 bound-carrier lesson).

Run order, in scope:

1. GATE, zero bench: construction-tier search over classes whose co
   set can render a store into [0012]@2 (extend
   `gen_probe_macph5.plane_staging_search` beyond the target class:
   enumerate candidate classes, adjudicate with the disasm asserts —
   the construction tier IS an offline probe). Record the full
   search JSON (docs/kernels/p6_macp6_stagesearch.json), pre-registered:
   "constructible = at least one fully constructed word sequence
   (<=32 words) renders co `st rV,[0012]@2` ahead of the mac word
   with the mac word's decode INVARIANT (co set, operand drift)".
2. FORK A (constructible): `gen_probe_macph6` IMPORTING macph5
   machinery. Docstring pre-registration BEFORE any bench:
   - injection law prediction: dest tracks rV of the staged store
     (plane = the cell; contamination INVERTS to a preload channel);
   - law grid over the STAGED cell (unity + LSB + sign grids as
     c3/c4 did, now drivable);
   - r-suffix ROUND, clean pair: macnull wc3 (measured two_product
     law) vs wc3r, coefficient-matched staging, dest-WORD compare —
     (a) identical => r not round at dest, (b) LSB-grid divergence =>
     round CONFIRMED (lattice rounded_mode 6->1), (c) representation
     only => writeback-form axis, recorded;
   - ALL-ONES carve-outs, repeat controls, fidelity flags per law.
3. FORK B (empty search): record c0y/c2r as PERMANENTLY recorded
   (law not identifiable, no injection channel); pivot to the
   zero-bench structural queue (item 3): mac_p1wc1 clean template
   (851 ops), imm-past-instruction, K=7 decode, joint-bridge growth.
4. Bench ONE session, agenda sized by information gain (grid
   density, solver rows from traces/next_probes_joint3.csv via
   solver_probes_to_agenda.py, controls included). Validation slice
   first, preflight tools/recover.py, crash->recovery->continue-if-healed.
5. Fit RAW-domain -> verdict (with `next`) -> ISA-GAPS ->
   softop_report refresh (cohort after promotion) -> NEXT-OP-4.
   Promotion ONLY via the full protocol (census 1,561 byte-identical,
   partition selftest, collisions, asm suite, make test, golden
   zero-diff quarantine-off).

At stake: c0y+c2r = 7,292 soft ops become identifiable (plus likely
c3r 773, c1 450, wp2c0y 552 = ~9.1k district); the r-suffix round
question finally separable on a clean pair; the rig gains a named
missing instrument (data-bank poke) if the design lands.
