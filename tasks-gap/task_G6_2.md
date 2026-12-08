# Task G6.2 — USB MIDI: Jack Count, Per-Port `TxUSB`, USB Thru, SysEx Routing Policy

- **Severity:** P1
- **Relates to:** Task 2.1/2.2 (MIDI layer, USB side) — new increment inside phase 6
- **Depends on:** G2.2, G2.4
- **Blocks:** G6.1 (composite device sharing), G8.1 (MIDI TX captures)
- **Files:** `core0/src/console.rs`, `core0/src/midi_din.rs`, `core0/src/usb.rs`
- **Spec sources:** manual §System Settings → MIDI (`TxUSB`, `RX Start USB`,
  `SyncOut USB`, `USB Thru`, `Control Tx USB`), §Track Operations → MIDI
  (`TxUSB` per track), §Complete System Audio & USB Routing (USB-MIDI jacks),
  `mc707-toolbox/docs/MC707-SYSEX.md` (device/model bytes over USB)

## Gap in current code

The composite device exposes **one 1×1 USB-MIDI jack**
(`console.rs:227`: `MidiClass::new(&mut builder, 1, 1, 512)`), and the
firmware’s USB-MIDI path is used only by the SysEx debug console.

Missing:

- **Jack topology**: the stock device presents multiple virtual cables/jacks
  (DIN IN/OUT bridging + internal engine); mc-1r1 has 1 cable in / 1 out.
- **No USB MIDI RX into the router**: the router runs on the DIN port
  (`core0/src/midi_din.rs`), so `MIDI Rx Auto Channel`, `Control Rx`,
  `RX Start USB`, `RX Scatter` do not apply to USB messages.
- **No USB MIDI TX**: `MIDI_USB_TX_CH` exists (`midi_din.rs:160`) and
  `midi_tx_clock_event(msg, sync_din, sync_usb)` (`:268`) exists,
  **both with zero callers** (G2.4) — no `TxUSB`, no `SyncOut USB`,
  no `Control Tx USB`.
- **No `USB Thru`** (USB → DIN + internal engine, per manual, without
  double-triggering).
- **SysEx policy**: USB carries the debug tunnel (`F0 7D 4D 31 …`,
  `usb_audio_desc::SYSEX_DBG_HDR`), but there is no policy separating
  the debug tunnel from Roland identity/RQ1/DT1 traffic (G2.1) and no
  rule for SysEx over the MIDI cable vs the vendor bulk MIDI endpoint
  (profile 2 uses bulk MIDI, `0x03`/`0x84`, which has different framing).
- **No flow control policy** for a full USB MIDI IN endpoint (dropping policy,
  no stall), and no handling of HS bulk framing in profile 2.

## Required behavior

1. **Topology**: build the USB-MIDI class with the stock jack map
   (named jacks: `MC-101 DIN IN`, `MC-101 DIN OUT`, `MC-101 Internal`,
   verified against a stock enumeration in G8.1/G8.2) and per-cable direction;
   on profile 2, use the vendor bulk-MIDI interface framing.
2. **RX**: route USB-MIDI bytes through the **same** `MidiRouter` as DIN, with
   `port = Usb`, so per-port gates apply (`RX Start USB` vs `RX Start Stop`,
   `Control Rx`, `RX Scatter`, auto-channel) (G2.2), and the SysEx service
   (G2.1) is reachable over USB.
3. **TX**: feed `MIDI_USB_TX_CH` from the TX arbiter (G2.4) with the per-track
   `TxUSB` gate, `SyncOut USB`, `Control Tx USB`, and clip `Tx PC`;
   bounded by `usb::bus_configured()` and the IN-write timeout law.
4. **`USB Thru`**: bridge USB → DIN (and optionally → internal engine), with
   echo suppression so a host on the same bus is not fed its own messages and
   G2.2 routing is not double-applied.
5. **SysEx policy**: one demux — debug tunnel (`F0 7D 4D 31`) → console;
   Roland `F0 41 <model> …` → SysEx service; identity → reply; everything else
   → drop with a census counter (no silent queue growth).
6. **Timestamping**: use USB-SOF/HS microframe time for RX timestamps
   (the sequencer’s external-sync path, G3.1, needs sub-millisecond stamps);
   document jitter (measure at 24 PPQN over USB).

## Acceptance gates

- [ ] Host: router tests per port (DIN vs USB) for every `SystemConfig`
      combination — `RX Start USB` gates USB Start/Stop only, etc.
- [ ] Host: TX arbiter tests — the same scripted session produces the DIN and
      USB byte streams with independent gates (G2.4 fixtures).
- [ ] Host: SysEx demux tests (tunnel vs Roland vs identity vs garbage),
      incl. fragmented frames and the bulk-MIDI profile framing.
- [ ] Device: a DAW/hardware host over USB: sees the stock jack names, plays the
      engine (with `MIDI Rx Auto Channel` applied), receives clock/notes/PC
      per the `TxUSB` flags, and `USB Thru: ON` bridges to DIN.
- [ ] Device: the MC707-Toolbox web editor over USB MIDI (G2.1 gate) and
      the debug console over the tunnel both work on the same connection.
- [ ] Device: 24 PPQN clock over USB for 10 min — no drift/loss (count clocks),
      and unplugging mid-stream does not stall DIN TX or Core 0.
