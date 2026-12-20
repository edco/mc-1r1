# MC-1R1 Backlog

Tracking future engineering, ISA reverse-engineering, and compiler/toolchain work for `mc-1r1`.

---

## 1. BMC DSP ISA & `isa_bridge.toml` Gaps (from 2026-12-16 Audit)

### 1.1 Misclassified `policy = "lift_only"` Ops to Fix
- [ ] **Remap `add` (`op=0, X=6`) and `sub` (`op=0, X=7`) to `op = "add_h"` (`hreg = 6, 7`):**
  - Live DSP4 silicon probes showed `add` computes `rD + Y + h6` and `sub` computes `rD + Y + h7` (not `rD + Y` or identical copies), completing the `addh4..addh7` (`op=0, X=4..7`) family.
  - Determine what hardware registers `h6` and `h7` represent/how they are written (`hset`?), document them in `isa.json` / `AUDIO_AND_DSP.md`, and expose them in `roland-plugout-reveng/sdk/bmc_edsl/isa_bridge.toml` with `policy = "both"` under `op = "add_h"`.

### 1.2 Under-Modeled Capabilities Currently Gated as `lift_only`
- [ ] **Support memory-resident `C` cell operands on `coefreg = 1` MACs (`mac_p1wc{2,3}r`, `mac_p1p2c{1,2,3}r`):**
  - In `isa.json`, `coefreg = 1` reads `C` directly from a data memory cell (`C * rZ`) without spending a `ld` slot or register.
  - Extend `Op::Mac` / `MacTerm` in `roland-plugout-reveng/sdk/bmc_edsl/src/ir.rs` (and `sched_export.rs` / `emit_asm.py`) to optionally carry a `MemRef` on `C` and promote these variants from `lift_only` to `both`.
- [ ] **Promote Bank-2 writes & alternate Bank-1/Bank-5 transfer modes into the eDSL (`stb2_8c`, `ldb1_70`/`stb1_70`, `stb5h7_db`):**
  - DONE (2026-12-16): silicon semantics are certified — all three are non-quarantined `measured` variants in `roland-plugout-reveng/asm/isa.json` (`stb2_8c` `mode = 140, R >= 8`; `ldb1_70`/`stb1_70` `mode = 112`; `stb5h7_db` `mode = 219, R >= 8`).
  - REMAINING: all three are still `policy = "lift_only"` (decode-only, not emittable) in `roland-plugout-reveng/sdk/bmc_edsl/isa_bridge.toml`; promote to `both` (plus IR / `sched_export.rs` / `cpsat_sched.py` support) when a delay-line-writing or Bank-1/5 kernel needs them.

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
- [ ] **Expand bit-exact silicon verification:** Reimplement and verify additional certified stock DSP segments across DSP0..DSP6 using `mc-1r1/tools/dsp_silicon_harness.py compare`.
  - Verified / recorded so far: `k845_comp` (seg 845) bit-exact on live DSP4 **and** DSP6 (`AUDIO_AND_DSP.md` §7); harness `selftest` covers DSP0..DSP6 execution plus the 19,523-halfword Segment 3 load on DSP6 (`AUDIO_AND_DSP.md` §1).
  - **`k1458_fx` (seg 1458, native DSP5) — rungs 0/1 done, rung 2 open (2026-12-16).** Current build: **1,235 halfwords / 146 cycles** (supersedes the stale 1,217/134) vs stock 1,316 hw / 148 instrs.
    - Rung 0 (port fidelity): re-read against a fresh `Table.load(quarantine="off")` disassembly of stock 1458 — 123 `exact` + 25 `measured`, 0 `inferred`, 0 `raw`.
    - Rung 1 (clean compile + static checks): `cargo test` green (2 bridge + 6 e2e incl. `e2e_k1458_fx_largest_certified_audio_segment`); new gate `mc-1r1/tools/e2e_artifact_check.py` PASS (1,235 hw, 146 cycles, 581 IR ops, 0 raw lines, 48 poked relocations, clean asm→bytes→asm round-trip).
    - Rung 2 (silicon `compare`, DSP5): **blocked, run stays `VACUOUS` (exit 2).** The vendor side's audio-output store is the bundle `3d06 00f8 8fe0 200a cfe2 200b` = `cond 0,15,8 | st r0,[200a] | st r4,[200b]`, and that bundle **wedges the core** in the frame-gated `dspcapture` path (bisect: stock prefixes live through instruction 145, dead at 146; bundle in isolation wedges DSP5 and DSP4). The harness neutralizes it to unconditional stores (law 8, `--no-neutralize-cond-gates` to disable), which makes the vendor image frame-live. With that in place both images agree **bit-exactly, 0 mismatches over 32 samples x 16 probed cells**, on every cell that carries energy (`0x2008` input, `0x0352`, `0x0360`, `0x036E`), and the agreement is reproducible across invocations — but the audio outlets `0x200A`/`0x200B` are zero on **both** sides under every seed/stimulus combination swept (`impulse`/`sustained`/`dc`, ENV `0.125..1.0`, poked `0.25..1.0`, 64..256 frames), so the anti-vacuity gate refuses to certify. Rung 2 on the outlet is NOT closed; closing it needs an outlet-observation path whose relay phase is validated on both sides (law 13).
    - Silicon findings from this work (all live-verified, recorded as laws 8-13 in `AUDIO_AND_DSP.md`): `00f8` cond-op wedge; `dspcapture` framing/input-feed/bank-2 taps all exonerated; 48 ARM-poked PRG immediates make an un-poked vendor segment silent; per-cell non-vacuity; **Bank-1 residue made `compare` non-deterministic** (fixed by clearing all 2048 Bank-1 slots); shifting-cell reads are not evidence.
    - **Control regression (blocker):** `compare --dsp 4 --prog-a stock:845 --prog-b roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json --in-cells 2030,2031 --out-cells 2032,2033` is now `VACUOUS` (both sides silent) through today's capture path, and `--seed-poked-auto` refuses to run it (`prog-a` has 9 ROM-zero poked slots, `k845_comp` declares 18 relocations). The documented DSP4/DSP6 certification of `k845_comp` does not reproduce via `compare` with the current harness and needs re-establishing.
  - REMAINING: full `compare` evidence for segments on `DSP0..DSP3` and DSP5 (native-unit runs).
- [ ] **Root-cause Bank-3 (`IOMD0`) `-2/+2` frame ping-pong beat in `dspcapture` (2026-12-21 finding, `AUDIO_AND_DSP.md` Law 19):**
  - Symptoms (live-verified DSP5): both `RAW` (`0x4113_E280`) and `IEEE` (`0x4113_C280`) views of `0x6000`, `0x6020`, and `0x60A0` exhibit a crisp `-2` frame lag held for ~7–17 frames followed by a `+2` snap-back, repeating roughly every ~40–45 frames (~1 ms at 44.1 kHz). Adding `st r0, [60a0]` to the same program (`pad = 700`) also causes `DT1 0x2050` to skip (`[(2,1,0), (3,0,3), (4,3,5)]`).
  - Workaround in place: `dsp_silicon_harness.py` uses static `DT1` (`RING_MIRROR_BASE = 0x2700`), which gives `0/64` skips across 3/3 runs for segments that do **not** touch Bank 3.
  - Next probe: log `(0x4110_0030, DSP_MICROS_CNT)` timestamps in `core1/src/main.rs::DspCapture` around each `IOMD0` store/read to determine whether the beat originates in DSP stall time vs. the ARM `0x4113_xxxx` read mirror (or `DAI`/I2S buffering from `audio_poc.rs`'s `0x4110_0100..0x4110_0188` setup).
