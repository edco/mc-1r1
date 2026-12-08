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
Design Laws 1–6, Hardware Minefields). `make -C mc-1r1 test` is at 103 passing tests;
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
| [G4.7](tasks-gap/task_G4_7.md) | Routing graph: no per-track chain, send/return buses, PC IN, USBMix taps, D.USB Mixout, phones CUE, rec taps | P0 | `dsp/dsp4_mix.rs`, `shared/src/mmio/audio_router.rs`, `core1/src/` | G4.1, G1.5 | manual §Complete System Audio & USB Routing Block Diagram |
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
| [G8.2](tasks-gap/task_G8_2.md) | No per-feature on-device acceptance checklist (the bench probe agenda for all 46 tasks) | P0 | `tasks-gap/task_G8_2.md` (living checklist) | all | PLAN §5.9 probe agenda format |
| [G8.3](tasks-gap/task_G8_3.md) | Open RE items blocking P0 work: BMC DSP `0x4006_0000+`/PL080 register spec (PLAN §5.7), codec/DAC init + panel-MCU DIN UART (PLAN §5.6), kernel-substrate facts (program table/sizing/swap) | P0 | `mc-101-re/docs/mmio_register_map.md`, `mc-1r1/docs/AUDIO_AND_DSP.md` | — | PLAN.md §5.6/§5.7 |
| [G8.4](tasks-gap/task_G8_4.md) | Panel wire protocol never audited for completeness: RX switch (`0x0101_2F5C`) + TX writer families untabulated, panel-SysEx RX undecoded | P0 | new `mc-1r1/docs/PANEL_PROTOCOL.md`, `core0/src/{panel,display}.rs` | — | `App1_Main` `0x0101_2F5C`/`0x0102_41B4`, `0x6004_7EDE`, `0x600A_0918`; `DISPLAY.md` wire families |

## 10a. Phase 9 — NEW: Kernel Program & Distribution Contract

| Task | Gap | Severity | Target files | Depends on | Primary oracle / spec |
| :--- | :--- | :-: | :--- | :--- | :--- |
| [G9.1](tasks-gap/task_G9_1.md) | No inventory of the vendor DSP kernels: `sdram1.bin` (3.71 MB engine, all 94 MFX + voice arch) never censused; no MFX→kernel map, no program table | P0 | new `tools/kernel_catalog.py`, new `docs/KERNELS.md` + `docs/kernels/*.json`, generated `tasks-gap/kernels/` | 1.3, 4.1 | `sdram1.bin`/`idm1.bin` Ghidra; `update_pack_file_formats.md:247`; `muse_pcmx_sound_table_formats.md` |
| [G9.2](tasks-gap/task_G9_2.md) | Loader is single-program and blind: no manifest, no verify, no hot-swap law, no control-block owner model, `build_dsp.py` hardcodes one source | P0 | `core1/src/dsp_runtime.rs`, `shared/src/mmio/dram_io.rs`, new `shared/src/dsp_prog.rs`, `tools/build_dsp.py` | G8.3, G9.1 | `dram_io.rs` PROG/PAGE law; `StackWriteDramIOProg 0x0112C7B4`; `VerifyProg` `0x0C03_EE03` |
| [G9.3](tasks-gap/task_G9_3.md) | Kernel reimplementation program (rollup): every vendor kernel → Rust, per-family specs, waves A–F, A/B gates (core families P0; MFX tail P1) | P0 | `dsp/*.rs`, `tasks-gap/kernels/*.md`, `docs/KERNELS.md` | G9.1, G9.2, G8.1, G9.5 | `sdram1.bin` decompilation; ZEN doc param groups; G8.1 kernel vectors |
| [G9.4](tasks-gap/task_G9_4.md) | Distribution contract unpinned: `MC1R1.C0A`/`.C1A` load laws untested, mc-101-boot SD-load path + fallback/recovery law undocumented, no boot matrix | P0 | `tools/package_c0a_firmware.py`, `xtask`, new `mc-1r1/docs/BOOT.md` | 1.1, 4.1 | PLAN §2.1 container/load laws; `repack_qspi_container.py`; deploy loop `TASKS.md:26-28` |
| [G9.5](tasks-gap/task_G9_5.md) | ISA completeness: 199/301 vendor programs blocked (139 insn-0 undecodable + 45 deeper class hits e.g. class `0x45c`; 7 taps; 6 jumps), rig lacks jumps/PC + taps + program-window data; Ghidra program-RAM windows; commit G9.x baseline + vendor generator inputs | P0 | `re/dsp_templates.txt`+`dspcomp`, `setup_ghidra_layout.py`, `mc-1r1/dsp-model`, `mc-1r1/tools/gen_prog_*.py` | G9.1, G8.3 | vendor program images; `dsptemplates.py` template format; `test_core.one_instruction`; G8.3 probes |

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
