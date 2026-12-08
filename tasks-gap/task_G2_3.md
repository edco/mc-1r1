# Task G2.3 — Panel & LCD Depth: Sensitivity, Velocity, Icons, Battery, Demo, Storage Gesture

- **Severity:** P1
- **Relates to:** Task 2.3 (`panel.rs`, `display.rs`, `main.rs`, `console.rs`) — same scope
- **Depends on:** 2.3, G1.5
- **Blocks:** G3.12, G5.4, G5.7, G7.4
- **Files:** `core0/src/panel.rs`, `core0/src/display.rs`, `core0/src/power.rs`, `core0/src/main.rs`
- **Spec sources:** manual §Top Panel, §Bottom Panel (battery), §System Settings
  (`Pad Trg Sens`, `DISPLAY`, `Batt Type`), §Making Note Mode Settings (`Pad Velo`),
  §Maintenance & USB Storage Mode; `mc-1r1/DISPLAY.md:554` (icon wire family
  `0x40|(k<<3)` + 8 B, CG-RAM `0x6000_703C/7060`) and `:467` (shadow word
  `0x6002_82F0`: dirty mask bit0 text, bit1 cursor, bit2 contrast,
  bits 8..15 icon rows, bit3 full-flush)

## Gap in current code

- **`Pad Trg Sens` (10–200) is not applied.** `SystemConfig.pad_trig_sens` exists
  (`synth_state.rs:1056`) and the panel reports raw hits; nothing debounces/weights
  retrigger, so pad double-trigger behaviour is uncontrolled.
- **`Pad Velo` (1–127 sensitivity curve, or fixed value) is absent.** `PanelEvent::PadPress
  { pad, velocity }` (`panel.rs:141-143`) passes the raw 8-bit value straight through
  (`ui_model.rs:721`).
- **LCD has text only.** `core0/src/display.rs` (273 lines) sends 16×2 text frames,
  contrast, backlight. `mc-1r1/DISPLAY.md:554` documents the icon family
  (`0x40 | (k << 3)` + 8 B, CG-RAM cells `0x6000_703C/7060`, 8 glyphs) and `:467`
  the shadow word `0x6002_82F0` (dirty mask bits 8..15 = icon rows) —
  **no icon writer exists**. The manual needs icons for the
  project **lock** marker, sample **In-Use** marker, `REC` marker, `NEXT` clip
  indicator, and `!!CAUTION!! BATTERY LOW` presentation.
- **Battery**: `power.rs` (123 lines) handles rails and reads supply state, and
  `BattType` is stored, but no `BATTERY LOW` banner, no NiMH vs alkaline threshold
  curve (Ver. 1.80 `Batt Type`), and no auto-shutdown ladder tie-in.
- **`Demo Mode`** (`OFF`, `1min–10min` idle LED demo) is stored and unused.
- **USB Storage Mode gesture**: MSC is entered from the console, not by holding
  `[PROJECT]` while powering on (manual: `STORAGE MODE` displayed).
- `LED Bright` / `LED Glow` / `Backlight` are plumbed to the LED TX channel; verify the
  glow level applies in the idle path (used by demo mode).

## Required behavior

1. `panel.rs`: apply `pad_trig_sens` as a retrigger window/velocity gate. The
   pad/velocity packets decode from the sub-CPU stream already (`panel.rs`,
   `App1_Main 0x0101_2F5C`, `PanelEvent::PadPress` = raw 8-bit velocity),
   but the vendor **sensitivity curve is not located** in the dump — measure it
   on a stock unit (G8.2 rig) and encode it as a table, recording the probe
   result G8.3-style. Then map
   `Pad Velo` (fixed value or 1–127 curve) into the note velocity sent to Core 1.
2. `display.rs`: add `write_icons(&[[u8; 8]; N])` implementing `0x40|(k<<3)` + 8 B, a
   dirty-mask model matching the vendor shadow (`bit0` text, `bit2` contrast,
   bits 8..15 icon rows, `bit3` full flush), and an icon glyph table for lock /
   in-use / REC / NEXT / caution.
3. `power.rs`: implement `BattType` discharge curves → `BATTERY LOW` overlay
   (`!!CAUTION!!  / BATTERY LOW`, manual §Bottom Panel), then the existing
   auto-shutdown path; keep the `0x424C_405C`/`0x424C_4060` power-cut ownership law
   (TASKS.md minefield: owned strictly by `power.rs`).
4. Idle-time **demo mode** per `Demo Mode` setting: LED/pad choreography after the
   idle timeout, cancel on any panel event.
5. Power-on gesture: sample `[PROJECT]` state during boot; if held, enter MSC
   (`msc::set_storage_mode(UsbMsc)`) and display `STORAGE MODE` (reuse `msc.rs`,
   `fs.rs` arbitration).
6. Honor `Load Proj: INIT` at boot (needs G1.1 factory seed) and `LAST`
   (`SystemConfig.last_project`).

## Acceptance gates

- [ ] Device: hard pad hits with `Pad Trg Sens: 200` produce single triggers; at `10`
      fast re-hits register individually (probe counter print on LCD row 2).
- [ ] Device: `Pad Velo: 1` → velocity 1 notes; `Pad Velo: 127` → velocity 127;
      mid values produce a monotonic curve.
- [ ] Device: lock icon appears in the top-right when the project is locked, and
      disappears on unlock; sample browser shows the In-Use icon.
- [ ] Device: with `Batt Type: NiMH` and a bench supply pulled below the NiMH
      threshold, `!!CAUTION!! BATTERY LOW` appears earlier than with `ALKL`.
- [ ] Device: power-on holding `[PROJECT]` mounts the SD card as USB storage and the
      LCD shows `STORAGE MODE`; releasing and rebooting returns to firmware mode.
- [ ] Device: `Demo Mode: 1min` starts LED demo after 60 s idle; any key stops it.
