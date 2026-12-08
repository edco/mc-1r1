# Task G5.2 — Real Parameter Editing: `[VALUE]` Value Editing, Paging, Sub-Folders, Screen Frame Model

- **Severity:** P0
- **Relates to:** Task 5.2 (`shared/src/ui/menus.rs`, `ui/browser.rs`, `ui_model.rs`) — same scope
- **Depends on:** G1.3, G5.1
- **Blocks:** every G5.4–G5.7 screen, G3.3, G3.8, G3.9, G3.10, G3.11
- **Files:** `shared/src/ui/menus.rs`, `shared/src/ui/browser.rs`, `shared/src/ui_model.rs`
- **Spec sources:** manual §Basic Operation (the `[VALUE]` dial: “turn to select an
  item, press to enter/confirm, turn to change a value”), §Parameter List
  (per-parameter ranges/labels), §System Settings (`DISPLAY`), §Project Operations

## Gap in current code

**Nothing can edit a value.** The encoder handler
(`ui_model.rs:448-458`) does exactly two things: move the browser cursor, or
`top.item += delta` on the menu stack. The menu frame carries an
`editing: bool` field (`ui/menus.rs:25`, initialized `false` at `:86`) that is
**never read or written anywhere** (grep: single definition + one initializer).
So every screen in the manual that says “turn `[VALUE]` to change the value”
is unimplementable in the current model.

Also missing:

- **No parameter-row model**: `MenuFrame` is a list of strings
  (no `(label, value, descriptor)` rows), so there is no notion of a value,
  its range, its units, its enum set, or its write-back target.
- **No paging**: `ui/browser.rs` shows a single 8-entry page
  (`apply_page(total, window_start, entries)`); the manual’s browsers page
  continuously (and presets sort by number/alphabet, G1.2).
- **No sub-folder navigation**: the manual’s `SAMPLE/` browser shows hierarchical
  folders with the `F:` prefix (Ver.), and `fs.rs` is 8.3-only (G7.1) —
  the browser has no `..` entry, no path stack, no folder-type filtering.
- **No preview**: `[SOUND]` preview (manual: preview a sample/chord/tone) has no
  model (no preview action, no Core 1 preview voice).
- **No soft-key row conventions**: the manual's on-screen conventions
  (`>` markers, `[VALUE]` press = enter, `[EXIT]` = back, `[PROJECT]`-shifted
  `[CLEAR]`, confirmation dialogs for destructive ops) are partly present
  (`ConfirmDialog` exists) but there is no shared screen-frame contract that
  screens build on (title formatting per screen, `T1-01:` prefixes, cursor rules).
- **No filter/tab model**: several screens are tabbed in the manual
  (`NOTE SETTING` with the `ARP` tab, `TRACK SETTING` GEN/EQ/MIDI,
  `TONE EDIT` partial/MFX tabs) — `MenuFrame` has a single stack, no tabs.

## Required behavior

1. **Row model**: `ParamRow { label: [u8; N], value: u16, desc: &ParamDescriptor }`
   + an edit state machine in `MenuFrame` using the existing `editing` flag:
   `[VALUE]` press toggles select/edit; while editing, the encoder changes the
   value by `delta` (with acceleration for wide ranges), clamped to the
   descriptor range; enum parameters wrap; `[ENTER]` commits, `[EXIT]` cancels.
   Commit writes through a `ValueSink` (project, system config, Core 1
   `SetParam`/`SetZenParam`) so screens never touch app internals.
2. **Formatting**: value rendering from the descriptor (units, dB, ms, note
   names, `OFF`, `L64–63R` pan style, `-24.0–+24.0 dB` with one decimal), right-
   aligned in 16 columns; labels come from G1.3 (manual strings, no inventions).
3. **Paging + scrolling** for both menus and browsers (windowed, 8 rows,
   page up/down by pad/`[MEASURE]` per the manual's key conventions) and a
   browser path stack with `..`, `F:` folder entries, type filters
   (`.mpj`/`.mvc`/`.wav`/`.sdz`), and the sort modes from G1.2.
4. **Tabs** in the frame model (`tab: u8`, tab strip label row), used by
   `TRACK SETTING`, `NOTE SETTING`, `TONE EDIT`, `KIT EDIT`.
5. **Preview action** (`UiAction::Preview { kind, ref }`) → Core 1 one-shot voice
   (G4.2 lane with owner `Preview`), with stop-on-leave; used by sample, tone,
   kit, and chord preview (G3.8).
6. **Screen-frame contract**: one `Screen` trait (title, rows, tabs, key handling,
   dirty LCD repaint) so G5.4–G5.7 add screens as data + small handlers; the
   manual’s on-screen text (e.g. `N1 C4 / VEL 100 STA 0 LEN 0.80`,
   `VEL 100 STA 0 / MTE 60 SUB 1/2`, `T1-01: [REC] / STEP 1`) is reproduced
   byte-for-byte in tests.
7. Keep the 16×2 LCD constraints: `display.rs` frame writes, overlay priority
   (errors > confirm > peek > screen), and no per-frame `format!` allocations
   (the UI is `no_std`, fixed buffers).

## Acceptance gates

- [ ] Host: encoder state machine — select item, enter edit, ±delta, clamp at
      min/max, enum wrap, commit/cancel; the same sequence applied to a
      descriptor at each packing (7-bit, `+64`, 2-nibble, 4-nibble) round-trips.
- [ ] Host: formatting golden tests for every descriptor unit (dB with decimals,
      ms, Hz, note values, pan `L64–63R`, `OFF`, `TIE`, `inf:1`) at min/max/default.
- [ ] Host: paging tests — 100-entry browser pages correctly, `..` and `F:`
      navigation, filter hides non-matching extensions, sort modes stable.
- [ ] Host: 24-row screen renders within 16×2 with the manual's exact strings
      (fixture list of screen snapshots).
- [ ] Device: `SYSTEM` settings edit end-to-end (`Pad Trg Sens`, `Batt Type`,
      `DISPLAY`, `Load Proj`) and the value survives reboot (G5.3 persistence).
- [ ] Device: browser paging through 60 `.mpj` files with subfolders, preview a
      `.wav` with `[SOUND]`, and `[EXIT]` backs out one level at a time.
- [ ] Static: `editing` is read and written (the “unused field” smell is gone),
      and no `MenuFrame` string is built by ad-hoc `format!` in app code.
