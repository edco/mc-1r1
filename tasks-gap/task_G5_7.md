# Task G5.7 — Shortcut-Key Parity, Demo Mode, DISPLAY Settings, LCD Icon Overlay

- **Severity:** P2
- **Relates to:** Task 5.1/5.2 (UI layer) — new increment inside phase 5
- **Depends on:** G2.3 (icons), G5.2 (frame contract)
- **Blocks:** G8.2 (parity checklist item)
- **Files:** `shared/src/ui_model.rs`, `core0/src/display.rs`, `core0/src/panel.rs`, `shared/src/ui/screens_global.rs`
- **Spec sources:** manual §Complete List of Shortcut Keys (the full table),
  §System Settings (`DISPLAY`, `Demo Mode`), §Bottom Panel (battery banner),
  `mc-1r1/DISPLAY.md:554` (icon wire commands `0x40 | (k << 3)` + 8 B) and
  `:467` (shadow state word `0x6002_82F0` dirty-mask bits)

## Gap in current code

The manual’s shortcut table (the “Complete List of Shortcut Keys” section,
~60 rows including Ver. 1.30–1.80 additions) is **not implemented as a table**
in code: key handling in `ui_model.rs::on_key_down` is a hand-written chain of
`if`/`match` arms over a handful of combinations
(`[SHIFT]`, `[EXIT]`, `[TEMPO]`, the 4-knob chord at `:495`, `[MEASURE]` pairs,
pad-mode keys, pads). Everything the table specifies that isn’t in that chain
(Duplicate Measure, NOTE UTILITY entry, CHORD DESIGNER, COPY, FIRST/LAST STEP,
MOTION entry, scene chain, `Undo/Redo` (present), `[SHIFT]`+`[●]` quantize,
project lock, storage-mode gesture, `Load Proj`, preview keys, `Edit Note`)
is unreachable.

Also:

- **No icon layer.** `display.rs` (273 lines) writes 16×2 text, contrast,
  backlight. The icon family from `DISPLAY.md:554` (`0x40|(k<<3)` + 8 bytes,
  dirty-mask bits 8..15 for icon rows) has **no writer** → no lock marker,
  In-Use marker, `REC` marker, `NEXT` indicator, `!!CAUTION!! BATTERY LOW`
  presentation (G2.3 owns the battery logic; the icons live here).
- **Demo mode** is stored (`SystemConfig`) and unused (G2.3 owns the LED
  choreography; the UI must show the state and cancel it).
- **DISPLAY** screen (contrast, LED brightness/glow, backlight) has no view
  (G5.4 lists it; the values exist in `SystemConfig`).
- Overlay arbitration is ad-hoc: `show_overlay` (`ui_model.rs:746,762,775`) with
  fixed ms, and `ui/errors.rs` has its own `OVERLAY_MS` — no priority model,
  so a peek can hide an error.

## Required behavior

1. **Shortcut table as data**: a `const SHORTCUTS: &[(keys, ctx, action, label)]`
   table mirroring the manual’s rows (including version-gated entries),
   interpreted by one resolver in `ui_model.rs` (context = current view / pad
   mode / track kind / recording state). Delete the ad-hoc chain in favor of
   table lookup, and make the resolver host-testable.
2. **Coverage test as the contract**: a generated host test that walks the
   manual’s table (checked in as a fixture:
   `shared/tests/fixtures/shortcuts.md` → parsed list) and asserts every row
   resolves to a non-`Unassigned` action, with an explicit allowlist of
   rows deferred to other tasks (each row names its task, e.g. G3.11, G3.9).
3. **Icon layer**: `display.rs::write_icons(&[[u8; 8]; N])` + shadow-state
   dirty mask (text bit 0, contrast bit 2, icon rows bits 8..15, full flush
   bit 3), glyph table (lock, in-use, `REC`, `NEXT`, caution, metronome,
   recording-arm, scene-chain, low-battery), and the icon state derived from
   project/seq state (single owner: `UiOut` LED/icon commands).
4. **Overlay priority model**: `Error > Confirm > ModeChange > Peek`, each with
   the vendor’s duration (errors 1500 ms from `ui/errors.rs`, `KNOB ASSIGN`
   10 000 ms as today, peeks 500 ms), and a queue that never drops an error.
5. **DISPLAY settings screen** (G5.4 owns the screen; this task owns the
   device-side application: contrast register, LED brightness/glow into the
   100-channel LED stream, backlight duty) and **demo mode** state reporting
   (idle timeout, cancel on key, LED glow use).
6. **`Edit Note` / lock / preview keys**: the project lock toggle
   (`[PROJECT]`+lock key per manual) writing the lock flag (icon, G2.3) and
   gating destructive operations, and preview keys routing to G5.2’s preview
   action.

## Acceptance gates

- [ ] Host: the shortcut fixture (manual table) has **zero** unresolved rows
      outside the documented allowlist (allowlist entries must carry a task id).
- [ ] Host: icon dirty-mask model — a state change sets exactly the rows it
      should (text-only change leaves icon rows clean, and vice versa),
      matching the vendor shadow-bit semantics.
- [ ] Host: overlay priority — an error during a peek is visible for its full
      1500 ms; two errors coalesce deterministically.
- [ ] Device: walk the manual’s shortcut table top to bottom on hardware,
      recording the result of each row (this becomes the G8.2 checklist section).
- [ ] Device: lock icon appears/disappears with the lock flag; `REC` marker
      shows while armed; `NEXT` marker shows the queued clip; battery banner
      uses the caution icon (G2.3).
- [ ] Device: `DISPLAY` edits (contrast/LED bright/glow/backlight) take effect
      live and persist; `Demo Mode: 1min` runs and cancels on the first key.
