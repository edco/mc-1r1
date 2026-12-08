# Core 0 ↔ Core 1 IPC Schema (`mc1r1-shared::ipc_msg`)

**Scope:** Self-owned Rust inter-core command and telemetry protocol between Core 0 (UI/MIDI/Sequencer/USB/SD) and Core 1 (Audio/Voice Engine/BMC DSP).
**Compatibility contract:** Boot-level core swap + external compatibility (`PLAN.md` §1). Core 0 and Core 1 share the hardware-verified dual SPSC queue windows in `0x4004_8000` (`shared::ipc::StockQ`), while owning the 12-word message schema cleanly in Rust.

---

## 1. Transport Layer (Hardware-Verified)

| Channel | Base Address | Direction | Owner (Producer → Consumer) | Size |
|---|---|---|---|---|
| **Window A** (`StockQ::window_a()`) | `0x4004_8000` | Core 1 → Core 0 | Core 1 → Core 0 (Telemetry & Acks) | 2 slots × 12 `u32` (48 B) |
| **Window B** (`StockQ::window_b()`) | `0x4004_8128` | Core 0 → Core 1 | Core 0 → Core 1 (Commands) | 2 slots × 12 `u32` (48 B) |
| **CH2 Handshake** (`0x4005_90C0`/`D0`) | `0x4005_90C0` | Bidirectional | Boot-time `HSK_MARKER = 0x1A4` | 2 words |
| **HelloMailbox** | `0x0114_0800` | Core 1 → Core 0 | Bring-up greeting only | 64 B |
| **CH9 Stir Wake** (`NVIC_STIR`) | `0xE000_EF00` | Software IRQ | Slot 1 = MIDI RX, Slot 9 = DSP cmd drain | 1 word |

### Ordering & Ownership Invariants
1. **Strict SPSC per window:** Core 0 ONLY writes Window B and reads Window A. Core 1 ONLY writes Window A and reads Window B. Never post from both cores to the same window.
2. **Release/Acquire framing:** `StockQ::post_batch()` writes all 12 words, executes `dmb sy`, then sets the slot armed flag last. `StockQ::recv()` reads the armed flag, executes `dmb sy`, copies 12 words, then clears the armed flag.
3. **Zeroing at boot:** Core 0 zeroes both Window A and Window B before releasing Core 1 from reset (or before starting the IPC consumer task when `mc-101-boot` preloaded Core 1).
4. **Wake path:** Currently polled on 1 ms tick; Phase 5 upgrades wake to CH9 NVIC STIR (`0xE000_EF00`) so Core 1 wakes immediately on Window B commands without 1 ms polling jitter.

---

## 2. Wire Format (12 × `u32` = 48 Bytes per Record)

Every record is `[u32; 12]`:
- **`w[0]`** = `[magic_hi: u16][opcode: u16]`
  - Core 0 → Core 1 (Window B): `magic_hi = 0xC001`
  - Core 1 → Core 0 (Window A): `magic_hi = 0xC100`
- **`w[1]`** = `seq: u32` (monotonic sequence number per direction, for gap/drop detection and `CmdAck` matching)
- **`w[2..12]`** = opcode-specific payload (unused words MUST be `0`).

### 2.1 Core 0 → Core 1 Commands (Window B, `0xC001_xxxx`)

| Opcode | Variant | `w[2]` | `w[3]` | `w[4]` | `w[5]` | Notes |
|---|---|---|---|---|---|---|
| `0x0001` | `Ping` | `cookie` | 0 | 0 | 0 | Core 1 replies with `CmdAck { seq, status: 0, detail: cookie }` |
| `0x0010` | `NoteOn` | `track: u8 \| note: u8<<8 \| vel: u8<<16` | `detune_cents: i32` | 0 | 0 | Trigger voice on track `0..3` |
| `0x0011` | `NoteOff` | `track: u8 \| note: u8<<8 \| vel: u8<<16` | 0 | 0 | 0 | Release voice(s) matching `(track, note)` |
| `0x0012` | `AllNotesOff` | `track_mask: u32` | 0 | 0 | 0 | Bitmask of tracks (`0x0F` = all 4 tracks) |
| `0x0013` | `ControlChange` | `track: u8 \| cc: u8<<8 \| val: u8<<16` | 0 | 0 | 0 | MIDI CC 0..127 |
| `0x0014` | `PitchBend` | `track: u8` | `bend: i32` (`-8192..8191`) | 0 | 0 | Per-track pitch bend |
| `0x0015` | `Aftertouch` | `track \| note<<8 \| press<<16 \| poly<<24` | 0 | 0 | 0 | Poly (`poly=1`) or Channel (`poly=0, note=0`) |
| `0x0020` | `SetParam` | `track: u8 \| param_id: u16<<8` | `value_bits: u32` (`f32::to_bits`) | 0 | 0 | Legacy/bring-up typed synth parameter |
| `0x0021` | `SetTrackMix` | `track: u8` | `gain_bits: u32` (`f32`) | `pan_bits: u32` (`f32`, `-1..1`) | `mute_solo: u32` | Mixer level, pan, mute/solo flags |
| `0x0022` | `SetTrackKind` | `track: u8 \| kind: u8<<8` | 0 | 0 | 0 | `0=Tone, 1=Drum, 2=Looper, 3=DrumComp, 0xFF=None` |
| `0x0023` | `SetZenParam` | `target \| track<<8 \| sub<<16` | `param_id: u16` | `value: i32` | 0 | `ParamTarget` (`0..=14`: Tone/Kit/EQ/TotalFX) |
| `0x0024` | `LoadTone` | `track: u8` | `sdram_addr` | `byte_len` | `crc32` | Stage `0x598`/`0x660` `ZenTone` via SDRAM |
| `0x0025` | `LoadKit` | `track: u8` | `sdram_addr` | `byte_len` | `crc32` | Stage `0xD00` `ZenKit` (+ optional `88×0xD8` Inst) |
| `0x0030` | `SetTestTone` | `enable: u32` (`0`/`1`) | `freq_hz_bits: u32` (`f32`) | `gain_bits: u32` (`f32`) | 0 | Stage 5a M4F audio PoC generator |
| `0x0031` | `TriggerPcm` | `slot: u8 \| mxm0_slot: u16<<8` | `ctrl` | `base_addr` | `start_24_8` | `w[6..9]`: `loop_24_8, end_24_8, pitch_4_28, gain` |
| `0x0032` | `LooperCtl` | `track: u8 \| op: u8<<8` | `eram_addr` | `sample_frames` | `pitch_4_28` | `w[6]=flags`; `LooperOp` (`0..=4`) |
| `0x0040` | `LoadDspProg` | `slot: u32` | `sdram_addr: u32` | `byte_len: u32` | `crc32: u32` | Stage 5b: load clean-room DSP program from shared SDRAM |
| `0x0050` | `SetTransport` | `playing: u32` | `bpm_x100: u32` | `tick_24ppqn: u32` | 0 | Sync LFOs/delays to sequencer tempo |
| `0x0051` | `MetronomeTrig` | `accent \| level<<8 \| routing<<16` | 0 | 0 | 0 | `routing`: `0=MixOut, 1=PreTfx, 2=PostTfx` |
| `0x0052` | `ScatterCtl` | `active \| pad<<8 \| step<<16` | `track_mask: u32` | `fx_flags: u32` | 0 | Scatter slice / FX control |

### 2.2 Core 1 → Core 0 Telemetry (Window A, `0xC100_xxxx`)

| Opcode | Variant | `w[2]` | `w[3]` | `w[4]` | `w[5]` | Notes |
|---|---|---|---|---|---|---|
| `0x0001` | `Heartbeat` | `uptime_ms` | `audio_irqs` | `active_voices` | `cpu_load_permille` | Posted periodically (~10–50 ms) |
| `0x0002` | `CmdAck` | `ack_seq` | `status` (`0`=OK, `1`=BadAddr, `2`=CrcErr, `3`=FmtErr) | `detail` | 0 | Confirms `Ping`, `LoadTone`, `LoadKit`, `LoadDspProg`, etc. |
| `0x00FF` | `Fault` | `code` | `pc` | `cfsr` | `detail` | Non-fatal DSP/DMA overrun or fault report |

*(Opcode `0x0010 Meters` was removed: Core 0 does not consume audio meter telemetry.)*

### 2.3 Shared-SDRAM Staging Window (`0x60F1_0000 .. 0x6100_0000`)

- `0x60F0_0000..0x60F0_0FFF` (4 KiB): reserved for `IPC_CORE1_MBOX_*` headers/anchor.
- `IPC_STAGING_BASE = 0x60F1_0000`, `IPC_STAGING_SIZE = 0x000F_0000` (960 KiB): bulk payload staging for `LoadTone`, `LoadKit`, `LoadDspProg`, and sample chunks.
- **Ordering contract:** (1) Core 0 writes 4-byte-aligned payload inside `[0x60F1_0000, 0x6100_0000)`, (2) computes `crc32_ieee`, (3) executes `dmb sy`, (4) posts the `C0Cmd`, and (5) waits for `C1Event::CmdAck` before reusing that staging region.

---

## 3. Rust Implementation & Acceptance Tests

- **Source:** `mc-1r1/shared/src/ipc_msg.rs` (no-std, host-compilable).
- **Encoding law:** `C0Cmd::encode(seq) -> [u32; 12]` / `C0Cmd::decode(&[u32; 12]) -> Option<(u32, C0Cmd)>`, and identically for `C1Event`.
- **Host unit tests:** Round-trip every variant of `C0Cmd` and `C1Event`, reject wrong magic/unknown opcodes, and verify full `StockQ` post/recv round-trip on stack-backed windows.
- **Hardware smoke test (Phase 2/5a):** Core 0 console sends `Ping` → Core 1 returns `CmdAck` with matching `cookie`; Core 0 sends `SetTestTone(1, 440.0, 0.25)` → Core 1 outputs 440 Hz tone.

---

## 4. Vendor IPC command-surface census (2026-12-08, G1.4 ground truth)

Census of the **stock** Core 0 ⇄ kernel protocol in `App1_Main_decrypted.bin`
(C0A, VMA `0x6000_0000`) + the C1 kernel band in `sdram1`
(`0x6100_0000`). This is the command surface mc-1r1's schema must cover:
every vendor service arm = one product function. Status tags: **VERIFIED** =
decompiled with cited address; **HYPOTHESIS** = inference pending probe.

### 4.1 Transport channels (VERIFIED — four, above the shared windows)

| # | channel | post side | wake | consumer side |
| :-: | :-- | :-- | :-- | :-- |
| 1 | **stamp/event ring** (4-byte stamps) | `DspMsgIrqKick3 0x0110_AE6A`: mask NVIC slot 3 (`IrqSlotNvicDisable16(3)` + `IRQ->ICER`), `EventStampRingPush(stamp)`, `IrqSlotStirPulse(5)` | stir slot 5 | `IpcDrainSweep 0x0111_CBBA` → `IpcRingPop 0x0111_CA26` → `IpcWordHandlerDispatch 0x0111_CFB8` = tail-jump `[[ptr @0x0111_D1EC → 0x2101_4010], word[0]<<2]` — handler table lives in **shared SDRAM cell `0x2101_4010`** (runtime-installed; contents = probe) |
| 2 | **lane msg stream** | `LaneMsgWordPush` + `IrqSlotStirPulse(2)` | stir slot 2 | lane consumer (probe) |
| 3 | **bulk TX** | `IpcTxBytes 0x0112_4C76`: chunks ≤ `0xFFFE` via `IpcTxPostClamp`; done flag `0x2008_390C`, init flag `0x2008_390D`; first call installs ack cb `0x0112_4C51` via `IpcCbSlotInstall 0x0110_2864`, IRQ 91 prio `0x12` | IRQ 91 | ack flag + callback |
| 4 | **flags/handshake** | 8-lane flag block `0x4005_9000 + n·0x40` (`IpcFlagLaneGet8 0x0110_2554`; lane 2 word0 = notify gate `0x4005_9080`, `IpcGateNotifyBit3Set 0x0110_28C6`) | lane0 bit0 | ack: `IpcFlagAckCbFire 0x0110_2568` (clear bit0, guarded `blx [0x2008_5FBC]`, counter `0x2008_5FFC++`, DSB); cb slots `0x2008_5FBC..FC8` + counters `0x2008_5FFC..6018` (bound-8 accessors `0x0110_283E/284C`) |

Boot handshake (VERIFIED): `IpcHandshakeC0Post 0x0110_2994` — clear lane0
bit0 (loop), DMB, write `D4 = 0`, `C4 = 0x1A4`, set lane0 bit0; kernel side
`IpcHandshakeD0Spin 0x0110_2974` spins `D0 ≥ 0x1A4` (the mc-1r1
`HSK_MARKER` law). Kernel prep `InitIpcKernelPrep 0x0100_6044`: IPC window
base cell (+0x2DC), SDRAM base `0x6100_0000`, IRQ `0xB7` prio `0xE0`.

### 4.2 Stamp record (VERIFIED, `MsgBuildIdA3 0x0113_26A0` + senders)

4 bytes: `b0` = class (`0x21` = id+index service; `0x34/0x44` = stream
tags), `b1` = device/service id, `b2` = **service tag** (arm table §4.3),
`b3` = slot (7 bit). Word 1 = `idx & 0x3F | (slot & 0x7F) << 6`, plus
attribute bits `0xD/0xE/0xF` merged from ctl-byte 6 bits 0–2
(`AssignCtlWordMergeSend 0x0110_C220`). Every dispatch arm latches the tag
nibble to `g_adBootKickWords 0x2008_0538`.

### 4.3 Vendor service-arm table (`AssignMsgGenericDispatch 0x0110_F522`, VERIFIED)

Stamp low nibble = class; `b2` = service tag. Arms (class 1 sweep):

| tag | arm (handler) | product function |
| :-: | :-- | :-- |
| `0x76` | `PatchDspProgLaneWrite(&g_dwPatchDspSlotCtx, b2, b3)` | DSP program lane write (program load) |
| `0x77` | `PatchDspSlotRelease` | program slot release |
| `0x7c` | `PatchRecIdxGate 0x0111_FB78` → vtable `+0x18` | patch-record index gate |
| `0x80` | `IpcKickPollInit 0x0111_07EC` queue pop sweep: 0 = vtable `+0x10` patch sweep · 2 = `LaneInitCallB 0x0111_04C4` · 3 = `PerformModePtr` + `PerformTempoSet 0x0111_08EA` · 4 = `DspMasterTuneSet 0x0111_FD20`(ctl·0.01) + vtable `+0x78` · 5 = `DspLaneTblByteWrite` · 6 = `IpcStateHandshake` + LCG mod-3 refill | init / performance mode / tempo / **master tune** / lane table / state handshake |
| `0x88`, `0xee` | `PatchMuseLoadApply 0x0110_F1F6`(p2&0x3F) + stamp `0x2000_0000` → vtable `+0x68` | MUSE patch-load apply |
| `0x99` | no-op | — |
| `0x9d` | `PartKbdScanA/B 0x0111_04A4/0484` | keyboard-scan trigger |
| `0x9e` | `PartSysCtlScan 0x0111_0564` | system-ctl scan |
| `0xa0`/`0xa2` | vtable `+0x6c(0)` | preset-arm legs |
| `0xa6` | vtable `+0x6c((word>>6)&0x1FFF)` | indexed preset arm |
| `0xaa` | `VoicePresetGate 0x0111_0AB0` + `0x8521` flush frame | voice-preset gate |
| `0xab` | `VoicePresetApply 0x0111_0850` + vtable `+0x6c` | voice-preset apply |
| `0xb1/0xb2/0xb4` | vtable `+0x70` | assign arms |
| `0xb3/0xb5/0xb6/0xb7` | vtable `+0x6c` legs | assign arms |
| `0xef` | full-reset sweep | engine reset |

Class nibbles (same dispatcher): `0` = vtable `+0x10` sweep; `2` = tune
arm (`g_awPatchRecTune 0x2008_6238[idx*2] = stamp>>0x16 & 0xFF` + vtable
`+0xc`); `4–7` = **DSP byte-ring fills** (ring `0x6140_0F00..02`, count
`0x6140_1100`, gates `0x1FC..0x1FF`, 3/1/2/3-byte legs, overflow → `0x10`)
= realtime DSP parameter stream; `8/a/b/d/e` = object-write legs (vtable
`+4/+0x30/+0x5c/+0x60`, SysTick-delta magic `0x5B05B05B` → kick ctl
`0x2008_0544/548`, kick max `0x2008_0542`, blk `+0xA8/+0x138`, pair base
`0xE000`). Band context `0x0110_E288..0x0110_FFDD` (core1 post-init pair,
32-slot `PatchStatusMsgSend 0x0110_E36C`, queue-drain sweep, mod-matrix
kick sweep, perf-span msg quartet).

Stream framing (VERIFIED, `MsgSend34Packet 0x0112_0E86` /
`MsgSend44Packet 0x0112_0E8E`): payload split 3 bytes/word under tag
`0x34`/`0x44`; remainders 1/2/3 bytes → tail tags `0x35/0x36/0x37` and
`0x45/0x46/0x47`. Each word = one `LaneMsgWordPush` + stir 2.

C0-internal note consumer (VERIFIED, `Core1QueueDrainSweep 0x0110_E4E8`):
note-on = vtable `+0xB0` (flush via `PerformLaneSwitch` +
`PatchStatusMsgSend` at count > `0x1E`), note-off = vtable `+0xB4` +
`DspEnvMsgDrain`, note-start = scale-lane writes (`DspScaleLaneMulWrite`
tag `0x70` + nibble + vtable `+0x24`), 3-queue patch-rec kill chains
(`0x9C`-byte records, flags `0x2000/0x200`), slot reset 0x20×
(pitch `0xFFFF`, gate 1, vel `0x80`).

Kernel side (from G9.1/G9.2): boot fire `KernelIpcBootFireSvc
0x6101_C0DC` (4 groups, param block `0x2C00`, RAM window `0x400`); param
transport `KernelParamGateDispatch 0x6100_A960` (modes 0–8, descriptor
type `0x14`).

### 4.4 Coverage mapping — vendor arms × mc-1r1 `C0Cmd` (20 opcodes)

Core 1 dispatcher wiring (`core1/src/main.rs:282–406`): **8 wired**
(`Ping 0x0001, NoteOn 0x0010, NoteOff 0x0011, AllNotesOff 0x0012,
ControlChange 0x0013, SetTrackMix 0x0021, SetTestTone 0x0030, LooperCtl
0x0032`); 12 declared-unwired (ack `status:1`): `PitchBend 0x0014,
Aftertouch 0x0015, SetParam 0x0020, SetTrackKind 0x0022, SetZenParam
0x0023, LoadTone 0x0024, LoadKit 0x0025, TriggerPcm 0x0031, LoadDspProg
0x0040, SetTransport 0x0050, MetronomeTrig 0x0051, ScatterCtl 0x0052`.

| vendor arm | mc-1r1 opcode | status |
| :-- | :-- | :-- |
| note-on/off dispatch (drain sweep) | `NoteOn/NoteOff 0x0010/0x0011` | wired ✓ |
| tempo (`0x80` sweep 3) | `SetTransport 0x0050` | declared, unwired |
| program lane write (`0x76`) | `LoadDspProg 0x0040` | declared, unwired (G9.2 substrate) |
| patch/rec load (`0x7c`, `0x88/0xee`) | `LoadTone/LoadKit 0x0024/0x0025` | declared, unwired |
| realtime DSP param stream (class 4–7 ring) | `SetZenParam 0x0023` (per-value records) | declared, unwired |
| lane msg stream (bulk SysEx/kit relay) | `LoadTone/LoadKit` SDRAM staging §2.3 | declared, unwired |
| **master tune (sweep 4 + tune class 2)** | — | **opcode gap** |
| **performance mode (sweep 3 `PerformModePtr`)** | — | **opcode gap** |
| **lane table byte write (sweep 5)** | — | **opcode gap** |
| **voice-preset gate/apply (`0xaa/0xab`)** | — | **opcode gap** (G1.3 registry) |
| **program slot release (`0x77`)** | — | **opcode gap** |
| **engine full reset (`0xef`)** | `AllNotesOff` (partial) | **opcode gap** |
| state handshake (sweep 6) | boot hello + `Heartbeat` | covered by design |
| kbd/sys-ctl scan (`0x9d/0x9e`) | — | N/A by design (panel events land in Core 0) |

Consequence for G1.4: the opcode extension set = master tune, performance
mode, lane table, voice preset, slot release, engine reset (6), plus
wiring of the 12 declared opcodes. Probes: handler-table contents
(`0x2101_4010`), lane-stream consumer, kernel-side stamp-ring consumer
(`EventStampRing*` in `sdram1`) — G8.3 agenda.
