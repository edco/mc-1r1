# Task G2.4 — MIDI / USB Transmit Side (Sync Out, Tx Flags, Control Tx, Thru)

- **Severity:** P1
- **Relates to:** Phase 2 (transmit is not covered by 2.1–2.3) → incremented ID
- **Depends on:** G2.2, G1.5
- **Blocks:** G6.2, G8.1
- **Files:** `core0/src/midi_din.rs`, `core0/src/usb.rs`, `core0/src/app.rs`, `shared/src/midi_parse.rs`
- **Spec sources:** manual §Track Operations → MIDI (`TxMIDI Out`, `TxUSB`, `Tx Note`,
  `Tx CC`, `Tx PC`, `Tx FILTER/MOD/FX CC Number`), §Editing a Clip's Settings (`Tx PC`
  + bank MSB/LSB), §System Settings → MIDI (`Sync Out`, `SyncOut USB`, `Control Tx
  OUT`, `Control Tx USB`, `Soft Thru`, `USB Thru`), §Saving and Recalling a Scene

## Gap in current code

The transmit plumbing exists as two channels (`MIDI_DIN_TX_CH`, `MIDI_USB_TX_CH`,
`midi_din.rs:161-162`) and a helper `midi_tx_clock_event(msg, sync_din, sync_usb)`
(`midi_din.rs:268`), **which has zero callers** (verified by grep). Everything
transmitted today is: identity reply and the SysEx console replies.

Missing behavior:

- **MIDI Clock / Start / Stop generation** — the sequencer emits
  `SeqEvent::MidiClock` / `MidiStart` / `MidiStop` and Core 0 drops them in
  `_ => {}` (`core0/src/app.rs:173`). `Sync Out` / `SyncOut USB` are stored settings
  with no effect.
- **Per-track `Tx Note` / `Tx CC` / `Tx PC`** — no gate exists; knob moves, note
  plays, and clip switches are never transmitted.
- **`Tx FILTER/MOD/FX CC Number`** (`CC0`–`CC119`) — no mapping from panel knob
  actions to CC numbers.
- **Clip `Tx PC`** (with bank select MSB/LSB) on clip change — absent (field is being
  added by G1.5; transmit side is this task).
- **Control-channel scene transmission** (`Control Tx OUT` / `Control Tx USB`) — absent.
- **`Soft Thru`** (MIDI IN → MIDI OUT) and **`USB Thru`** (USB ↔ DIN + internal engine)
  — absent.
- **Active Sensing** — RX is a no-op (`sysex.rs` route); TX is not sent at all
  (stock sends `F8`/`FE` per its own rules).
- Port ownership: DIN TX is Core 0 SCI Ch 6 (TASKS.md minefield) and USB TX is the
  composite MIDI jack in the console profile (`console.rs:227`, 1×1) — see G6.2.

## Required behavior

1. A single **MIDI TX arbiter** task fed by a small ring, with per-destination
   enable gates evaluated per event:
   - clock/transport → `Sync Out` (DIN) / `SyncOut USB`.
   - notes → `tracks[t].midi.tx_out && tx_note`.
   - knob CC → `tx_cc` + the track's `Tx {FILTER|MOD|FX} CC Number`.
   - clip change → `tx_pc` + clip `TxPc` (bank MSB `CC0`, LSB `CC32`, PC), per
     manual §Editing a Clip's Settings.
   - scene change → control channel (bank LSB = bank, PC = scene-in-bank) gated by
     `Control Tx OUT`/`Control Tx USB`.
2. Clock pacing law: 24 PPQN derived from the same master clock as the sequencer
   (never a second timer), and Start emitted after count-in ends (manual §System
   Settings, `Count-In Stp`).
3. `Soft Thru`: forward MIDI IN bytes to MIDI OUT verbatim (unfiltered, no re-parsing).
   `USB Thru`: bridge USB MIDI ↔ DIN, and (per the manual wording) into the internal
   engine without double-triggering G2.2's routing.
4. Bounded TX: gate on `usb::bus_configured()` and use the existing IN-write timeout
   law (TASKS.md minefield `#820`) so an unread host port cannot stall DIN TX.
5. TX census counters (DIN bytes, USB bytes, clock ticks) exposed to the console for
   G8.1 parity captures.

## Acceptance gates

- [ ] Host: golden TX trace tests — given a scripted session (transport start, 8 clock
      ticks, note, knob move, clip change, scene change) assert the exact byte streams
      for each combination of the 6 TX flags.
- [ ] Host: `Tx PC` with bank select emits `CC0`, `CC32`, `PC` in vendor order.
- [ ] Device: DIN OUT into a hardware counter: `Sync Out: ON` yields exactly 24 clocks
      per quarter note at the displayed BPM; `OFF` yields zero.
- [ ] Device: knob move on `[FILTER]` with `Tx FILTER CC Number: CC74` emits CC74 on
      that track's channel; `Tx CC: OFF` suppresses it.
- [ ] Device: `Soft Thru: ON` echoes a DIN-in note to DIN-out; `USB Thru: ON` bridges
      a USB note to DIN and back.
- [ ] Device: unplugging USB mid-playback never stalls DIN TX (10 min soak, counters
      advancing).
