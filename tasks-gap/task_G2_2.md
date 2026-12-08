# Task G2.2 — MIDI Router Driven by `SystemConfig`, All Routed Actions Applied

- **Severity:** P0
- **Relates to:** Task 2.2 (`core0/src/midi_din.rs`) — same scope, unfinished depth
- **Depends on:** 2.2, G1.5
- **Blocks:** G2.4, G3.1, G3.5, G3.6, G6.2
- **Files:** `core0/src/midi_din.rs`, `shared/src/sysex.rs` (`MidiRouterConfig`/`MidiRouter`), `core0/src/app.rs`
- **Spec sources:** manual §System Settings → MIDI, §Track Operations → MIDI,
  §Pad Operations (Scatter via notes 60–75), §Saving and Recalling a Scene,
  `MC707-SYSEX.md` §Quirk 6/7

## Gap in current code

`MidiRouter` is complete as a pure model (`sysex.rs:675-800`: control-channel scatter
notes 60–75, bank-LSB + PC → scene index, track fan-out, `rx_auto_ch` de-duplication,
CC120/123), and 103 host tests pass — but the firmware calls it with **hard-coded
defaults**:

- `core0/src/midi_din.rs:227` `let cfg = MidiRouterConfig::default();` — so
  `Track1–4 Ch`, `Control Channel`, `Control Rx`, `RX Scatter`,
  `MIDI Rx Auto Channel`, `RX Start Stop`, `Device ID` from `SystemConfig` are ignored.
- `core0/src/midi_din.rs:232` `router.route_msg(&cfg, 0, msg, …)` — `selected_track`
  is the literal `0`, so `MIDI Rx Auto Channel` always targets Track 1.
- The closure forwards **only** `RoutedAction::SynthCmd`. `SelectClip`, `SelectScene`,
  `ScatterPad`, `MidiClock`, `TransportStart`, `TransportContinue`, `TransportStop`
  are dropped → external MIDI cannot select clips/scenes, trigger Scatter, drive the
  master clock, or start/stop transport.
- SysEx handling (`midi_din.rs:238+`) is identity + debug console only (see G2.1).
- No `Edit Note` gate (manual: allow external notes into steps during step editing)
  and no `Rx` 1.80 per-CC motion-recording filters.

## Required behavior

1. Build `MidiRouterConfig` from the live `SystemConfig` **per message** (cheap copy),
   and pass the real `selected_track` from `UiState`.
2. Apply every routed action:
   - `TransportStart/Continue/Stop` → `Sequencer::start/stop` (gated by
     `RX Start Stop` / `RX Start USB` per port).
   - `MidiClock` → `MasterClock::ext_clock_pulse(port_is_usb)` (24 PPQN) and the
     96 PPQN sequencer advance path (G3.1).
   - `SelectClip` → `Sequencer::queue_clip` at the next master-cycle boundary.
   - `SelectScene` → `Sequencer::queue_scene` (applies on next master clock,
     manual §Saving and Recalling a Scene).
   - `ScatterPad` → `ScatterEngine::pad_press/pad_release` (gated by `RX Scatter`).
3. Per-track `Tx` gating on the RX side is out of scope (G2.4), but RX must respect
   `Rx` flags: pitch bend, channel pressure, and the 1.80 CC list, forwarding only
   enabled parameters, and feeding motion recording (G3.10).
4. Port semantics: MIDI IN (DIN) and USB MIDI are separate ports; `RX Start Stop`
   applies to DIN, `RX Start USB` to USB; `Control Rx` applies to both; auto-channel
   must not double-trigger a track whose own channel also matches (existing rule —
   keep it).
5. `Edit Note`: while a step-edit screen is open (G5.6), route incoming notes to the
   edited step instead of performance, per manual.

## Acceptance gates

- [ ] Host: config matrix test — for each `SystemConfig` (channels 1–16, control CH1–16,
      auto CH off/1–16, scatter off/on) assert the exact action list.
- [ ] Host: auto-channel + own-channel overlap on the same channel emits exactly one
      `NoteOn`.
- [ ] Device: DIN MIDI clock from a drum machine at 120 BPM drives the step LEDs at the
      right rate with `Sync Src: MIDI`; Start/Stop from the host starts/stops playback.
- [ ] Device: PC 3 on Control Channel selects scene; bank-LSB 32 CC + PC selects scenes
      49–64 region correctly; notes 60–75 trigger Scatter pads 1–16 with `RX Scatter: ON`
      and do nothing with `OFF`.
- [ ] Device: `MIDI Rx Auto Channel: CH5` routes to the currently `TRACK SEL`-ed track
      (change tracks mid-session and confirm retargeting).
