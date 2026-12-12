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

---

## P6-MACP6 window results (2026-12-13, iteration 6 PRIMARY: plane injection)

**GATE (zero bench, `p6_macp6_stagesearch.json`):** the store-then-load
search over the FULL mac census (27 classes; natural Vc co sets + store
retarget + 64 K new-unit sweeps, adjudicated by the disasm asserts)
found exactly ONE channel: **`mac_p1p2c2r` slot-1 retarget
`st r0,[0012]@1` before `ld r6,[0012]@2`, mac decode invariant** →
FORK A (pre-registered rule; family-split, per-variant). No other class
in the census stages its ld cell (the store-before-load cell pairs
`mac_p1wc2r`/`wc3r` render st AFTER the ld: order-rejected).
**c0y: no channel** (24/24 Vc one co `[ld]`; its single non-staging slot
sweeps 64 K empty) → PERMANENTLY RECORDED (fork B for the variant).

**Bench (one session, 129 probes, 0 crashes; journal 3,609 → 3,740):**
preflight clean; validation slice (i0) first. The channel pair executes
DETERMINISTICALLY (i0 ref/rep dest WORD identical): the rig gains its
named instrument (P6-MACP6 VERIFIED: the st→ld pair executes in slot
order; cell = preload(source)).

**The injection law is REFUTED (the discovery):** staging the plane
cell moves the dest ZERO at all 20 grid points (plane 0,1,1±2^-23,0.5,
2,-1,-1.5, LSB, C-sweeps). Fit over all (source, coefficient) pairs
identifies the c2r law offline: **dest = f32(f32(r0·Yr) + f32(r3·C)) +
r2** (45/46 rows; K = r3 and the 4th operand = r2 are RENDERED
registers: the hidden-plane hypothesis is dead for c2r; the ld/st co
pair is a side-effect, r6 = clobber). 26/46 rows WORD bit-exact
(ieee+raw); residuals = C-proportional LSB leaks (0 at C∈{0,1};
0.01–16 RAW quanta at C=1.25/2/4; plane=300 saturation) + one anomaly
row (i2/seed6: dest = the mov-imm base value). Y@6 staging is INERT on
this construction (staged/render byte sites disjoint — construction-tier
fact); the staged byte-8 coefficient drives dest WORD-exactly (C grid
0.5/1/2/4).

**Gates:** measured gate FAILED as pre-registered (intersection 0 over
the fit grid: the leak exceeds single-round/chain rounding) → c2r
RECORDED with the fitted law, NO promotion (family gate = honest
result). exact_gate n/a. ALL-ONES: no K15 repoints exist on these
N-spaces (kvals empty) — recorded, nothing carved out.

**r-suffix clean pair (wc3/wc3r):** FORMAL (d) — 1/28 points
non-deterministic under repeat (q1/m9: the wc3r ld reads cell 0x0011 =
the harness store-back cell; the cell is unstageable by the channel
rule: pair permanently contaminated). FITTED reading (recorded): every
deterministic divergence = dY_base·X exactly (Δ = -2.67e-5·X: Y staging
inert on both sides) → law(dests) = rX·Y_base + r1·C on BOTH, zero
residual: the r-suffix is INERT at the dest (source = coefficient
LOCATION + co side-effect); the ROUND question moves to the lattice
(rounded_mode 6-valued; mac_tie_neg_odd_r benched).

**Solver rows (next_probes_joint3.csv):** 4/4 built for wp2c3r (VARIANT
unchanged: the CSV's 2 mulr rows have no template here, recorded
skipped); 3 idempotent-skipped (journal), 1 new:
acc_per_product_quant_f40 → dest 0.0 (feed the joint bridge).

**Fresh cohort (regenerated this window, isa 4de978dcbc245dba, verify-
never-inherit):** soft_ops_targetable 66,184; district verified fresh:
c0y 3,674 + c2r 3,618 + c3r 773 + c1 450 + wp2c0y 552 = 9,067 (the
"~9.1k" claim survives); measured tier fresh: cond 7,126, setflags
5,737, ph_clamp 4,027, sum8 3,876, ph_wrap 3,317, cmp 3,212. The p1p2
district is CLOSED as a target (see next).

**Verdict:** `docs/kernels/p6_macph6_verdict.json` (gates + fitted
record + `next`). `next` (condensed, full text in the verdict): (1)
c2r's fitted law + LSB-leak profile → joint bridge (journal_to_vectors
with a c2r law→ops map: op0=r0, op2=r3, op1=C, op3=Yr; leak axis first
cut, 26/46 rows already WORD-exact at C≤1); (2) p1p2 district CLOSED
(c0y permanent, wp2c0y unconstructible, c1 no-ld plane + ksweep closed)
→ pivot the MEASURED→EXACT tier, pick `cond` (7,126) per §2 with the
profile-class pre-registration; (3) r-suffix: permanently contaminated
pair — round lives in the lattice, not the dest; (4) construction-tier
facts (Y staging inert sites; harness store-back cells: determinism
controls mandatory on ld-carrying probes); (5) solver rows into the
bridge. **NEXT-OP-4 seeded.**
