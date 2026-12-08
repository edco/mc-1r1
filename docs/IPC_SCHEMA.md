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
