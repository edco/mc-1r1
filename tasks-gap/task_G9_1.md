# Task G9.1 — DSP Kernel & Program Catalogue (`sdram1.bin` / `idm1.bin`)

- **Severity:** P0
- **New phase:** Phase 9 (kernel program, distribution contract)
- **Depends on:** 1.3 (ZEN tables as registry seed), 4.1 (loader facts)
- **Blocks:** G9.2, G9.3 (this catalogue is their work-breakdown), G4.6 depth
- **Files:** new `tools/kernel_catalog.py`, new `mc-1r1/docs/KERNELS.md`,
  new `mc-1r1/docs/kernels/*.json`, generated spec stubs under
  `tasks-gap/kernels/`
- **Spec sources:** `vendor/mc101_sys_v182/extracts/RPG69_C1A/{sdram1.bin,
  idm1.bin}` (the DSP program itself — decrypt-free, 3.71 MB ARM at
  `0x6100_0000`, `firmware_format_and_contents.md:247`);
  `cross_core_protocol.md:16` (program = `sdram1`, loaded via DRAM-IO
  PROG/PAGE, CH7); `mc-101-re/docs/muse_pcmx_sound_table_formats.md`
  (`spf_*/wpf_*` data); `ZENCORE-PARAMETERS.md` (MFX registry, param groups);
  `external/roland-plugout-reveng/docs/`

## What already exists (verified)

- The complete oracle is mapped live: the unified Ghidra program
  (`setup_ghidra_layout.py`) contains `sdram1` (3,709,692 B, executable at
  `0x6100_0000`) and `idm1` (at `0x0110_0000`), the QSPI1 C1A/C1C archives
  (`0x0C00_0000`/`0x0C40_0000` — the on-flash images the vendor load path
  reads), DSP MMIO blocks, and 18,113 identified functions, **2,646 of them
  in `sdram1`** and 1,560 in `idm1` (early naming pass:
  `Core1BootModeSvc`, `IpcBootMsgFire*`, …). `sdram1.bin` is “the complete
  Zen-Core voice architecture, MFX processors, and diagnostic shell”
  (`firmware_format_and_contents.md:247`); C1C ships `spf_muse_*.bin` /
  `wpf_muse_*.bin` (effect/voice **data** packs) and `metronome.bin`.
- `mc-1r1/dsp/` contains 6 hand-written kernels (`poly4_saw` compiled, the
  rest dead — `build_dsp.py:27`); `shared/src/fx_params.rs` enumerates 12
  MFX types; nothing maps MFX type → kernel. The `sdram1` functions are
  **auto-identified and spot-named** (2,646 in the unified census program,
  early names like `Core1BootModeSvc`) but never classified as kernels —
  there is no kernel inventory, no program table, no MFX→kernel map.

## Gap in current code

The project goal is to **reimplement every DSP kernel in Rust** (so they can
be modified and ported). Today there is no inventory: no list of what kernels
exist in `sdram1.bin`, where each starts, what params it takes, which MFX
types share one kernel, how many programs the DSP program RAM actually
carries, or how the vendor's program table is organized. Every Phase 4 task
(G4.2/G4.3/G4.6/G4.7) currently guesses at this boundary. The catalogue is
the roadmap's work-breakdown structure — without it, "all 94 MFX types" is
an uncounted pile.

## Required behavior

1. **Census pass in the live unified program** (the layout from
   `mc-101-re/tools/ghidra/setup_ghidra_layout.py` is loaded: `sdram1` and
   `idm1` share the address space with App1, overlays resolve the boot-stage
   collisions, and the DSP MMIO blocks `KernelCtl 0x41100000`,
   `DSP_LaneCtl_41184000/411C0000`, `DSP_Param_411CC000`,
   `DSP_SlotWin_41280000`, `DSP_DramIo_41440000` are mapped): the 2,646
   auto-identified `sdram1` functions + 1,560 `idm1` functions get the
   naming/classification pass, with cross-space xrefs to the App1 writers.
2. **Scan tool** (`tools/kernel_catalog.py`): over the Ghidra export, locate
   (a) program-image headers/tables consumed by the PROG/PAGE loader
   boundary (`shared/src/mmio/dram_io.rs` law: implement at the
   `StackWriteDramIOProg`/`ReadDramIOProg` boundary, not a claimed register
   table), (b) DSP-opcode instruction-stream islands (the pattern already
   proven by `mc-1r1/dsp_gen`/`s1cc` output — search for our own generated
   signatures to find the vendor's equivalents), (c) per-kernel param-block
   descriptors cross-referenced with `ZENCORE-PARAMETERS.md` param counts.
3. **Catalogue** (`docs/KERNELS.md` + machine-readable `docs/kernels/*.json`):
   one entry per kernel/program: id, entry VA, size, role (osc / filter /
   amp / LFO / mod-matrix / SVF / EQ band / comp / delay / reverb / chorus /
   FXM / VA / MXM routing / master bus / looper / metronome / FXM …),
   MFX-type list served, param block layout, control/word count, VLIW slot
   budget, status (`UNMODELED / DECOMPILED / RUST-PORTED / A-B-PASSED`).
4. **Family grouping table**: MFX types sharing one kernel with parameter
   deltas collapse to one spec (this is what makes ~94+ types tractable);
   the registry side (94 names/params) stays in G1.3, the kernel side here.
5. **Completeness bar (the hard gate)**: every observable DSP role has a
   catalogue row —
   - all 94 MFX types (`00`–`93`, manual §MFX Parameters) map to a kernel row;
   - every voice-architecture element named in ZEN groups
     (`PMT/PTL/PENV/FENV/AENV/LFO/EQ/SCMN/SPMT/SPTL/KCMN/KCMP/KPTL`) maps to
     a kernel row;
   - the master-bus roles (COMP, 5-band EQ, 9 DELAY types, 7 REVERB types,
     manual §Total Effects), MXM routing, metronome, and looper playback DSP
     each map to a row.
   An unmapped role is a census bug, not a feature gap.
6. **Cross-check vs data packs**: effect type ↔ program correlations found in
   `spf_muse_*.bin` tables (`muse_pcmx_sound_table_formats.md`) validate the
   MFX→kernel mapping; record divergences.
7. **Generator**: emit `tasks-gap/kernels/K<nn>_<slug>.md` spec stubs
   (template below) from the catalogue, one per **family**, pre-filled with
   entry VA, size, param block, MFX list, and its A/B fixture path
   (G8.1 `dsp/` category). The stub is the input to G9.3.

   Stub template: entry/VA/size · decompiled pseudocode (filled by G9.3) ·
   param block table · control words · Rust API sketch (`dsp/` module name) ·
   math vectors (impulse/sweep/spectra, captured vs vendor kernel on-device) ·
   acceptance = A/B pass per G8.1 tolerances.

## Acceptance gates

- [ ] Repo: `docs/KERNELS.md` + JSON committed; the unified Ghidra program
      (rebuilt by `setup_ghidra_layout.py` + census batches) is the
      referenced source; every entry cites a VA in `sdram1`/`idm1`
      (census-citation law).
- [ ] Named pass: every `sdram1`/`idm1` function identified as kernel /
      kernel-manager / engine-service / data, with a census name (no
      `NoopHook*` placeholders left in kernel regions).
- [ ] Coverage: 94/94 MFX types, all ZEN voice groups, master-bus roles,
      metronome, looper → catalogue rows (generated coverage report,
      wired into `xtask parity --coverage`, G8.1).
- [ ] Program table: the vendor program-table format is decoded — program
      count, per-program size, and the total fit within the per-channel
      program RAM geometry (`0x4180_0000 + chan*0x18000`, `dsp_runtime.rs`);
      numbers reconcile with G8.3's probe.
- [ ] Device: load the **vendor** `sdram1.bin` program set on-device via the
      DRAM-IO loader, observe the vendor's load order/sizes (probe trace),
      and confirm the catalogue's program table reproduces it.
- [ ] Repo: generated `tasks-gap/kernels/` stub count == family count;
      G9.3's wave plan references only stub IDs.

## Progress log

- **2026-12-08, passes 1–3 complete** (`docs/KERNELS-SURVEY-1.md`,
  inventory `docs/kernels/programs.json`): kernel band located
  (`0x6109_0000..0x6138_64B8`); **program unit = 838 halfwords, VERIFIED**;
  encoding law = per-`u32` halfword swap (loader-critical); **301 validated
  programs** enumerated, family-split (107 delay-FX / 103 param-voice /
  63 pure-compute / 16 delay+SFU / 2 mailbox / 1 MXM); `DspPset` zones =
  parameter-set record tables (`DSPSET_001..016` labeled); loader family +
  `ProgListPkt` descriptor law decoded (`KERNELS-SURVEY-1` §9.1); DSP
  window map `g_adDspWinBaseTab @ 0113_8184` read (§9.2); boot + param
  dispatch law captured (§9.3); **301 `KPROG_001..301` labels applied in
  the live Ghidra program** (§9.4).
- **2026-12-08, MFX→kernel mapping + catalogue emitted (this task’s
  deliverables):** 91-type registry (types 0–90, slot counts) extracted from
  `mc707-toolbox/docs/ZENCORE-PARAMETERS.md`; per-KPROG fingerprints
  (parameter-cell count, delay-bank usage, SFU/mac counts) decoded for all
  301 programs; family classification (13 families) + candidate-kernel law
  (param-cell count == type slots, delay-bank iff family needs it) —
  **HYPOTHESIS rows, slot binding = G8.3 probe item**. Outputs:
  `docs/KERNELS.md` (catalogue + 91-row registry table),
  `docs/kernels/registry.json`, updated `docs/kernels/programs.json`
  (fingerprints), 13 family spec stubs + README in `tasks-gap/kernels/`
  (wave assignments per G9.3 plan; G9.3 references stub IDs only).
  Notable: fingerprint discrimination is clean (Equalizer 11 slots →
  KPROG_070 has exactly 11 param cells; Delay 15 → five exact-15 delay
  programs); 116/301 programs touch the delay bank; kernel count ≪ type
  count (mode-parametrized shared kernels) confirmed by candidate overlap.
- **Open for closure:** (a) slot binding of candidate rows = G8.3 probe
  (assign type → trace `ProgListPkt` chan/adrs → slot → KPROG). Static
  vtable walk is a **confirmed dead end** for this (all `DspPset*`/`Efct*`
  dispatch is vtable+pool, no direct xrefs, no pointer tables — fingerprint
  law replaces it); (b) G8.3 probe confirmations (swap-inversion, size
  rows, vendor load trace).
- **2026-12-09, extraction bug fixed (`tools/extract_dsp_progs.py`):**
  `/tmp/opencode/kernscan/scan5.py`'s `walk(i)` had `j = 0`, walking from
  offset 0 on every seed and producing the spurious constant `838` halfwords
  (259/301 mid-program slices + 40 non-code entries). Replaced with direct
  `ProgListPkt` (`mode=0/1`) + `ProgListEnt` extraction per `WriteDspProgAllImpl`
  (`0x0112_EAA2`) & `StackWriteDspProg` (`0x0112_C3D2`): **108 `mode=0` packets**
  yielding **1,567 unique DSP segments** (`0x6108_A510..0x612A_8514`, 832,053
  halfwords) + **88 `mode=1` DRAM-IO packets**. Regenerated
  `docs/kernels/programs.json` and `dsp-model/kernels/programs.json`;
  `docs/KERNELS.md` family/candidate tables still need re-indexing against the
  1,567 real segments.
