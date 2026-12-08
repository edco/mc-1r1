# Task G4.1 — Multi-Program BMC DSP Build, Load & Lifecycle

- **Severity:** P0
- **Relates to:** Task 4.1 (`tools/build_dsp.py`, `core1/src/dsp_runtime.rs`) — same scope
- **Depends on:** 4.1, G8.3 (BMC DSP register truth, PLAN §5.7), G9.1
  (kernel/program catalogue = the manifest source), G9.2 (loader/program manager), G9.1
  (kernel/program catalogue = the manifest source), G9.2 (loader manager)
- **Blocks:** G4.2, G4.3, G4.4, G4.5, G4.6, G4.7, G4.8
- **Files:** `tools/build_dsp.py`, `core1/src/dsp_gen.rs` (generated), `core1/src/dsp_runtime.rs`, `core1/src/main.rs`
- **Spec sources:** `mc-1r1/docs/AUDIO_AND_DSP.md` §3–§4; census `StackWriteDramIOProg`
  `0x0112_C7B4`; PLAN.md §5.7 (OPEN)

## Gap in current code

The pipeline is **single-program by construction**:

- `tools/build_dsp.py:27` — `DSP_SRC = ROOT / "dsp" / "poly4_saw.rs"`, and
  `:29` a single build dir, `:76` `compile_poly4_saw()`, `:233` called once. The
  generator writes exactly one program into `core1/src/dsp_gen.rs`
  (`POLY4_SAW_MICROCODE`, header at `:209`).
- Consequence: `dsp/dsp0_osc.rs` (109 lines), `dsp/dsp2_filt.rs` (62),
  `dsp/dsp4_mix.rs` (33), `dsp/fx_thru.rs` (16), `dsp/master_bus.rs` (24) are
  **never compiled** — no `s1cc` invocation, no microcode, never loaded. Every
  DSP-side feature claimed by those files is dead.
- `dsp_runtime.rs` documents the program RAM/control-block geometry
  (`0x4180_0000 + chan*0x18000`, `0x4110_4000 + chan*0x1000`, global enable
  `0x4110_0004 = 0x2700_7FFF` for DSP0..5) but there is no multi-program load
  sequencer, no per-channel program table, no DPC/param-block layout manager, and
  no reload/hot-swap path (needed by MFX type changes, G4.6).
- The loader boundary is only partially characterized: `shared/src/mmio/dram_io.rs`
  records the **census law** — “zero static xrefs to any `0x4144_xxxx` cell; every
  access is computed through the RAM base tabs, so no per-cell register layout is
  recoverable from the xref graph; the layout rides the PROG/PAGE writer code paths
  (`StackWriteDramIOProg 0x0112C7B4`, twin reader `ReadDramIOProg 0x0112C8A2`) —
  implement at that boundary, not from a claimed register table.” This task
  implements at that boundary and records the probed layout (G8.3).
- The **program manifest has no source of truth**: the program set, sizes, and
  per-channel assignment must come from the kernel/program catalogue
  (`G9.1` decodes the vendor's program table in `sdram1.bin`; `G9.2` owns the
  loader/manager that consumes this task's build products).
- `voice_mgr.rs` writes DPC/ENV values into program slots that only exist if the
  corresponding program is loaded; with only `poly4_saw` live, the writes are
  into RAM the DSP does not execute.

## Required behavior

1. **Multi-target build**: `build_dsp.py` takes a **program manifest**
   (`tools/dsp_programs.toml`-style list: name, source file, target DSP channel,
   DPC slot map, param descriptors, entry symbol) and emits one
   `dsp_gen.rs` containing every program’s microcode + a program table. The
   build must be deterministic (byte-stable output, same `s1cc` flags) and
   `make dsp` must build all programs, with a lint/host test asserting every file
   in `dsp/*.rs` appears in the manifest (prevents silent dead code again).
2. **Loader**: `dsp_runtime::load_program(chan, &Program)` — write instruction RAM,
   control block, param/DPC descriptor table, then enable, with the census-derived
   sequencing (`StackWriteDramIOProg` `0x0112_C7B4`) and the `PLAN.md §5.7` probe
   results; unload/hot-swap with a documented quiesce (needed for MFX swap,
   `fx_swap.rs` RAMCLR FSM).
3. **DPC/param map**: one owner for the DPC slot layout per program (voice params,
   filter params, mix params, FX params, bus taps), shared by `voice_mgr.rs`,
   `partial_ctl.rs`, `fx_engine.rs`, and the generated programs, so slot numbers
   are defined once (today they are literals scattered across files).
4. **Program set for the MC-101 shape**: at minimum DSP0 = oscillator bank,
   DSP2 = filter bank, DSP4 = mix/routing, DSP5 = MFX/master (comp/EQ/reverb/delay)
   — matching how `dsp4_mix`/`master_bus`/`fx_thru` were written — plus the
   per-program budget check (VLIW slot count, `PLAN.md §5.7` register truth).
5. **Runtime introspection**: console `dsp programs` prints channel → program,
   instruction count, DPC usage, and CPU permille; census counters for load/swap
   (feeds G1.4 telemetry and G8.2 acceptance).
6. **Failure modes**: a program that fails to execute (no output, watchdog) must
   be detected and reported, never left half-enabled (audio glitch minefield).

## Acceptance gates

- [ ] Host: `make dsp` builds N programs; a host test asserts the manifest covers
      every `dsp/*.rs` and that program sizes fit the per-channel instruction RAM.
- [ ] Host: generated `dsp_gen.rs` is byte-stable across two builds (cache law).
- [ ] Device: `dsp programs` lists DSP0/2/4/5 loaded with the expected programs;
      `poly4_saw` remains available as a debug program.
- [ ] Device: a sine program in DSP0 is audible end-to-end (bench scope on the DAC),
      and a 100× load/unload loop produces no stuck voices and no watchdog reset.
- [ ] Device: MFX type change hot-swaps DSP5 through the `fx_swap` FSM with no
      dropout > 1 block (bench listen + census).
- [ ] Cross: the manifest’s program table matches the G9.1 catalogue
      (program ids, roles, sizes) in a host comparison test — no program is
      built, loaded, or budgeted that the catalogue does not list.
