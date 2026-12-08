# Task G8.4 — Panel Wire-Protocol Census & Completeness Audit

- **Severity:** P0
- **New phase:** Phase 8 (parity harness, bench probes, open RE items)
- **Relates to:** Task 2.3 (`core0/src/panel.rs`, `core0/src/display.rs`) — the
  protocol surface underneath it
- **Depends on:** — (static census; runs any time)
- **Blocks:** G2.3, G3.12, G5.7, G7.4 (all panel-consuming tasks get their
  completeness argument from here)
- **Files:** new `mc-1r1/docs/PANEL_PROTOCOL.md`, `core0/src/panel.rs`,
  `core0/src/display.rs`, `mc-1r1/DISPLAY.md`
- **Spec sources:** `App1_Main_decrypted.bin` census anchors cited below;
  `mc-1r1/DISPLAY.md` §shadow/wire sections; manual §Top Panel, §Bottom Panel,
  §Pad Operations, §Complete List of Shortcut Keys

## Why this is P0

The panel sub-CPU (STM32G0) is vendor firmware on every shipping device (users
flash the vendor C1A, which carries `DD010_pnl/App_Panel.bin`), and it is
**out of scope for reimplementation**. That makes the wire protocol the
**entire** panel obligation: every product input (keys, pads, encoders, pots,
power-on gestures) and every product output (LCD text, icons, CG-RAM glyphs,
100-channel LED matrix, contrast) crosses exactly one serial channel
(SPI/SCI Ch 4, `0x4002_2000`, 115200 baud). A missed wire command is invisible
to the manual, invisible to host tests, and surfaces as a dead key or dark LED
on a user's device — the exact residual risk class the project accepts, so
this is the one input surface that must be audited **exhaustively, not
empirically**.

## What already exists (verified)

- `core0/src/panel.rs` header documents the bring-up contract from App1_Main:
  pinmux (`0x6001_B074`), sub-CPU reset sequence (`0x600A_9E1E..9E3A`:
  NRST/BOOT0, 10 ms + 300 ms), Ch 4 config (`0x601D_0378`, desc
  `[0xB301, 0x0000, 0x0803, 0x030C, 0x2000]`), boot init TX command list
  (`0x6004_7EDE..7EEA` → `0x600A_0918`: `[0x80,0x28,0x00,0x26]`,
  `[0x80,0x20,0x00,0x0D]`, `[0x80,0x0C,0x00,0x00]`, `[0x80,0x14,0x00,0x00]`).
- RX decoder models `App1_Main 0x0101_2F5C` with branches
  `1,2,3,4|10,7|8,0x0B,0x0C` and `_ => None` (`panel.rs:427-470`); RX framing
  from `0x0102_41B4`: 4-byte binary packets (bit 7 set) **or** a 10-byte
  Roland SysEx `F0 41 60 00 <msb> <b0..b3> F7`.
- `mc-1r1/DISPLAY.md` documents the TX families piecemeal: text, icons
  `0x40|(k<<3)` + 8 B (`:554`), CG-RAM writes (`0x6000_703C/7060`), LED matrix
  `0x80|(col + row*64)` + 8 B/row (`0x6000_70A6`), contrast
  `0x70|lo, 0x54|hi2` (`0x6000_70D4`), command template word `0x6002_82F8`,
  shadow state word `0x6002_82F0` (`:467`: dirty mask bit0 text, bit1 cursor,
  bit2 contrast, bits 8..15 icon rows, bit3 = full-flush/led), wake byte
  `0x26` (`:534`), and the update-mode banner strings (the vendor's
  `==== update ====` path).
- `xtask` logs LCD/LED wire traces; `console.rs` exposes them.

## Gap in current code

1. **No exhaustiveness argument.** The census claims in `panel.rs`/`DISPLAY.md`
   are spot-verified, not branch-complete. The vendor RX decoder's switch and
   the vendor TX writer's dispatch must be enumerated **branch by branch** and
   shown to equal (or supersede) what `panel.rs`/`display.rs` implement.
   Today's `_ => None` silently drops anything unmodelled — the census must
   prove there is nothing to drop.
2. **TX families are scattered, not tabulated**: the full command-byte space
   (`0x26` wake, `0x40|(k<<3)` icons, `0x70/0x54` contrast, `0x80` LED rows,
   `0xC0` DDRA rows, cursor, init template) needs one table: byte pattern →
   writer census address → effect → shadow-mask bit → product feature.
3. **RX semantics unproven**: the SysEx-from-panel packet is **decoded nowhere**
   in `panel.rs`; its meaning (panel firmware version? bootloader request?
   storage-mode gesture?) is unknown. The `held_mask` gate `id8 <= 0x25`
   (38 buttons) needs its vendor justification. Cmd `7/8` vs `4/10` pot
   encodings need per-ID mapping (which physical knob/fader/swipe is which ID).
4. **Timing/flow law undocumented**: TX queue pacing (Ch 4 gate
   `[0x4002_2C18] ≤ 0x3C` / RX probe `[0x4002_2C18] < 0x40` at
   `DISPLAY.md:487`; write byte to `0x4002_2C08`, wait `[0x4002_2C04]`
   bit31 then bit30 — `DISPLAY.md` §6.3 minimal-replication recipe),
   wake/backlight sequence `0x6000_6F60(contrast)` with boot contrast
   `0x26` (`DISPLAY.md:493`), LED-stream refresh cadence,
   RX packet inter-arrival limits, and the boot handshake window between
   sub-CPU reset (300 ms) and the first accepted command.
5. **No product mapping table**: manual key list → button IDs → `PanelEvent`
   → app handler; pad IDs → pad maps (G3.12); pot IDs → `KnobTarget`
   (G5.1); LED channels → the 100-channel semantics (LEDs + 16 pads × RGB?).
6. **Version/handshake queries unknown**: whether App1 ever queries the panel
   MCU (version string, display type, calibration) is uncensused.

## Required behavior

1. **Census pass (Ghidra, `App1_Main_decrypted.bin`)**:
   - RX: walk the full decoder at `0x0101_2F5C` **and** its framing layer
     `0x0102_41B4`: every case, every field extraction, every side effect
     (SysEx-from-panel path, `held_mask` law, any rate limiting).
   - TX: find the single writer/queue used by all panel commands (Ch 4
     gate/doorbell law above), enumerate every caller family, and record the
     command byte construction sites.
   - Shadow state: map every read/write of `0x6002_82F0` bits and the
     `0x6002_82F8` template to a command family — this partitions the output
     space and closes the TX side.
2. **`docs/PANEL_PROTOCOL.md`** (deliverable):
   - RX table: `cmd` value → fields → product meaning → vendor address →
     mc-1r1 status (implemented / missing / intentionally dropped **with
     evidence**).
   - TX table: command family → byte format → writer addresses → shadow bit
     → product meaning → mc-1r1 status.
   - Handshake & timing section: boot sequence, reset timings, flow-control
     law, refresh cadence, power-on-gesture sampling window (`[PROJECT]` held
     during power-on → `STORAGE MODE`, G7.4).
   - Completeness proof section: the two exhaustive lists (RX switch branches,
     TX writer callers) with the statement that mc-1r1 covers all of them,
     each row citing its census address — mirroring the census-citation law
     used in `mmio_register_map.md`.
3. **Close mc-1r1 against the tables**: implement missing RX decodes (at
   minimum the 10-byte panel SysEx, once decoded) and any missing TX families;
   replace silent `_ => None` drops with a counted census counter
   (logstream, G8.2) so an unmodelled panel command is visible on-device
   instead of silent.
4. **Freeze test**: a host fixture (recorded vendor traffic log from the
   xtask panel trace) decodes through `panel.rs` with zero unmodelled
   commands; the TX plan for a scripted UI frame matches the vendor trace
   byte-for-byte (the G8.1 `display/` category consumes this).

## Acceptance gates

- [ ] Doc: `docs/PANEL_PROTOCOL.md` RX/TX tables + timing + completeness
      proof; every row cites a census address; no row marked INFERRED without
      a G8.3 probe ticket.
- [ ] Census: RX switch branch count == table row count (vendor decoder),
      TX writer caller list == TX family list; reviewed and recorded in the doc.
- [ ] Host: recorded vendor traffic fixture decodes with 0 unmodelled
      commands; scripted-frame TX plan matches vendor trace.
- [ ] Device: every button, pad, encoder, pot, and fader on the panel
      produces its mapped `PanelEvent` (walk all IDs, log it into G8.2 §5);
      all LED channels and LCD icons light from the TX table.
- [ ] Device: 10× power-on with `[PROJECT]` held / not held behaves per
      G7.4; an unmodelled RX command raises a visible console counter (inject
      via the panel-SysEx path once decoded).

## Progress log

- **2026-12-08, census pass complete → `docs/PANEL_PROTOCOL.md`.** RX
  switch branch-complete (13 branches, kinds 5/6/9 + default proven dead;
  status-code map 0x81/82/84/8A/8C/8D/8F/90/9D; 38-bit held set proves
  `held_mask ≤ 0x25`; pad velocity = `VelocityCurveEval 0x0102_5E68` +
  136-entry flag table `0x2001_7D88`). Framing = DMA IRQ dispatch
  (`IrqDispatchPoll 0x0102_41B4`, callback vectors `0x60A8_5E00[n]`, ack
  bits). SysEx RX law fully decoded: collector `0x0101_356A` (arm/append/
  cap 0x1FF/F7-flush) → dispatch `0x0101_46F4` (0x41/0x7E/0x7F) →
  Record-A parse `0x0101_4500` (checksum `sum&0x7F==0`, kinds 0x11/0x12)
  — the 10-byte panel packet is a Record-A read on device `0x60`
  (semantics = probe P3; panel-side census found no SysEx analogue in the
  T8 family firmware, so P3 is probe-only — PANEL_PROTOCOL §8). Negative proof: `0x6000_6F00..710A` is the
  audio-stream subsystem; `0x600A_0918` is the MIDI-out builder family
  (9 `MidiEvent*` callers), not panel TX. TX families partition onto the
  shadow-mask bits 1:1 (§4/§7). Open: implement collector + Record-A in
  `panel.rs`, counted drop counter, probes P1–P5.
- **2026-12-08, panel-side census (T8 `App_Panel.bin` reference).** The
  MC-101 panel firmware is not in any package on disk (`extracts/` = C0A/
  C0C/C1A/C1C/sector0; panel flashed separately) → T8 `DD010_pnl` v1.010001
  (STM32 Cortex-M0+, 20,532 B) censused as the family reference: capstone
  recursive-descent, 8,858 insns, 90.1 % coverage, 445 fns. Law confirmed
  at origin: USART1 `0x4001_3800`+DMA host link; 7-bit-clean word builders
  (`0x8002A24/0x8002A46` insert/clear = kind+id+value packing == `panel.rs`
  decode); 14-entry kind-indexed dispatch table @flash `0x0800_0088`
  (live cmds 1/2/9, NOPs 3–8/10, null 0/11–13) mirroring the Core-0
  receiver switch; panel = MIDI controller engine (status insert
  0x80029F8/0x8002A10, velocity-curve lookup 0x80000F4). **No SysEx in
  panel family code** (zero 0xF7, no F0 41) → P3/P1/P2/P4/P5 stay probe-
  gated with negative evidence recorded. Census → `PANEL_PROTOCOL.md` §8.
