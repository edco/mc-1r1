# MC-1R1 Implementation Roadmap & Task Index

This index organizes all remaining `mc-1r1` implementation into **20 dependency-ordered, agent-ready task specs** under [`tasks/`](tasks/). Each task file contains verified **Vendor Oracle** ground truth from Ghidra (`App1_Main_decrypted.bin`), non-obvious vendor pitfalls, concrete `#![no_std]` Rust API boundaries, and unit/hardware verification gates.

**Hardware-verified foundation already working on MC-101:**
Core 0 + Core 1 boot, dual-window IPC (`StockQ`), 16×2 LCD (SPI Ch 7), Panel Sub-CPU RX + 100-ch LED TX (Ch 4), SD FAT32 + USB-MSC, Read-Only QSPI0 `RPG69_C0C`, 5-pin DIN MIDI (SCI Ch 6 @ 31,250 baud), USB-HS Composite CDC+MIDI, `rustc` → `s1cc` → BMC DSP microcode pipeline, Hardware PCM Wave ROM playback (`0x4118_4000`/`0x411C_C000`/`0x411C_0000`), and ERAM burst write/read (`0x4110_00E0`/`0x4110_00F8`/`0x4110_00E8`).

**Gap roadmap (all 20 tasks below are Done):** the delta between these skeletons and observable MC-101 v1.82 behavior is indexed in [`TASKS-GAP.md`](TASKS-GAP.md) — 46 `G*` task specs under [`tasks-gap/`](tasks-gap/), with the same rules, laws, minefields, and vendor-oracle discipline.

---

## 0. Mandatory Rules, Design Laws & Hardware Minefields

### Build, Test, Lint, Deploy
```bash
# 1. Host unit tests (fast — run after every edit to mc1r1-shared / xtask)
make -C mc-1r1 test

# 2. Cross-compile Core 0 + Core 1 ARM ELFs & package C0A/C1A images
make -C mc-1r1 package

# 3. Repository citation & module-declaration lint gates (must pass before commit)
make -C mc-1r1 lint

# 4. Fast live deploy over USB CDC-ACM (0.8s total) + reboot into mc-101-boot
python3 mc-101-re/tools/serial_send.py /dev/ttyACM0 mc-1r1/target/dist/RPG69_C0A_up.bin /firmware/mc1r1/MC1R1.C0A
python3 mc-101-re/tools/serial_send.py /dev/ttyACM0 mc-1r1/target/dist/MC1R1.C1A /firmware/mc1r1/MC1R1.C1A
python3 mc-101-re/tools/acm_cli.py reboot 0.5
```

### Design Laws
1. **Bit-identical observable output, clean idiomatic Rust:** Match stock MC-101 v1.82 observable behavior (audio, MIDI, SysEx, LCD/LEDs, `.mpj`/WAV/SMF, USB) by consulting each task's **Vendor Oracle** functions in Ghidra (`App1_Main_decrypted.bin`), then implement in clean, idiomatic Rust without cloning vendor boilerplate or inventing unrequested abstractions.
2. **Manual + vendor fidelity:** Only implement features described in `manuals/` or observed in the vendor firmware (plus debug tools and explicitly requested features). Where the manual is ambiguous, Ghidra (`App1_Main_decrypted.bin`) and `mc-101-re/docs/` are the tie-breaker.
3. **Pure logic in `mc1r1-shared` (`#![no_std]`, zero `unsafe`, zero MMIO):** Every parser, codec, state machine, and algorithm MUST live in `mc1r1-shared` with `x86_64` unit tests; thin hardware/async glue lives in `core0/src/` or `core1/src/`.
4. **Declare every new `shared/src/*.rs` module in `shared/src/lib.rs`** (`make lint` enforces zero orphan files).
5. **Parameterize on `NUM_TRACKS` (`4` → `8` MC-707 readiness):** Never hardcode `0..=3` or `4`; use `shared::synth_state::NUM_TRACKS`.
6. **Read your task spec + primary references before editing:**
   - `manuals/roland_mc_101_reference_manual_firmware_specification.md`
   - `mc707-toolbox/docs/{MC707-SYSEX.md, ZENCORE-PARAMETERS.md}` & `mc707-toolbox/src/{zen/, core/mpj.js}`
   - `mc-101-re/docs/{cross_core_protocol.md, mmio_register_map.md, muse_pcmx_sound_table_formats.md, update_pack_file_formats.md}`
   - `mc-1r1/docs/{IPC_SCHEMA.md, AUDIO_AND_DSP.md, PERIPHERALS.md, CORE0_APP_ARCH.md}`

### Hardware Minefields (NEVER Violate)
- **`0x424C_4050` (`0x4002_6200` bit 20):** Active-low **Analog/DAC power rail** (`0` = ON), owned strictly by Core 1. **NEVER write from `core0/src/sd.rs`!**
- **`0x424C_4054` (`0x4002_6200` bit 21):** Active-low **SD 3.3V power rail**, owned strictly by `core0/src/sd.rs`.
- **`0x424C_405C` & `0x424C_4060` (bits 23/24):** BATT/LED4V & **power-cut latch** (writing `1` to both cuts board power), owned strictly by `core0/src/power.rs`.
- **Wave-Bus `0x4110_00E4` Latch:** Out-of-range `0x4118_4004` addresses (e.g., ARM SDRAM `0x6180_0000`) or invalid `ctrl`/`loop == end` combinations latch `0x4110_00E4 = 0xC000_0000` until a **full power cycle**. Validate Wave ROM (`0x1000_0000..0x17FF_FFFF`) and ERAM (`0x0000_0000..0x03FF_FFFF`) bounds and `>= 0x10`-byte start/end separation before arming Hardware PCM.
- **NEVER write `0x4002_6468`/`0x4002_646C` (instant power-off), `0x4002_6688`/`0x4002_66BC` (streaming DMA FIFOs, not router slots), or unmapped `0x4002_6A3C`.**
- **NEVER call `C1_ROUTER_WRITES` or `CODEC_INIT_PAIRS`** in `audio_router.rs` — dead eval-board code that clobbers MC-101 DAC reset (`0x4002_6660`) and analog mute #1 (`0x4002_6664`).
- **DIN MIDI is Core 0 SCI Ch 6 (`0x4002_2800`, 31,250 baud `0x0B3F`)**, NOT Core 1 Ch 10 (`0x4005_6000`).
- **NEVER erase or write QSPI0 `< 0x0100_0000`** (`App0` & `mc-101-boot` live there).
- **USB endpoint loops** MUST gate on `while !usb::bus_configured()` (`#820`) and bound IN writes with a timeout so an unread host port never stalls OUT reads.

---

## Execution Order & Task Specs

### Phase 1 — Core Data Models, Static Asset Formats & Cross-Core Contract (`mc1r1-shared`)
| Task | Status | Spec | Target Files | Depends On | Primary Vendor Oracle |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **1.1** | Done | [`tasks/task_1_1.md`](tasks/task_1_1.md) | `shared/src/qspi_toc.rs` | — | `FileOpenFind` (`0x0112_3BD0`), `FileQspiNameCmpI` (`0x0112_3B70`), `SvcInitLateA` (`0x0112_415C`) |
| **1.2** | Done | [`tasks/task_1_2.md`](tasks/task_1_2.md) | `shared/src/wave_table.rs` | 1.1 | `CurveParamApply` (`0x0110_D96A`), `CurveParamCalc` (`0x0110_D9B8`), `InstPcmxSlotRead` (`0x0110_DCC6`) |
| **1.3** | Done | [`tasks/task_1_3.md`](tasks/task_1_3.md) | `shared/src/zencore_fmt.rs`, `synth_state.rs` | 1.2 | `ParamTbl*ValGetSvc` (`0x6008_0000+`), `TonePcmExSlotRead`, `RecDesc*` (`0x0101_8A28+`) |
| **1.4** | Done | [`tasks/task_1_4.md`](tasks/task_1_4.md) | `shared/src/ipc_msg.rs`, `docs/IPC_SCHEMA.md` | 1.3 | `AssignMsgConsume` (`0x0110_FDFA`), `WinSendNote` (`0x0101_F158`), `DspMboxPost` (`0x0112_13A2`) |

### Phase 2 — MIDI, SysEx & Complete Front-Panel Hardware I/O
| Task | Status | Spec | Target Files | Depends On | Primary Vendor Oracle |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **2.1** | Done | [`tasks/task_2_1.md`](tasks/task_2_1.md) | `shared/src/midi_parse.rs` (`sysex.rs`) | 1.3, 1.4 | `DispatchMidiStatusRingEmit` (`0x6009_9594`), `MsgSlotEventKindDispatch` (`0x0101_4F8C`) |
| **2.2** | Done | [`tasks/task_2_2.md`](tasks/task_2_2.md) | `core0/src/{midi_din.rs, console.rs, main.rs}` | 2.1 | `IrqChan6CbRegSvc` (`0x6002_666C`), `MsgRingEmitSvc` (`0x6001_D938`), `MsgRingDrainDispatchSvc` (`0x6001_DE38`) |
| **2.3** | Done | [`tasks/task_2_3.md`](tasks/task_2_3.md) | `core0/src/{panel.rs, display.rs, main.rs, console.rs}` | — | `MidiMsgWordEventParse` (`0x0101_2F5C`), `KitSlotNotifyDispatchSvc` (`0x601D_0554`), `SendVoiceParamWord` (`0x6009_60A0`), `ArmPlayWorker` (`0x6009_6C84`) |

### Phase 3 — Sequencer, Performance Logic & Native Storage Codecs (`mc1r1-shared`)
| Task | Status | Spec | Target Files | Depends On | Primary Vendor Oracle |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **3.1** | Done | [`tasks/task_3_1.md`](tasks/task_3_1.md) | `shared/src/sequencer.rs` | 1.3, 1.4 | `SeqTrackActiveSync` (`0x600A_10DC`), `PatNoteSlotInit15Svc` (`0x6005_1098`), `MetronomeKeyToggleSvc` (`0x6003_9350`) |
| **3.2** | Done | [`tasks/task_3_2.md`](tasks/task_3_2.md) | `shared/src/{sequencer.rs, scatter.rs}` | 3.1 | `SceneCtlViewSetSvc` (`0x6006_9AEC`), `DrawCreateMotionPage` (`0x6007_9E6A`), `InitScatterPage` (`0x6009_EB3C`) |
| **3.3** | Done | [`tasks/task_3_3.md`](tasks/task_3_3.md) | `shared/src/{project_fmt.rs, smf.rs}` | 1.3, 3.1, 3.2 | `PatProjInitSvc` (`0x6005_13C6`), `SongHdrParseSvc` (`0x6004_5450`), `FileFmtPostSvc` (`0x6004_7780`) |

### Phase 4 — ZEN-Core Core 1 Sound Engine & BMC DSP Architecture
| Task | Status | Spec | Target Files | Depends On | Primary Vendor Oracle |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **4.1** | Done | [`tasks/task_4_1.md`](tasks/task_4_1.md) | `core1/src/{main.rs, dsp_runtime.rs}`, `shared/src/mmio/dram_io.rs`, `dsp/` | 1.4 | `Core1BootInit` (`0x0110_19B4`), `Core1DevRegSetup` (`0x6103_238C`), `StackWriteDramIOProg` (`0x0112_C7B4`), `WriteDspCoefFloatWithEnv` (`0x0112_D2CC`) |
| **4.2** | Done | [`tasks/task_4_2.md`](tasks/task_4_2.md) | `core1/src/pcm_gen.rs`, `dsp/dsp0_osc.rs`, `shared/src/{mmio/dsp_lanes.rs, osc_math.rs}` | 1.2, 4.1 | `PatchDspProgLaneWrite` (`0x0110_A106`), `PatchDspLaneBoot` (`0x0110_A610`), `VoiceLaneCtlValidSet` (`0x0111_19DC`), `DspVoicePairKick` (`0x0111_9282`) |
| **4.3** | Done | [`tasks/task_4_3.md`](tasks/task_4_3.md) | `shared/src/mod_engine.rs`, `core1/src/partial_ctl.rs`, `dsp/dsp2_filt.rs` | 1.3, 4.2 | `PatchRecParamCurveA/B` (`0x0110_4F06`/`5D1E`), `VoicePresetApply` (`0x0111_0850`), `DspParamFWrite` (`0x0112_2D12`) |
| **4.4** | Done | [`tasks/task_4_4.md`](tasks/task_4_4.md) | `shared/src/{synth_state.rs, drum_kit.rs}`, `core1/src/voice_mgr.rs`, `dsp/dsp4_mix.rs` | 1.3, 4.2, 4.3 | `PolyVoiceSteal` (`0x0110_FFDE`), `KitSlotLoadGate` (`0x0111_0972`), `CFspRCompCOMP2CH1BAND` (`0x612B_F2B3`) |
| **4.5** | Done | [`tasks/task_4_5.md`](tasks/task_4_5.md) | `shared/src/eram_alloc.rs`, `core1/src/{eram.rs, looper.rs}`, `core0/src/fs.rs` | 3.3, 4.2 | `KernelDmaAddrWrite` (`0x6033_E8D4`), `KernelMemReadHalfword` (`0x0101_1D5E`), `KernelSmplCtlInit` (`0x6033_59C8`) |
| **4.6** | Done | [`tasks/task_4_6.md`](tasks/task_4_6.md) | `dsp/`, `core1/src/` (FX, IDM/EDM, RAMCLR, Metronome) | 4.1, 4.4 | `WriteIdmEdmMemoryRaw` (`0x0112_D79A`), `CFspCho/Mfx/RevRAMCLR` (`0x6104_40E6`/`6105_CCEA`/`6106_FD4A`), `CFspSCompCOMP2CH3BAND` (`0x612B_F2CB`) |

### Phase 5 — Complete MC-101 Front-Panel UI & Core 0 App Integration
| Task | Status | Spec | Target Files | Depends On | Primary Vendor Oracle |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **5.1** | Done | [`tasks/task_5_1.md`](tasks/task_5_1.md) | `shared/src/{ui_model.rs, synth_state.rs}` | 2.3, 3.1, 3.2 | `MsgCmdDispatchSvc` (`0x6001_DA18` cases `5/6/7/9/0x21`), `ArmPlayWorker` (`0x6009_6C84`), `SceneCtlViewSetSvc` (`0x6006_9AEC`) |
| **5.2** | Done | [`tasks/task_5_2.md`](tasks/task_5_2.md) | `shared/src/ui_model.rs` (or `shared/src/ui/`) | 1.3, 3.3, 5.1 | `DrawCreateMotionPage` (`0x6007_9E6A`), `MetronomeKeyToggleSvc` (`0x6003_9350`), `FactoryRstConfirmThunk` (`0x6006_94F8+`) |
| **5.3** | Done | [`tasks/task_5_3.md`](tasks/task_5_3.md) | `core0/src/{app.rs, main.rs, fs.rs, display.rs}` | 2.2, 2.3, 3.3, 5.1, 5.2 | `ProjOpenBootSvc`/`ReloadSvc` (`0x600A_11B0`/`1264`), `PatProjInitSvc` (`0x6005_13C6`) |

### Phase 6 — USB Audio Streaming (`VENDOR` Multi-Track & `GENERIC` Class-Compliant)
| Task | Status | Spec | Target Files | Depends On | Primary Vendor Oracle |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **6.1** | Done | [`tasks/task_6_1.md`](tasks/task_6_1.md) | `core0/src/{usb.rs, usb_audio.rs, main.rs}`, `core1/src/` | 4.1, 4.6, 5.3 | `SetConfHandler` (`0x600A_AD74`), `SetMidiIntfAssign` (`0x600A_B480`), `SrtrimCfgApplySvc` (`0x6002_3190`), HS desc `0x602C_A674` |
