# Task 2.2 — Core 0 Unified MIDI Task (DIN Ch 6 + USB-MIDI + SysEx Dispatch)

- **Files:** `mc-1r1/core0/src/midi_din.rs`, `mc-1r1/core0/src/console.rs`, `mc-1r1/core0/src/main.rs`
- **Depends on:** Task 1.4 (`C0Cmd` Window B IPC), Task 2.1 (`MidiRouter`, SysEx collector, Roland RQ1/DT1 codec in `mc1r1-shared::midi_parse`)
- **Vendor Oracle:** `IrqChan6CbRegSvc` (`0x6002_666C` → `0x6002_E8ED` → `IrqDispatchPoll` `0x0102_41B4`), `MsgRingEmitSvc` (`0x6001_D938`), `MsgRingDrainDispatchSvc` (`0x6001_DE38` → `MsgCmdDispatchSvc` `0x6001_DA18`)
- **Reference Specs:** `mc-1r1/docs/PERIPHERALS.md` §1 & §4, `mc-1r1/docs/CORE0_APP_ARCH.md`, `manuals/roland_mc_101_reference_manual_firmware_specification.md` (§"MIDI"), `mc707-toolbox/docs/MC707-SYSEX.md`

---

## Goal 1 — Spawn `midi_din_task` & Merge DIN Ch 6 with USB-MIDI (`EP5`/`EP6`)

### Vendor Ground Truth & Pitfalls
- **DIN MIDI hardware (`IrqChan6CbRegSvc` `0x6002_666C`):** Strictly Core 0 SCI Channel 6 at `0x4002_2800` (`+0x00 = 0xB301`, `+0x0C = 0x0B3F` = 90 MHz / 2880 = 31,250 baud 8N1, `+0x14 = 0x0803`, `+0x18 = 0x2000`; pinmux `0x4002_66B8 = 0`, `0x4002_6A48 = 1`, `0x4002_66BC = 0x0803`, `0x4002_66B4 = 0x0800`, `0x424C_4924 = 0`).
- **HARDWARE MINEFIELD:** NEVER touch Core 1 SCI Channel 10 (`0x4005_6000`) or `0x4002_6458`/`0x4002_645C` — those pinmux addresses control the MC-101 Analog/DAC (`0x424C_4050`) and SD 3.3V (`0x424C_4054`) power rails.
- **Error recovery (`IrqDispatchPoll` `0x0102_41B4`):** `MidiDinCh6::poll_rx_byte` checks `0x4002_2804 & 0x3800` (framing/overrun/parity) and clears via `+0x04 |= 0x8000`, `+0x14 |= 8`, `+0x14 |= 2`. At 31,250 baud (3.125 B/ms) with a 64 B RX FIFO, polling every 1–2 ms avoids overruns; TX FIFO gates on `(+0x18 & 0xFF) <= 0x3C`.
- **USB-MIDI `#820` gate (`core0/src/console.rs`):** `usb_midi_loop` MUST keep `while !usb::bus_configured() { Timer::after_millis(50).await; }` before `read_packet`/`write_packet`, or pre-`SET_CONFIG` `Disabled` returns spin-starve `dev.run()`.
- **Non-blocking USB IN writes:** Every `midi.write_packet(...)` MUST be wrapped in `select(..., Timer::after_millis(20))` so an unread host ALSA/CoreMIDI IN port never stalls OUT reception or CDC-ACM.
- **USB-MIDI SysEx framing:** Replace the debug echo in `console.rs::usb_midi_loop` (lines 359–414). Each 512 B USB packet holds `n & !3` bytes of 4-byte Event Packets `[cable_cin, b0, b1, b2]`. Besides channel voice (`CIN 0x8..=0xE`) and 1-byte real-time (`CIN 0xF` / `0x5`), decode SysEx chunks: `CIN 0x4` (3 B start/continue), `CIN 0x5` (1 B end / 1 B common), `CIN 0x6` (2 B end), `CIN 0x7` (3 B end).
- **Per-port parser isolation:** Maintain separate `MidiByteParser` + SysEx accumulator state for `MidiPort::Din` vs `MidiPort::Usb` so concurrent DIN and USB SysEx messages never interleave and corrupt each other.

### Rust Design
- Define port & packet types in `core0/src/midi_din.rs` (or `core0/src/midi.rs` declared in `main.rs`):
  ```rust
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum MidiPort { Din, Usb }

  pub enum MidiInEvent {
      Msg { port: MidiPort, msg: MidiMsg },
      SysEx { port: MidiPort, len: u16, data: [u8; 512] }, // sized for max RQ1/DT1 packet
  }
  pub enum MidiTxPacket {
      Short(MidiMsg),
      Raw { len: u16, data: [u8; 512] }, // SysEx DT1 / Identity reply
  }
  ```
- Static Embassy channels (`CriticalSectionRawMutex`):
  - `MIDI_IN_CH: Channel<_, MidiInEvent, 32>` (fed by both `midi_din_task` and `usb_midi_loop`)
  - `MIDI_DIN_TX_CH: Channel<_, MidiTxPacket, 32>` (drained exclusively by `midi_din_task`, sole owner of `MidiDinCh6`)
  - `MIDI_USB_TX_CH: Channel<_, MidiTxPacket, 32>` (drained exclusively by `usb_midi_loop`, sole owner of `MidiClass`)
- `#[embassy_executor::task] pub async fn midi_din_task(mut din: MidiDinCh6)`:
  - Loops on `Ticker::every(Duration::from_millis(1))`: drains all bytes from `din.poll_rx_byte()` through a DIN-owned `MidiByteParser` + SysEx collector, pushing completed events via `MIDI_IN_CH.try_send(...)` (drop-on-full matching `MsgRingEmitSvc` `0x6001_D938`, which drops when `(wr + 1) % 256 == rd` rather than blocking).
  - Drains `MIDI_DIN_TX_CH.try_receive()` and writes raw MIDI bytes via `din.tx_bytes(...)` (splitting large SysEx writes into ≤32 B slices with `yield_now().await` so a 256 B DT1 reply never blocks the executor for 80 ms!).
- Update `usb_midi_loop` in `core0/src/console.rs`: `select(midi.read_packet(&mut buf), MIDI_USB_TX_CH.receive())` inside the `while usb::bus_configured()` loop; encode outgoing `MidiTxPacket::Short` via `usb_midi_encode(0, msg)` and `MidiTxPacket::Raw` into 4-byte CIN `0x4`/`0x5`/`0x6`/`0x7` USB-MIDI packets (up to 512 B/transfer), each write guarded by a 20 ms timeout.
- In `main.rs`: move `p.midi_din` into `spawner.spawn(midi_din_task(p.midi_din))` (no longer dropped after `p.midi_din.init()`).

---

## Goal 2 — Performance Routing, RQ1/DT1 Dispatch, Thru & Clock TX

### Vendor Ground Truth & Pitfalls
- **Vendor ring semantics (`MsgRingEmitSvc` `0x6001_D938` / `MsgRingDrainDispatchSvc` `0x6001_DE38`):** 256-slot × 8 B ring at `0x605C_4410` (head/tail at `0x602C_AD94`). Producer never blocks; consumer drains FIFO in order before returning.
- **SysEx reply port affinity:** RQ1 (`0x11`), DT1 (`0x12`), and Identity Request (`F0 7E 7F 06 01 F7`) replies MUST go back ONLY to the originating `MidiPort` (never cross-posted to the other port). Remember `MC707-SYSEX.md` quirks implemented in Task 2.1: reply addresses are relabelled to masked 8-bit linear bytes, multi-packet replies split at block boundaries, and `model = 0x5E` (MC-101) with configurable `Device ID` (`17..=32` → wire `0x10..=0x1F`).
- **Lock discipline (`CORE0_APP_ARCH.md` §3):** Never hold the `ProjectState` / `AppState` mutex across `.await`, USB TX, or DIN TX. Lock, run `MidiRouter` / RQ1 read / DT1 mutate into a stack reply buffer, unlock, then enqueue `C0Cmd` to Window B and reply packets to `MIDI_{DIN,USB}_TX_CH`.
- **Thru & Sync flags (`manuals/...` §"MIDI"):**
  - `Soft Thru` (`ON`/`OFF`): forwards incoming DIN Channel Voice, System Common, and non-internal SysEx messages directly to `MIDI_DIN_TX_CH` (excludes System Real-Time `0xF8`/`0xFA`/`0xFB`/`0xFC`, which are independently emitted via `Sync Out` so external clock is never double-sent).
  - `USB Thru` (`ON`/`OFF`): single-hop bridge forwarding incoming USB-MIDI → `MIDI_DIN_TX_CH` and incoming DIN MIDI → `MIDI_USB_TX_CH` (likewise excluding Real-Time `0xF8`/`0xFA`/`0xFB`/`0xFC`, which are gated by `Sync Out` / `SyncOut USB`). Because forwarding writes straight to the target TX channel and NEVER re-injects into `MIDI_IN_CH`, enabling both `Soft Thru` and `USB Thru` simultaneously forwards DIN → `{DIN, USB}` and USB → `DIN` with zero feedback loops.
  - `Sync Out` / `SyncOut USB`: gate outgoing `0xF8` (Clock), `0xFA` (Start), `0xFC` (Stop) per port from sequencer events.
  - `RX Start Stop` / `RX Start USB`: gate incoming `0xFA`/`0xFB`/`0xFC` per port; `Sync Src` (`AUTO`/`INT`/`MIDI`/`USB`) gates incoming `0xF8`.
- **Debug Console SysEx Tunnel (`F0 7D 4D 31 <ascii> F7`, Task 2.1 & Task 6.1):** When `port == MidiPort::Usb` receives `RolandSysEx::DebugConsoleCmd(cmd_ascii)`, dispatch directly through `console::dispatch_cmd` (exact same command set as CDC-ACM: `ver`, `reboot`, `peek`, `poke`, `dump`, `usb next ...`) and stream ASCII output back over `MIDI_USB_TX_CH` as chunked `F0 7D 4D 31 ... F7` SysEx frames (never forwarded via Thru).
- **Window B backpressure:** Use `crate::try_post_c1_cmd(cmd)`; increment a drop counter on full queue instead of spinning.
- **Zero hardcoded 4-track routing:** Honor `NUM_TRACKS` (`4` → `8`) from `mc1r1_shared::synth_state`.

### Rust Design
- Spawn `#[embassy_executor::task] pub async fn midi_router_task()` consuming `MIDI_IN_CH.receive().await`:
  1. **Thru stage:** Check `SystemConfig.{soft_thru, usb_thru}` and `try_send` forwarded messages to the target TX channel (`Din` / `Usb`) without re-injecting into `MIDI_IN_CH`.
  2. **SysEx stage:** On `MidiInEvent::SysEx { port, len, data }`, first check `RolandSysEx::DebugConsoleCmd` (on `MidiPort::Usb`, dispatch via `console` and stream `F0 7D 4D 31 ... F7` replies to `MIDI_USB_TX_CH`); otherwise lock state briefly, invoke Task 2.1's `handle_sysex(&data[..len], &mut project, &sys_cfg, &mut reply_buf, &mut ipc_cmds)`, release lock, post any resulting `C0Cmd::SetParam`/`LoadTone`/`LoadKit` to Window B, and `try_send` each reply packet to `port`'s TX channel.
  3. **Channel & Real-Time stage:** Run Task 2.1's `MidiRouter::route(port, msg, &sys_cfg, active_track, &mut actions)`:
     - `NoteOn`/`NoteOff`/`ControlChange`/`PitchBend`/`Aftertouch`/`AllNotesOff` → `try_post_c1_cmd(...)` (+ forward to live-rec/edit-note hook when sequencer is active).
     - `ProgramChange` / `Control Channel` notes `60..=75` (`RX Scatter`) / `Clock`/`Start`/`Continue`/`Stop` → forward to `SEQ_CMD_CH` (Task 3.1/3.2/5.3).
- Expose `pub fn midi_tx_clock_event(msg: MidiMsg, sync_din: bool, sync_usb: bool)` helper for `seq_task` to emit `0xF8`/`0xFA`/`0xFC` via `try_send` to `MIDI_DIN_TX_CH` / `MIDI_USB_TX_CH`.

---

## Verification & Unit Tests
- **Host tests (`mc1r1-shared`):** Verify USB-MIDI multi-packet SysEx CIN `0x4`/`0x5`/`0x6`/`0x7` reassembly + packetization round-trips (lengths 1, 2, 3, 6, 17, 64, 260 B), interleaved `0xF8` real-time inside SysEx on both DIN and USB, and `Soft Thru`/`USB Thru`/`Sync Out` gating logic.
- **On-device MC-101 checks:**
  1. `amidi -p hw:X,0,0 -S '90 3C 7F'` and `'80 3C 00'` trigger audible NoteOn/NoteOff via Window B without stalling when host IN port is closed.
  2. Physical DIN MIDI OUT→IN loopback cable passes NoteOn/CC/SysEx (`F0 7E 7F 06 01 F7`) bit-exact with zero FIFO overruns during sustained 24 PPQN clock + chords.
  3. Connect `mc707-toolbox/diagnostics/zencore-diagnostics.html` over USB-MIDI: verify Identity Reply (`model = 0x5E`) and RQ1 tone/kit readback match `ProjectState` bytes.
