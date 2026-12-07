# Task 5.2 — Edit, Utility, Browser & Error Screens (`[SHIFT]` Menus)

- **Files:** `mc-1r1/shared/src/ui_model.rs` (or split `mc-1r1/shared/src/ui/{mod.rs, menus.rs, browser.rs, errors.rs}` — every file declared in `lib.rs`), `mc-1r1/shared/src/synth_state.rs` (`SystemConfig` struct)
- **Depends on:** Task 1.3 (ZEN-Core Tone/Kit/MFX/Project param schemas), Task 3.1 & 3.2 (sequencer/motion/Scatter), Task 3.3 (`.mpj`/WAV/SMF formats), Task 5.1 (core `UiState`, dirty 2×16 LCD, transient overlays, `LedCmd`, `held_keys`)
- **Vendor Oracle:** `DrawCreateMotionPage` (`0x6007_9E6A`), `MetronomeKeyToggleSvc` (`0x6003_9350`), `FactoryRstConfirmThunk` (`0x6006_9D..` in `0x6006_94F8..0x6006_B363`), `PatDispWrongTrkMsgSvc` (`0x6009_E358..0x6009_F95F`), `MsgCmdDispatchSvc` (`0x6001_DA18` error/browser gates)
- **Reference Specs:** `manuals/roland_mc_101_reference_manual_firmware_specification.md` (§"Project Operations", §"Track Operations", §"Importing & Exporting", §"Tone, Drum, and Looper Track Editing", §"Editing a Clip's Settings", §"Tempo Settings & Metronome", §"UTILITY", §"Error Message List", §"Effect Parameters")

---

## Goal 1 — Sound/Track Edit & Clip/Measure/Motion/Copy Menus

### Vendor Ground Truth & Pitfalls
- **Navigation Law (all 2×16 MC-101 menus):**
  - `[VALUE]` encoder scrolls menu item or edits value; `[ENTER]` (`0x11`) enters submenu / confirms; `[EXIT]` (`0x10`) backs up one level (or cancels confirm dialog); `MEASURE [<]/[>]` (`0x03`/`0x04`) steps categories/tabs (e.g. `COM -> OSC1..4 -> FILTER -> ENV -> LFO -> MATRIX -> EQ`).
  - Confirm dialogs (`FactoryRstConfirmThunk` `0x6006_9Dxx`): Row 0 = question (`"Factory Reset?  "`), Row 1 = `"Exit:N Ent:Y    "`. Always gate destructive operations (`CLEAR`, `DELETE`, `FORMAT`, `FACTORY RESET`) behind this exact 2-line confirm pattern.
- **Sound / Track Edit (`[SHIFT] + [SOUND]` `0x0B`):** dispatches strictly by active track's `TrackKind` (wrong-type shortcuts emit `"Wrong TrackType!"` for 1500 ms per `PatDispWrongTrkMsgSvc`):
  - **TONE (`TONE EDIT`):** `TONE SETTING` (quick params), `MFX` (`Type 00..90+v1.80`, 32 params, `MFX CTRL`), **Ver. 1.80 4-Partial Editor** (`COM`, `OSC 1–4`, `OSC MOD 1–2 / 3–4`, `FILTER`, `ENV FILTER/AMP/PITCH/COM`, `LFO 1/2`, `MATRIX 1–4`, `VELOCITY SENS`, `EQ 1–4`), plus `RANDOM TONE` (`PAD [NOTE] -> [VALUE]`).
  - **DRUM (`KIT EDIT MENU`):** `KIT SETTING`, `MFX`, `PAD CTRL` (per-pad level, pan, pitch, decay, filter, mute group, sends, WMT1–4 wave), `PAD EQ` (per-pad 3-band EQ), `COMP 1–6` (`DRUM + COMP` 6-bus compressor).
  - **LOOPER (`LOOPER MENU`):** `SETTING` (playback gain, pan, pitch chrom/fine/shift, reverse, time-stretch), `SAMPLE EDIT` (start/end/loop/BPM/length), `EFFECT` (Looper MFX).
- **Track Settings (`[SHIFT] + TRACK SEL [1..4]`):** 3 tabs — `GEN` (Track Type, Sound Source `TRACK`/`CLIP`, Audio Insert, Color), `EQ` (3-band Track EQ), `MIDI` (Tx/Rx switches, bank/PC).
- **Clip / Measure / Motion / Copy Menus:**
  - **`[SHIFT] + PAD [CLIP]`:** Clip Settings (Name, Color, Length, Scale, Direction, Shuffle, Next Clip, Looper Clip settings).
  - **`[SHIFT] + MEASURE [<]/[>]`:** Measure Settings (Duplicate, Clear, Insert/Delete measure; Looper clip settings).
  - **`[SHIFT] + PAD [SEQ]`:** `FIRST / LAST STEP` editor. **`[SHIFT] + [●]`:** Recording `QUANTIZE` settings. **`[SHIFT] + PAD [NOTE]`:** Note Mode scale/key/octave/Chord Designer (`[SHIFT]+[FILTER]` in `CHORD` mode) & `NOTE UTILITY` (`[SHIFT]+[FILTER]` in `STEP EDIT`).
  - **`[SHIFT] + [MOD]` (`DrawCreateMotionPage` `0x6007_9E6A`):** Motion On/Off, Smooth/Stepped, `CREATE MOTION` (row table `0x6021_EB38`: parameter lane, start/end step, curve shape), Clear Motion.
  - **`[SHIFT] + [FX]`:** `COPY` menu (Clip, Sound, Phrase, Measure, Tone step in NOTE EDIT, Drum pad in Drum NOTE mode) + `CLEAR`/`DELETE` (`[SHIFT]+[PROJ]+SEL` deletes track).

### Rust Design (`mc1r1-shared/src/ui/menus.rs`, `#![no_std]`, zero `unsafe`)
- Table-driven `MenuPage` / `ParamField` descriptors (no heap allocation, `const` static tables) mapping `(MenuId, tab_idx, item_idx)` -> label (`&'static str`), `ParamKind` (`Bool`, `Enum(&'static [&'static str])`, `RangeI16 { min, max, step, unit }`, `BpmHundredths`, `NoteVal`, `Pan`, `Action`), getter/setter against `(&ProjectState, &Sequencer, &SystemConfig)`, and resulting `UiAction` / `C0Cmd`.
- `MenuStack`: fixed depth-4 stack `[MenuFrame; 4]` (zero alloc) supporting `push`, `pop` (`[EXIT]`), tab step (`[<]/[>]`), scroll/edit (`[VALUE]`), and `ConfirmDialog { title: [u8; 16], on_confirm: UiAction }`.

---

## Goal 2 — Total FX, Scatter Edit & Tempo/Metronome Menus

### Vendor Ground Truth & Pitfalls
- **Total FX (`[SHIFT] + [MULTI FX]` `0x0A`):** tabs `MFX` (Total Multi-FX type `00..90+v1.80`, switch, 32 params, Delay/Reverb send, `MFX CTRL`), `DELAY` (Chorus/Delay type `0..9`, switch, level, rev send, 20 params), `REVERB` (type `0..7`, switch, level, 20 params), `EQ` (5-band Master EQ), `COMP` (3-band Master Comp + Ver. 1.60 per-band GR display).
- **Scatter Edit (`[SHIFT] + PAD [SCATTER]` `0x15`):** per-pad (`PAD 1–16`) & per-step (`STEP 1–16`, v1.80) parameters (Type, Depth, Length, Speed, Direction, Pitch, Gate, Scope `PC/TRK1..N/MIXOUT`, MFX 1/2 trigger) plus global `SETTING` & `MFX 1, 2`.
- **Tempo & Metronome (`[TEMPO]` `0x0F`, `MetronomeKeyToggleSvc` `0x6003_9350`):**
  - Menu items: `BPM` (`40.00..300.00` in 0.01 steps via `[VALUE]`; coarse/fine edit), `MstrScale` (`1/8, 1/16, 1/32, 1/4T, 1/8T, 1/16T`), `MstrStepLen` (`2..128`), `METRONOME` (`ON`/`OFF`).
  - **Direct shortcut (`0x6003_9350`):** Holding `[TEMPO]` (`0x0F`) + pressing `[EXIT]` (`0x10`) toggles Metronome (`EvQ 3/0xBF`) and posts a **`500 ms`** overlay with exact vendor strings `"METRONOME : ON"` (`0x6003_93F8`) / `"METRONOME : OFF"` (`0x6003_93E4`).
  - **Tap Tempo:** `[SHIFT]` (`0x00`) + `[EXIT]` (`0x10`) pressed 3+ times computes rolling average interval -> clamps `40.00..300.00 BPM`.

### Rust Design
- Add `TempoScreen` + `TapTempoCalc { timestamps_ms: [u32; 4], count: u8 }` in `mc1r1-shared/src/ui/menus.rs`.
- Total FX and Scatter menus reuse the same `ParamField` table renderer, dynamically switching MFX/Delay/Reverb parameter names/ranges from Task 4.6's `fx_params` descriptors when algorithm type changes.

---

## Goal 3 — Utility (`SYSTEM`), SD Browser & Vendor Error Messages

### Vendor Ground Truth & Pitfalls
- **`UTILITY` (`[SHIFT] + [FILTER]` `0x0C`):**
  - **`SYSTEM -> CTRL`:** `Knob Mode` (`DIRECT`/`CATCH`), `KnobTrk` (`SINGLE`/`MULTI`), `Pad Trg Sens` (`10..200`), `USBMix` (`PRE T-FX`/`POST T-FX`), `Load Proj` (`LAST`/`INIT`), `Count-In Stp` (`OFF`, `1..128`), `MetPos` (`MIXOUT`/`PRE T-FX`/`POST T-FX`), `USB Drv` (`VENDOR`/`GENERIC`), `D.USB Mixout` (`OFF`, `1..127`), `Batt Type` (`ALKL`/`NiMH`).
  - **`SYSTEM -> DISPLAY`:** `Contrast` (`1..10`), `Backlight` (`1..10`), `LED Bright` (`1..10`), `LED Glow` (`1..10`), `Demo Mode` (`OFF`, `1min..10min`).
  - **`SYSTEM -> MIDI`:** `Sync Src` (`AUTO`/`INT`/`MIDI`/`USB`), `Sync Out`, `SyncOut USB`, `RX Start Stop`, `RX Start USB`, `Track1..N Ch` (`1..16`, parameterized on `NUM_TRACKS`), `Control Channel` (`CH1..16`), `Control Tx OUT`, `Control Tx USB`, `Control Rx`, `MIDI Rx Auto Ch` (`OFF`, `CH1..16`), `RX Scatter`, `Device ID` (`17..32`), `Soft Thru`, `USB Thru`, `Edit Note`.
  - **Maintenance:** `SD CARD FORMAT`, `FACTORY RESET` (`"Factory Reset?  "` / `"Exit:N Ent:Y    "`), `LOOPER OPTIMIZE`.
  - **`PROJECT` (`0x01`) menu:** `LOAD`, `NEW`, `SAVE`, `SAVE AS`, `RENAME`, `DELETE`, `LOCK`, `SETTING` (`COMMON`, `PC IN`, `COLOR`), `SAMPLE DELETE`. Holding `[PROJECT]` briefly displays current project name (v1.02).
- **SD Browser (Pure UI side; async I/O lives in Task 5.3):**
  - Supports directory & file list browsing over fixed-size entry window (16-char scrolling name + type badge) for `/ROLAND/GROOVEBOX/PROJECT/*.MPJ`, `/ROLAND/GROOVEBOX/CLIP/`, `/ROLAND/GROOVEBOX/SAMPLE/*.WAV`, `/ROLAND/GROOVEBOX/MIDI/*.MID`, `/ROLAND/SOUND/*.SDZ`, plus `PRESET` (QSPI0 `RPG69_C0C` factory tones/kits).
  - **Pitfall:** UI state machine MUST NEVER block on SD I/O — selecting a browser source emits `UiAction::BrowseDir(BrowserSource)` / `UiAction::LoadFile(...)` and enters a non-blocking `Busy("Now Loading...")` state until Task 5.3 feeds back `UiInput::BrowserPage(...)` or `UiInput::StorageDone(Result)`.
- **Exact Vendor `SYSTEM` 16-char LCD Labels (byte-verified from `App1_Main` ROM string tables):**
  - `SYSTEM(CTRL)` (`0x6021_9E14`): `"Knob Mode"`, `"Knob Trk"`, `"Pad Trig Sens"`, `"USBMix"`, `"D.USB Mixout"`, `"USB Drv"`, `"Load Proj"`, `"Count-In Stp"`, `"Metro Type"`, `"Metro Lev"`, `"MetPos"` (+ `"Batt Type"`).
  - `SYSTEM(MIDI)` (`0x6021_9F48`): `"Sync Src"`, `"Sync Out"`, `"SyncOut USB"`, `"RX StartStop"`, `"RX Start USB"`, `"Track Ch1"`..`"Track Ch4"` (parameterized up to `NUM_TRACKS`), `"Ctrl Ch"`, `"Ctrl Tx OUT"`, `"Ctrl Tx USB"`, `"Ctrl Rx"`, `"Rx Scatter"`, `"Auto Ch"`, `"Device ID"`, `"Soft Thru"`, `"USB Thru"`, `"Edit Note"`.
  - `SYSTEM(DISP)` (`0x6021_A15C`): `"Contrast"`, `"Backlight"`, `"LED Bright"`, `"LED Glow"`, `"Demo Mode"`.
- **Exact Vendor Error Messages (Reference Manual §"Error Message List", 1500 ms overlay per `PatDispWrongTrkMsgSvc`):**
  - `"Now Playing"`, `"Locked Proj File"`, `"Memory Full!"`, `"Clip Not Found!"`, `"Wrong TrackType!"`, `"Clip Is Exist!"`, `"Optimize Error!"`, `"No SD CARD"`, `"Track Not Found!"`, `"Too Many Looper!"`, `"Format Error"`, `"License Error"`, `"Can't UNDO"`, `"Can't REDO"`.

### Rust Design
- `mc1r1-shared/src/synth_state.rs`: `pub struct SystemConfig` holding all `CTRL`/`DISPLAY`/`MIDI` fields (with `track_midi_ch: [u8; NUM_TRACKS]`, `Default` matching factory defaults, and compact binary encode/decode for SD persistence in Task 5.3).
- `mc1r1-shared/src/ui/browser.rs`: `pub struct BrowserState { source, cursor, count, entries: [[u8; 16]; 8], window_start, loading: bool }`.
- `mc1r1-shared/src/ui/errors.rs`: `pub enum UiError` mapping all 14 vendor error variants to exact `&'static [u8]` strings (`1500 ms` overlay).

---

## Verification & Unit Tests
- **Host tests (`cargo test -p mc1r1-shared --target x86_64-unknown-linux-gnu`):**
  - Menu dispatch: `[SHIFT]+[SOUND]` opens Tone/Kit/Looper edit matching `TrackKind`; invalid track operation produces `UiError::WrongTrackType` (`"Wrong TrackType!"`, 1500 ms).
  - `[TEMPO]+[EXIT]` toggles Metronome and renders `"METRONOME : ON"` / `"METRONOME : OFF"` (500 ms); 4-tap `[SHIFT]+[EXIT]` at 500 ms intervals sets `120.00 BPM` and clamps extremes to `40.00..300.00`.
  - `FACTORY RESET` and `SD CARD FORMAT` require `[ENTER]` on `"Exit:N Ent:Y    "`, and `[EXIT]` cancels without emitting destructive `UiAction`.
  - `SystemConfig` field clamping (`Pad Trg Sens 10..200`, `Device ID 17..32`, `Contrast/Backlight/LED 1..10`, `Count-In Stp 0..128`) and encode/decode round-trip.
  - Browser pagination & async `UiAction::BrowseDir` -> `UiInput::BrowserPage` -> `UiAction::LoadFile` flow, plus formatting of all 14 `UiError` messages within 16 columns.
