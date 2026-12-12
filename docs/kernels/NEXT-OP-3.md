# NEXT-OP-3 — iteration 6 handoff (seeded 2026-12-13 from P6-MACPH5 + the fresh cohort)

Loop: `docs/OPCODE-TO-EVIDENCE-PLAYBOOK.md` (governing constitution;
the 2026-12-13 bench addendum is binding: agendas sized by
INFORMATION VALUE, windows run when designs are ready). Data:
`tools/softop_report.py` -> `docs/kernels/softop_cohort.json`
(evidence view, isa `4de978dc`, regenerated 2026-12-13 AFTER the
macp5 window — verify, never inherit),
`docs/kernels/p6_macph5_verdict.json`, `docs/kernels/kernel_stats.json`
(stats_ver 2, BOTH status views), `docs/kernels/bank_feeds.json`
(triage scan, ISA-GAPS 2026-12-13 late).

This file is the live brief for the executing agent: execute, then
APPEND your window results and dispositions below (append-only from
here on).

## 0. What iteration 5 settled (read this first, it retires designs)

- `mac_p1p2c0y` / `mac_p1p2c2r`: **RECORDED, gate-fail as
  pre-registered** (measured_alive 0 over 144/260 cells). Their plane
  is LIVE BANK-CELL STATE (`ld r6, [0012]@2`): no constructed N word
  stages it, no invariant coefficient nibble selects a 4th operand,
  262/264 sweep points dest-invariant with 23/24 families
  deterministic. **Do not re-run template-class probes on these two:**
  the law is not identifiable from constructed words (ISA-GAPS
  2026-12-13). The coefficient-bank hypothesis is corroborated
  (carrier segs store their fed cells: c0y 114/345, c2r 228/709) and
  SHARPENED: the discriminator is the coefreg SOURCE select (isa.json
  spec 5.2), NOT bank-load presence (mac_p1 EXACT carries 16,493
  bank loads). The route is plane INJECTION (item 1) only.
- The Phase-C "coefficient nibble = 4th-operand selector" is a
  `mac_p1p2wp2c3r`-specific fact, NOT a family trait (refuted
  offline for c0y/c2r, confirmed on-device 262/264).
- The degenerate partition (c0, c1, w, wc2, wp2c0, wp2c3) has **zero**
  constructed N words with two stageable non-colliding selectors
  (`p6_macp5_ksweep.json`): no nonzero-imm agenda is constructible —
  the macp2 "promote the degenerate partition via K-sweep" route is
  CLOSED, recorded.
- r-suffix: coefficient SOURCE moves, measured (27/27 divergent,
  coefficient-matched c2/c2r) — round-vs-source NOT separable on that
  contamination-void pair; the clean design exists (item 1 fork A).

## 1. PRIMARY: the dedicated plane-injection run (iteration 6)

At stake: c0y + c2r = 7,292 soft ops become identifiable (plus
likely c3r 773, c1 450, wp2c0y 552 — a ~9.1k district), the r-suffix
ROUND question finally separable, and the rig gains its named missing
instrument: a data-bank staging channel.

**Step 1 — GATE, zero bench.** Construction-tier search over classes
whose co set can render a store into [0012]@2 (extend
`gen_probe_macph5.plane_staging_search` beyond the target class;
enumerate candidate classes, adjudicate with the disasm asserts —
the construction tier IS an offline probe). Record the full search to
`docs/kernels/p6_macp6_stagesearch.json`. Pre-registered acceptance:
*"constructible = at least one fully constructed word sequence
(<= 32 words) renders co `st rV,[0012]@2` ahead of the mac word with
the mac word's decode INVARIANT (co set, operand drift)."*

**Fork A (constructible).** `gen_probe_macph6` IMPORTING macph5
machinery (no clone drift). Docstring pre-registration BEFORE any
bench call:
- injection law prediction: dest tracks rV of the staged store
  (plane = the cell; the contamination law INVERTS into a preload
  channel);
- law grid over the STAGED cell: unity + LSB + sign grids as c3/c4
  did, now drivable;
- r-suffix ROUND on the CLEAN pair: macnull's `mac_p1wc3` (measured
  two_product law `dest = rX*Y + rK*C`, 12/12 incl. LSB grid) vs
  `mac_p1wc3r`, coefficient-matched staging, dest-WORD compare.
  Pre-registered: (a) identical words at the LSB grid ⟹ `r` is NOT
  round at the dest (wc3r's LSB-grid PASS constrains the round axis
  to shared-mode); (b) LSB-grid divergence ⟹ round CONFIRMED (new
  profile axis, lattice `rounded_mode` collapses 6 -> 1);
  (c) representation-only divergence ⟹ writeback-form axis, recorded;
- ALL-ONES (K15) carve-outs recorded, never gated; repeat controls;
  fidelity flags per entry; seedD-alias guard (preload mapping law).

**Fork B (search empty).** Record c0y/c2r as PERMANENTLY recorded
(no injection channel, law not identifiable); pivot this run to the
zero-bench structural queue (item 3).

**Bench:** ONE session, agenda sized by information gain — grid
density, control/repeat rows included, solver rows from
`traces/next_probes_joint3.csv` (5 rows, top gain 2.09 bits:
omy_exp0_half_nibble, mac_tie_neg_odd_r, acc_per_product_quant_f40,
omy_non_canonical_half, mac_round_overflow_e0_to_e1) built via
`python3 tools/solver_probes_to_agenda.py traces/next_probes_joint3.csv
docs/kernels/p6_macph_matrix3_probes.json` (VARIANT constant: edit to
the CSV's opcodes; the idempotent journal skip retires word-identical
rows free). Driver:
`python3 tools/run_agenda_bench.py --agenda <json...>`; validation
slice first; preflight `tools/recover.py`; crash → journal `crash` →
recovery → continue only if healed.

**Fit and verdict:** RAW-domain fit, `--report` verdict with `next`
field, ISA-GAPS addendum, `softop_report` cohort refresh (after every
promotion), NEXT-OP-4. Promotion ONLY via the full protocol (census
1,561 byte-identical, partition selftest, collisions, asm suite,
`make test`, golden zero-diff quarantine-off); family-split promotion
is the rule.

## 2. SECOND RUN (separate, follow-up): the MEASURED -> EXACT tier

Do NOT mix with the injection run — its predictions must be pinned
from the joint-bridge profile class in clean headspace (the c2
"bound carrier" lesson: a prediction written from a half-decoded
reading costs rows; design flaws get recorded as fitted results,
never patched).

Fresh cohort soft mass (targetable 66,184): after the recorded p1p2
floors, the top of the tally is the MEASURED tier, not inferred:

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
the lattice owns those axes (joint bridge: 77,286 shared bit-exact
profiles over 313 vectors of TWO opcodes; `rounded_mode` 6-valued,
`round_flag_scope` 2-valued, `round_overflow` 2-valued = the open
datapath questions; all other axes remain AMBIGUOUS except
one_minus_y).

Proposed pick `cond` (7,126 ops, 1-op x 1,559 segs, measured siblings
f4..f7): LSB/unity/half-way grids on the constructed word (macph
b4/c3 pattern), pre-registered single-round-f64 vs RNE-f32-chain vs
quantized-product predictions FROM THE SURVIVING JOINT-BRIDGE PROFILE
CLASS (predictions from the profile class, not from shopping), then
the exact gate = intersection nonempty AND one surviving profile
reproduces every dest WORD bit-exact (representation axis included:
the 262/264 identity + two ieee-only moves show it is real and
testable). Family-split promotion; full protocol.

## 3. Free offline (filler for any session)

- **K=7 special mode decode** (macnull m5: 10/24 deviate,
  coefficient = POST-WRITE r7, observable r7 self-write): decode in
  the lattice as a documented carve-out (recorded-only; the macp5 a4
  K15 ALL-ONES rows are the c0y/c2r sibling of the same mode — the
  journal has them).
- **Joint bridge growth**: `tools/joint_bridge.py` (wp2c3r +
  mac_dualr wired; 313 vectors, 77,286 profiles); the macp2 journal
  (784 rows) + lift (276) + macph measured families add opcode rows
  the same way (each family needs only a `law -> op0..op3` map).
  `--only-opcodes` + joint class = the cheapest axis cutter left.
- **Structural zero-bench queue**: imm-past-instruction family
  (~629 lines), sdram1 descriptor, `mac_p1wc1` clean template
  (851 ops, 518 segs).
- **Census view**: cite the WORD-level view from `kernel_stats.json`
  v2 (235,223 exact / 56,096 measured / 10,088 inferred / 35,771 raw
  per decoded unit) for retirement math; the instruction-floor view
  (64,406 / 39,146 / 12,468 / 4,982) for line-level honesty.
  Word-level floor hook exists (disasm `unit_statuses`, macp5).

## 4. Standing constraints (binding)

- Journal `docs/kernels/probe_journal.jsonl` APPEND-ONLY (3,609
  rows); probe ids unique, id-skip = idempotent re-run.
- Pre-register every prediction into the generator docstring / agenda
  BEFORE the first bench call; prediction mismatches discovered
  mid-window are recorded and fitted offline, never patched.
- Lattice match = law-fit, never understanding; every silicon
  assumption carries VERIFY-ON-SILICON.
- Cohort/census claims verified from fresh numbers, never inherited.
- ALL-ONES (K15) probes: carve-outs, recorded, never gated.
- Docs append-only with dated addenda (this file: execute-then-append).
