# NEXT-OP-6 — iteration 9 handoff (retargeted 2026-12-13, ~5× multi-track scope)

Retargeted at `mc-1r1` HEAD `4576b73` / `roland-plugout-reveng` HEAD `7a88547` (`isa_sha = 008502ace7972d8a`, clean trees, **0** partition violations).

- **Governing playbook:** `docs/OPCODE-TO-EVIDENCE-PLAYBOOK.md` (bench NOT rationed; size agendas by information value; recovery registry cures).
- **Live tooling:** `tools/probe_lib/` (cross-locked `raw_encode`, fixed MSB-aligned `decode_raw_imm` / `extract_slot_imms`, cached `Construct`, fixed `dmap`), `tools/run_window.py` (`prepare` -> `execute`), `tools/promote_gate.py` (~25 s full protocol, **0** allowed partition violations), `tools/refresh_corpus.py`, `tools/validate_journal.py`, `tools/render_window_docs.py`, `make progress`, and `isa.synthesize_class` / `asm.Assembler(synthesize=True)` (no need to hunt `isa.json` for host classes).
- **Live state (recompute fresh via `make progress`, never inherit):** `raw 5,056` (`quarantine=off`), `zero-raw 571/1567`, `roundtrip 1561/1561` (`mnemonic-only 512`), `quarantined 72`, `exact 238,166` / `measured 64,490` / `inferred 6,530` (**8** active `mac` families). Lattice (`traces/joint_iter8.csv`, 354 vectors): **8** surviving profiles (`rounded_mode` 2-way, `one_minus_y` 4-way, `unrounded_mode` unexercised). Journal: `docs/kernels/probe_journal.jsonl` (4,051 rows, append-only).

---

## Execution Rules for This Multi-Track Batch (Binding)

1. **Commit-per-track checkpointing:** Finish **every** Track below with `python3 tools/promote_gate.py --dry-outputs` (must PASS with **0** partition violations), `make refresh-census`, `tools/validate_journal.py`, structured verdict JSON + doc addenda (`tools/render_window_docs.py`), and a clean commit in **every** touched repo (`roland-plugout-reveng` first, then `mc-1r1`) **before** starting the next track.
2. **Pre-registration before bench:** Every generator docstring / agenda `pred` is written and committed/frozen BEFORE the first live probe. Mismatches are recorded and fitted offline, never patched.
3. **Per-family bailout cap (Track 2):** If any single `mac` family does not fit bit-exact after 1 offline re-fit + 1 discriminating silicon grid, record the fork in the verdict JSON and move immediately to the next family. Do not loop on one stubborn variant.
4. **Honesty rules:** `quarantine="off"` for all ground-truth consumers; `ALL-ONES` probes recorded, never gated; determinism repeats mandatory on `ld`-carrying constructions; channel gates require explicit control separation (`staged != no-prefix baseline`); golden zero-diff checked at **64 samples** (canonical `NSAMPLES=64`).

---

## Track 1 — Close 8→1 Lattice Residual + Promote `cond` (9,423 ops) + `p7` Repeat

1. **Close lattice (8 → 1 profile):**
   - Run `./target/x86_64-unknown-linux-gnu/release/dsp-profile-solver traces/joint_iter8.csv --probe-dests <points.csv>` from `mc-1r1` root (workspace target dir is `mc-1r1/target/`).
   - Bench the discriminating subset covering `rounded_mode` (`mul_pure_tie_odd/even/odd_neg`, 1.5-LSB odd splits ToEven vs Truncate), `one_minus_y` (`omy_*` splitters), and `unrounded_mode` (top `nr`-tagged `round=false` recommendation).
   - Preflight `tools/recover.py`, determinism repeats on `ld`-carrying rows, append to `traces/joint_iter9.csv`, verify 1 surviving profile.
2. **Promote `cond` (`9,423` word-ops, `measured -> exact`):**
   - Re-pin and re-run `cond` k1 dest + branch projections (104 rows) against the **FINAL** closed 1-profile class (the sole iter-8 diverge `tie_pure_neg cc4` sits on `rounded_mode`).
   - If 104/104 passes, promote `cond` via full `promote_gate.py`, register in `SANCTIONED_MNEMONICS` if required, record `tie_pure_neg cc4` resolution in `isa.json` evidence.
3. **`p7` repeat adjudication:**
   - Re-stage exact `p7` (`P = 1+2^-23`) under a fresh unique probe ID. Reproduces → record as `c0y` law fork; does not → close as recorded bench-noise fork.
4. **Checkpoint:** run `promote_gate.py`, `make refresh-census`, commit both repos.

---

## Track 2 — Sweep All 8 Remaining Active `inferred` `mac` Families (6,530 ops)

Target cohort (verify fresh via `docs/kernels/softop_cohort.json`):
`mac_p1p2c2r` (3,656), `mac_p1wc1` (850), `mac_p1p2c3r` (773), `mac_p1p2wp2c0y` (647), `mac_p1p2c1` (450), `mac_p1p2wp2c1` (57), `mac_p1c2r` (57), `mac_p1p2wp2c3r` (40).

Method per family (in descending op-count order):
1. **Offline re-fit FIRST (zero bench):** Decode existing `probe_journal.jsonl` rows for the family using `tools/probe_lib/numfmt.py` (`extract_slot_imms` / `decode_raw_imm`, fixed `<< (32 - width)` MSB alignment) and test the ISA-documented equation first (M1 lesson: `mac_p1p2c0y` fit 336/337 rows to `rX*Y + Z + W` once immediates were decoded properly). Only invoke the class-`0x60` sequence-store channel if a family demonstrably consumes a fed bank cell (with explicit `staged != no-prefix` control).
2. **Batched silicon verification:** Pre-register discriminating grids (register + imm + W/C sweeps, cross-class check using `asm.Assembler(synthesize=True)`, determinism repeats).
3. **Promote** every family achieving bit-exact fit via full `promote_gate.py` (family-split promotion). Apply the **per-family bailout cap** if a family forks.
4. **Checkpoint:** run `promote_gate.py`, `make refresh-census`, commit both repos.

---

## Track 3 — Batch-Adjudicate All 72 Quarantined Variants (−2,442 `raw` lines)

Run 3 orthogonal bit-law sweeps (instead of 72 individual campaigns), pre-registered and determinism-checked:

1. **`alu_b` (33 quarantined variants):** One batched sweep verifying the `k1 = b & 0xE` twin law, immediate-operand paths (`andi/ori/xori/xnori`, `absxi/absyi`), flag forms, and `bnoop2`/`bnoop3` (~60–80 probes). Un-quarantine & promote every verified group; retire or mark refuted any non-matching variant.
2. **`mac` (36 quarantined variants):** One batched sweep verifying `D >= 8 -> result/2` (`mac_*h`) across already-`measured` MAC families + `mac_noop`/`mac_hnoop` (~70–90 probes). Only un-quarantine `mac_*h` whose base MAC variant is already `measured`/`exact`.
3. **`transfer` + `alu_a` (3 quarantined variants):** 12-seed state-diff sweep covering `tnop` (17 corpus mode bytes — **prioritize content-like `0x04`, `0x20`, `0x70`** from `tnop_context.py` + `0xa8` 952×), `ldb5ds` (store-side direction), and `alu_a` `nop3` (op-0 sub-code 3 inert).
4. **Checkpoint:** run `promote_gate.py`, `make refresh-census`, commit both repos.

---

## Track 4 — High-Yield `raw` Tail Harvest (~660 `raw` lines)

Two compact orthogonal probes targeting the top remaining buckets in `docs/kernels/isa_gaps.json`:

1. **`register-out-of-range r8..r15` (~512 lines):** Probe `D >= 8` on `alu_a`, `alu_b`, and `transfer` to measure the exact silicon law (analogous to `sum8` / `mac_*h` `/2`) and model verified forms in `isa.json`.
2. **Non-zero high bits on `cond` / `jmp` (~150+ lines, `word-diff slots`):** Probe whether the upper bits seen in vendor `cond`/`jmp` words (e.g. `0xcd00` vs `0x0d00`, `0x4092` vs `0x0092`) are architecturally free (`.free` mask in `isa.json`) or carry a semantic modifier.
3. **Final checkpoint:** run `promote_gate.py`, `make refresh-census`, `make progress`, seed `NEXT-OP-7.md` (~100 lines max), and commit both repos.

---

## Results — Track 2 (P6-MACP10, 2026-12-14)

Full verdict: `docs/kernels/p6_track2_verdict.json` (+ `docs/kernels/p6_track2_fit.json`, `p6_macp10_verdict.json`). Offline re-fit then ONE discriminating grid per family (cap honored):

- **Silicon-confirmed laws:** `mac_p1p2c3r` `rD <- rD + rX*Y + imm32*Z` (32/32 EXACT, G-DET 16/16) and `mac_p1p2wp2c1` `rD <- -rX*Y + W + imm16*Z` (32/32 EXACT, G-DET 16/16) — evidence entries in `isa.json`, **status stays `inferred`**: the promote-gate partition law requires per-`(class, body_len)` probe runs (773 + 57 lines span body_len 3..8; the constructed programs certify their own shape only). Promotion is the NEXT-OP-7 seed. Zero gate weakening: the family-wide flip (792 partition violations) was REVERTED.
- **Forks recorded (cap):** `mac_p1wc1` 46/48 — 2 co-unit staging-contamination rows (dest = K*C, staged Y term gone, rows move run-to-run); `mac_p1p2c2r` canonical rows all exact, f32-grid-imm renderings carry the 1..10 LSB leak tier + 1 repeat dest-instability; `mac_p1p2c1` every family shape refuted (hidden-plane term); `mac_p1p2wp2c3r` plane-atom law fit deferred (48 ref rows, 21/24 det); `mac_p1p2wp2c0y` carrier construction refuses (zero rows); `mac_p1c2r` unbenchable (zero rows).
- **Grid-1 VOID recorded:** slot-index register addressing defect in the generator predictions (non-canonical templates); journal rows kept, grid-2 re-keyed `macp10b` predicts through `e["ops"]` with per-seed store keys.
