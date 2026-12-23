# MC-1R1 Backlog

Tracking future engineering, ISA reverse-engineering, and compiler/toolchain work for `mc-1r1`.

---

## 1. BMC DSP ISA & `isa_bridge.toml` Gaps (from 2026-12-16 Audit)

### 1.1 Misclassified `policy = "lift_only"` Ops to Fix
Ticket ledger for the 2026-12-23 stock emission-parity census: [`ISA-PROMOTION-TICKETS.md`](ISA-PROMOTION-TICKETS.md) (T1–T4; each ticket carries its stock-exhibit evidence, work list, and gate). **STATUS 2026-12-24: T1–T4 all PROMOTED with law pins (AUDIO_AND_DSP laws 25–29; probes `tools/probe_emission_parity.py` T1/T2 + T1b–T1e); certified frontier `1ebfaf28` (sec0 1,694 / est 1,720, cert 6/6 0/115; SDK suite 16/16; sugar_diff 17/17; k845 1/1). Open items tracked in the ledger: T1/T2 frontier-picks > 0 (stock fat-bundle shapes), T3 `mac_p1p2c1r` BLOCKED (law-shape refuted, probe owed), sec0 gap −96 (measured lever: ld/st spill reduction).**
- [x] **T1 — Promote `stf`/`ldf` field-form transfers (stock seg42 `124` sites: `stf` 66 + `ldf` 58; bridge `lift_only`, builder offers `0`)** (opened 2026-12-23):
  - Probe one field-form load + one store on live DSP5 (OPCODE-TO-EVIDENCE m1–m5), write the law into `isa.json`, promote the `stf`/`ldf` + mode-`62/14/16/18` `ld`/`st` rules to `policy = "both"`, and wire field-address transfer encoding in `sched_export.rs` / `emit_asm.py` + the transfer selector so the builder OFFERS them.
  - Gate: sim law tests, k42 bit-exact differential, sec0 census delta at BUNDLE level (prior unit-neutral audit is unverified for packing: stock's field forms ride its 6-transfer bundles), `k845_comp` cert replay (harness-change rule) + `k42_cert.py` 6/6.
- [ ] **Remap `add` (`op=0, X=6`) and `sub` (`op=0, X=7`) to `op = "add_h"` (`hreg = 6, 7`):**
  - Live DSP4 silicon probes showed `add` computes `rD + Y + h6` and `sub` computes `rD + Y + h7` (not `rD + Y` or identical copies), completing the `addh4..addh7` (`op=0, X=4..7`) family.
  - Determine what hardware registers `h6` and `h7` represent/how they are written (`hset`?), document them in `isa.json` / `AUDIO_AND_DSP.md`, and expose them in `roland-plugout-reveng/sdk/bmc_edsl/isa_bridge.toml` with `policy = "both"` under `op = "add_h"`.

### 1.2 Under-Modeled Capabilities Currently Gated as `lift_only`
- [ ] **Support memory-resident `C` cell operands on `coefreg = 1` MACs (`mac_p1wc{2,3}r`, `mac_p1p2c{1,2,3}r`):**
  - In `isa.json`, `coefreg = 1` reads `C` directly from a data memory cell (`C * rZ`) without spending a `ld` slot or register.
  - Extend `Op::Mac` / `MacTerm` in `roland-plugout-reveng/sdk/bmc_edsl/src/ir.rs` (and `sched_export.rs` / `emit_asm.py`) to optionally carry a `MemRef` on `C` and promote these variants from `lift_only` to `both`.
- [ ] **Promote alternate Bank-1 transfer modes into the eDSL (`ldb1_70`/`stb1_70`):**
  - DONE (2026-12-21): `ldb2_8a`, `stb2_8a` (`h6`-indexed, no post-inc), and `stb2_8c` (`h4`-indexed + `post_inc = true`) modeled to DSP5 silicon (`Op::LoadIndexed`/`StoreIndexed::post_inc`, `bank2_indexed_post_inc_matches_dsp5_silicon`) and promoted to `policy = "both"` in `roland-plugout-reveng/sdk/bmc_edsl/isa_bridge.toml`.
  - DONE (2026-12-22): `stb5h7_db` (`mode = 219, R >= 8`) verified on live DSP5 silicon and promoted to `policy = "both"` (replacing the mnemonic-colliding `ldb5h7` `mode = 223` store).
  - DONE (2026-12-24, ticket **T4**): `stb1_70` (`mode = 112`) promoted to `policy = "both"` — law already silicon-measured (isa.json P8-S2: `bank1[h4 + Y] <- r(R-8)`), sim pin `silicon_laws::law30_stb1_70_bank1_h4_emission`, stock x12/4 segs (seg24/27). `ldb1_70` stays `lift_only`: ZERO stock usage in the 1,567-seg exhibit corpus (Rule 9: no promotion obligation). `ldb5h7` store-variant residue: fixed form emits (74 picks in the certified frontier).
- [x] **T2 — `f6` producer (`add_h_mod512` at h-register advance sites; stock seg42 `200` sites, rule plumbed, builder offers `0`)** (opened 2026-12-23, ledger: [`ISA-PROMOTION-TICKETS.md`](ISA-PROMOTION-TICKETS.md)):
  - Emit-side producer at every `hreg`-advance site, sim test for the mod-512 law, co-unit/layout invariance checks per `OPCODE-TO-EVIDENCE-PLAYBOOK.md`. Expect ~`200` removed advance-add units. Gate: same as T1.
- [x] **T3 — immediate-Y mac variant family (`mac_p1p2c0y`/`mac_p1p2wp2c0y` + `c1/c2/c3/r` siblings in `lift_only`)** (opened 2026-12-23 — Rule 9 requires a ticket on every `lift_only`; the law-24 interlock never had one):
  - OPCODE-TO-EVIDENCE field sweep per family (product-gate bits, W/Z roles, rounding, saturation), `isa.json` variant-semantics rewrite, sim law tests; promote + producer ONLY where a corpus segment needs it (`tools/kernel_stats.py` tally sets priority — stock seg42 does NOT: its sites are register-form 3-term ADDERS, products intentionally absent, and our emission is already at pick parity `mac_p1p2c0` 128 = 128, `ymacd` 324 = 324).

### 1.3 Missing ISA Symmetries & Unverified Encodings to Probe on Silicon
Use `mc-1r1/tools/dsp_silicon_harness.py` (`dspcapture`) on live DSP4/DSP6 hardware to test whether these gaps in `roland-plugout-reveng/asm/isa.json` are valid hardware encodings:
<!-- All modes listed below currently decode as quarantined `tnop` no-ops (only
`mode = 218` is not: `ldb5` owns `R < 8` there and the `R >= 8` store slot is
unmapped), so probing them also feeds the §1.4 quarantine cleanup. -->
- [ ] **`transfer` indexed `h4..h7` gaps:**
  - Bank 1 indexed (`96, 100, 104, 108`): **`mode = 108`** (`ldb1idx_h7` / `stb1idx_h7`) is missing.
  - Bank 4 indexed (`200..203`): **`mode = 201, 202`** (`h5`, `h6`) are missing.
  - Bank 6 indexed (`232..235`): **`mode = 233, 234`** (`h5`, `h6`) are missing.
  - Bank 5 indexed (`216..219`): **`stb5`** (`mode = 218` store counterpart to `ldb5`) is missing.
- [ ] **`transfer` `ldreg_bN` / `streg_bN` bank gaps (`144..151`):**
  - Banks `0, 1, 4, 5, 6` (`144, 145, 148, 149, 150`) exist; probe **Banks `2, 3, 7` (`mode = 146, 147, 151`)**.
- [ ] **`alu_b` `inferred` shift variant:**
  - Certify **`shrn1`** (`b11_8 = 13, mode = 3`), the missing `measured` counterpart to `frexp1` / `shl1` / `shr1`.
- [ ] **`alu_a` `D >= 8` extended destination encodings (`op = 0, X = 1..7`):**
  - Only `sum8` is currently mapped for `D >= 8` (`add3r` is the `D < 8` form); check whether `op = 0, X = 1..7` with `D >= 8` encode anything distinct.

### 1.4 Uplift Quarantined & `inferred` Variants/Classes to Non-Quarantined `measured`/`exact`
Current `roland-plugout-reveng/asm/isa.json` baseline: `178` certified non-quarantined variants (`40` `exact`, `138` `measured`), `38` quarantined (`14` `measured` + `24` `inferred`), `38` non-quarantined `inferred`, `1` `raw`; and `120` certified classes (`1` `exact`, `119` `measured`) vs `144` `inferred` classes.
- [ ] **Clear the 38 quarantined variants (probe on live DSP4 silicon & remove `quarantine`):**
  - `33` `/2` (`D >= 8`) `*h` MAC variants (`14` `measured` + `19` `inferred`).
  - `5` `inferred` control/no-op/abs variants: `nop3` (`op=0, X=3` — already verified as true NOP on DSP4), `absxi`, `mac_hnoop`, `mac_noop`, `tnop`.
- [ ] **Certify the 38 non-quarantined `inferred` variants (`inferred` -> `measured`/`exact`):**
  - `21` `alu_b` variants (`bnoop2`, `bnoop3`, `absxf`/`absxif`/`absyf`/`absyif`, `shrn1`, and `14` immediate/complement bitwise variants such as `andi`/`ori`/`xori`/`andn1`/`orn1`/`xnor1`).
  - `17` `mac` variants (`mac_p1b9`, `mac_p1c0`, `mac_p1w2b9`, `mac_p1w2c0`, `mac_p1w2c1`, `mac_p1p2wc0`, `mac_p1c1r`, `mac_p1c3r`, `mac_p1w2c*r`, `mac_p1wc1r`, `mac_p1p2wc*r`, `mac_p1p2wp2c*r`).
- [ ] **Certify the 144 `inferred` instruction classes (`inferred` -> `measured`):**
  - Run silicon slot-array/layout verification across the remaining `144` `inferred` classes (including multi-unit classes like `0x258` `MABTNR`) and promote matching rules in `roland-plugout-reveng/sdk/bmc_edsl/isa_bridge.toml` from `lift_only`/`opaque` to `both`.

---

## 2. Compiler & On-Silicon Verification Roadmap
- [x] **Move `temp/` eDSL + CP-SAT scheduler + `emit_asm.py` into `roland-plugout-reveng/sdk/bmc_edsl/`** (completed 2026-12-16).
- [x] **Certify `k1458_fx` (`seg 1458`, native DSP5) bit-exact on live silicon** (completed 2026-12-21, `1,238` hw / `136–137` cyc vs `1,316` / `148` stock; `0` mismatches on `0x03B8`, `0x200A`, `0x200B`, and upstream state cells with `--remap-delay-to-bank0 --defuse-ring`). Resolved `ymacd` Law 14 (1-output `rD <- rY + rD * rX`), pre-mul stores, `isa.json` layouts `0x2D8`/`0x318`/`0x590`, and `bic` `rX = r1` encoding pin.
- [x] **Restore `k845_comp` control canary on live DSP4 silicon** (verified 2026-12-21: `BIT-EXACT MATCH`, `16×2`, `0` mismatches, `0x2032:15/15`, `0x2033:15/15` with `--seed-bank6-auto`).
- [x] **Scheduler & bank-constraint upgrades landed (2026-12-21):** `fwd_1p_3.0s` rolling CP-SAT + safe boundary relaxation, `(8, 8, 8)` lookahead warm start, `os.cpu_count() - 2` worker default, `random_seed = 101`, Bank-4 (`MXM`) `1R/1W` cap (`_bank_port_cap`), per-core Bank-4 aperture check (`LinkError::IllegalMxmAccess`), and union-find RMW coalescing in `_linear_scan_regalloc`.
- [x] **Certify `k2_dsp2` (`seg 2`, native DSP2) bit-exact on live silicon** (completed 2026-12-21): voice strip 0 (`k2_voice_strip`, `218` hw vs `stock:2` `013..039`) **`0/22` mismatches (`22/22` non-zero, `Δs = 0`)**; stereo bus mix tail (`180..187`) **`0/4` mismatches (`4/4` non-zero)**. Fixed `sched_export.rs` exporting `mem_bank = None` for indexed/reg-indirect ops (caused 3 Bank-1 reads/cycle).
- [x] **Certify `k1_dsp0` (`seg 1`, native DSP0) bit-exact on live silicon** (completed 2026-12-21): `k1_exp_curve` (`129` hw vs exact-width `stock:1` `555..582`) **`0/10` mismatches (`10/10` non-zero)**; `k1_mix_tail` (`43` hw vs `stock:1` `743..748`) **`0/3` mismatches (`3/3` non-zero)**; `run_shaper_stage` aligned to live DSP0 `040..046`. Fixed `cpsat_sched.py` `expsplit`/`min|min`/`max|max` single-issue laws (`AUDIO_AND_DSP.md` §§7, 9) and `emit_asm.py` `mac_p1p2c*` swap bug.
- [x] **k42 stereo-sugar port (2026-12-23)**: ALL pair-structured sections ported (band banks, resonators, stage1/tail, resonator gain, synth banks, output sum/tail, final mix, wet/dry mix, mix loop, tap filters/envelopes; `StereoCells::split` for split-bank state runs; `sugar_diff_k42` **17/17** bit-exact; preamble DMA / meters / delay-clear stay hand-written — no pair structure). Full program shipped certified: guard ACCEPTED seed 101 est `1,822` margin `226`, `k42_cert.py` **6/6** `0/115`, digest `cae55829…` (15,403 hw, sec0 1,796 = +99 vs mono-frontier 1,697, inside ±100 rolling noise; kernel census sugar 688 vs baseline 692 bundles).
- [x] **mac-shape parity (2026-12-23 audit)**: sugar export offers `ymacd` 972 / `ymsubd` 2,852; cpsat picks `ymacd` **324** (= stock 324), `ymsubd` 449, `mac_p1*` 1,379. Gap CLOSED by the StereoSig port (RMW accumulator idiom binds; mono frontier emitted 0).
- [ ] **k42 shape parity (frontier sec0 1,694 -> < 1,598, gap -96)** — record CORRECTED 2026-12-23 by the stock encoding-parity census ([`ISA-PROMOTION-TICKETS.md`](ISA-PROMOTION-TICKETS.md)): the 1-unit register-form 3-term adders are **AT parity and shipping** — cpsat picks `mac_p1p2c0` **128** (= stock 128), `mac_p1p2wp2c0` (stock 68), `ymacd` **324** (= 324). The law-24 attribution "stock's sites use IMMEDIATE-Y coefficients" is **refuted by the exhibits**: stock's `mac_p1p2c0`/`wp2c0` sites are register-form, the products are *intentionally absent* (the measured adder law), and the bundle's single immediate word is the co-bundled `mac_p1 … #0.5` rounding op. `fuse3` failure fully explained: we bound products INSIDE the y-form; stock binds 3-term SUMs with products pre-computed by legal `mul` sites. The imm-Y rules stay `lift_only` under ticket **T3**. 2-product `mac_p1p2` fusion remains measured-REJECTED (est 2,042..2,069, memory-op-bound, law 12). OPEN emission-parity gaps with stock users: **T1** `stf`/`ldf` (stock x124, offers 0) and **T2** `f6` (stock x200, offers 0) — the earlier "f6/stf/ldf unit-neutral" audit is demoted to UNVERIFIED at bundle level (stock rides them in 6-transfer bundles). Remaining pair deficit (582 vs 480) = register-bound PACKING (stock scalar 1-live/val + 4–6-transfer bundles; StereoSig 2-live-reg/val on the 8-reg machine). OPEN lever: resonator ld/st spill reduction (464 ld / 256 st per pair vs 19+10 semantic per channel).

- [x] **Certify `k42_dsp5` (`seg 42`, native DSP5) end-to-end bit-exact on live silicon** (completed 2026-12-22): full single-image multi-section `bmc_edsl::Program` (`sec0 + f7 r7,r0 + 0x001F, 0x0001 + sec1`, **`14,968` hw / `1,732` bundles, `0` spills** vs `15,683` hw / `1,608` bundles stock, `−715` hw / `−4.6%`, **ZERO call neutralization**) certified **`0/115` diffs (`103/115` non-zero)** across `samples = 1, 2, 4` covering all 19 `sec0` stages + all 20 Bank-5 meters + all 4 live `sec1` Bank-2 delay-clear boundaries (`0..129` cleared, `130` untouched); `k42_taps_prog` also `0/23` diffs (`13/23` nz) verifying `sec1` Bank-0 clears. Unlocked silicon-verified fixes for phantom 3-pipe classes (`a_cnt+m_cnt>=3 || b_cnt>=3`), 3-compute+1-`C` classes, `absy|absy` single-issue, `hset`+`setflags`, Bank-5 `1W/cycle`, exact `setflags` slot binding, and `stb5h7_db`.
- [ ] **Expand bit-exact silicon verification:** Reimplement and verify additional certified stock DSP segments across DSP0..DSP6 using `mc-1r1/tools/dsp_silicon_harness.py compare`.
  - Certified so far: `k845_comp` (`seg 845`, DSP4 & DSP6), `k1458_fx` (`seg 1458`, DSP5), `k2_dsp2` (`seg 2`, DSP2), `k1_dsp0` (`seg 1`, DSP0), **`k42_dsp5` (`seg 42`, DSP5 — full single-image multi-section, zero call neutralization)**.
- [ ] **Root-cause Bank-3 (`IOMD0`) `-2/+2` frame ping-pong beat in `dspcapture` (2026-12-21 finding, `AUDIO_AND_DSP.md` Law 19):**
  - Symptoms (live-verified DSP5): both `RAW` (`0x4113_E280`) and `IEEE` (`0x4113_C280`) views of `0x6000`, `0x6020`, and `0x60A0` exhibit a crisp `-2` frame lag held for ~7–17 frames followed by a `+2` snap-back, repeating roughly every ~40–45 frames (~1 ms at 44.1 kHz). Adding `st r0, [60a0]` to the same program (`pad = 700`) also causes `DT1 0x2050` to skip (`[(2,1,0), (3,0,3), (4,3,5)]`).
  - Workaround in place: `dsp_silicon_harness.py` uses static `DT1` (`RING_MIRROR_BASE = 0x2700`), which gives `0/64` skips across 3/3 runs for segments that do **not** touch Bank 3.
  - Next probe: log `(0x4110_0030, DSP_MICROS_CNT)` timestamps in `core1/src/main.rs::DspCapture` around each `IOMD0` store/read to determine whether the beat originates in DSP stall time vs. the ARM `0x4113_xxxx` read mirror (or `DAI`/I2S buffering from `audio_poc.rs`'s `0x4110_0100..0x4110_0188` setup).
