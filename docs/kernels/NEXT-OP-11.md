# NEXT-OP-11 — iteration 14 seed (post P8-KC1, KERNEL-COMPILE PIVOT closed)

Anchors: mc-1r1 HEAD (post P8-KC1), roland-plugout-reveng HEAD 447ac76,
isa_sha a624f33b5c42d382, journal 10,284 rows, quarantine 40, lattice 86
survivors (5 locked / 4 open), 1,567 loader segments (1,560 replayable).

P8-KC1 ran the kernel-compile loop (compile -> replay -> diff) over the
full loader-segment corpus. The machine result (p8_kc1_verdict.json):

- **1,560 / 1,567 segments replay bit-exact** on the device-verified vendor
  C core (NSAMPLES=64). Modeled-vs-replayed **divergent cells = 0** across the
  entire replayable corpus, top-coverage segments included.
- The **7 non-replayable segments (1, 2, 3, 4, 25, 28, 42)** are the
  `0x001F`-barrier housekeeping stubs: the vendor core walks them as
  length-0-header / undecodable-insn programs and structurally rejects them
  (verbatim causes in `kernel_compile_census.json`). These are a
  **structural decode gap** (playbook loop step 2: offline only, zero bench),
  NOT opcode law gaps, and carry 0 replay divergences.
- The **stop condition fires on the closure branch**: divergence census 0 is
  at/below the staging floor (NO-ld 0/24, ld-carrier 19/888) on every
  replayable segment. The ISA model is **corpus-adequate**. Propose the
  **closure report** to the manager.

The mac-family probe path stays FROZEN: no replay divergence implicates a mac
family, so NO unfreeze is proposed (the freeze is the default).

## The frequency-weighted law-gap census (what is left, replay-visible)

`tools/kernel_compile_census.py` ranks every decoded unit-mnemonic by segment
coverage with its replay verdict. Every family the replayable corpus exercises
reproduces the core cell-for-cell (divergent_cells = 0). The remaining
open questions are NOT replay-visible divergences — they are:

1. **Lattice — 4 open datapath axes** (accumulator, adder_bypass_single_product,
   round_flag_scope, unrounded_mode) at 86 / 1,173,744 survivors (6.43 bits).
   5 axes locked (mul_ports, one_minus_y, round_overflow, rounded_mode,
   zero_policy). Closing the 4 open axes needs **targeted datapath probes**
   (playbook step 8: solver-recommended agenda, `solver_probes_to_agenda.py`),
   which are neither kernel-validation replays nor determinism calibration —
   a **bench-scope ruling** for the manager.
2. **Quarantine 40** (`quarantine_triage.json`): (a) 2 word-identity
   collisions (absxi, frexp1) — permanently blocked, no clean probe form;
   (b) 0 family-independent dest-geometry (the alu_b D>=8 dest law was
   consumed by the P6-Q7 Track-0 promotion of the 13 alu_b twins);
   (c) 38 needs-bench (36 mac D>=8 dest-alias twins, mac family FROZEN +
   nop3 / tnop template extensions). Class (c) is probeable in principle;
   the mac portion is frozen.
3. **7 structural segments**: the `0x001F` housekeeping microcode. Offline
   only — map the post-`0x001F` clearing stubs as separately-dispatched
   housekeeping (playbook standing lesson: `0x001F` is a sub-program
   delimiter, not EOF). Zero bench.

## Iteration 14 tracks (closure report + residual value)

0. Anchors + promote-gate on the current tree; refresh-census at
   a624f33b5c42d382; journal validation. (Mechanical.)
1. **CLOSURE REPORT** (main deliverable): assemble the corpus-adequacy case —
   1,560/1,567 replay bit-exact, 0 divergent cells, the 7 structural rejects
   attributed to the `0x001F` housekeeping boundary. State the residual
   open set (4 lattice axes, 40 quarantine, 7 structural) with its
   probeability class. Deliver to the manager; the manager rules on closure.
2. **Lattice closure (offline)**: re-run `joint_bridge.py` -> `dsp-profile-solver`
   (already 86-stable, joint_iter10 == iter9); emit the solver's
   entropy-optimal probe recommendations for the 4 open axes
   (`dsp-profile-solver` CSV-ready output) as the *proposal* the closure report
   carries — do NOT run the datapath bench window without the manager's
   bench-scope ruling.
3. **Structural offline work** (zero bench): characterize the 7 `0x001F`
   housekeeping segments — decode-grammar walk vs the loader size-bounded
   walk (`gen_prog_golden.program_insns`), record the dispatch boundary. This
   is the only remaining way to bring segments 1/2/3/4/25/28/42 into the
   replayable set, and it is decode-grammar work, not silicon.
4. **Determinism budget (recorded)**: NO-ld 0/24, ld-carrier 19/888 (Q7
   tables). No bench. Use as the per-construction budget in any future cert.
5. **Report**: p8_kc1_verdict.json is written; render_window_docs.py appended
   (append-only). Seed this file.

## Protocol bindings (carried)

- Promote-gate before/after every isa.json touch; partition full 0
  violations; never weaken promote_gate. Violation -> revert, record, stop.
- Golden protocol: NSAMPLES=64 regen + A/B attribution (baseline vs
  promoted table) + regenerate only grammar-changed segments + full replay
  suite (make test) green.
- Evidence in isa.json variant `evidence` arrays ONLY; no `$`-prefixed keys;
  no MANAGER-LOG appends.
- Commit order: roland-plugout-reveng FIRST, then mc-1r1.
- Value-level G-DET is PRIMARY (base-row semantics); pair view recorded;
  never retroactive. The wc1 (0x2a0,9) value-level cert is RECORD ONLY:
  shipping it to isa.json status requires a fresh pre-registered cert window
  (manager ruling, MANAGER-LOG 2026-12-14).
- mac-family law grids FROZEN at recorded evidence (P6-Q7 stagnation trigger,
  ratified). Bench open ONLY for kernel-validation replays and determinism
  calibration on existing constructions.

## Stop conditions (carried)

- Any promote-gate violation -> revert, record, stop.
- Closure: the kernel-compile loop shows 0 modeled-vs-replay divergences
  above the staging floor on the top-coverage segments (P8-KC1 CONFIRMED:
  0 divergent cells) -> the ISA model is corpus-adequate; the loop's remaining
  value is quarantine class-(b) promotion (0 available) + lattice closure
  (4 open axes) — deliver the closure report and let the manager rule.
- If a future kernel-compile run finds divergences ABOVE the floor, they
  define the next probe targets — propose unfreezing ONLY the implicated
  mac families, per family, with evidence.


---

## Results (2026-12-14) — P8-KC2

## Addendum 2026-12-14 (P8-KC2) — closure window: structural closure (7 segs -> 1,567/1,567 replay), lattice construction-plateau adjudication, corpus-adequacy case assembled

- structural closure: the 7 0x001F-barrier segments split into 16 dispatch stubs (loader delimiter law vs the core's 31-word-header walk); 13 of 16 stubs transcribe + golden + replay bit-exact, 3 refused (RAW-grid-bounded imms recorded) -> the census is 1567 of 1567 replayable, 0 structural rejects
- divergence census after closure: 0 modeled-vs-replayed divergent cells over 1567 replayable segments; 93 opcode families, divergent-cells sum recomputed = 0
- lattice plateau (P8-LT1): 0 of the solver's menu is benchable on the probeable construction domain; survivors 86 of 1173744 unchanged, 5 of 9 axes locked, 0 cuts - the 4 open axes are a construction-domain boundary, not a bench deficit
- quarantine probeability unchanged: (a) 2 of 40 word-identity blocked, (b) 0 of 40, (c) 38 of 40 needs-bench (mac portion FROZEN); 0 promotions
- determinism floor (recorded, no bench): NO-ld 0 of 24; ld-carrier 19 of 888, all attributed (Q7 tables)
- zero isa.json touches: isa_sha a624f33b5c42d382 unchanged; promote-gate PASS, partition full 0 violations; journal 10284 rows unchanged
- **G-KC2-STRUCT (Track 3) (PASS [PASS: the 7 structural segments joined the replayable set as dispatch-stub sequences (census structural rejects 7 -> 0)]):** 7 of 7 segs stub-replayable; 13 stubs ported green, 3 refused (recorded reasons), 0 rolled back
- **G-KC2-CENSUS (closure criterion) (PASS [PASS: corpus-adequacy at the precision stated (model-vs-core consistency over goldens derived from the same core, frequency-weighted); ADEQUACY IS NOT 'semantics fully known' - the residual open set is carried in track1_closure]):** 1567 of 1567 replayable, 0 structural, 0 divergent cells, 93 families sum 0
- **G-KC2-LATTICE (P8-LT1 gates incorporated) (PASS [PASS as pre-registered (axis gate = RECORDED NOT RUN at 0 benchable probes; never retroactive); the closure report carries the plateau + probeability attribution]):** 3 refusals recorded, 0 rows benched, survivors 86 of 1173744, axes locked 5 of 9, 0 cuts
- **G-KC2-Q (quarantine) (PASS [RECORDED: class-(a) word-identity blocked; class (c) mac portion frozen (no replay divergence implicates a mac family)]):** (a) 2 of 40, (b) 0 of 40, (c) 38 of 40; promotions 0
- **G-KC2-DET (recorded) (PASS [PASS (recorded): the per-construction budget for any future cert window]):** NO-ld 0 of 24; ld-carrier 19 of 888
- **G-KC2-NOISA (protocol) (PASS [PASS: zero gate weakening; commit reveng-first trivially satisfied (reveng untouched)]):** isa_sha a624f33b5c42d382 unchanged; promote_gate PASS (partition full 0); 13 new goldens; make test green
- **Trajectory (manager ruling 2026-12-14) (PASS [CLOSURE READY: the corpus-adequacy case is complete at artifact level with the residual open set carried (4 lattice axes + quarantine 40 + 3 refused stub cores + recorded mac law-layer gaps)]):** closure case assembled (Track 1); lattice bench frontier machine-closed at the construction tier (Track 2); structural residue cleared to 3 recorded stub cores; determinism recorded (Track 4)
