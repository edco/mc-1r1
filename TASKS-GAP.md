# MC-1R1 Gap Roadmap & Task Index (`tasks-gap/`)

Audit dated **2026-12-08**, comparing the shipped `mc-1r1/` tree against:

- `manuals/roland_mc_101_reference_manual_firmware_specification.md` (through Ver. 1.80)
- `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` (+ `src/zen/*`, `src/core/mpj*.js`)
- `mc707-toolbox/docs/MC707-SYSEX.md`
- vendor ground truth in Ghidra (`App1_Main_decrypted.bin`)

`TASKS.md` / `tasks/` built the **skeletons** (all 20 marked Done: host-tested data
models, MMIO drivers, boot/IPC/panel/storage bring-up, one DSP program). This index
tracks the **delta between those skeletons and observable MC-101 v1.82 behavior**.

## 0. ID convention

| Rule | Meaning | Example |
| :--- | :--- | :--- |
| **Same ID as an existing task** | The gap is unfinished depth inside that task's declared scope | `G4.3` extends `tasks/task_4_3.md` |
| **Incremented ID inside a phase** | The gap belongs to a phase but to no existing task | phase 4 has `4.1…4.6` → new work is `G4.7`, `G4.8` |
| **New phase** | The gap fits no existing phase | `G7.x` vendor interop/asset pipeline, `G8.x` parity & RE closure |

Every `G*` task inherits **all** rules in `TASKS.md` §0 (build/test/lint/deploy loop,
Design Laws 1–6, Hardware Minefields). `make -C mc-1r1 test` is at 1,647 passing tests (2026-12-09, incl. 1,511 bit-exact program-segment replays; 19 `xtask` container-contract tests);
a `G*` task is only Done when it adds at least one host parity test **and** its
on-device gate (in `tasks-gap/task_G8_2.md`'s checklist) passes.

**Shipping model (pinned by G9.4):** mc-101-boot ships as a patch to the
vendor C0A; users flash the four vendor files (`RPG69_C0A/C0C/C1A/C1C`, C0A
patched) and MC-1R1 arrives as two unencrypted replacements,
`MC1R1.C0A`/`MC1R1.C1A`, normally **loaded from SD at boot** by mc-101-boot.
Factory data lives in the flashed C0C/C1C; the panel sub-CPU runs vendor
firmware (never reimplemented — only its wire protocol is audited, G8.4);
and **every DSP kernel is reimplemented in Rust** (the G9.1–G9.3 program).

### Severity

- **P0** — no credible path to a working groovebox without it (audio engine, routing, project format).
- **P1** — a whole manual feature is absent or inert.
- **P2** — parity/polish (labels, colors, shortcuts, meters).

## 1. Verified baseline (no gap; do not re-do)

Core 0 + Core 1 boot, dual-window `StockQ` IPC, 16×2 ST7032 LCD (SPI Ch 7, contrast,
backlight), panel sub-CPU RX + 100-ch LED TX, pad velocity, SDHI FAT32, USB-MSC,
QSPI0 TOC read, DIN MIDI (SCI Ch 6 @ 31250), composite USB CDC+MIDI,
`rustc → s1cc → BMC` microcode pipeline, Hardware PCM Wave-Bus playback (bench-audible
piano), ERAM burst write/read, Roland RQ1/DT1 **codec** (`sysex.rs`), ZEN-Core **record
layout** (`zencore_fmt.rs`, `PTL` field-for-field vs the doc), full 14-string vendor
error table (`ui/errors.rs`).

## 2. Gap ledger (counts)

| Phase | Scope of gap work | Tasks | P0 | P1 | P2 |
| :--- | :--- | :-: | :-: | :-: | :-: |
| 1 | Asset formats, parameter metadata, IPC/scene data model | 5 | 3 | 2 | 0 |
| 2 | SysEx service, MIDI routing/transmit, panel/display depth | 4 | 2 | 2 | 0 |
| 3 | Sequencer behavior, performance features, phrase codecs | 13 | 3 | 9 | 1 |
| 4 | ZEN-Core engine, BMC DSP programs, FX, looper, buses | 8 | 7 | 1 | 0 |
| 5 | Front-panel screens, parameter editing, app integration | 7 | 3 | 3 | 1 |
| 6 | USB audio streaming + USB MIDI | 2 | 1 | 1 | 0 |
| 7 | **NEW** — vendor interop, packs/license, SD conventions, maintenance | 4 | 0 | 4 | 0 |
| 8 | **NEW** — parity harness, bench probes, open RE items | 4 | 4 | 0 | 0 |
| 9 | **NEW** — kernel program (catalogue → Rust reimplementation) + distribution contract | 5 | 5 | 0 | 0 |
| | **Total** | **52** | **28** | **22** | **2** |

## 3. Phase 1 — Core Data Models, Static Asset Formats & Cross-Core Contract

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G1.1](tasks-gap/task_G1_1.md) | QSPI asset extraction: LZSS `init.lzs`, `tone_pcmx_*`, `kit_pcmx_*`, `wromInfo_*` never loaded | P0 | `shared/src/lzss.rs`, `core0/src/qspi0.rs` | 1.1 | `FileRecStreamRead` `0x0112_3EC4`; `update_pack_file_formats.md` §6 |
| [G1.2](tasks-gap/task_G1_2.md) | Preset tone/kit + wave ROM catalog (banks, categories, All Number / All Alphabet) | P1 | `shared/src/wave_table.rs`, `shared/src/preset_cat.rs` | G1.1 | `InstPcmxSlotRead` `0x0110_DCC6`; ZEN doc `MFX types` |
| [G1.3](tasks-gap/task_G1_3.md) | Parameter metadata tables (range/label/curve/7-bit packing), Part-param id set, v1.80 MFX index >90 | P0 | `shared/src/param_meta.rs`, `zencore_fmt.rs`, `synth_state.rs` | 1.3 | ZEN doc all groups; manual §Parameter List; `ParamTbl<NNN>` (mmio_register_map) |
| [G1.4](tasks-gap/task_G1_4.md) | IPC command/telemetry schema extensions for every new subsystem | P1 | `shared/src/ipc_msg.rs`, `docs/IPC_SCHEMA.md` | 1.4 | `WinSendNote` `0x0101_E7C2`; docs/IPC_SCHEMA.md |
| [G1.5](tasks-gap/task_G1_5.md) | Project/track/clip/scene data model completeness (names, Key/Scale, Tx PC, master clock fields, PC IN, COLOR palette) | P0 | `shared/src/synth_state.rs`, `sequencer.rs` | 1.3 | manual §Project Operations, §Track Operations, §Editing a Clip's Settings |

## 4. Phase 2 — MIDI, SysEx & Front-Panel Hardware I/O

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G2.1](tasks-gap/task_G2_1.md) | No RQ1→DT1 responder, no DT1 write path → ZEN-Core editor unusable; quirks 1–6 unmodeled | P0 | `shared/src/sysex_service.rs`, `core0/src/midi_din.rs` | 2.1, G1.3 | `MC707-SYSEX.md` Messages / Values / quirks |
| [G2.2](tasks-gap/task_G2_2.md) | MIDI router runs on hard-coded defaults; scene/clip/scatter/transport/clock actions discarded | P0 | `core0/src/midi_din.rs`, `shared/src/sysex.rs` | 2.1, G1.5 | manual §UTILITY → MIDI |
| [G2.3](tasks-gap/task_G2_3.md) | Panel/display depth: `Pad Trg Sens`, `Pad Velo`, battery-low banner, demo mode, LCD icons, storage-mode gesture | P1 | `core0/src/panel.rs`, `core0/src/display.rs`, `core0/src/power.rs` | 2.3 | `DISPLAY.md` §icons; manual §Bottom Panel, §System Settings |
| [G2.4](tasks-gap/task_G2_4.md) | MIDI transmit side: Sync Out, Tx Note/CC/PC + bank, Tx CC numbers, Control Tx, Soft/USB Thru | P1 | `core0/src/midi_din.rs`, `core0/src/usb.rs` | G2.2 | manual §Track Operations → MIDI, §Complete System Audio & USB Routing |

## 5. Phase 3 — Sequencer, Performance Logic & Native Storage Codecs

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G3.1](tasks-gap/task_G3_1.md) | Seq events dropped (`_ => {}` app.rs:173); clock/transport/metronome/pitch-bend/scene/looper never applied; no external sync | P0 | `core0/src/app.rs`, `shared/src/sequencer.rs` | 3.1, G1.5 | manual §Tempo Settings, §Saving and Recalling a Scene |
| [G3.2](tasks-gap/task_G3_2.md) | Undo/Redo: actions emitted, no 10-level buffer, `Can't UNDO/REDO` unreachable | P1 | `shared/src/undo_log.rs`, `sequencer.rs` | 3.1 | manual §Undo / Redo (Ver. 1.80) |
| [G3.3](tasks-gap/task_G3_3.md) | Destructive `quantize_all` is a stub (zeroes `start`), no grid model, no `Input Qtz`/`S.Qtz` parameter surface (playback quantize + priority rule already implemented, `sequencer.rs:1047`) | P1 | `shared/src/sequencer.rs`, `quantize.rs` | 3.1 | manual §Recording & Quantize, §NOTE UTILITY |
| [G3.4](tasks-gap/task_G3_4.md) | No complete vendor `.mpj` (PRJA) codec: `M1R1` is what ships; PRJA helpers exist and are uncalled | P0 | `shared/src/project_fmt.rs`, `core0/src/app.rs` | G1.5, G3.7 | `mpj.js`, `mpj-write.js`; manual §Project Operations |
| [G3.5](tasks-gap/task_G3_5.md) | Scatter: full parameter model, no slice engine, no POS override path, pad mode a no-op (`ui_model.rs:725`) | P1 | `shared/src/scatter.rs`, `core1/src/`, `dsp/` | 3.2, G4.6 | manual §SCATTER, `InitScatterPage` `0x6009_ECC8` |
| [G3.6](tasks-gap/task_G3_6.md) | 128-scene table exists, but the app discards scene actions (`app.rs:292`); commit timing, chain rules, CRUD, persistence, bank mapping missing | P1 | `shared/src/sequencer.rs`, `ui_model.rs` | G1.5 | manual §Saving and Recalling a Scene, §Scene Chain |
| [G3.7](tasks-gap/task_G3_7.md) | SMF import/export host-tested, zero firmware refs; **no `.mvc` codec at all** | P1 | `shared/src/smf.rs`, new `shared/src/clip_fmt.rs` | 3.3 | manual §Importing & Exporting, `mc-101-re/docs/update_pack_file_formats.md` |
| [G3.8](tasks-gap/task_G3_8.md) | Chord mode + Chord Designer (`KEY/SCALE/ROOT/SPREAD`, `WRITE ALL TYP1/TYP2`, 13 pads) | P1 | `shared/src/chords.rs`, `ui_model.rs` | G3.12 | manual §Using Chord Mode & Chord Designer |
| [G3.9](tasks-gap/task_G3_9.md) | Arpeggiator (10 motifs, `NOTE ORDER` 128 notes, `VARIATION`, `OCTAVE`, `HOLD`, Auto Ch) | P1 | `shared/src/arpeggio.rs` | G3.12, G3.1 | manual §Arpeggiator (Ver. 1.60) |
| [G3.10](tasks-gap/task_G3_10.md) | Motion Designer, external CC/pitch-bend motion pages, MOTION clear suite, punch-in | P1 | `shared/src/sequencer.rs`, `motion_design.rs` | 3.1, G1.4 | manual §Recording Knob Movement in Steps (MOTION) |
| [G3.11](tasks-gap/task_G3_11.md) | Step-edit utilities: NOTE UTILITY, TR-REC weak beats, substep entry, tie, copy/paste step & pad, duplicate measure | P1 | `shared/src/step_util.rs`, `ui_model.rs` | 3.1 | manual §Step-Recording a Phrase, §NOTE UTILITY |
| [G3.12](tasks-gap/task_G3_12.md) | Pad layouts diverge (`pad/4, pad%4` clip grid; linear note pads), no scale tables, no pad mutes | P0 | `shared/src/pad_map.rs`, `ui_model.rs` | G1.5 | manual §Pad Operations (PAD MODE), §List of Scales |
| [G3.13](tasks-gap/task_G3_13.md) | Random Tone Designer (12 algorithms, `ALGORITHM: POLY…C.BELL`) | P2 | `shared/src/random_tone.rs` | G1.2, G1.3 | manual §Selecting Sounds & Random Tone Designer |

## 6. Phase 4 — ZEN-Core Core 1 Sound Engine & BMC DSP Architecture

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G4.1](tasks-gap/task_G4_1.md) | `build_dsp.py:26` hardcodes `poly4_saw`; DSP0/2/4/5 kernels never built or loaded; MXM routing static | P0 | `tools/build_dsp.py`, `core1/src/dsp_runtime.rs` | 4.1 | `StackWriteDramIOProg` `0x0112_C7B4`; `AUDIO_AND_DSP.md` §3/§4 |
| [G4.2](tasks-gap/task_G4_2.md) | Osc parity: VA wave set, PW/PWM, SuperSAW detune, PCM-Sync, Noise, FXM; PCM lane allocator not wired | P0 | `dsp/dsp0_osc.rs`, `core1/src/pcm_gen.rs` | G4.1, 4.2 | ZEN doc `PMT`/`PTL`; lane-control truth from G8.3 probe |
| [G4.3](tasks-gap/task_G4_3.md) | Engine runs on hard-coded env/LFO/cutoff; `ZenTone` never mapped; env/LFO/matrix/filter/EQ feature gaps | P0 | `core1/src/partial_ctl.rs`, `shared/src/mod_engine.rs` | G4.1, G1.3, G1.5 | ZEN doc `PENV/FENV/AENV/LFO/EQ/SCMN/SPMT/SPTL`; `zc-env.js` |
| [G4.4](tasks-gap/task_G4_4.md) | Part-parameter layer, 4-partials-per-voice, drum kit runtime, track EQ, audio insert, polyphony parity | P0 | `core1/src/voice_mgr.rs`, `shared/src/drum_kit.rs` | G4.3 | manual §Part Parameter (KNOB CTRL), §Drum Kit Tone Parameters |
| [G4.5](tasks-gap/task_G4_5.md) | Looper is a state enum + window fn; capture, streaming, stretch, reverse, rec source, optimize absent | P0 | `core1/src/looper.rs`, `shared/src/eram_alloc.rs`, `core0/src/fs.rs` | 4.5, G1.1 | manual §Recording Audio on a Looper Track, §LOOPER Track |
| [G4.6](tasks-gap/task_G4_6.md) | MFX: 12 enum values vs 93 types, only `fx_thru` kernel; delay/chorus (9) & reverb (7) stubs; comp/EQ kernels missing; no MFX CTRL | P0 | `dsp/`, `shared/src/fx_params.rs`, `core1/src/fx_engine.rs` | G4.1, G1.3 | manual §MFX Parameters, §Total Effects; ZEN doc `MFX types` |
| [G4.7](tasks-gap/task_G4_7.md) | Routing model + Core 1 driver implemented (`shared/src/audio_routing.rs` v1.71 insert rules, `PC IN`, `USBMix`, `D.USB Mixout`, `MetPos`, `PhonesMode`; `core1/src/routing.rs`, `dsp/dsp4_mix.rs`, `dsp/master_bus.rs`); remaining: hardware `MXM`/audio smoke test + stem DMA taps | P0 | `shared/src/audio_routing.rs`, `core1/src/routing.rs`, `dsp/dsp4_mix.rs`, `dsp/master_bus.rs` | G4.1, G1.5 | manual §Complete System Audio & USB Routing Block Diagram |
| [G4.8](tasks-gap/task_G4_8.md) | Metronome (routing/`MetPos`), count-in, panic/all-sound-off, DSP CPU budget & VLIW slot plan | P1 | `core1/src/metronome.rs`, `core1/src/dsp_runtime.rs` | G4.1, G4.7 | manual §Tempo Settings & Metronome, §Shortcut Keys |

## 7. Phase 5 — Complete MC-101 Front-Panel UI & Core 0 App Integration

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G5.1](tasks-gap/task_G5_1.md) | State/UI model: `KnobTarget` invented set, `KnobAssignTable` unused, 9-color vs 19, KnobTrk toggle inert | P0 | `shared/src/synth_state.rs`, `ui_model.rs` | G1.5, G1.3 | manual §Assigning Parameters to the Knobs (KNOB ASSIGN), §COLOR |
| [G5.2](tasks-gap/task_G5_2.md) | No parameter editing: `MenuFrame.editing` unused, `[VALUE]` only bumps `item` (`ui_model.rs:448-458`); no paging/subfolders in browser | P0 | `shared/src/ui/menus.rs`, `ui_model.rs`, `ui/browser.rs` | G1.3, G5.1 | manual §Basic Operation, §Parameter List |
| [G5.3](tasks-gap/task_G5_3.md) | App action application: most `UiAction`s hit `_ => {}` (app.rs:292); storage reqs incomplete (format/reset/lock/delete/sample) | P0 | `core0/src/app.rs`, `core0/src/fs.rs` | G5.2, G3.4 | manual §Project Operations, §UTILITY |
| [G5.4](tasks-gap/task_G5_4.md) | Screens: PROJECT, TRACK SETTING (GEN/EQ/MIDI), CLIP/MEAS EDIT, TEMPO, QUANTIZE, UTILITY/SYSTEM | P1 | `shared/src/ui/screens_project.rs` … | G5.2 | manual §Project Operations, §Track Operations, §Tempo Settings |
| [G5.5](tasks-gap/task_G5_5.md) | Screens: TONE EDIT (+MFX/SAMPLE EDIT/PARTIAL), KIT EDIT, LOOPER MENU, TOTAL FX (MFX/COMP/EQ/REV/DELAY) | P1 | `shared/src/ui/screens_sound.rs` | G5.2, G4.3, G4.6 | manual §Tone, Drum, and Looper Track Editing, §Total Effects |
| [G5.6](tasks-gap/task_G5_6.md) | Screens: SCENE banks, SCATTER setting, NOTE SETTING (+ARP tab), CHORD DESIGNER, MOTION (+designer), COPY, FIRST/LAST STEP | P1 | `shared/src/ui/screens_perf.rs` | G5.2, G3.5–G3.11 | manual §Pad Operations, §SCATTER, §MOTION, §COPY/PASTE |
| [G5.7](tasks-gap/task_G5_7.md) | Shortcut-key parity table, demo mode, DISPLAY settings, LCD icon overlay layer | P2 | `shared/src/ui_model.rs`, `core0/src/display.rs` | G2.3, G5.2 | manual §Complete List of Shortcut Keys, §DISPLAY |

## 8. Phase 6 — USB Audio Streaming

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G6.1](tasks-gap/task_G6_1.md) | ISO pump, profile selection (GENERIC 249 B vs VENDOR 282 B descriptors: 4-ch OUT / 10-or-20-ch IN, bulk MIDI), channel map, rate switching, USBMix/D.USB, PC IN, rec taps | P0 | `core0/src/usb_audio.rs`, `core0/src/console.rs`, `core1/src/usb_audio_dsp.rs` | G4.7, G1.5 | manual §Complete System Audio & USB Routing; verified descriptor constants in `usb_audio_desc.rs` |
| [G6.2](tasks-gap/task_G6_2.md) | USB MIDI: 1×1 jacks (`console.rs:227`); no per-port `TxUSB`, no USB Thru, no SysEx routing policy | P1 | `core0/src/console.rs`, `core0/src/midi_din.rs` | G2.4 | manual §UTILITY → MIDI (`SyncOut USB`, `RX Start USB`, `USB Thru`) |

## 9. Phase 7 — NEW: Vendor Interop, Asset Pipeline & Maintenance

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G7.1](tasks-gap/task_G7_1.md) | SD conventions: full `ROLAND/GROOVEBOX/…` tree, LFN write (8.3-only today), hierarchical `SAMPLE/` (`F:`), WAV preview level | P1 | `core0/src/fs.rs`, `shared/src/project_fmt.rs` | 3.3 | manual §SD Card Directory Structure; git law “SD 8.3 creation, LFN-write TODO” |
| [G7.2](tasks-gap/task_G7_2.md) | `.sdz` / `.svz` / `.mcz` containers + license install / `License Error` / FACTORY RESET clear | P1 | `shared/src/pack_fmt.rs`, `core0/src/fs.rs` | G1.1, G7.1 | manual §Browser Compatibility Matrix, §Error Message List |
| [G7.3](tasks-gap/task_G7_3.md) | Clip flows: `LOAD CLIP` / `LOAD MIDI` / `CLIP IMPORT` / `SAVE CLIP` / `EXPORT CLIP` with `Sound Src CLIP` prompt | P1 | `core0/src/app.rs`, `shared/src/clip_fmt.rs` | G3.7, G7.1 | manual §Creating a Clip, §Importing & Exporting Clips |
| [G7.4](tasks-gap/task_G7_4.md) | Maintenance: `SD CARD FORMAT`, `LOOPER OPTIMIZE`, `FACTORY RESET`, USB storage mode power-on gesture, battery thresholds | P1 | `core0/src/{msc,sd,power,fs}.rs`, `core1/src/eram.rs` | G4.5, G2.3 | manual §Maintenance & USB Storage Mode, §Error Message List |

## 10. Phase 8 — NEW: Parity Harness, Bench Probes & Open RE Items

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G8.1](tasks-gap/task_G8_1.md) | No vendor-parity test harness: golden SysEx dumps, `.mpj` round-trips vs stock, MIDI TX traces, DSP coefficient vectors | P0 | `shared/tests/parity/`, `xtask/src/parity.rs`, `tools/parity.py` | G1.3, G2.1, G3.4 | Design Law 1 (bit-identical observable output) |
| [G8.2](tasks-gap/task_G8_2.md) | No per-feature on-device acceptance checklist (the bench probe agenda for all 46 tasks); **2026-12-09: §9 rows 3/3 PASS on bench (`git-bb8ac29`, results log row added)** | P0 | `tasks-gap/task_G8_2.md` (living checklist) | all | PLAN §5.9 probe agenda format |
| [G8.3](tasks-gap/task_G8_3.md) | Open RE items blocking P0 work: BMC DSP `0x4006_0000+`/PL080 register spec (PLAN §5.7), codec/DAC init + panel-MCU DIN UART (PLAN §5.6), kernel-substrate facts (program table/sizing/swap); **2026-12-09 bench session: campaign 1,225/1,225 (0 crashes, journal+report committed), §9 rig rows VERIFIED, panel P1–P5 NOT run (device tooling gap: no drop counter/collector/panel trace), slave-reset = probe-slot respawn VERIFIED / FCxx N/A on mc-1r1 / hung-slave OPEN — crashy agenda stays gated** | P0 | `mc-101-re/docs/mmio_register_map.md`, `mc-1r1/docs/AUDIO_AND_DSP.md` | — | PLAN.md §5.6/§5.7 |
| [G8.4](tasks-gap/task_G8_4.md) | `PANEL_PROTOCOL.md` + `DD010_pnl` panel-side census complete; remaining: collector + Record-A in `panel.rs`, drop counter, probes P1–P5 | P0 | `mc-1r1/docs/PANEL_PROTOCOL.md`, `core0/src/{panel,display}.rs` | — | `App1_Main` `0x0101_2F5C`/`0x0102_41B4`, `0x6004_7EDE`, `0x600A_0918`; `DISPLAY.md` wire families |

## 10a. Phase 9 — NEW: Kernel Program & Distribution Contract

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G9.1](tasks-gap/task_G9_1.md) | **COMPLETE:** `reindex_kernels.py` re-indexed **91** MFX types across the **1,567** `mode=0` segments (`programs.json`) into `docs/KERNELS.md` and `docs/kernels/registry.json` | P0 | `tools/reindex_kernels.py`, `docs/KERNELS.md`, `docs/kernels/registry.json` | 1.3, 4.1 | `WriteDspProgAllImpl 0x0112_EAA2`, `StackWriteDspProg 0x0112_C3D2` |
| [G9.2](tasks-gap/task_G9_2.md) | **COMPLETE:** Manifest + verify/rollback FSM + control-block manager (`shared/src/dsp_prog.rs`), Core 1 `DspManifestLoader` (`core1/src/dsp_manifest.rs`), and manifest-driven `tools/build_dsp.py` (with `<= 0x4000` capacity guard) emitting `core1/src/dsp_gen.rs` | P0 | `shared/src/dsp_prog.rs`, `core1/src/dsp_manifest.rs`, `tools/build_dsp.py`, `core1/src/dsp_gen.rs` | G8.3, G9.1 | `dram_io.rs` PROG/PAGE law; `StackWriteDramIOProg 0x0112C7B4`; `VerifyProg` `0x0C03_EE03` |
| [G9.3](tasks-gap/task_G9_3.md) | Core Rust kernels (`poly4_saw`, `dsp0_osc`, `dsp2_filt`, `dsp4_mix`, `fx_thru`, `master_bus`) compile cleanly via `s1cc` -> `dspsched` -> `asm.py` into `core1/src/dsp_gen.rs`; `DspProbe` live-probing path documented in `task_G9_3.md`; **mass-port: 1,511/1,567 loader-segment programs transcribed to Rust kernels + `dspref.Machine` goldens, bit-exact (96.4%; board in `docs/KERNELS.md`, detail `port_report.json`); text round-trip 1,561/1,561 byte-identical**; remaining: 56-segment tail, all closed by one reference-model growth session (G8.3 open item 5): 30 probe-bound classes (G8.3 slot law), 19 newton-r7 model-gap segs (`dspcore.h:323` refusal → extend by probe), 7 `0x001F` split-law deferred, full Wave A–F MFX family reimplementation & A/B audio parity; **lift loop OPEN (rig `tools/lift_verify.py`, param-sensitivity law, type-32 contract 104/104 window-law VERIFIED; rung ladder 0–4 in task_G9_3; **rungs 0+1+2 DONE: contract selftest 19/19 rig replay, vendor reschedule 19/19 goldens bit-exact, capacity pre-flight passes 80-insn scale (constraints: s1cc branch folding, S1 packing density); rung 3 glue DONE (per-instance window law 0xc1f4+0x14i / 0x0080+0x64i / 0x2030+4i, MC-101 4/6 packing, `--no-fold-branches`, hex word-file output, driver `tools/lift32_gtr_amp.py --walls|--accept`), authoring STOPPED at 3 measured walls: s1cc scales float statics by `p2ceil(max|range|)` so 34/60 vendor window cells cannot be raw, 11 vendor insns carry undecoded classes 0x0440/0x0320/0x00d0, replay pins r0-r7+flags every sample (needs vendor register allocation); **walls 1+3 RETIRED 2026-12-09**: rung 3a DONE (mc-1r1 `1eb471d`: rig output-only acceptance mode, pinned law untouched), rung 3b DONE (reveng `e3cfcbb`: `s1cc --raw-state` raw-cell state rep — 0 scale walls on the state window, `--rawcells` agenda printer; 3 param-window cells keep their scale-law wall)**; **candidacy law recorded (emittability screen; raw-rates GtrAmp 13.8% / MidSide 9.3% / Thru 1.3%) + rung 3c (Thru canary + encoders: Thru E-cell `0a02 8e93` as G8.3 probe-agenda input, amp classes) / 3d amp flagship, task_G9_3**) | P0 | `dsp/*.rs`, `core1/src/dsp_gen.rs`, `dsp-model/kernels/`, `dsp-model/src/program.rs`, `tools/port_segments.py`, `tasks-gap/kernels/*.md`, `docs/KERNELS.md` | G9.1, G9.2, G8.1, G9.5 | `sdram1.bin` decompilation; ZEN doc param groups; G8.1 kernel vectors |
| [G9.4](tasks-gap/task_G9_4.md) | **Host/console contract DONE (2026-12-09):** `docs/BOOT.md` census, `MC1R1.C0A` builder, `xtask validate-dist` (boot-chain laws on all 4 dist artifacts + 12 negative fixtures: CRC flips, TOC off-by-0x20, oversized, Word-21 ≠ 0, truncation, empty tag), C1A TOC vendor-structural gate vs `mc101_sys_v182` capture, git-sha build tags in every footer + console `Ver sha <sha>`, boot-release pin reviewed vs `mc-101-boot` @ `6b94139` (payload v0.2); remaining = device gates: boot matrix (≥6 cards, 100 cycles), failure-injection ×10, recovery latch (#3, deferred 2026-12-09), DISPLAY footer readout (needs mc-101-boot handoff cell) | P0 | `xtask`, `mc-1r1/docs/BOOT.md` | 1.1, 4.1 | PLAN §2.1 container/load laws; `repack_qspi_container.py`; deploy loop `TASKS.md:26-28` |
| [G9.5](tasks-gap/task_G9_5.md) | **CORE COMPLETE (syntax 100%; semantics partially probed):** **1,567/1,567** segments (126,145 insns) unpack 100% via 120 inferred templates + `0x001F` fix; `portability.json` 1,567/1,567; `dsp-model` `K_J`/`XTAP`/`0x001F` pass (12 tests); live `DspProbe` (`0x0026`) probed 103/120 classes — 24 clean, 58 with unresolved `?` slots, 17 unprobed (`g9_5_probes.json`); Ghidra PRG blocks added. Tail: unit-semantics probes for the 58+17 classes + `6,298` `dsp_check != 0` variants, then device goldens per class; **goal = all firmware-footprint classes `measured`** (G8.3 open item 5; remote-safe agenda probes now, crashy agenda gated on deferred crash-recovery); **scheduler-grammar increments added to scope (2026-12-09): dspsched cond/setflags units + mask-aware isa.json class entries — self-proving acceptance tests + reveng operating rules in task_G9_5; ITEM 1 DONE (reveng `259f301`): dspsched cond/setflags + `dspresched.py` glue, 19/19 type-32 vendor programs rescheduled and replayed bit-exact, asm suite baseline unchanged**; **ITEM 2 DONE (2026-12-09): mask-aware isa.json class entries (`"pattern": {len: [[mask,value]|null,…]}`) + `tools/gen_isa_promotion.py` promotes **118 of the 120 layout-DB classes (202 lengths, 27 thin) as `inferred`** — table 139→257 classes; residue recorded in `tools/isa_promotion_residue.json` (0x6d4/len8 grammar; 0x1e0 len3+4+6, 0x0d0 len2 mask-overclaim over measured 0x170/0x0a8); preservation proved per instruction (`tools/check_promotion_partition.py`: all statuses stable, only raw→inferred 3,332 insns) + corpus overlay scan 0 (`tools/check_promotion_collisions.py`); reveng suite refreshed to 0 failures (5 stale expectations, decoder unweakened), mc-1r1 `make test` green, census re-run: 1,561/1,561 byte-identical, raw→inferred 3,332, inferred 12,162→15,494, no-syntax 1,403→1,382, all other counts stable)**; **rung-3 wall items added: raw-cell state representation in s1cc (`lower.cpp:1936` scale law) + encoders for lift-blocking classes (Thru `0a02 8e93` E-cell, amp 0x0440/0x0320/0x00d0 mac coefficient-mode) — rungs 3b/3c, task_G9_5/3; ITEM 3 DONE (reveng `e3cfcbb`): `s1cc lower --raw-state` — scale-1/bare-transfer window cells, band-normalised loads, W910/W907/E129, new `TestRawStateCells` (s1cc suite 15 green, asm baseline unchanged)**; **rig-substrate increment DONE offline (2026-12-09): `dspprobe` bank-addressed readback — `shared/src/dspprobe.rs` plan generator (host table-tested; transfer law VERIFIED: field R≥8 = store, slot ref = full 16-bit `bank<<13|addr`); bank-mode postamble `ld` exact cells (param 0xC1F4+, hardware 0xE930/E0E0, A-window, delay taps) → `r0..r7` → `st` bank-0 scratch, ≤8 words/probe, `mem_key` normalization applied; banks 6/7 read-only-for-DSP legality per Vol. II ch.6 §7.1/§3.1, no stores beyond bank-0 scratch; campaign lift exemplars gain bank read specs (agenda 1,105→1,225, selftest green, crash-pause untouched); bench-pending: flash + first bank-read validation (G8.2 §9)**; **2026-12-09 BENCH DONE: fw `git-bb8ac29` flashed, all §9 rows VERIFIED (bank reads stable incl. non-zero c1f4, `ERR dspprobe span`, bank-0 alias band 0x800-repeat VERIFIED on silicon), campaign 1,225/1,225 with 0 crashes (journal + `probe_campaign_report.json` committed: 1 slot B / 18 `?` / 58 `inactive` on the 77 pending slots — headline fit item; newton d6/d7 + lift bank windows all recorded), journal resume law exercised; new probe-context law: first probe after cold boot = one-shot `cold_boot_init` (mutes DPC4, reads zero) → re-`poke` before probing.**; **2026-12-10 PROBES v2 BENCH DONE (design `docs/kernels/probes_v2_design.md` pre-registered + committed pre-bench; harness v2 = dspref-simulated IEEE-word expectations, seeded-cell preamble, bank readback, full r0..r7; clean campaign probe2c 4,969/4,969, 0 crashes — journals/reports committed): rig-poison law VERIFIED twice (`0a02 ff71` mutes DPC4 preload for the boot; power-cycle restores; console reboot does not; `ff71` "no visible effect" REFUTED); B0 gate: fused `max|max` INERT (S1-RE-DIVERGENCE) → bad-forms sweep safe; headline model gap: **r5/r7 = load-result shadow registers** (12/12, ~2/3 of mismatch words); LAT2=0 CONFIRMED; bank-0 0x800 alias CONFIRMED (0x400-wrap N/A); fused-`ldidx` + forbidden-forms-hang laws DIVERGE (16/16 groups run; `mac_c1_any` MATCH 12/12); 53/77 F1 rows keep r3 (layout-DB A-write predictions refuted), F3 seeded-instance signatures raw; `0x1e0/len3` runs (model undecodable); refusal census 4,045/121,002 (6,298 = fit-session reconciliation); fitted `bic` bit-exact 12/12 → first `fitted→measured` promotion candidate. **The fit session (fit/promotion) is the next step; nothing promoted in the bench sessions****; 2026-12-11 PROBES v5 BENCH DONE (trip 5, BENCH) + FIT SESSION 5 DONE (offline, device in storage): 1,645/1,645 runnable + 144 BLOCKED; flagship **v5-3 E-bank writability law FITTED as kernel evidence** (E-window store DROP: word-invisible 24/24 both boots all sets; Thru `0a02 8e93` word-invisible = rung-3c probe side CLOSED); model-pair drop-law growth **TRIPWIRE-REJECTED** (segs 49-58 goldens; reverted; law kernel-conditional); v5-1 falsifier CONFIRMED; v5-2 pos map COMPLETE; v5-5 model scoring enc 68/72 (RAW lane = IEEE&0xFFFFF000, recorded); v5-6 per-N tail CONFIRMED; v5-7 hypothesis (2) CONFIRMED (iomd_6020 6/6); probe2c tail replay baseline 16,312 REPRODUCED, law NULL; 0 promotions (FIT-4 closure stands). Next: probes-v6 named list (probes_v5_design.md §7)** | P0 | `tools/probe_g9_5.py`, `docs/kernels/g9_5_probes.json`, `dsp-model/src/program.rs`, `setup_ghidra_layout.py` | G9.1, G8.3 | `WriteDspProgAllImpl`, `dspdec.h`, `dsptemplates.py`, G8.3 probes |

## 11. Critical path

```
G8.3 (register truth + kernel substrate) ─► G9.1 (kernel catalogue) ─► G9.2 (loader/manager)
                                    │                                        │
                                    ▼                                        ▼
                              G4.1 (multi-program build) ──────► G9.3 (kernel waves A–F, A/B)
G9.5 (ISA completeness: RAW classes, jumps, taps) ─► G9.3 (RAW-class + tap-gated pools)
                                    │                                        │
G1.1 (QSPI assets) ─► G1.2 (catalogs) ─► G1.3 (param meta)                   │
                                    │                                        ▼
G1.5 (data model) ─► G3.4 (.mpj) ─► G5.1/G5.2 (screens) ─► G4.4 (part params) ─► audible, editable instrument
        │                                  │
        └─► G2.1/G2.2/G2.4 (MIDI+SysEx) ─► G8.1 (parity gates) ◄──── kernel A/B fixtures
                                    │
G4.6 (FX) ─► G4.7 (routing) ─► G6.1 (USB audio) ─► G4.5 (looper) ─► G3.5 (scatter)

shipping rails (parallel, early): G8.4 (panel census)   G9.4 (containers + boot matrix)
```

## 12. Cross-cutting acceptance laws for every `G*` task

1. **Observable-output parity first.** Each task ships a golden vector in the `G8.1`
   harness (SysEx reply bytes, `.mpj` bytes, MIDI TX stream, LCD frame text, DSP
   coefficient words). Behavior parity is the contract; internal shape is idiomatic Rust.
2. **Wire formats are the vendor's.** `.mpj`, `.mvc`, `.sdz/.svz/.mcz`, SMF, WAV,
   RQ1/DT1, and the LCD/LED panel wire formats are byte-compatible with stock MC-101,
   MC-707 and MV-1 tooling.
3. **No invented parameter names.** Every label, range, and enum index must come from
   the manual, `ZENCORE-PARAMETERS.md`, or a Ghidra address. Existing divergences
   (`KnobTarget`, `TrackColor`, `MfxType`, `param_id`) are defects to fix, not baselines.
4. **`NUM_TRACKS` parameterization** (TASKS.md Law 5) applies to every new table
   (`4 → 8`, MC-707 readiness), including SysEx slot strides `t*17+k`.
5. **Declare new `shared/src/*.rs` modules in `shared/src/lib.rs`** (`make lint`).
6. **Hardware minefields unchanged**: the `0x4110_00E4` Wave-Bus latch, the
   `0x424C_4050/4054/405C/4060` power rails, `C1_ROUTER_WRITES`/`CODEC_INIT_PAIRS`
   prohibition, and DIN-MIDI-on-Core-0-Ch-6 rule bind all new Phase 2/4/6 code.

---

## 13. Work Triage: High-End Agent vs. Bulk Local Agents

### Track A — High-End Agent (Hard RE, Hardware Probes, Architecture & Cross-Core Coupling)
These tasks involve undocumented hardware registers, Ghidra decompilation of vtable-indirected C++, live device probing (where a wrong register write wedges or powers off the MC-101), or tight real-time cross-core timing:

1. **G8.3 & G8.4 (Hardware RE & Protocol Truth — PARTIAL):** `PANEL_PROTOCOL.md` + `DD010_pnl` panel census done; remaining: BMC DSP `0x4006_0000+` / PL080 DMA register truth, codec/DAC + panel-MCU DIN UART, and `panel.rs` Record-A + P1–P5 probes.
2. **G9.5 Closure (ISA syntax DONE; device semantics partially probed):** **1,567/1,567** segments (126,145 insns) unpack 100%, `dsp-model` `K_J`/`XTAP`/`0x001F` pass all 12 tests, `DspProbe` (`0x0026`) measured `0x001F` on silicon and A/B slot discrimination for 103/120 inferred classes — 24 clean, 58 with unresolved `?` slots, 17 unprobed (`g9_5_probes.json`); Ghidra program-RAM blocks added (`setup_ghidra_layout.py`). **Remaining device work:** full unit-semantics probes (multi-seed monomial fitting) resolving the 58 `?` classes + 17 unprobed + `6,298` `dsp_check != 0` variants, then per-class device goldens — until then the 120 classes are decode-complete but not device-verified, and kernel ports touching them carry that caveat. **Intent (pinned 2026-12-09): every firmware-footprint class reaches `measured` on the isa.json ladder (`exact` only from recovered vendor code — probes cap at `measured`); no `raw`/`inferred`/`fitted` terminal states.** Path = G8.3 open item 5 (reference-model growth batch: probe → fit → check). Mode: remote bench — safe single-instruction agenda probes now, crash-pause on accident; crashy agenda gated on the deferred crash-recovery capability (G9.4 recovery latch + rig power automation + DSP slave-reset characterization). **2026-12-10: the probes v2 campaign delivered the fitting material (BENCH.md §Clean v2 campaign; shadow-register law + law scorecard + full B1–B5 corpus); the fit session is next.**
3. **G9.1 Re-index & G9.2 Multi-Program Loader (DONE):** `reindex_kernels.py` re-indexed 91 MFX types across 1,567 segments (`docs/KERNELS.md`, `registry.json`); `shared/src/dsp_prog.rs`, `core1/src/dsp_manifest.rs`, and manifest-driven `tools/build_dsp.py` implemented and verified.
4. **G9.3 Core Rust Kernels & G4.7 Routing Graph (CORE DONE):** Core `dsp/*.rs` kernels (`poly4_saw`, `dsp0_osc`, `dsp2_filt`, `dsp4_mix`, `fx_thru`, `master_bus`) compile via `s1cc` -> `core1/src/dsp_gen.rs`; `shared/src/audio_routing.rs` (v1.71 insert rules, `PC IN`, `USBMix`, `D.USB Mixout`, `MetPos`, `PhonesMode`) and `core1/src/routing.rs` implemented. Remaining: full MFX tail (`Wave B..F`) + on-device audio parity.
5. **G6.1 Live USB Audio Isochronous Pump:** `EP13`/`EP14` real-time ISO streaming + `0x4008_xxxx` bridge + `USBMix`/`D.USB Mixout` live audio verification on Linux ALSA.
6. **G9.4 & G8.2 Shipping & On-Device Acceptance (host DONE 2026-12-09):** the
   `MC1R1.C0A`/`.C1A` SD-boot contract is pinned in `docs/BOOT.md` (validated by
   `make validate-dist` + negative fixtures + vendor-structural TOC gate; git-sha
   build tags stamped and echoed by the console). Remaining: the on-device hardware
   acceptance checklist (boot matrix, failure injection, recovery latch — device gates).

### Track B — Bulk Local Agents (Parallelizable, Spec-Driven Pure Rust + Host-Tested Work)
Once the Track A specs/metadata are pinned, these tasks are pure `#![no_std]` Rust in `mc1r1-shared` (or well-bounded `core0` wiring) with clear vendor specs and 100% host unit-testability (`cargo test -p mc1r1-shared --target x86_64-unknown-linux-gnu`):

1. **Phase 1 Asset & Metadata Tables (`G1.1`–`G1.5`):** LZSS decompressor (`init.lzs`), preset tone/kit/wave catalog (`preset_cat.rs`), full parameter metadata tables (`param_meta.rs`: ranges, labels, curves, 7-bit packing, MFX 00–93), IPC schema extensions (`G1.4`), and project/track/clip/scene model fields (`G1.5`).
2. **Phase 2 MIDI/SysEx Codec & Routing (`G2.1`, `G2.2`, `G2.4`, `G6.2`):** RQ1→DT1 responder & DT1 writer (`sysex_service.rs`, quirks 1–6), configurable MIDI RX/TX routing, Sync Out, Tx Note/CC/PC, Soft/USB Thru.
3. **Phase 3 Sequencer & Performance Engines (`G3.2`, `G3.3`, `G3.4`, `G3.6`–`G3.13`):** 10-level Undo/Redo (`undo_log.rs`), Quantize grid (`quantize.rs`), full vendor `PRJA` `.mpj` codec (`project_fmt.rs` using `mpj.js` / `mpj-write.js`), `.mvc` clip codec (`clip_fmt.rs`), Chord Mode & Chord Designer (`chords.rs`), Arpeggiator (`arpeggio.rs`), Motion Designer (`motion_design.rs`), Step Utilities (`step_util.rs`), Pad/Scale maps (`pad_map.rs`), Random Tone (`random_tone.rs`), and Scene CRUD/Chain wiring (`G3.6`).
4. **Phase 5 UI Screens & Editing (`G5.1`–`G5.7`):** Fixing `KnobTarget`/`TrackColor` enums (`G5.1`), `MenuFrame.editing` + `[VALUE]` parameter editing + browser pagination (`G5.2`), wiring `UiAction`s in `app.rs` (`G5.3`), and building the menu/screen tables (`G5.4` Project/Track/Clip/Utility, `G5.5` Tone/Kit/Looper/TotalFX, `G5.6` Scene/Scatter/Note/Motion/Copy, `G5.7` shortcuts/icons).
5. **Phase 7 Vendor Interop (`G7.1`–`G7.4`):** LFN FAT32 writes & `ROLAND/GROOVEBOX` tree (`G7.1`), `.sdz`/`.svz`/`.mcz` container parsers (`G7.2`), clip import/export flows (`G7.3`), and maintenance flows (`G7.4`).
6. **Phase 8 Golden Parity Harness (`G8.1`):** Automated host regression suite (`shared/tests/parity/`, `xtask/src/parity.rs`) comparing SysEx, `.mpj`, MIDI TX, and `dsp-model` kernel CSVs (`gen_prog_kernel.py` + `gen_prog_golden.py` for the **305** already-measured segments).
