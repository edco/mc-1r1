# Task G9.2 — DSP Program Loader & Manager (Substrate for All Kernels)

- **Severity:** P0
- **New phase:** Phase 9 (kernel program, distribution contract)
- **Depends on:** G8.3 (BMC DSP register/program-RAM truth), G9.1 (catalogue
  manifest: ids, sizes, roles)
- **Blocks:** G9.3 (every kernel rides this), G4.6 (MFX swap), G4.7 (control
  blocks), G4.8 (per-program CPU budget)
- **Files:** `core1/src/dsp_runtime.rs`, `shared/src/mmio/dram_io.rs`,
  `tools/build_dsp.py`, new `shared/src/dsp_prog.rs` (manifest format),
  new `core1/src/dsp_manifest.rs`
- **Spec sources:** `shared/src/mmio/dram_io.rs` census law (zero static xrefs
  to `0x4144_xxxx`; implement at the PROG/PAGE boundary
  `StackWriteDramIOProg 0x0112C7B4` / `ReadDramIOProg 0x0112C8A2`);
  vendor verify path `"aDSP%c VerifyProg()"` (`0x0C03_EE03`) + `"PDMAC LLI
  Chain"` (`0x0C03_E8BF`), `DISPLAY.md:296`; geometry from `dsp_runtime.rs`
  (`0x4180_0000 + chan*0x18000` program RAM, `0x4110_4000 + chan*0x1000`
  control blocks, global enable `0x4110_0004 = 0x2700_7FFF`);
  `cross_core_protocol.md` §5.5 (engine firmware is runtime-downloaded)

## What already exists (verified)

- The PROG/PAGE writer path with the PROG ack spin (state-2 leg of
  `StackWriteDramIOProg`, `dram_io.rs:129`), program-RAM geometry constants
  in `dsp_runtime.rs`, and **one working end-to-end load**: `poly4_saw`
  (bench-audible). `fx_swap.rs` models the MFX swap FSM from names.
- The vendor chain is traceable: Core 0 App1 loads the chip-1 image via the
  SMC1 window (`0x0C00_0000`), `"aDSP%c VerifyProg()"` is the vendor's
  program-verify step, PDMAC LLI is the copy path.
- **Vendor load contract, VERIFIED 2026-12-08** (`KERNELS-SURVEY-1.md` §9,
  decompile pass): loader family `WriteDramIOProgAllImpl 0x0112_EA48` /
  `WriteDspProgAllImpl 0x0112_EAA2` + `ProgListPkt` (mode=1, chan, entry
  count, 16 descriptors of 16 B: `{dwBlkAdrs, dwBlkSize, ?, pBlkData}`);
  NOP-sentinel `(0x807FFFFF, 0)` clear pass; `StackFillDramIOProgNop
  0x0112_CB3E` pads slots to bound with the NOP word; busy bytes
  `g_abDspProgBusyWdBB0/1`; flush `DspListFlush 0x0112_C4F4`.
  Address law `GetDspProgAdrs = g_adDspProgBaseTab[chan≤6] + off` (even
  offsets); **window map `g_adDspWinBaseTab @ 0113_8184`** (idm1): program
  windows `0x4148_0000 + n·0x100_0000` (n=0..5) + `0x4126_0000` — the
  `dsp_runtime.rs` geometry (`0x4180_0000 + chan*0x18000`) predates this
  table and must be reconciled against it (probe-bound) during this task.
  Kernel boot handshake: `KernelIpcBootFireSvc 0x6101_C0DC` (four group
  objects, `vtbl+0x64` msg set, `vtbl+0x58 (obj, 0x400, 0x2C00)` window/
  param alloc). Param dispatch law: `KernelParamGateDispatch 0x6100_A960`,
  modes 0–8, descriptor type `0x14`.

## Gap in current code

There is a **loader, not a manager**. Missing: a program manifest (the
catalogue's table as a binary artifact on the device), per-channel program
assignment, program RAM sizing from measured budgets (today: one program,
hand-placed), a verify step (we load blind — the vendor verifies), a
hot-swap handshake proven against hardware (MFX type change, G4.6), a
control-block/param-block owner model (who writes `0x4110_4000 + chan*0x1000`
fields, and when), failure policy, and census/telemetry per program.
`build_dsp.py:27` hardcodes a single source, so there is no build product
for a program set. This task is deliberately sequenced **before all kernel
work**: every kernel spec (G9.3) assumes a manifest-driven loader with
verify, swap, and per-program budget.

## Required behavior

1. **Manifest format** (`dsp_prog.rs`, pure, host-tested): program table
   (id, role, image offset, size, target channel, control-block template,
   CPU permille budget from G9.1/G4.8), CRC-32, versioned — the Rust answer
   to the vendor's program table (G9.1 decoded its format; ours is
   self-owned, aligned to the same geometry).
2. **Load sequencer**: at boot, program the DSP channels from the manifest —
   quiesce → PROG/PAGE write → ack → **verify** (readback compare at the
   `ReadDramIOProg` boundary) → enable — with the global-enable pairing
   respected, replacing the single-program `dsp_runtime` flow. Boot census
   print: per-channel program id/size/ack/verify status (console).
3. **Hot swap** (MFX type change, G4.6): stop lane traffic → RAMCLR/handshake
   per the G8.3-documented sequence → load → verify → enable → resume, with
   bounded dropout (≤ 1 audio block) and rollback on verify failure (restore
   the previous program).
4. **Failure policy (hard law)**: verify failure ⇒ channel disabled, previous
   program restored, error reported to the logstream census — **never** leave
   the DSP global-enable set with an unverified program.
5. **Control-block manager**: allocate/own the per-channel control fields
   (routing taps, param windows) with an explicit owner table; Phase 4 tasks
   (G4.2 PCM lanes, G4.7 routing) request blocks through it, no magic offsets.
6. **Build pipeline**: `build_dsp.py` becomes manifest-driven — compile every
   `dsp/*.rs` in the manifest, emit one program-set artifact consumed by the
   loader (per-channel sizes must fit the G9.1 geometry; build fails on
   overflow).
7. **Suspend/resume & USB cycles** (G6.1): define reload-vs-retain semantics;
   audio path re-power (codec re-init, G8.3) must not leave programs loaded
   but unenabled, or enabled but unverified.

## Acceptance gates

- [ ] Host: manifest encode/decode round-trip, CRC checks, overflow rejection
      (program set larger than program RAM fails at build, not boot).
- [ ] Host: swap FSM tests — verify-failure injection ⇒ rollback + census
      event; dropout budget asserted by the FSM model.
- [ ] Device: boot census lists every manifest program per channel with
      `verify ok`; 100× power-cycle soak, all verified, no watchdog.
- [ ] Device: MFX-type-change swap loop 100× (test program): click-free
      within budget, census clean (this gate is G4.6's precondition).
- [ ] Device: corrupt a program image in the manifest fixture on SD →
      channel disabled + console error + previous program live again (never a
      dead global enable).
- [ ] Device: suspend/resume + USB `SET_CONFIGURATION` cycles (G6.1 rig):
      audio path recovers with programs enabled and verified, 30 cycles.
