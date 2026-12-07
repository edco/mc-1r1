# Task 2.1 — MIDI Router & Roland RQ1/DT1 SysEx Engine (`mc1r1-shared`)

- **Files:** `mc-1r1/shared/src/midi_parse.rs` (optionally split SysEx codec into `mc-1r1/shared/src/sysex.rs` and declare `pub mod sysex;` in `lib.rs` if cleaner; re-export from `midi_parse.rs`)
- **Depends on:** Task 1.3 (`zencore_fmt.rs` / `synth_state.rs` structs & `NUM_TRACKS`), Task 1.4 (`ipc_msg.rs` `C0Cmd`)
- **Vendor Oracle:** `SysExRecATransferParse` (`0x0101_4500`), `SysExProtocolMessageDispatch` (`0x0101_46F4`), `MsgSlotEventKindDispatch` (`0x0101_4F8C`), `KernMsgSlotAcq` (`0x0101_50D2`), `DispatchMidiNibble89Svc` (`0x6009_94AE`), `DispatchMidiStatusRingEmit` (`0x6009_9594`)
- **Reference Specs:** `mc707-toolbox/docs/MC707-SYSEX.md`, `mc707-toolbox/docs/ZENCORE-PARAMETERS.md`, `manuals/roland_mc_101_reference_manual_firmware_specification.md` (MIDI settings)

## Goal 1 — Fixed-Buffer SysEx Collector, USB-MIDI SysEx Framing & Roland RQ1/DT1 + Identity Codec

### Vendor Ground Truth & Pitfalls
- **Existing `MidiByteParser` (`midi_parse.rs`):** currently skips SysEx (`in_sysex = true`) and `usb_midi_decode` ignores CIN `0x4..=0x7`. Keep all existing `MidiMsg` / `MidiByteParser` / `usb_midi_decode` / `usb_midi_encode` behavior working while adding SysEx collection!
- **SysEx framing rules (`SysExProtocolMessageDispatch 0x0101_46F4`):**
  - Starts with `0xF0`, ends with `0xF7`, minimum length `4`; **every payload byte between `F0` and `F7` MUST be `<= 0x7F`**.
  - Interleaved real-time bytes (`0xF8..=0xFF`) MUST pass through immediately without corrupting or aborting an active SysEx buffer. Any other status byte (`0x80..=0xF6`) aborts the incomplete SysEx frame.
  - **USB-MIDI 4-byte packet CINs for SysEx:** `CIN 4` = SysEx starts/continues (3 bytes), `CIN 5` = 1-byte SysEx ends (`F7`), `CIN 6` = 2-byte SysEx ends (`b0, F7`), `CIN 7` = 3-byte SysEx ends (`b0, b1, F7`).
- **Universal Identity Request (`0x7E`):** `F0 7E <dev> 06 01 F7` (accept `<dev> == 0x7F` broadcast or configured `device_id` `0x10..=0x1F`). **Exact 15-byte MC-101 Reply (byte-verified from `App1_Main 0x6002_7EB0..0x6002_7EBE` & `0x6002_7D5A`):** `F0 7E <dev> 06 02 41 52 03 00 00 00 01 00 00 F7` (byte 2 patched to configured `device_id` `0x10..=0x1F`; `0x41` = Roland, family `0x52 0x03`, member `0x00 0x00`, software rev `0x00 0x01 0x00 0x00`).
- **Debug Console SysEx Tunnel (`mc-1r1` dev extension, `0x7D` Non-Commercial Manufacturer ID):** `F0 7D 4D 31 <7-bit ASCII cmd> F7` (`"M1"` = `0x4D 0x31`) tunnels the exact `shared::console::parse_command` CLI over USB-MIDI in **both** Dev Profile and Music Profile (Task 6.1), replying with one or more `F0 7D 4D 31 <7-bit ASCII reply> F7` frames. Always validate every payload byte `< 0x80`.
- **Roland RQ1 (`0x11`) & DT1 (`0x12`) wire format (`SysExRecATransferParse 0x0101_4500`):**
  - Header: `F0 41 <dev> 00 00 00 <model> <cmd> <a1 a2 a3 a4> ... <sum> F7`.
  - `<dev>`: `0x10..=0x1F` (Device ID `17..=32`, default `0x10`).
  - `<model>`: **`0x5E`** for MC-101 (`0x5D` for MC-707; configurable on codec so MC-707 tools work seamlessly).
  - **Checksum (`SysExRecATransferParse`):** `sum = (128 - (acc % 128)) % 128` over `addr[4]` + (`size[4]` for RQ1, or `data[..]` for DT1). Validation: `((sum_of_addr_payload_and_csum) & 0x7F) == 0`.
  - **7-bit packed 28-bit address/size:** `linear(a) = ((a[0] as u32) << 21) | ((a[1] as u32) << 14) | ((a[2] as u32) << 7) | (a[3] as u32)` (each input byte `< 0x80`).
  - **Nibble-packed values (big-endian nibbles, 4 bits/byte, each `0x00..=0x0F`):**
    - 1-byte param: 1 × 7-bit byte (with optional bias `+64`).
    - 2-nibble param: `[v >> 4, v & 0xF]` (with optional bias `+128`).
    - 4-nibble param: `[(v >> 12) & 0xF, (v >> 8) & 0xF, (v >> 4) & 0xF, v & 0xF]` (with optional bias `+1024` or `+32768`).
- **CRITICAL MC-101/MC-707 Reply Quirks (`MC707-SYSEX.md`):**
  1. **Reply address relabelling:** DT1 replies to RQ1 do NOT echo the 7-bit packed address verbatim; they write the 28-bit linear address as 4 × 8-bit BE bytes with bit 7 masked off: `relabel(lin) = [((lin >> 24) & 0x7F) as u8, ((lin >> 16) & 0x7F) as u8, ((lin >> 8) & 0x7F) as u8, (lin & 0x7F) as u8]`. Example: `10 00 08 00` (`lin = 0x0200_0400`) → reply label `02 00 04 00`.
  2. **Whole-parameter & block-boundary replies:** RQ1 requests that cross block boundaries emit **multiple DT1 packets** (one per contiguous block); requests starting/ending mid-parameter produce no reply.
  3. **Silent gaps:** Tone `CMN` bytes `17..=20` and `44..=51` are non-parameters and emit no reply; Clip Step Settings (`+02 00 00`) reply with 3 bytes even if 4 are requested.

### Rust Design
- `pub const ROLAND_MFR_ID: u8 = 0x41;` / `MODEL_ID_MC101: u8 = 0x5E;` / `MODEL_ID_MC707: u8 = 0x5D;` / `DEFAULT_DEVICE_ID: u8 = 0x10;` / `MC101_IDENTITY_BODY: [u8; 9] = [0x41, 0x52, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00];` / `DEBUG_SYSEX_PREFIX: [u8; 3] = [0x7D, 0x4D, 0x31];`
- `pub struct SysExCollector<const N: usize>` (recommend `N = 280` or `512` B; fits largest single-block DT1: `LFO` 158 B + 14 B framing = 172 B, or `MFX` 144 B):
  - `feed_byte(&mut self, b: u8) -> SysExStep` (`None`, `Realtime(MidiMsg)`, `Complete(usize)`, `Overflow`), `as_slice(&self) -> &[u8]`.
  - `feed_usb_packet(&mut self, pkt: [u8; 4]) -> ...` + `encode_sysex_to_usb_packets(frame: &[u8], cable: u8, out: &mut [[u8; 4]]) -> usize`.
- `pub enum RolandSysEx<'a> { IdentityReq { dev: u8 }, Rq1 { dev: u8, model: u8, addr: [u8; 4], size: [u8; 4] }, Dt1 { dev: u8, model: u8, addr: [u8; 4], data: &'a [u8] }, DebugConsoleCmd(&'a [u8]) }`
- `pub fn parse_roland_sysex<'a>(frame: &'a [u8]) -> Result<RolandSysEx<'a>, SysExError>` (validates `F0`/`F7`, 7-bit payload, checksum, plus `F0 7D 4D 31 ... F7` debug tunnel).
- `pub fn roland_checksum(bytes: &[u8]) -> u8`, `pub fn pack_7bit_u28(v: u32) -> [u8; 4]`, `pub fn unpack_7bit_u28(a: [u8; 4]) -> Option<u32>`, `pub fn relabel_reply_addr(linear: u32) -> [u8; 4]`.
- `pub fn encode_dt1(dev: u8, model: u8, addr: [u8; 4], data: &[u8], out: &mut [u8]) -> Option<usize>` + `encode_rq1(...)` + `encode_identity_reply(dev: u8, out: &mut [u8; 15])` + `encode_debug_sysex_reply(ascii: &[u8], out: &mut [u8]) -> Option<usize>`.
- Nibble helpers: `encode_nib2(val: i32, bias: i32) -> [u8; 2]`, `decode_nib2(b: [u8; 2], bias: i32) -> Option<i32>`, `encode_nib4(val: i32, bias: i32) -> [u8; 4]`, `decode_nib4(b: [u8; 4], bias: i32) -> Option<i32>`.

## Goal 2 — RQ1/DT1 Address Space Mapper to Task 1.3 Structs

### Vendor Ground Truth & Pitfalls
- **All address math is in 28-bit linear space** (`unpack_7bit_u28`), NOT raw bytewise addition!
- **Slot formula:** `slot = track * 17 + clip`, where `track in 0..NUM_TRACKS` (`0..=3` MC-101, `0..=7` MC-707), `clip in 0..=15` (Clips 1–16) and `clip == 16` = the Track's own sound (`Sound Src = TRACK`).
- **Four top-level address regions:**
  1. **Project (`10 00 00 00`):**
     - `10 00 00 00` (+0 name 16 B, +`10` tempo 4-nib BPM×100, +`14` master level, +`4C + s` scene `s` chain length `0..=127`).
     - `10 00 08 00 + t * 00 00 02 00`: Track `t` settings (+`0..1` bank, +`4` sound_src `0=TRACK/1=CLIP`, +`3E + s` clip `0..=16` in scene `s`).
     - `10 00 18 00 + t * 00 00 01 00`: Track `t` EQ.
     - `10 00 20 00` / `22 00` / `24 00`: Project MFX 0..2 (`0` = Master MFX).
     - `10 00 26 00`: Delay/Chorus (+0 on, +1 type `0..9`, +2 level, +3 rev_send, +4.. 20×4-nib `+32768`).
     - `10 00 27 00`: Reverb (+0 on, +1 type `0..7`, +2 level, +3.. 20×4-nib `+32768`).
     - `10 00 39 00`: Master 5-band EQ (+0..5 gains `+64`, +6..0A freqs, +0B..0D mid Qs, +0E sw).
     - `10 00 3A 00`: Master 3-band Comp (+0 sw, bands at `+1`/`+7`/`+0D`, splits `+13`/`+14`, syncs `+15..+17`).
  2. **Clip Sequencer / Motion / Knob Assign (`20 00 00 00` + `slot * 00 08 00 00` in packed 7-bit = `slot * (8 << 14)` linear):**
     - Track `t` clip 0 starts at `t=0: 20 00 00 00`, `t=1: 21 08 00 00`, `t=2: 22 10 00 00`, `t=3: 23 18 00 00` (`17 * 8 = 136 = 0x88` → `+1` in `a1`, `+8` in `a2`!).
     - Sub-blocks: `+00 00 00` clip descriptor/name; `+01 00 00` knob assign (`+29 + knob*3C`, 4-nib); `+02 00 00` step settings (`step_size`, `num_steps` 2-nib); `+03 00 00 + step*01 00` step 16-slot notes; `+04 00 00 + step*01 00 + lane*10` motion (8 lanes); `+05 00 00` pitch bend.
  3. **Tone (`30 00 00 00` + `slot * 00 02 00 00`):** sub-blocks `CMN` (`00 00`), `MFX` (`01 00`), `PMT` (`10 00`), `PTL[4]` (`20 00`, step `01 00`), `PENV[4]` (`24 00`), `FENV[4]` (`28 00`), `AENV[4]` (`2C 00`), `LFO[4]` (`30 00`, step **`02 00`**), `EQ[4]` (`38 00`), `SCMN` (`3C 00`), `SPMT` (`3D 00`), `SPTL[4]` (`3E 00`).
  4. **Drum Kit (`32 10 00 00` + `slot * 00 03 00 00`):** sub-blocks `KCMN` (`00 00`), `MFX` (`01 00`), `KCMP[6]` (`10 00`, step `01 00`), `KPTL[88]` (`16 00`, step `01 00`), `KEQ[88]` (`6E 00`, step `01 00`).

### Rust Design
- `pub enum SysExTarget { Project { offset: u32 }, TrackSettings { track: u8, offset: u32 }, TrackEq { track: u8, offset: u32 }, ProjectMfx { idx: u8, offset: u32 }, DelayChorus { offset: u32 }, Reverb { offset: u32 }, MasterEq { offset: u32 }, MasterComp { offset: u32 }, ClipSeq { track: u8, clip: u8, sub_block: u8, offset: u32 }, Tone { track: u8, clip: u8, block: ToneBlock, offset: u32 }, Kit { track: u8, clip: u8, block: KitBlock, offset: u32 } }`
- `pub fn decode_sysex_address(addr: [u8; 4], num_tracks: usize) -> Option<SysExTarget>`
- Block codec functions (`encode_tone_block`, `apply_tone_dt1`, `encode_kit_block`, `apply_kit_dt1`, `encode_project_block`, `apply_project_dt1`) plus a multi-packet `Rq1Responder` that splits block-crossing reads into sequential DT1 packets with `relabel_reply_addr`.

## Goal 3 — `MidiRouter` Across `0..NUM_TRACKS`

### Vendor Ground Truth & Pitfalls
- **Routing config (from MC-101 Reference Manual MIDI Settings, parameterized on `NUM_TRACKS`):**
  - `track_ch: [u8; NUM_TRACKS]` (`0..=15`, default `[0, 1, 2, 3]` = CH1..CH4). Multiple tracks MAY share a MIDI channel—route to **all** matching tracks!
  - `rx_auto_ch: Option<u8>` (`OFF` or `0..=15`): incoming channel messages on this channel route to `selected_track` (avoid double-triggering if `selected_track` already matches `track_ch[selected_track]`).
  - `control_ch: Option<u8>`, `control_rx: bool`, `rx_scatter: bool`:
    - On `control_ch` with `rx_scatter`: NoteOn/NoteOff `60..=75` trigger/release Scatter pads `0..=15` (`RoutedAction::ScatterPad { pad, on }`).
    - On `control_ch` with `control_rx`: Program Change (+ Bank Select CC 0/32 for banks `0..=7`) selects Scene `0..=127` (`RoutedAction::SelectScene(u8)`).
  - **Track channel messages:**
    - `NoteOn` / `NoteOff` / `PitchBend` / `PolyAftertouch` / `ChannelPressure` → `C0Cmd`.
    - `CC 64` Sustain (`val >= 64` held), `CC 120` All Sound Off (immediate silence), `CC 123` All Notes Off (release held notes) → explicit `RoutedAction` / `C0Cmd` handling.
    - `ProgramChange(0..=15)` on a track's channel → `RoutedAction::SelectClip { track, clip }`.
  - **System Real-Time:** `Clock` (`F8`), `Start` (`FA`), `Continue` (`FB`), `Stop` (`FC`) emitted as `RoutedAction::Transport(...)` gated by `rx_start_stop` / `sync_src`.

### Rust Design
- `pub struct MidiRouterConfig { pub track_ch: [u8; NUM_TRACKS], pub control_ch: Option<u8>, pub control_rx: bool, pub rx_scatter: bool, pub rx_auto_ch: Option<u8>, pub rx_start_stop: bool, pub device_id: u8, pub model_id: u8 }`
- `pub enum RoutedAction { SynthCmd(C0Cmd), SelectClip { track: u8, clip: u8 }, SelectScene { scene: u8 }, ScatterPad { pad: u8, active: bool }, MidiClock, TransportStart, TransportContinue, TransportStop }`
- `pub struct MidiRouter` with `pub fn route_msg(&mut self, cfg: &MidiRouterConfig, selected_track: u8, msg: MidiMsg, emit: &mut impl FnMut(RoutedAction))` (callback avoids heap allocation and handles fan-out cleanly when multiple tracks share a channel).

## Verification & Unit Tests
- **SysEx framing & USB-MIDI tests:** feed DIN bytes with interleaved `0xF8` Clock mid-SysEx (Clock emits immediately, SysEx completes intact); feed USB-MIDI `CIN 4/4/6` multi-packet RQ1 and round-trip DT1 to USB-MIDI packets; reject `> 0x7F` byte inside SysEx and buffer overflow.
- **Checksum, address math & relabelling vectors:**
  - `unpack_7bit_u28([0x10, 0x00, 0x08, 0x00]) == Some(0x0200_0400)` and `relabel_reply_addr(0x0200_0400) == [0x02, 0x00, 0x04, 0x00]`.
  - Track 3 (`t=3`), Clip 0 (`k=0`) Tone address = `[0x30, 0x66, 0x00, 0x00]` (`3 * 17 = 51 = 0x33`, `0x33 * 2 = 0x66`).
  - Track 1 (`t=1`), Clip 0 Sequencer address = `[0x21, 0x08, 0x00, 0x00]`.
  - Nibble round-trip: `500` as 4 nibbles = `[0x00, 0x01, 0x0F, 0x04]`; `-100..=100` with `+128` (`-100` → `[0x01, 0x0C]`, `+100` → `[0x0E, 0x04]`); MFX param `-20000` with `+32768`.
  - Bad checksum byte fails `parse_roland_sysex` with `SysExError::BadChecksum`.
- **RQ1/DT1 round-trip & multi-packet reply tests:** encode/apply `Tone` (`CMN`, `MFX`, `PTL`, `LFO` crossing `0x7F→0x01 00` offset boundary), `Kit` (`KCMN`, `KPTL`), `Project` (tempo `128.00` = `03 02 00 00`, scene chain, reverb); verify RQ1 spanning `CMN` + `MFX` produces 2 DT1 packets with relabelled addresses and skips silent `CMN` bytes `17..=20` / `44..=51`.
- **`MidiRouter` tests:** multi-track shared channel fan-out, `rx_auto_ch` targeting `selected_track` without duplicate emission, `control_ch` Scatter notes `60..=75` (and ignoring note `59`/`76`), `CC 64`/`120`/`123`, Program Change clip/scene select, and `F8`/`FA`/`FC` gating.
