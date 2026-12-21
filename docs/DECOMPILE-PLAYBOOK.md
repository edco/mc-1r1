# MC-101 Zero-Raw DSP Decompilation & Hardware-Verification Playbook

> **How to use this file:** Point an agent directly at this file alone
> (*"Read `mc-1r1/docs/DECOMPILE-PLAYBOOK.md` and execute the assignment."*).
> No other prompt, manager/worker split, or conversation history is required.

## 1. Mission & Scope

Decompile every vendor DSP segment in `mc-1r1/docs/kernels/kernel_stats.json`
that has **zero `raw` lines** (`raw_lines == 0`, currently 785 of 1,567 segments
under `quarantine="off"`) into **semantic Rust**, compile each one back to a
DSP halfword binary via the `s1cc` → `dspsched` → `asm` pipeline, and verify
**bit-identical I/O on the MC-101 hardware** against the vendor segment.

- **Single sequential batch:** Work through the zero-raw segments **one at a
  time** in ascending `seg` order (or grouped only if you still process, verify,
  log, and commit one segment at a time).
- **Equivalence criterion:** The recompiled DSP binary does **not** need to
  match the vendor binary's exact instructions, opcodes, register allocation, or
  VLIW ordering. It **must** produce **bit-identical outputs and persistent
  state** (32-bit device RAW words) for identical seeded inputs on hardware.
- **No manager/worker split:** You are the sole executor. Own the full loop
  from decompilation through hardware verification, progress logging, and
  per-segment commits.

---

## 2. Repos, Anchors & Bootstrap

- `mc-1r1`: `<workspace>/mc-1r1`
- `roland-plugout-reveng`: `<workspace>/roland-plugout-reveng`

On session start — and immediately after any context compaction — run:

```bash
git -C mc-1r1 status --short && git -C mc-1r1 log --oneline -n 5
git -C roland-plugout-reveng status --short && git -C roland-plugout-reveng log --oneline -n 5
cd mc-1r1 && make lint
```

Then:
1. Check `mc-1r1/docs/kernels/decompile_progress.jsonl` (create it on your
   first segment if it does not exist yet). Read its tail to see the last
   completed/committed segment and resume at the next pending zero-raw segment.
2. Generate or verify the target segment list from
   `mc-1r1/docs/kernels/kernel_stats.json` (ensure it reflects
   `quarantine="off"` via `python3 tools/kernel_stats.py --quarantine off` if
   stale): all entries `s` in `segments` with `s["raw_lines"] == 0`, sorted by
   `s["seg"]`.
3. Skim the tooling guides when you need an API or an existing tool:
   `mc-1r1/tools/README.md` (index of active tools — includes the on-silicon
   multi-DSP harness `tools/dsp_silicon_harness.py`, see Step 4) and
   `mc-1r1/tools/REVENG-API.md` (`roland-plugout-reveng/asm` API cheat-sheet).
   **Before building any new tool or hardware path, check that index — the
   capability usually already exists.**

---

## 3. Per-Segment Workflow (Strict Order)

Execute these 6 steps for **one segment at a time**. Do not start segment N+1
until segment N is logged and committed.

### Step 1 — Inspect the Vendor Segment
- Look up the segment's target DSP unit (`"chan"` in `0..6`, corresponding to
  `DSP0..DSP5` and slot 6 = `DSPM` per `mc-1r1/shared/src/dsp_prog.rs`) in
  `mc-1r1/dsp-model/kernels/programs.json`.
- Extract the vendor instruction stream with `tools/gen_prog_golden.py`
  (`program_insns(seg)`) and inspect:
  - Its disassembly via `roland-plugout-reveng/asm/disasm.py`
    (`disasm.program(words, isa.Table.load(quarantine="off"), f"SEG{seg}")`).
  - Its mechanical op-table port in `mc-1r1/dsp-model/kernels/segNNNN.rs` (if
    present, or generated via `tools/gen_prog_kernel.py`).
  - Its 64-sample golden trace in `mc-1r1/dsp-model/golden/segNNNN.csv`
    (inputs `i*`, seeds `s*`, outputs `o*`).
- Trace the full dataflow: bank-1 audio/misc I/O (`MI*`/`MO*`, `0x2000..0x2400`),
  state window cells (`S<k>`), parameter window cells (`{P:dpc:M}`, `0xC...`),
  and control/gating structure (`cmp`/`cond`/`setflags`).

### Step 2 — Decompile to Semantic Rust
- **Worked examples of completed runs (read these before writing your own):**
  `mc-1r1/dsp/k845_comp.rs` (stock seg 845, `chan 4` = DSP4 — dynamics segment;
  209 halfwords / 31 cycles vs 288 stock, verified bit-exact on live DSP4 and
  DSP6 silicon) and `mc-1r1/dsp/k1458_fx.rs` (stock seg 1458, `chan 5` = DSP5 —
  the largest 100%-certified audio segment; 1,217 halfwords / 134 cycles vs
  1,316 / 148 stock). These are the reference shape for a finished segment:
  full signal-flow header comment, exact stock state addresses, runtime-poked
  parameters named, no placeholder math. Mirror copies live in
  `roland-plugout-reveng/sdk/bmc_edsl/examples/` (as `cargo test` fixtures) and
  `mc-1r1/dsp-model/kernels/semantics/`.
- Write clean, idiomatic semantic Rust in the `s1cc`-compilable `#![no_std]`
  subset (follow the patterns in `mc-1r1/dsp/*.rs`,
  `mc-1r1/dsp-model/kernels/semantics/k579_eq.rs`, and
  `mc-1r1/tools/lift32_gtr_amp.py`).
- **Fidelity rules:**
  - Translate the actual decoded math, coefficients, state shifts, and branch
    gates faithfully.
  - Keep runtime-poked parameter/state/IO slots parameterized (`dpc(...)`,
    named `S<k>`, `MI<j>`, `MO<j>`) — never hardcode constants for runtime
    cells or use placeholder DSP math.
  - Use `s1_wrap(...)` where the vendor stream uses wrapping arithmetic, and
    preserve raw-state cell semantics (`--raw-state`) where cells are moved
    unscaled.

### Step 3 — Compile Back to a DSP Binary & Offline Pre-Screen
- Compile the semantic Rust through the real toolchain (`tools/build_dsp.py`:
  `rustc --edition 2021 -O --emit=llvm-ir` → `llvm-link` with `dpc_shim` →
  `s1cc prof` / `s1cc lower` → `dspsched.py` / `dspresched.py` → `asm.py`).
- Check the per-channel program RAM capacity (`<= 0x4000` halfwords).
- **Export the compiled program in a form Step 4's hardware harness loads
  directly:** the scheduler artifact `mc-1r1/target/dsp/<name>/<name>.sched.s`
  (BMC assembly, assembled by `asm.py`) works as-is; an
  `<name>.asm.json` with `"words": [u16, ...]` (what `bmc_edsl`
  `export_kernel_bundle` → `emit_asm.py` emits), `.bin`, or `.hex` also work.
- **Offline pre-screen first:** Run `tools/lift_verify.py` (`replay_outputs`
  against `dsp-model/golden/segNNNN.csv`) before touching hardware so obvious
  decompilation mistakes are caught at zero bench cost.

### Step 4 — Verify Bit-Identical I/O on Hardware
- **Test on the segment's own DSP unit (`chan` `0..6`):** Some segments access
  resources (peripherals, memory windows, delay/ERAM/IOMD/bank-3/7 regions)
  only available on the specific DSP unit (`DSP0..DSP5` or `DSPM`, slot `0..6`)
  they come from. Run both the original vendor segment and the recompiled DSP
  binary **on that segment's `chan` (`0..6`)** — never substitute `DSP4` for a
  segment belonging to another unit.
- **Use the existing tool — `tools/dsp_silicon_harness.py` (the multi-DSP
  on-silicon harness).** This is the per-unit, full-program runner/loader this
  step needs; it already exists, so **do not hand-roll a new hardware path.**
  It deploys full-size microcode (up to 32,768 halfwords / 64 KiB — covers
  Segment 3's 19,523 halfwords on DSP6) onto **any** of the 7 BMC DSP cores via
  the USB-CDC `dspload` / `dsprun` / `dspcapture` console commands, steps exact
  44.1 kHz sample counts, and compares two programs **bit-for-bit**. Program
  sources are compiler-agnostic: `stock:<seg>` (vendor segment straight from
  `sdram1.bin` + `dsp-model/kernels/programs.json`), `<path>.asm.json`,
  `<path>.s` / `.asm`, `<path>.bin`, `<path>.hex`.
  ```bash
  # Bit-exact A/B on the segment's own unit: vendor segment vs recompiled binary
  python3 mc-1r1/tools/dsp_silicon_harness.py compare \
    --dsp <chan> --prog-a stock:<seg> --prog-b mc-1r1/target/dsp/<name>/<name>.sched.s \
    --in-cells <hex,...> --out-cells <hex,...> --samples 64 --seed-bank6-auto
  # Smoke-run one program / check all 7 cores + full-size load:
  python3 mc-1r1/tools/dsp_silicon_harness.py run --dsp <chan> --prog stock:<seg> --samples 4
  python3 mc-1r1/tools/dsp_silicon_harness.py selftest
  ```
- **Not** `dspprobe` (`DspProbe` in `core1/src/main.rs`): it runs only on `DSP4`
  and caps at `prog_words.min(32)` halfwords, so it silently truncates and
  pins the unit. Use `dsp_silicon_harness.py` for every per-unit full-program
  verification (it implements the per-DSP page maps and the full program-RAM
  window of `DSP_PROG_WIN_BASES` in `shared/src/dsp_prog.rs`); the full law set
  is recorded in `mc-1r1/docs/AUDIO_AND_DSP.md` §"Silicon-Verified DSP
  Programming & Test-Harness Laws".
- If silicon hangs or enters a poisoned state, run `tools/silicon_recovery.py`
  (`0a02 ff70` recovery registry) before continuing.
- Seed identical RAW-grid inputs and initial state cells (matching the
  segment's `i*` / `s*` windows), execute across multiple samples (at least
  the golden's 64-sample horizon or representative multi-sample vectors), and
  compare **every output and persistent state word** in the 32-bit device RAW
  domain (`raw_value` / raw u32).
- Acceptance: **0 divergent output/state words** across all tested samples, and
  the run must be **non-vacuous** — a 0-mismatch `compare` where every captured
  output word is `0x0000_0000` proves nothing. Seed non-zero inputs and use
  `--seed-bank6-auto` (Bank-6 `C...` cells) so outputs are non-zero.

### Step 5 — Diagnose Failures (Anti-Fudging Rule)
When compilation fails or hardware I/O diverges:

1. **Assume your decompilation is wrong first.**
   - Re-check operator precedence, sign/polarity, immediate quantization,
     `s1_wrap` vs saturating/clamped ops, `cmp`/`cond`/`setflags` polarity,
     state update ordering (read-before-write vs write-before-read), and
     bank/window address mappings.
   - Compare intermediate cell values offline against `dspref` / `dsp-model`
     (`segNNNN.csv`).
   - Bisect on silicon with `tools/dsp_silicon_harness.py compare` by adding
     intermediate state cells to `--out-cells` over 2–4 samples to find the
     **first** sample and **first** cell where the recompiled program diverges
     from `stock:<seg>`.

2. **Compiler / Scheduler (`s1cc`, `dspsched.py`, `dspresched.py`, `asm.py`)
   Repair Gate — DO NOT TOUCH LIGHTLY:**
   - Only modify the compiler, scheduler, or assembler when you have **isolated,
     minimal, reproducible proof** that:
     1. Your semantic Rust faithfully expresses the intended DSP operation, AND
     2. A specific pass in `s1cc`, `dspsched.py`, `dspresched.py`, or `asm.py`
        mis-lowers, mis-schedules (e.g., VLIW hazard/distance violation, wrong
        bank/port constraint), or mis-encodes a valid construct.
   - **Strictly forbidden ("fudging"):**
     - Never add segment-specific special cases or workarounds for one segment.
     - Never weaken or bypass `dspsched` hazard/bank/bad-forms checks,
       `promote_gate.py`, or `asm` assertions to force a segment through.
     - Never alter rounding, scaling, or saturation semantics globally just to
       match one segment without hardware proof (`probe_g9_5.py`).
   - **Mandatory verification for any compiler/scheduler fix:**
     - Add a minimal standalone regression test covering the bug (in
       `roland-plugout-reveng/asm/tests/` or `mc-1r1/tools/test_probe_lib.py`).
     - Run `make lint` and `make test` in `mc-1r1`, plus `pytest` in
       `roland-plugout-reveng/asm`.
     - **Re-verify all previously completed segments** in
       `decompile_progress.jsonl` (offline replay + hardware spot-check if
       needed) to prove zero regressions.
     - Record the exact root cause and fix in `compiler_fixes` in the progress
       log.

### Step 6 — Log Progress & Commit (After Every Segment)
1. **Append one JSON line** to `mc-1r1/docs/kernels/decompile_progress.jsonl`
   (strictly append-only — **never** edit, reorder, or delete prior lines).
   Required schema:

```json
{"ts":"2026-12-15T01:30:00+11:00","seg":59,"chan":4,"status":"done","rust_path":"mc-1r1/dsp/seg0059.rs","vendor_words":124,"recompiled_words":138,"offline_replay":"pass","hw_io_check":"bit_exact","samples_tested":64,"compiler_fixes":[],"commits":{"roland_plugout_reveng":null,"mc_1r1":"<sha>"},"notes":"..."}
```

   - Use `"status": "blocked"` only if a segment cannot proceed due to a
     verified hardware/toolchain blocker that cannot be resolved cleanly; record
     the exact blocker in `"notes"` and move on to the next segment.
2. **Commit after each segment** (never batch multiple segments into one
   commit):
   - If `roland-plugout-reveng` was modified (justified compiler/scheduler fix
     only), commit `roland-plugout-reveng` **first** with a clear message
     describing the compiler/scheduler fix and its regression test.
   - Commit `mc-1r1` with the new semantic Rust file, any test/build updates,
     and the newly appended line in `docs/kernels/decompile_progress.jsonl`.
   - Record the short commit SHA(s) in your progress log entry (or commit the
     log entry alongside the `mc-1r1` segment commit).
   - Confirm both repos report clean `git status --short` before starting the
     next segment.

---

## 4. Standing Non-Negotiables

- **Append-only history:** Never delete or rewrite lines in
  `decompile_progress.jsonl` or `probe_journal.jsonl`. If a later segment
  reveals a mistake in an earlier entry, append a new correction record with
  `"status": "correction"` referencing `"seg"`.
- **Use shared helpers:** Import number-format and ISA helpers from
  `tools/probe_lib/numfmt.py` and `roland-plugout-reveng/asm/` (`isa.Table.load(quarantine="off")`).
  Never hand-roll `raw_encode` or `#raw.<hex>` parsing.
- **Use the existing hardware harness:** `tools/dsp_silicon_harness.py`
  (`run` / `compare` / `selftest`) is the on-silicon path for **every** DSP unit
  (`chan 0..6`) at full program size. Never verify a segment through the
  `DSP4`-only, 32-halfword-capped `DspProbe` path, and never add a parallel
  ad-hoc hardware loader. Check `tools/README.md` for existing tools first.
- **Ports live in `mc-1r1/dsp/`:** write each segment as
  `mc-1r1/dsp/k<id>_<name>.rs` (mirrored semantic models in
  `mc-1r1/dsp-model/kernels/semantics/`). Only add a copy to
  `roland-plugout-reveng/sdk/bmc_edsl/examples/` if it proves useful as an
  end-to-end test fixture; otherwise keep `roland-plugout-reveng/` for
  compiler / scheduler / ISA changes only.
- **No silent approximations:** Bit-identical I/O means exact 32-bit RAW word
  equality. Never pass a segment on "close" float tolerances (`1e-5`, etc.).
- **No dirty trees:** Never leave uncommitted changes across segments or
  sessions.
