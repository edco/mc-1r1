# Task 1.4 — Cross-Core Command Contract (`C0Cmd` / `C1Event`)

- **Files:** `mc-1r1/shared/src/ipc_msg.rs`, `mc-1r1/docs/IPC_SCHEMA.md`
- **Depends on:** Task 1.3 (`zencore_fmt.rs` / `synth_state.rs` parameter IDs and `NUM_TRACKS`)
- **Vendor Oracle:** `AssignMsgGenericDispatch` (`0x0110_F522`), `AssignMsgConsume` (`0x0110_FDFA`), `PatchMuseLoadApply` (`0x0110_F1F6`), `MboxWordPostB` (`0x0112_1424`), `DspCmdRingPush` (`0x0112_14C8`), `WinSendNote` (`0x0101_F158`)
- **Reference Specs:** `mc-101-re/docs/cross_core_protocol.md` (§5, §10), `mc-1r1/docs/IPC_SCHEMA.md`, `mc-1r1/shared/src/memmap.rs`

## Goal 1 — Align `C0Cmd` / `C1Event` Wire Contract with Vendor Command Surface

### Vendor Ground Truth & Pitfalls
- **Transport invariants (hardware-verified, DO NOT alter):**
  - Dual SPSC `StockQ` windows in `0x4004_8000` (Window A, C1 → C0 `C1Event`, `C1_MAGIC_HI = 0xC100`) and `0x4004_8128` (Window B, C0 → C1 `C0Cmd`, `C0_MAGIC_HI = 0xC001`). Each record is `[u32; 12]` (48 B): `w[0] = (magic_hi << 16) | opcode`, `w[1] = seq`, `w[2..12] = payload` (unused words MUST be `0`).
  - **Core 0 is authoritative for all project/patch state** (vendor `RecDescSet` → `TplKindPostDispatch` pushes edits on change; Core 1 never mutates Core 0 project state and never pushes audio meter telemetry).
- **Vendor command coverage audited from `AssignMsgGenericDispatch` (`0x0110_F522`) & `AssignMsgConsume` (`0x0110_FDFA`):**
  - Performance events: NoteOn/NoteOff (cases `9`/`8`), PolyAftertouch (`0xA`), ControlChange (`0xB`), ChannelPressure (`0xD`), PitchBend (`0xE`), AllNotesOff/release (`0x1C` / `0x77`).
  - Patch/kit reload (`0x88` / `0xEE` → `PatchMuseLoadApply` + `PatchSlotLoadGate`/`KitSlotLoadGate`), per-key drum inst reload (`0xAB` → `VoicePresetApply`), typed param updates (`WinSendNote` / `0xA0..0xB7` dirty notifications).
  - Direct hardware PCM wave triggers (`0x76` → `PatchDspProgLaneWrite`, `0x17`/`0x18` stereo/ERAM sample lane arm/stop), tempo/master-tune (`0x80` queue cases `3`/`4`).
- **Breaking-change pitfalls:**
  - Existing `core0/src/console.rs`, `core0/src/main.rs`, `core1/src/main.rs`, and `shared/src/synth_state.rs` already construct/match `Ping`, `NoteOn`, `NoteOff`, `AllNotesOff`, `ControlChange`, `PitchBend`, `SetParam`, `SetTrackMix`, `SetTestTone`, `LoadDspProg`, `SetTransport`, and `C1Event::{Heartbeat, CmdAck, Fault}`. **Preserve all existing opcode numbers (`0x0001`, `0x0010..0x0014`, `0x0020..0x0021`, `0x0030`, `0x0040`, `0x0050`, and C1 `0x0001`, `0x0002`, `0x00FF`) and field signatures** (add `SetZenParam` alongside `SetParam` so `make package` builds cleanly without modifying `core0`/`core1`).
  - **Remove unused `C1Event::Meters` (`0x0010`):** zero callers in `core0`/`core1` (verified via grep); `C1Event` keeps ONLY `Heartbeat` (`0x0001`), `CmdAck` (`0x0002`), and `Fault` (`0x00FF`).
  - **Parameterize track indices & masks for `NUM_TRACKS` (`4` → `8`):** `track: u8` (`0..NUM_TRACKS`), `track_mask: u32` (never assume 4 bits; `0x0F` for 4 tracks, `0xFF` for 8).

### Rust Design
- Keep `#![no_std]`, zero `unsafe` in `ipc_msg.rs`. Assign non-overlapping opcodes to new `C0Cmd` variants (`w[2..12]` = up to 10 `u32` payload words available):
  - **Voice control (`0x001x`):**
    - Existing: `0x0010 NoteOn`, `0x0011 NoteOff`, `0x0012 AllNotesOff`, `0x0013 ControlChange`, `0x0014 PitchBend`.
    - New `0x0015 Aftertouch { track: u8, note: u8, pressure: u8, poly: bool }`: `w[2] = pack_u8x4(track, note, pressure, u8::from(poly))` (`poly=false` → Channel Pressure, `note=0`).
  - **Track & sound assignment (`0x002x`):**
    - Existing: `0x0020 SetParam { track: u8, param_id: u16, value: f32 }`, `0x0021 SetTrackMix { track: u8, gain: f32, pan: f32, mute_solo: u32 }`.
    - New `0x0022 SetTrackKind { track: u8, kind: u8 }` (`0=Tone, 1=Drum, 2=Looper, 3=DrumComp, 0xFF=None`): `w[2] = pack_u8x2(track, kind)`.
    - New `0x0023 SetZenParam { target: ParamTarget, track: u8, sub: u8, param_id: u16, value: i32 }`: `w[2] = pack_u8x4(target as u8, track, sub, 0)`, `w[3] = param_id as u32`, `w[4] = value as u32`. (`ParamTarget` enum: `ToneCmn=0, ToneMfx=1, TonePmt=2, TonePartial=3, KitCmn=4, KitMfx=5, KitComp=6, KitKey=7, KitKeyEq=8, TrackEq=9, TotalMfx=10, DelayChorus=11, Reverb=12, MasterEq=13, MasterComp=14`; `sub` = partial `0..3` / comp `0..5` / key `0..87` / project MFX `0..2`).
    - New `0x0024 LoadTone { track: u8, sdram_addr: u32, byte_len: u32, crc32: u32 }`: `w[2]=track`, `w[3]=sdram_addr`, `w[4]=byte_len`, `w[5]=crc32`.
    - New `0x0025 LoadKit { track: u8, sdram_addr: u32, byte_len: u32, crc32: u32 }`: `w[2]=track`, `w[3]=sdram_addr`, `w[4]=byte_len`, `w[5]=crc32` (stages `0xD00` `ZenKit` optionally followed by `88 × 0xD8` `InstRecord`s).
  - **Wave ROM / ERAM & Looper (`0x003x` / `0x004x`):**
    - Existing: `0x0030 SetTestTone`, `0x0040 LoadDspProg`.
    - New `0x0031 TriggerPcm { slot: u8, ctrl: u32, base_addr: u32, start_24_8: u32, loop_24_8: u32, end_24_8: u32, pitch_4_28: u32, gain: u32, mxm0_slot: u16 }`: packs cleanly into `w[2..10]` (`w[2] = slot | (mxm0_slot << 8)`, `w[3]=ctrl`, `w[4]=base_addr`, `w[5]=start_24_8`, `w[6]=loop_24_8`, `w[7]=end_24_8`, `w[8]=pitch_4_28`, `w[9]=gain`).
    - New `0x0032 LooperCtl { track: u8, op: LooperOp, eram_addr: u32, sample_frames: u32, pitch_4_28: u32, flags: u32 }`: `LooperOp` enum (`Stop=0, Play=1, Record=2, Overdub=3, SetStretch=4`), `w[2]=pack_u8x2(track, op as u8)`, `w[3..7]`.
  - **Transport / Metronome / Scatter (`0x005x`):**
    - Existing: `0x0050 SetTransport { playing: bool, bpm_x100: u32, tick_24ppqn: u32 }`.
    - New `0x0051 MetronomeTrig { accent: bool, level: u8, routing: u8 }` (`routing`: `0=MixOut, 1=PreTfx, 2=PostTfx`): `w[2] = pack_u8x3(u8::from(accent), level, routing)`.
    - New `0x0052 ScatterCtl { active: bool, pad: u8, step: u8, track_mask: u32, fx_flags: u32 }`: `w[2] = pack_u8x3(u8::from(active), pad, step)`, `w[3] = track_mask`, `w[4] = fx_flags`.
- Add pure `#![no_std]` IEEE 802.3 `pub fn crc32_ieee(data: &[u8]) -> u32` and `pub fn is_valid_staging_range(addr: u32, len: u32) -> bool` helper for staging validation.

## Goal 2 — Shared-SDRAM Staging Window Convention (`docs/IPC_SCHEMA.md`)

### Vendor Ground Truth & Pitfalls
- **Physical SDRAM partitioning (`memmap.rs` & `cross_core_protocol.md` §3):**
  - `0x6000_0000..0x60EF_FFFF`: Core 0 SDRAM (`App1_Main` + Core 0 heap/BSS).
  - `0x60F0_0000..0x60FF_FFFF` (1 MiB): Shared Core 0 ↔ Core 1 IPC pool (`0x60F0_0000..0x60F0_0FFF` reserved for `IPC_CORE1_MBOX_*` headers/anchor).
  - `0x6100_0000..0x61FF_FFFF`: Core 1 SDRAM (`sdram1.bin` + Core 1 runtime).
- **Staging protocol (zero race, zero partial reads):**
  - Define `pub const IPC_STAGING_BASE: u32 = 0x60F1_0000;` and `pub const IPC_STAGING_SIZE: u32 = 0x000F_0000;` (960 KiB, fits full `ZenKit` + 88×`InstRecord` = ~22 KiB, DSP microcode, or sample chunks with room for double-buffering).
  - **Ordering contract:** (1) Core 0 writes bytes into `[addr, addr + len)` inside `IPC_STAGING_BASE..IPC_STAGING_BASE + IPC_STAGING_SIZE` (4-byte aligned), (2) computes IEEE 802.3 CRC-32, (3) executes `dmb sy`, (4) posts `LoadTone`/`LoadKit`/`LoadDspProg`, (5) MUST NOT overwrite that staging slot until Core 1 returns `C1Event::CmdAck { ack_seq, status, detail }` (`status = 0` OK, `1` bad addr/bounds, `2` CRC mismatch, `3` format error).
  - Update `mc-1r1/docs/IPC_SCHEMA.md` with the complete opcode table, removed `Meters`, `ParamTarget` / `LooperOp` encodings, `CmdAck` status codes, and the SDRAM staging protocol diagram.

## Verification & Unit Tests
- **Exhaustive encode/decode round-trip:** test EVERY `C0Cmd` variant (including all 8 new variants: `Aftertouch` poly & channel, `SetTrackKind`, `SetZenParam` negative `i32`, `LoadTone`, `LoadKit`, `TriggerPcm`, `LooperCtl`, `MetronomeTrig`, `ScatterCtl`) and all 3 remaining `C1Event` variants (`Heartbeat`, `CmdAck`, `Fault`).
- **Rejection tests:** verify `C1Event::decode` returns `None` for removed opcode `0x0010` (`Meters`), wrong magic, invalid enum discriminants (`ParamTarget > 14`, `LooperOp > 4`), and cross-decoding `C0Cmd` as `C1Event` returns `None`.
- **Staging bounds & CRC32 tests:** verify `is_valid_staging_range` accepts `IPC_STAGING_BASE` + `0x660` / `0xD00`, rejects `< 0x60F1_0000`, overflow `addr.checked_add(len)`, zero-length, unaligned `addr & 3 != 0`, and `>= 0x6100_0000`; verify `crc32_ieee(b"123456789") == 0xCBF4_3926`.
- **Workspace build check:** `make -C mc-1r1 test && make -C mc-1r1 package && make -C mc-1r1 lint` must pass (confirming `core0` & `core1` compile with zero warnings).
