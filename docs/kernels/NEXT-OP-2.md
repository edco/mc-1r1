# NEXT-OP-2 — iteration 5 handoff (seeded 2026-12-13, playbook step 2 applied to fresh numbers)

## The pick (primary): `mac_p1p2c0y` + `mac_p1p2c2r` law campaign

Fresh cohort (softop_cohort.json, isa 4de978dc, regenerated 2026-12-12
post-macp2 — verified, not inherited):

| variant | soft ops | segments | partition | measured siblings |
|---|---|---|---|---|
| mac_p1p2c0y | 3,674 | 517 | stageable | c0 `measured` (2,323), c2 `measured` |
| mac_p1p2c2r | 3,618 | 709 | stageable | c2 `measured` (3,548), wc2r/wc3r `measured` |

Retirement value ~7.3k ops — the two largest inferred floors in the
mac family. Both sit on the STAGEABLE partition (macp2's family-split
lesson: gates certifiable on constructed words with nonzero-imm
evidence), and both have measured siblings for b3 anchors. Selection
score (ops retired × device support) is unbeaten in the current
tally.

**Method** (the loop, verbatim):
1. New generator from `tools/gen_probe_macph.py` (rename variant list,
   keep FULL CONSTRUCTION + staging + co-unit invariance machinery).
   The wp2c3r Phase-C decode is a family trait, not a one-off: sweep
   the T-word coefficient nibbles FIRST on c0y/c2r — a 4th-operand
   select + polarity likely exists there too (construction tier is an
   offline probe; decode before benching).
2. Pre-register in the generator docstring BEFORE benching: law grid
   ≤4 signed atoms over {rendered, imms, hidden h0..h7 minus
   rendered/clobbered/D}; rounding single-round f64 / left-assoc RNE
   f32 chain; gates = nonempty intersection over all stage evidence
   (measured: a0/b1/b2/b3; exact: + LSB grid), inert+accumulate in
   the grid to be refuted; ALL-ONES = carve-out.
3. Fit in RAW domain; family-split promotion is the rule (promote
   passers, record the rest).
4. The `r`-suffix = ROUND hypothesis rides THIS campaign for free:
   c2r vs its measured non-r sibling c2, identical staging, dest-LSB
   comparison (matrix row-2 design; pre-register the discriminating
   prediction: identical dest words ⟹ `r` ≠ round at the dest,
   LSB grid divergence ⟹ round confirmed).

## Secondary (macph iteration-5, from p6_macph_verdict.json `next`)

- **One bench** (ids auto-skip done rows):
  `python3 tools/run_agenda_bench.py --agenda docs/kernels/p6_macphc_probes.json docs/kernels/p6_macph_solver_probes.json`
  runs c3 (unity grid, canonical word; PRE-REGISTERED EXACT vs
  f32-chain per point) + c4 (LSB-leakage transfer; hypothesis leak ∝
  C, invariant under operand LSB steps) + remaining solver rows.
- **Free offline**: lattice axis extension (omy exp-1 quantize —
  solver cut omy 7→5 corroborates; adder-path LSB leakage ∝ C axis),
  re-scan the 60-vector trace; multi-opcode bridge (ymacd, mac_p1
  rows in the journal) -> joint solver; `next_probes_joint2.csv` ->
  `solver_probes_to_agenda.py`; degenerate-partition 2-selector K
  sweep (w/wc2 promote candidates); K=7 decode (recorded-only);
  structural zero-bench queue (imm-past-instruction ~629, sdram1
  descriptor, mac_p1wc1 clean template 851 ops).

## Bench-window budget (batched, one sitting)

c3 (8) + c4 (9) + r-suffix pair probes (~6) + c0y/c2r agenda (sized
by the generator, expect a few hundred like macph's 852) + emitted
matrix-row probes (~8). Preflight `tools/recover.py` first; recovery
registry handles mid-window cures; power-cycle only if it fails.

## Infra notes for the iteration runner

- Word-level floor hook (playbook scoreboard TODO) — first-priority
  infra item, unbuilt: kernel_stats counts CLASS floors, so
  word-specific promotions (wc2r/wc3r) do not propagate into the
  tally. The cohort table above is variant-level (accurate); the
  family aggregate is not self-measuring.
- Cross-lock codec test (Rust `DspWord` ↔ Python isa vectors,
  `dsp-model/tests/data/word_vectors.txt`, regenerate via
  `tools/gen_crosslock_vectors.py`) is GREEN in `make test` —
  word-convention drift now fails a test, not a scan interpretation.
- Journal is append-only (3,096 rows, 35 from Phase C);
  `journal_to_vectors.py --stages` selects trace slices.
