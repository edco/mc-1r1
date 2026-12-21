# MC-101 eDSL Porting Playbook (Worker & Manager/Auditor)

> **Purpose:** Guide a two-agent workflow (**Worker** + **Manager/Auditor**) to reimplement stock MC-101 DSP segments in `roland-plugout-reveng/sdk/bmc_edsl/` (`bmc_edsl` Rust eDSL), verify bit-exactness on live silicon (`dsp_silicon_harness.py`), and uncover & fix real compiler/scheduler/ISA bugs **only through solid silicon evidence rungs**—never by fudging the compiler or relaxing assertions.

---

## 1. Hard Rules (Both Agents)

1. **No speculative compiler/scheduler/ISA edits.** Never modify `roland-plugout-reveng/sdk/bmc_edsl/isa_bridge.toml`, `src/*.rs`, `sched/*.py`, or `roland-plugout-reveng/asm/isa.json` based on a hunch from a failing full-segment run. Every compiler/ISA change requires an **isolated silicon micro-probe** (Rung 3) proving the hardware behavior or a clear disassembly/encoding bug.
2. **Every `compare` must prove non-trivial execution.** A 0-mismatch run where all captured output words are `0x0000_0000` is **invalid** (vacuous). Seed `Bank 6` (`--seed-bank6-auto` or explicit `write_bank6_cell`) and non-zero inputs so outputs are non-zero.
   - **The vacuity trap (Rule 2 × Rule 10):** a cell can be **reproducible** (passes Rule 10) yet read **0/0 on both sides** (fails Rule 2) — a 0/0 match is a **tautology**, not signal-path evidence.
   - **A vacuous A/B has zero discriminating power and cannot clear a compiler bug.** "port == stock" on an all-zero observable is `0 == 0` — a *broken* implementation also lands on 0, so the match neither proves nor disproves correctness there. A silent/zeroed observable is fully capable of **masking** a compiler/tooling defect. If stock (the reference) goes from signal to silence between sessions, the *cause* changed (harness, seeding, device state) — that cause is not itself a compiler bug, but the resulting silence hides any wet-path defect until it is removed. **Do not report a masked path as "cleared by matching stock."** It is *untested*. The fix is always the same: make the A/B non-vacuous (unsilence), then the comparison detects a defect (they differ) or clears it (match on non-zero signal). **A segment must be certified on its *signature* observables** (the outputs its DSP path is defined to produce — e.g. the wet audio outlets of an FX segment), each non-zero. If the signature observables read 0/0, certifying on a *subset* of secondary non-zero cells (a dry cell, a defused mirror) is a **reduced/conditional cert**, not a full certification: the signal path behind the silent signature outlet is **unproven**, and its leg stays an **open sub-ticket**, not waived. Record the per-cell non-vacuity witness set. A rig/device state that zeroes the signature outlets (e.g. analog rail not energized) is a candidate **measurement/environment** cause — but it is a **hypothesis until proven on silicon** (Rule 11): probe the wet path now to classify the cause (harness-settable → set it and certify; analog/ADC → apply the energize recipe on the rig now; real defect → chase it). It is **not** a "close on a future rig session" item: the rig is on-demand. Never pass a segment on a vacuous 0/0 signature observable, and do not start the next segment with this leg open.
3. **Test on the segment's native DSP (`0..6`).** Some segments access resources/SFUs/IOMD banks only wired to their native DSP unit (`programs.json` `chan`).
4. **No `raw` lines or `quarantine` bypasses.** Target kernels must compile with `0` `raw` words and `Table.load(quarantine="off")`.
5. **Commit / log discipline.** Append hardware laws to `mc-1r1/docs/AUDIO_AND_DSP.md` and record every segment's per-unit result in the dedicated **`mc-1r1/docs/PORTING-LOG.md`** (template in §2 Rung 4), keep `roland-plugout-reveng/sdk/bmc_edsl` `cargo test` green, and commit cleanly after each verified segment.
6. **The scheduler is nondeterministic.** `cpsat_sched.py` (CP-SAT) is a time-budgeted search, so **the same kernel re-emits different code on every `cargo test`** (register allocation, cycle packing, `.class` headers, and total halfwords all shift run-to-run — e.g. seg 1458 regenerated at both 1,231 and 1,283 halfwords on the same source). A changed `.asm.json` digest is therefore **not** evidence of a changed input, port, or toolchain; it is expected noise. Never conclude "the binary changed, so something regressed" from a diff of two artifacts built from the same source — re-certify on silicon instead. Certify a **pinned** artifact (record its `words` digest, see Rung 4), not "whatever CP-SAT emitted today."
7. **The silicon harness is the verification oracle — protect it.** `mc-1r1/tools/dsp_silicon_harness.py` *defines* what "bit-exact on silicon" means (seeding, framing, zeroing, and the pass/vacuity verdicts), so a silent change moves the goalposts under already-certified kernels. Any edit to its pass/seed/frame/verdict logic is gated by the **Control-A/B rule** in §3 "Harness / Oracle Control". (This is a lighter tier than the compiler/ISA micro-probe gate, and does not block observability-only additions.)
8. **`cargo test` green is NOT silicon proof — the eDSL simulator has coverage gaps.** The `bmc_edsl` interpreter (`src/interp.rs`) models a *subset* of hardware laws; some ops are modeled with semantics the silicon does **not** implement (proven: `ymacd` modeled as an accumulator that silicon discards w/ a `rY` side-write; `bic rD, rX, #imm` modeled reading `rX` that silicon ignores; intra-bundle `mul|mul` modeled snapshot where silicon forwards — laws 14–16). A port can therefore pass the full `cargo test` suite and be **bit-wrong on silicon**. Consequences:
   - A silicon micro-probe that discovers a law the sim models **differently** is a **sim-coverage gap**: add a sim unit test asserting the *silicon* law, and make the sim's model match silicon (or downgrade the op to `lift_only`/`opaque` in `isa_bridge.toml` so it can't be emitted unmodeled — **as a transitional interlock only**; the destination is modeling to silicon and promoting to `both`, see Hard Rule 9). Then the whole class of bug fails `cargo test`, not just this port.
   - Rung 1 "cargo green" is a **necessary, not sufficient** gate; only Rung 2 silicon certifies. Never mark a segment CERTIFIED on test results alone.
9. **Model silicon faithfully — close ISA gaps by *widening* the eDSL, never by shrinking it.** The emittable op set must track silicon capability, not the subset the current sim handles. `isa_bridge.toml` encodes this: `policy = "lift_only"` = decode-only (unmodeled, not emittable); `policy = "both"` = modeled + emittable. Two fidelity failures, one remedy:
   - **Over-model** (sim asserts semantics silicon lacks — e.g. `ymacd` as accumulator, `bic` reading `rX`): correct the model **to silicon**, add the sim test (Hard Rule 8), then promote the op to `both`.
   - **Under-power** (eDSL cannot express a capability silicon has — e.g. `ymacd`'s fused `rD ← X*Y; rY ← rY + X*Y`, `bic #imm`'s sign-gated constant load, forward-chained `mul|mul`): **add / widen the op** in `src/ir.rs` + `src/interp.rs` + `src/sched_export.rs` + CP-SAT so the eDSL can use the real hardware capability, then promote to `both`. Prefer a port built from the **same capabilities the vendor used** (build the sign-select from the modeled op / `Op::Select` / `Op::Sign`), not one that sidesteps the hard op.
   - `lift_only`/`opaque` is a **transitional safety interlock** (block emitting an op the compiler cannot model), **never the resting state** — every gap carries a promotion ticket. A segment that "passes" only because the eDSL avoided a real op is a **less-faithful port**, not a certification.
   - **Support both natural math and strict stock matching:** whenever an expression fails lowering due to eager fusion or a hardware encoding shape gap (e.g. `NoLegalCandidates` on `Op::Mac { w, -p1, +p2 }`), fix it so **both** workflows succeed: (1) **natural math** compiles via a legalization/unfusing pass enabled by default (`ExportConfig::legalize_unmatched_mac = true`), and (2) **strict stock matching** remains selectable (`legalize_unmatched_mac = false` plus explicit `.round()` boundaries matching the stock instruction rounding points).
10. **A cert observable must be *reproducible*, proven by a stock-vs-stock control.** Symmetric to Rule 2 (non-vacuity: observable ≠ 0): an observable must also be well-defined, i.e. identical input yields identical output. Before certifying, run **`compare --prog-a stock:<id> --prog-b stock:<id>`** (the reference against itself, same neutralization/seeding) and classify every probed cell:
   - **Reproducible** (stock-vs-stock bit-exact) → a valid cert observable; the port must match bit-for-bit.
   - **Non-reproducible** (stock diverges from itself, e.g. direction flips / lattice jitter on Bank-0 ring/delay-line slots `0x0352…` under the per-tick ring-shift, laws 5/13) → a **non-observable**. Requiring bit-exactness on it is ill-posed, not hard.
   Certify on the reproducible-observable set (for audio: the outlets `0x200A/0x200B` + non-ring state) with the stock-vs-stock floor recorded in the same batch; port blips confined to the non-reproducible set, within the stock-vs-stock band, are accepted. **Selecting reproducible observables is not relaxing an assertion**; excluding a cell that stock-vs-stock reproduces, to make a port pass, IS fudging. A non-reproducible cell (e.g. a Bank-0/1 ring slot read at a rotating phase) is usually a **measurement** artifact, not physics — certifying on well-defined observables is the default and is **not blocked** on fixing it, and shipping an unproven oracle hack to "stabilize" it is fudging. Making the read *itself* reliable is a legitimate **capability upgrade** (better bisect), and a valid one: snapshot the shifting cell into a stable non-ringing ARM-readable mirror inside the frame (validated relay phase), read the ring head and report ring-relative indices, or pin `dspcapture` to a fixed frame tick — proven by **stock-vs-stock → 0 mismatches on the ring set** and gated by the §3 Control-A/B (Hard Rule 7).
11. **Silicon (the rig) is on-demand, not scarce — segments close fully before advancing.** The rig is always available for ad-hoc probes (a suite, a single disambiguating test, a power-cycle). "Need a rig session" is **not** a blocking dependency and never a reason to defer an open problem, mark a segment CONDITIONAL-and-move-on, or start the next queued segment. The point of the workflow is to **close every open problem on the current segment**; a deferred problem is inherited by the next segment (a real compiler/tooling bug resurfaces there, and an unproven symptom poisons the audit of everything downstream).
    - Every open leg of a segment is closed **by running silicon probes now** until its cause is proven (harness-settable? analog/ADC? real defect?), then the fix/cert is executed on the rig, then the leg is marked CLOSED. A leg stays open ONLY if its cause is *proven* to require an out-of-rig condition (e.g. an unrecoverable state needing a physical power-cycle); the log records that proof. "Cause unconfirmed, close on a future session" is not an acceptable open state.
    - **`stock:<next>` does not start while the current segment has an open leg.** A CONDITIONAL cert signals the segment is *not done*.
    - Do not label an unconfirmed mechanism "settled" to justify deferring. "Not the oracle, not the compiler, matches the reference" narrows the cause; it does not prove a benign condition. Prove it on silicon, then close.

---

## 2. Worker Playbook (Single-Segment Loop)

Before writing a port, read the eDSL reference and optimization guide:
`roland-plugout-reveng/sdk/bmc_edsl/PROGRAMMING.md`.

The Worker takes **one** assigned segment `stock:<id>` (on native DSP `chan`) per batch and climbs the 4 evidence rungs in order:

### Rung 0 — Faithful Semantic Port (`mc-1r1/dsp/k<id>_*.rs`)
1. Disassemble `stock:<id>` with `Table.load(quarantine="off")`:
   - Inspect exact constants (`#raw...`), Bank-0/1 state addresses, `DPC`/`ENV` (`c...`) parameters, `IOMD`/`MXM` I/O cells, and `#0` runtime-poked immediates (`poked32`).
2. Write the semantic eDSL port inside **`mc-1r1/dsp/k<id>_<name>.rs`** (default location for all new segments). Only copy a segment into `roland-plugout-reveng/sdk/bmc_edsl/examples/` if it proves useful as an end-to-end compiler/scheduler test fixture. Translate the actual decoded signal flow (preserving rounding `.round()`, saturation `.clamp_unit()`, operation order, and exact stock state addresses so intermediate cells can be compared 1:1).
   - **Finished exemplars to copy the shape of:** `mc-1r1/dsp/k845_comp.rs` (stock seg 845, native DSP4 — 209 halfwords / 31 cycles vs 288 stock, bit-exact on live DSP4 **and** DSP6 silicon) and `mc-1r1/dsp/k1458_fx.rs` (stock seg 1458, native DSP5 — the largest 100%-certified audio segment, 1,217 halfwords / 134 cycles vs 1,316 / 148 stock). Mirror copies are kept as fixtures in `roland-plugout-reveng/sdk/bmc_edsl/examples/`.
3. Compile it via `bmc_edsl` (`export_kernel_bundle` → `cpsat_sched.py` → `emit_asm.py`) to an `.asm.json` artifact under `mc-1r1/target/e2e/k<id>_<name>.asm.json`.

### Rung 1 — Clean Compilation & Static Checks
1. Compile the `mc-1r1` kernel and verify `bmc_edsl` tests remain green:
   ```bash
   cd roland-plugout-reveng/sdk/bmc_edsl && cargo test
   ```
2. Verify: `0` `raw` words, `0` uncertified/quarantined variants, peak live `<= 8` (or clean Belady remat/spill), and `disasm.py` round-trip clean.
3. **Pin the artifact for the cert.** `cargo test` regenerates every `target/e2e/*.asm.json` (gitignored) from CP-SAT, and CP-SAT is nondeterministic (Hard Rule 6), so capture the exact image you certify: record a digest of the artifact's `words` array (u16 little-endian), e.g. `python3 -c "import json,hashlib,sys;w=json.load(open(sys.argv[1]))['words'];print(hashlib.sha256(bytearray(sum([[x&0xFF,x>>8] for x in w],[]))).hexdigest())" <path.asm.json>`, in the PORTING-LOG entry. A later `cargo test` moving that digest is expected and **not** a regression signal.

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
- **Record the certifying command verbatim** (every flag, including `--seed-bank6-auto` / `--seed-poked-auto` / `--bank6-value` / `--poked-value`) in the PORTING-LOG entry (§2 Rung 4). A segment whose compute is products off `ENV`/`c...` cells (Bank 6) is **silent with unseeded coefficients**, so any control or A/B that omits a required seeding flag reads all-zero outlets → the non-vacuity gate returns `VACUOUS`. That is a mis-run, **not** a compiler/ISA/kernel/harness regression; reproduce the recorded command exactly before treating a silent run as a finding.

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
5. **Re-verify everything:** Re-run full `cd roland-plugout-reveng/sdk/bmc_edsl && cargo test`, re-run `compare` on `k<id>`, **and** re-verify previously passing silicon benchmarks (e.g. `k845_comp`) **using the exact certifying command recorded in `PORTING-LOG.md`** (all `--seed-*` flags) to ensure zero regressions. Confirm the *silicon* result, not the artifact bytes: CP-SAT re-emits different code every run (Hard Rule 6), so a changed `.asm.json` digest is not a regression and a byte-diff between two builds of the same source proves nothing.

### Rung 4 — Record & Handoff
1. Append a **segment record** to `mc-1r1/docs/PORTING-LOG.md` (one section per segment, using the template below), and append any newly-proven hardware law to `mc-1r1/docs/AUDIO_AND_DSP.md`. Do **not** append to `BACKLOG.md` — that file is the human owner's roadmap and is edited only on their request.
2. Report to the Manager with: the PORTING-LOG entry, exact commands run, raw outputs, micro-probe evidence (for any toolchain change), and `git status` / `git diff --stat`.

#### PORTING-LOG per-segment record template
Copy this into `mc-1r1/docs/PORTING-LOG.md` (one section per segment; keep the newest entry on top). Every field is required; write `N/A` with a reason if a field does not apply.

```markdown
## seg <id> — <short name>  (native DSP <chan>)
- **Status:** <CERTIFIED | OPEN | BLOCKED> — <one line: bit-exact where / why open>
- **Port:** `mc-1r1/dsp/k<id>_<name>.rs`   **e2e fixture (optional):** `roland-plugout-reveng/sdk/bmc_edsl/examples/k<id>_<name>.rs` (or `N/A`)
- **Port fidelity (Rung 0):** <exact/measured/inferred/raw counts from `disasm.program(stock:<id>)`, quarantine off>
- **Compile (Rung 1):** halfwords=<n> / cycles=<n>  (stock <n> / <n>);  IR ops=<n>;  raw lines=<n>;  peak live=<n>;  poked relocs=<n>;  cargo test: <green/red>
- **Artifact digest (pinned):** `sha256(words)`=<hex>   *(nondeterministic: a later `cargo test` moving this digest is NOT a regression)*
- **Certifying command (verbatim):** `python3 mc-1r1/tools/dsp_silicon_harness.py compare --dsp <chan> --prog-a stock:<id> --prog-b <path.asm.json> --in-cells <…> --out-cells <…> --samples 16 --seed-bank6-auto …`
- **Silicon result (Rung 2):** mismatches=<n>; non-zero outlets confirmed: <yes/no (list outlet cells + sample range)>; verdict: <PASS/VACUOUS/MISMATCH>
- **Observables:** audio out_cells <…>  **OR** orchestration stand-in cells <… (DPC/IOMD/MXM/DT/Bank4-5, frames)>
- **Bank-6 / poked seeding:** <which cells, seed flags, values> *(required for non-vacuity — list so a control can replicate exactly)*
- **Micro-probes (Rung 3):** <id: 1-5 insns, inputs, assembled hex, expected vs observed> — `N/A` if no toolchain edit
- **Toolchain edits:** <files + the probe that justified each> — `N/A` if none
- **Regression re-check:** `k845_comp` on DSP4/DSP6 via the *recorded* command: <result>
- **Commit(s):** <repo@sha …>   **`git status`:** <clean>
- **Blockers / next:** <what is open and why>
```

---

## 3. Manager / Auditor Playbook

The Manager has **fresh context** unclouded by the Worker's debugging detours. The Manager **does not** write kernel ports or debug loops; it audits the Worker's output and keeps the project on-track.

### Cold-Start Bootstrap
```bash
git -C roland-plugout-reveng status --short && git -C roland-plugout-reveng log --oneline -n 8
cd roland-plugout-reveng/sdk/bmc_edsl && cargo test
```
Read `mc-1r1/docs/PORTING-LOG.md` (prior segment records) and the Worker's handoff report. `BACKLOG.md` is the owner's roadmap — read it for context, do **not** expect the Worker to have edited it.

### Harness / Oracle Control
`mc-1r1/tools/dsp_silicon_harness.py` is the **verification oracle**: it decides what gets seeded, how a program is framed/zeroed for standalone capture, and what counts as a pass (the `compare` verdict + non-vacuity gate). Because the CP-SAT artifacts are nondeterministic and gitignored (Hard Rule 6), a harness change is invisible in the diff — so gate it structurally.

- **Control-A/B rule (required for oracle edits).** Any change to the harness's *pass / seed / frame / zero / verdict* logic (`wrap_for_standalone`, `zero_dt_cells_on_dsp`, `neutralize_cond_gates`, the non-vacuity gate, `compare`/`run`/`dspcapture` framing) must, **in the same commit**, re-certify a known-good control kernel — `k845_comp` on DSP4, replaying its **recorded certifying command** from `PORTING-LOG.md` — **through the modified harness**, and show it still reports **0 mismatches + non-zero outlets**. A harness change that cannot reproduce `k845` is **rejected**. Record the control run in the commit message and the `PORTING-LOG` regression field.
- **Classify each change.** *Oracle* (pass/seed/frame/verdict) → Control-A/B required. *Observability-only* additions (new flags, `--show-trace`, separate check tools like `tools/e2e_artifact_check.py`) → no control-A/B **unless** they change default pass behavior, in which case treat as oracle.
- **Default-on behavior is the dangerous class.** Anything that changes what counts as a pass by default (neutralize-by-default, seed defaults, a new gate) must be (a) recorded as a law in `AUDIO_AND_DSP.md`, (b) given an opt-out flag (the `--no-neutralize-cond-gates` shape), and (c) proven by the control-A/B not to have silently flipped a prior cert.
- **Never relax the non-vacuity / non-zero gate to make a run "pass."** Symmetric to the compiler "no relaxing assertions" rule.
- **Dedicated commits.** Land harness (oracle) edits in their own commit with the control-A/B evidence in the message, separate from segment ports, so oracle history is auditable against the certs.

### 6-Point Adversarial Audit Checklist
1. **Scope & Anti-Drift:** Did the Worker finish the assigned segment `stock:<id>` in `mc-1r1/dsp/k<id>_*.rs`, or did it wander into unrelated refactors? Are compiler edits strictly scoped to `roland-plugout-reveng/sdk/bmc_edsl/` (plus `asm/isa.json` only when promoted), with segment ports kept in `mc-1r1/`?
2. **Evidence-Rung Gate (No Fudging):** For every edit to `isa_bridge.toml`, `edsl.rs`, `sched_export.rs`, `cpsat_sched.py`, or `emit_asm.py`:
   - Did the Worker produce an **isolated 1-to-5-instruction silicon micro-probe** (inputs, hex words, observed vs expected) proving the hardware law or codegen bug?
   - Reject any change justified only by "it made `k<id>` pass" or that weakens/bypasses hardware constraints, assertions, or `quarantine="off"`.
   - **Reject eDSL *narrowing*** (Hard Rule 9): do not accept marking a real silicon op `lift_only`/`opaque` as a *destination* to dodge a hard case. A gap closes by modeling the op to silicon + promoting `lift_only → both` (with a sim test); `lift_only` is acceptable only as a transitional interlock with a promotion ticket. Flag a segment that "passes" only by avoiding an op the vendor used — that is a less-faithful port.
3. **Kernel Fidelity Check:** Read `mc-1r1/dsp/k<id>_*.rs` against `disasm.program(stock:<id>)`. Reject placeholder math, guessed constants on `poked32` slots, or dropped state updates.
4. **Silicon Proof Check:** Confirm `dsp_silicon_harness.py compare` (or orchestration state-cell capture) actually ran on the segment's **native DSP**, reported **0 mismatches**, and had **non-zero** output words. Confirm the recorded **certifying command** includes every seeding flag the segment needs (`--seed-bank6-auto` etc.); a silent/VACUOUS run produced by a control that omitted a required seed flag is a **mis-run, not a regression** — reject the run and demand the recorded command be replayed. **Confirm a stock-vs-stock control was run (Hard Rule 10)** and the cert is on **reproducible observables** (outlets + non-ring state); a cert claimed on cells that stock diverges from itself on is not a pass, and a cell excluded despite being stock-reproducible is fudging. **Confirm the cert covers the segment's *signature* observables non-vacuously (Hard Rule 2 vacuity trap)**: if the signature outlets (e.g. the wet audio outs) read 0/0 on both sides, the 0-mismatch is a tautology — the cert is **conditional/reduced** and the silent leg is an **open sub-ticket**, not waived; reject a self-declared full CERTIFIED in that state. **Per Rule 11, reject any plan to defer that leg to a "future rig session" and advance the queue** — the leg is closed by probing on the (always-available) rig, on this segment, before `stock:<next>` starts.
5. **Regression Check:** **First verify the committed tree at HEAD actually builds** — `cd roland-plugout-reveng/sdk/bmc_edsl && cargo build` (not a reported "cargo test N/N", which can reflect an uncommitted working tree). Confirm full `cd roland-plugout-reveng/sdk/bmc_edsl && cargo test` passed *after* the final edit, and any toolchain change was regression-tested on existing silicon-verified kernels (e.g. `k845_comp`) **replaying their recorded certifying commands**. Judge regressions by the **silicon** result, not artifact bytes — a changed `.asm.json` digest between runs is CP-SAT nondeterminism (Hard Rule 6), not a regression. **If the Worker touched the harness/oracle**, confirm the §3 "Harness / Oracle Control" Control-A/B was run (`k845_comp` re-certified through the *modified* harness in the same commit) and recorded. **If the Worker discovered an ISA/bridge/sim law (Hard Rule 8)**, confirm a sim unit test was added asserting the *silicon* law — a green suite that models silicon-wrong semantics is not a passing gate.
6. **Doc & Repo Hygiene:** Confirm a complete **PORTING-LOG.md** segment record was added (all template fields, incl. pinned artifact digest + verbatim certifying command), `mc-1r1/docs/AUDIO_AND_DSP.md` was updated for any new hardware law, `BACKLOG.md` was **not** touched (owner-only), and commits in both touched repos are clean.
7. **Verdicts must be recomputed from per-cell TOTALS in the raw captures, never from displayed mismatch lines** (show-trace caps at 10 lines; the Phase-3 report's "dry 0x036E 0 mismatches" was a display-cap artifact - raw totals showed 22/35 per run). Re-derive each "bit-exact cell X" claim from the capture data before accepting a dry/wet split.

### Manager Output
- **Approve & Commit** (if all 7 checks pass) → seed the next segment brief (`stock:<next_id>`, native `chan`, I/O or orchestration stand-in cells).
- **Reject & Return** (if any check fails) → name the exact missing rung (e.g., *"Missing isolated silicon probe for `X`"*, *"Vacuous all-zero `compare`"*, *"Control run omitted `--seed-bank6-auto` → replay the recorded certifying command"*, *"Harness/oracle edit without the `k845_comp` Control-A/B"*, or *"Claimed regression from a `.asm.json` byte-diff — CP-SAT is nondeterministic, prove it on silicon"*).

---

## 4. Nondeterminism Field Guide (true state, distilled 2026-12-17 — do not rediscover)

Established on silicon over the seg-1458 wet-leg campaign (PORTING-LOG rulings 17c/17b-retracted/2026-12-17c; law 19 sub-laws). Each entry: what is observed, the TRUE mechanism, the retracted misconceptions (do NOT repeat them), and cert handling.

**Identity facts first (they anchor everything):**
- The live Core1 engine is **mc1r1 firmware, OUR code** (`BOOT.md`: mc-101-boot payload loads MC-1R1 C0A to `0x6000_0000` → jumps → mc1r1 Core0→Core1). `idm1`/`App1`/`sdram1` are RE **reference images (specs)** — never booted, never runtime-callable. Scheduler behavior (mask walks, drift, reclamation, streamer arrival/decay) = code paths in OUR source: auditable, greppable, fixable.
- **Register ownership:** `+0x310`/`+0x318`/`sys+0x04` are the BMC per-DSP run/task communication registers; mc1r1-as-OS legitimately owns and continuously rewrites them — external pokes are reclaimed within ms (M4). Program them ONLY by extending/calling the scheduler (spec: idm1 `SetExeMode 0x0112D9BC` semantics, `mode<<28|bank<<24|addr`; mode-2 legal on chan {0,1,2,3,6} only — never DSP4/5).
- **Dry/wet ground truth (energized regime):** bit-exact = `0x2008, 0x0352, 0x0360`, k845 outlets. Wet-fed (diverge stock-vs-stock) = `0x200A, 0x200B, 0x036E` — `0x036E` is NOT dry (display-cap artifact called it dry; checklist #7). Build dry/wet splits from per-cell **totals**.

| # | Observed | TRUE state (settled) | Retracted misconceptions | Cert handling |
|---|---|---|---|---|
| 1 | Wet outlets `0x200A/0x200B` diverge run-to-run (stock-vs-stock 26/163/128) | **Deterministic in engine state**: one trajectory family replayed at ±1..2 sample phase offsets; captures of one live phase are bit-identical; converges to comb steady state ≈ −4.3677 (moving-match region is a REAL trajectory match; last ~5-8 samples = constant asymptote, trivial match). All-zero wet = regime dropout, not phase. | "Masked compiler bug" (Gate-4 retracted, zero discriminating power); "random noise"; "counter seeds it" (counter is a scan-phase **clock**; phase = counter mod scan period; sustained divergences prove window CONTENTS matter, not phase alone). | Rule-10 non-observable for naive A/B; certifiable via **phase-matched A/B** (pre-registered pairing: fixed N, blind pair selection, all pairs, sufficiency gate stock-vs-stock→0; WET-OBS). Never certify wet on unpinned runs. |
| 2 | Ring counter `0x4110_0030` differs ~2.8 s per launch | Deterministic free-running 44.1 kHz scan-phase clock — an **unpinned initial condition**, not nondeterminism. Launches are ours → phase is **schedulable** (wrap-period-multiple launches). | Treating it as randomness; treating raw counter equality as the fingerprint (mod-scan-phase is what matters; fingerprint must carry window contents). | Fingerprint component, not an excluded cell. |
| 3 | Streamer energize state arrives "natively" (mask self-walk `0x4F→0x80→0x2B→0x04`) and vanishes mid-session | Software state in **our** scheduler; arrival observed natively, never caused on demand; decay rank-1 suspect = **our own hygiene** (probe chan-6 park `[0x0A02,0xFF70]` removes the streamer's master slot + harness `zero_dt_cells_on_dsp`); revival WITHOUT power-cycle observed (engine re-entry). | "Self-decays" as silicon physics (tasks don't decay; software changes task state); "vendor engine magic"; "out-of-rig" (FALSIFIED — wet −2.2 captured on the rig). | Energize = implement mode-2 connect + task effect programs (ids 807-825, chan 4, slot `0x4020`) **in mc1r1**; hygiene-A/B to confirm decay cause. Not a cert observable itself — a precondition. |
| 4 | `+0x310/+0x318/sys+0x04` pokes rewritten within ms (mask drift `0x5F→0x1D→0x47→0x08`) | Register-ownership conflict with **our own** mc1r1 scheduler loop (it is the OS). No reservation violation; the gap is that mc1r1 never implements the mode-2 bank-2 connect the vendor OS did. | "Vendor Core1 engine rewrites us" (17b, retracted); "registers are hardware-owned / pokes are the mechanism" (they structurally fail — M4). | Never poke these registers; extend the scheduler. M4's V0-control discipline: a control variant of any "success" before believing it. |
| 5 | Bank-0/1 ring slots rotate per tick (pre-defuse floor 1-4) | **CLOSED**: fixed via defuse relay (law 18 mirror; stock-vs-stock 0/0) / irrelevant as raw reads (owner-accepted). Raw rotation is by-design internals; dry cert proven bit-exact on it. Caveat: ring CONTENTS feed the wet outlets (`z <- 03BD`) — pin as initial conditions, don't chase. | Reopening it as an open nondeterminism; "making internals deterministic" as a goal. | Use `--defuse-ring` in every cert. Not a blocker. |
| 6 | `0x0358` non-reproducible (stock-vs-stock 62/64, grows 2.6→54) | **Stock-program behavior under harness seeding**: uniform 0.5 seeds are out-of-range excitation for a recirculating reverb net; unstable pole (non-converging) amplifies phase offsets across the full capture = the phase family's worst case. Observed on STOCK words → not port-unique. | "Undiscovered port/compiler bug"; treating it as evidence in any A/B. | Rule-10 non-observable, excluded from all cert sets. Loop-gain audit (static, stock disasm) is the open classification ticket — a stock-reference question, never a port verdict input. |

**Meta-lessons baked in:** (a) determinism claims are per-regime (static-window vs energized); (b) "not reproducible in A/B" ≠ "nondeterministic" — run the stock-vs-stock control before attributing anything (Rule 10 first, always); (c) runtime-identity questions (who runs on Core1?) are answered by `BOOT.md`, not by inferring from register behavior; (d) a capability gated behind software we own is a tooling gap, never "out-of-rig" (Rule 11).

---

## 5. Quick-Start & Tool Reference (merged from `DECOMPILE-PLAYBOOK.md`)

- **Tool index:** `mc-1r1/tools/README.md` (active tools, incl. `dsp_silicon_harness.py`, `silicon_recovery.py`, `build_dsp.py`, `build_dsp_artifacts.py`) and `mc-1r1/tools/REVENG-API.md` (`roland-plugout-reveng/asm` API cheat-sheet). Check these before writing any new helper.
- **Incremental DSP artifacts (`make dsp-artifacts`):** Generates `mc-1r1/target/dsp-artifacts/programs.json` (master segment list with `"chan"` `0..6`, matching `DSP0..DSP5` and slot 6 = `DSPM`), `mc-1r1/target/dsp-artifacts/disasm/seg<id>.s` (all 1,567 stock assembly listings), `mc-1r1/target/dsp-edsl/<name>.asm.json` (semantic eDSL builds via `mc-1r1/dsp-build/`), and `mc-1r1/target/dsp-stats/seg<id>_<name>.md` (stock vs semantic stats tables). Run `python3 mc-1r1/tools/segment_scan.py <seg_id>` for a pre-implementation readiness scan before starting a new segment.
- **Stuck silicon recovery:** Run `python3 mc-1r1/tools/silicon_recovery.py` (`0a02 ff70` poison cure) before retrying hardware commands.
- **Progress summaries:** Plain-English completed-segment summaries live in `mc-1r1/docs/DSP-SEGMENTS.md`; per-segment evidence/cert records live in `mc-1r1/docs/PORTING-LOG.md`.
- **Single-agent workflow:** One agent may run both Worker (§2) and Manager (§3) loops sequentially for a single segment, still obeying all Hard Rules and Rungs 0–4.
