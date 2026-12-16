# MC-101 eDSL Porting Playbook (Worker & Manager/Auditor)

> **Purpose:** Guide a two-agent workflow (**Worker** + **Manager/Auditor**) to reimplement stock MC-101 DSP segments in `roland-plugout-reveng/sdk/bmc_edsl/` (`bmc_edsl` Rust eDSL), verify bit-exactness on live silicon (`dsp_silicon_harness.py`), and uncover & fix real compiler/scheduler/ISA bugs **only through solid silicon evidence rungs**—never by fudging the compiler or relaxing assertions.

---

## 1. Hard Rules (Both Agents)

1. **No speculative compiler/scheduler/ISA edits.** Never modify `roland-plugout-reveng/sdk/bmc_edsl/isa_bridge.toml`, `src/*.rs`, `sched/*.py`, or `roland-plugout-reveng/asm/isa.json` based on a hunch from a failing full-segment run. Every compiler/ISA change requires an **isolated silicon micro-probe** (Rung 3) proving the hardware behavior or a clear disassembly/encoding bug.
2. **Every `compare` must prove non-trivial execution.** A 0-mismatch run where all captured output words are `0x0000_0000` is **invalid** (vacuous). Seed `Bank 6` (`--seed-bank6-auto` or explicit `write_bank6_cell`) and non-zero inputs so outputs are non-zero.
3. **Test on the segment's native DSP (`0..6`).** Some segments access resources/SFUs/IOMD banks only wired to their native DSP unit (`programs.json` `chan`).
4. **No `raw` lines or `quarantine` bypasses.** Target kernels must compile with `0` `raw` words and `Table.load(quarantine="off")`.
5. **Commit / log discipline.** Append hardware laws to `mc-1r1/docs/AUDIO_AND_DSP.md`, keep `roland-plugout-reveng/sdk/bmc_edsl` `cargo test` green, and commit cleanly after each verified segment.

---

## 2. Worker Playbook (Single-Segment Loop)

Before writing a port, read the eDSL reference and optimization guide:
`roland-plugout-reveng/sdk/bmc_edsl/PROGRAMMING.md`.

The Worker takes **one** assigned segment `stock:<id>` (on native DSP `chan`) per batch and climbs the 4 evidence rungs in order:

### Rung 0 — Faithful Semantic Port (`mc-1r1/dsp/k<id>_*.rs`)
1. Disassemble `stock:<id>` with `Table.load(quarantine="off")`:
   - Inspect exact constants (`#raw...`), Bank-0/1 state addresses, `DPC`/`ENV` (`c...`) parameters, `IOMD`/`MXM` I/O cells, and `#0` runtime-poked immediates (`poked32`).
2. Write the semantic eDSL port inside **`mc-1r1/dsp/k<id>_<name>.rs`** (NOT in `roland-plugout-reveng/`), translating the actual decoded signal flow (preserving rounding `.round()`, saturation `.clamp_unit()`, operation order, and exact stock state addresses so intermediate cells can be compared 1:1).
   - **Finished exemplars to copy the shape of:** `mc-1r1/dsp/k845_comp.rs` (stock seg 845, native DSP4 — 209 halfwords / 31 cycles vs 288 stock, bit-exact on live DSP4 **and** DSP6 silicon) and `mc-1r1/dsp/k1458_fx.rs` (stock seg 1458, native DSP5 — the largest 100%-certified audio segment, 1,217 halfwords / 134 cycles vs 1,316 / 148 stock). Mirror copies are kept as fixtures in `roland-plugout-reveng/sdk/bmc_edsl/examples/`.
3. Compile it via `bmc_edsl` (`export_kernel_bundle` → `cpsat_sched.py` → `emit_asm.py`) to an `.asm.json` artifact under `mc-1r1/target/e2e/k<id>_<name>.asm.json`.

### Rung 1 — Clean Compilation & Static Checks
1. Compile the `mc-1r1` kernel and verify `bmc_edsl` tests remain green:
   ```bash
   cd roland-plugout-reveng/sdk/bmc_edsl && cargo test
   ```
2. Verify: `0` `raw` words, `0` uncertified/quarantined variants, peak live `<= 8` (or clean Belady remat/spill), and `disasm.py` round-trip clean.

### Rung 2 — Live Silicon Verification (`dsp_silicon_harness.py`)
- **Audio / filter / dynamics segments:** Run `compare` against `stock:<id>` on its native DSP (`--samples 16` or more, `--seed-bank6-auto` if Bank-6 cells are used):
  ```bash
  python3 mc-1r1/tools/dsp_silicon_harness.py compare \
    --dsp <chan> --prog-a stock:<id> \
    --prog-b mc-1r1/target/e2e/k<id>_<name>.asm.json \
    --in-cells <hex_list> --out-cells <hex_list> \
    --samples 16 --seed-bank6-auto
  ```
- **Orchestration / control / mixer segments** (where standard audio `out_cells` are not meaningful):
  - Define explicit **stand-in observables** *before* running: e.g., target `MXM` / `DT0` / `DT1` / `DPC` / `IOMD` state cells or `Bank 4`/`Bank 5` outputs written by the segment across `N` frames via `capture_run(...)`.
  - Verify non-zero state transitions match `stock:<id>` bit-for-bit across all sampled frames.
- If **0 mismatches** and **non-zero** output words: proceed to Rung 4 (Finish).

### Rung 3 — Evidence-Rung Diagnosis (Required Before Any Toolchain Edit)
If `compare` mismatches:
1. **Rule out a port bug first:** Compare `k<id>_<name>.rs` line-by-line against `stock:<id>` disassembly. Check `poked32` defaults, sign/negation, `.round()`, and Bank-0/1 addresses.
2. **Bisect on silicon:** Add intermediate state cells (`0x0080..`) to `out_cells` for 2–4 samples in `capture_run` to find the **first** sample and **first** cell where `k<id>` diverges from `stock:<id>`.
3. **Isolate with a minimal silicon micro-probe:**
   - Write a **1-to-5-instruction** standalone snippet isolating the suspected instruction, bundle class, co-issue pair, or bank-port combination, assemble with `asm.Assembler(table)`, and run `dspcapture` on the target DSP.
   - Record the **exact input, assembled hex words, expected value, and observed silicon output**.
4. **Only after the micro-probe proves a bug:**
   - **Disassembler / `emit_asm.py` bug** (wrong operand order, missing field, wrong imm offset): fix `roland-plugout-reveng/sdk/bmc_edsl/sched/emit_asm.py` and add a unit/e2e check.
   - **ISA / bridge law bug** (e.g. `absy` = `max(|rX|, rY)`, `add` = `rD+Y+h6`, `ph_clamp` polarity): update `roland-plugout-reveng/sdk/bmc_edsl/isa_bridge.toml` / `src/edsl.rs` and document in `mc-1r1/docs/AUDIO_AND_DSP.md`.
   - **Hardware resource / hazard law** (e.g. 2R/2W per bank, 1R on `DPC`, `sum(mul_units) <= 2`): export constraint in `roland-plugout-reveng/sdk/bmc_edsl/src/sched_export.rs`, enforce in **both** Tier 2 (`list_schedule_block` / `_pack_pass`) and Tier 1/3 CP-SAT in `roland-plugout-reveng/sdk/bmc_edsl/sched/cpsat_sched.py`, and document in `mc-1r1/docs/AUDIO_AND_DSP.md`.
5. **Re-verify everything:** Re-run full `cd roland-plugout-reveng/sdk/bmc_edsl && cargo test`, re-run `compare` on `k<id>`, **and** re-verify previously passing silicon benchmarks (e.g. `k845_comp`) to ensure zero regressions.

### Rung 4 — Record & Handoff
1. Record the segment's metrics (halfwords, cycles, peak live, relocations, silicon `compare` result) and any proven compiler/ISA fixes in `mc-1r1/docs/BACKLOG.md` / `AUDIO_AND_DSP.md`.
2. Report to the Manager with: exact commands run, raw outputs, micro-probe evidence (for any toolchain change), and `git status` / `git diff --stat`.

---

## 3. Manager / Auditor Playbook

The Manager has **fresh context** unclouded by the Worker's debugging detours. The Manager **does not** write kernel ports or debug loops; it audits the Worker's output and keeps the project on-track.

### Cold-Start Bootstrap
```bash
git -C roland-plugout-reveng status --short && git -C roland-plugout-reveng log --oneline -n 8
cd roland-plugout-reveng/sdk/bmc_edsl && cargo test
```
Read `mc-1r1/docs/BACKLOG.md` and the Worker's handoff report.

### 6-Point Adversarial Audit Checklist
1. **Scope & Anti-Drift:** Did the Worker finish the assigned segment `stock:<id>` in `mc-1r1/dsp/k<id>_*.rs`, or did it wander into unrelated refactors? Are compiler edits strictly scoped to `roland-plugout-reveng/sdk/bmc_edsl/` (plus `asm/isa.json` only when promoted), with segment ports kept in `mc-1r1/`?
2. **Evidence-Rung Gate (No Fudging):** For every edit to `isa_bridge.toml`, `edsl.rs`, `sched_export.rs`, `cpsat_sched.py`, or `emit_asm.py`:
   - Did the Worker produce an **isolated 1-to-5-instruction silicon micro-probe** (inputs, hex words, observed vs expected) proving the hardware law or codegen bug?
   - Reject any change justified only by "it made `k<id>` pass" or that weakens/bypasses hardware constraints, assertions, or `quarantine="off"`.
3. **Kernel Fidelity Check:** Read `mc-1r1/dsp/k<id>_*.rs` against `disasm.program(stock:<id>)`. Reject placeholder math, guessed constants on `poked32` slots, or dropped state updates.
4. **Silicon Proof Check:** Confirm `dsp_silicon_harness.py compare` (or orchestration state-cell capture) actually ran on the segment's **native DSP**, reported **0 mismatches**, and had **non-zero** output words.
5. **Regression Check:** Confirm full `cd roland-plugout-reveng/sdk/bmc_edsl && cargo test` passed *after* the final edit, and any toolchain change was regression-tested on existing silicon-verified kernels (e.g. `k845_comp`).
6. **Doc & Repo Hygiene:** Confirm `mc-1r1/docs/AUDIO_AND_DSP.md` / `BACKLOG.md` were updated for any new hardware laws or retired items, and commits in both touched repos are clean.

### Manager Output
- **Approve & Commit** (if all 6 checks pass) → seed the next segment brief (`stock:<next_id>`, native `chan`, I/O or orchestration stand-in cells).
- **Reject & Return** (if any check fails) → name the exact missing rung (e.g., *"Missing isolated silicon probe for `X`"* or *"Vacuous all-zero `compare`"*).
