# Task G1.4 — Cross-Core Schema Extensions for All New Subsystems

- **Severity:** P1
- **Relates to:** Task 1.4 (`ipc_msg.rs`, `docs/IPC_SCHEMA.md`) — same scope, unfinished depth
- **Depends on:** 1.4, G1.5
- **Blocks:** G3.1, G3.5, G3.6, G4.2, G4.3, G4.4, G4.5, G4.6, G4.7, G6.1
- **Files:** `shared/src/ipc_msg.rs`, `docs/IPC_SCHEMA.md`, `core1/src/main.rs` (dispatcher)
- **Spec sources:** `mc-101-re/docs/cross_core_protocol.md` §2/§12/§13.5;
  `mc-1r1/docs/IPC_SCHEMA.md`; census anchors `WinSendNote` `0x0101_E7C2`
  (lane write) and `AssignMsgConsume` (subject of the zero-static-xref law,
  `mmio_register_map.md`)

## Gap in current code

`ipc_msg.rs` (951 lines) defines **20 `C0Cmd` opcodes**, and Core 1 services **8**
(`core1/src/main.rs:284-395`: `Ping`, `SetTestTone`, `NoteOn`, `NoteOff`,
`AllNotesOff`, `SetTrackMix`, `ControlChange` (CC64 only), `LooperCtl` (state only)).
Everything else returns `status: 1 // unimplemented opcode` (`core1/src/main.rs:398`).

Unserviced today: `SetParam`, `PitchBend`, `Aftertouch`, `SetTrackKind`, `SetZenParam`,
`LoadTone`, `LoadKit`, `TriggerPcm`, `LoadDspProg`, `SetTransport`, `MetronomeTrig`,
`ScatterCtl`.

Missing schema entirely (no opcode): partial-level parameter bulk write, tone/kit
slot addressing (track + clip + sound-src), PCM lane allocation, per-track EQ,
audio insert, scatter slice + per-pad params, looper capture/position, USB audio
channel map + sample rate, MFX type + params, delay/reverb/comp/EQ, metronome
routing (`MetPos`), count-in, scene-driven mix changes, tempo/clock (BPM, master
scale, master step length).

Also note **bandwidth/latency law**: Window B carries 12-word stamp records
(`ipc::StockQ`); motion at 1 kHz × 32 voices cannot ride the queue. The schema needs
an explicit split: *command queue* (discrete, acked) vs *shared-memory state blocks*
(poll/fence, no ack) — today only the queue exists.

## Required behavior

1. Complete the dispatcher: every declared opcode gets a handler **or is deleted**.
   No opcode may remain `status: 1` after this task; `make lint`-visible table check.
2. Add opcodes for the feature set above, with these shapes:
   - `LoadTone { track, clip, sound_src, tone_ref }` / `LoadKit { ... }` (ref =
     QSPI catalog index | SD pack index | project slot), Core 1 acked with
     polyphony cost so Core 0 can update the display/poly count.
   - `SetPartialParams { voice, partial, mask, values }` (bulk, control-rate).
   - `PcmAlloc { hint } → C1Event::PcmLane { lane }`, `PcmRelease { lane }`,
     `PcmPitch { lane, rate_4_28 }`, `PcmCtl { lane, loop_mode, release }`.
   - `SetTransport { bpm_x100, master_scale, master_step_len, shuffle, playing,
     count_in_steps }` (replaces ad-hoc BPM handling).
   - `ScatterBusCtl { pos, split, scale, length, measure, loop_hold, mfx1, mfx2 }`
     + `ScatterSlice { bus, pad, step, params }` (compact word-packed form).
   - `FxSetType { slot, mfx_type }`, `FxSetParams { slot, first, values }` (gates the
     RAMCLR swap FSM in `fx_swap.rs`).
   - `UsbAudioMap { rate, profile, stem_mask, mix_tap, d_usb_level }`.
   - `MetronomeCtl { enable, level, pos: MetPosMode, beats_per_bar }`.
3. Add a **Core 1 → Core 0 telemetry** record for engine state the UI must show:
   active partials, PCM lanes in use, DSP CPU permille, ERAM free, looper positions,
   scatter bus active, `Memory Full!` condition. Today `C1Event::Heartbeat` carries
   4 ad-hoc fields.
4. Document the two-transport split (queue vs shared block) in `docs/IPC_SCHEMA.md`
   with the fence/continuity law (arm-flag-last, DMB release, continuity grace).

## Acceptance gates

- [ ] Host: table-driven codec round-trip test over **every** opcode (encode → decode
      → identical), plus truncation/garbage rejection.
- [ ] Host: static assert “no `status: 1` opcode” — dispatcher enum-exhaustive
      `match` (no `_ =>` arm).
- [ ] Device: console `ipc smoke` posts one of each opcode; `C1Event::CmdAck`
      returns `status 0` for all; telemetry record reports lane/partial counts
      that move during a 4-clip jam.
- [ ] Device: motion at 1 kHz does not stall the queue (window-B continuity gap `E`
      stays `0` over 60 s playback).

## Progress log

- **2026-12-08, vendor IPC census complete → `docs/IPC_SCHEMA.md` §4.**
  Four vendor transport channels VERIFIED (stamp/event ring w/
  `DspMsgIrqKick3 0x0110_AE6A` + handler table cell `0x2101_4010`; lane
  stream (`0x34/0x44` + tail `0x35-37/0x45-47` 3-byte framing; bulk TX
  `IpcTxBytes 0x0112_4C76` ≤0xFFFE + IRQ 91; flag lanes `0x4005_9000` +
  cb slots `0x2008_5FBC` + `0x1A4` handshake). Full service-arm table
  decoded from `AssignMsgGenericDispatch 0x0110_F522` (tags 0x76–0xef +
  class nibbles incl. the class-4–7 DSP byte-ring param stream). Coverage
  table §4.4: 8/20 opcodes wired, 12 unwired, **6 opcode gaps** (master
  tune, performance mode, lane table, voice preset, slot release, engine
  reset). Remaining probes: runtime handler table, lane-stream consumer,
  kernel-side ring consumer (G8.3).
