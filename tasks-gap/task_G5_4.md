# Task G5.4 — Screens: PROJECT, TRACK SETTING (GEN/EQ/MIDI), CLIP/MEAS EDIT, TEMPO, QUANTIZE, UTILITY/SYSTEM

- **Severity:** P1
- **Relates to:** Task 5.2 (screen layer) — new increment inside phase 5
- **Depends on:** G5.2, G5.3, G1.5
- **Blocks:** G2.3 (LCD markers used here), G3.3, G3.11, G8.2
- **Files:** new `shared/src/ui/screens_project.rs`, `shared/src/ui/screens_global.rs`, `shared/src/ui_model.rs`
- **Spec sources:** manual §Project Operations, §Track Operations (GEN / EQ / MIDI),
  §Editing a Clip’s Settings, §Tempo Settings & Metronome, §Recording & Quantize,
  §System Settings, §Parameter List

## Gap in current code

`shared/src/ui/` has `menus.rs` (generic frame stack, no value editing, G5.2),
`browser.rs` (8-entry page), `errors.rs` (strings), `mod.rs`. `CoreView` has 6
views: `Home`, `ClipLaunch`, `Scene`, `StepDetail`, `Menu`, `Browser`. **There is
not a single parameter screen**: PROJECT, TRACK SETTING, CLIP SETTING, TEMPO,
QUANTIZE, UTILITY, SYSTEM, DISPLAY, MIDI are all unreachable, so every project /
track / clip / tempo parameter in the manual is uneditable on the device,
including the fields G1.5 adds (they exist only in Rust).

## Required behavior

Build these screens on the G5.2 frame contract (rows from the G1.3 descriptor
table, vendor labels/units verbatim, tabs where the manual uses tabs):

| Screen | Entry (manual) | Content that must exist |
| :--- | :--- | :--- |
| **PROJECT** | `[PROJECT]` | `NAME`, `Load Proj` (`LAST`/`INIT`), `SAVE`, `LOAD`, `CLIP IMPORT`, `New Project`, project `Color`, lock marker, `WAV Prv.Lv`, `MstrTune`, `Key`, `Scale`, `First Scene` |
| **PROJECT COMMON** | PROJECT → `COMMON` | `Proj Level`, `PC Level` (0–255), `PC Pan`, `PC Dly Send`, `PC Rev Send`, `Insert` sources (v1.71) |
| **TRACK SETTING** | `TRACK SEL` + `[VALUE]` | tabs GEN / EQ / MIDI: GEN = `Type`, `Sound Src`, `Color`, `Insert`, `BPM Sync`; EQ = the 3-band + input-gain set; MIDI = `TxMIDI Out`, `TxUSB`, `Tx Note/CC/PC`, `Tx FILTER/MOD/FX CC Number`, `Rx` 1.80 list |
| **CLIP SETTING** | `[CLIP]` + pad + `[VALUE]` | clip `Name`, `Scale`, `Key` (1.80), `Step Length`, `Mode`, `Shuffle`, `NEXT CLIP`, `LENGTH`, `Transpose`, `Bend Mute`, `S.Qtz Clip`, `Tx PC` (+bank MSB/LSB), motion flags |
| **MEASURE/STEP EDIT** | `[SEQ]` + step pad, `[SHIFT]`+step pad | page 1/2 knob rows (`NOTE/VEL/STA/LEN`, `SUB`/`END`, motion `SND/FLT/MOD/FX`), `[VALUE]` slot selector, tie/substep/weak-beat entry (G3.11) |
| **TEMPO** | `[TEMPO]` + `[VALUE]` | `BPM` (40–300), `MstrScale`, `MstrStepLen` (2–128), `Metronome`, `MetPos`, `Count-In Stp`, tap tempo |
| **QUANTIZE** | `[SHIFT]`+`[●]` | `Input Qtz`, `S.Qtz Clip`, `S.Qtz Mstr` (G3.3) |
| **UTILITY** | `[SHIFT]`+`[UTILITY]`/`[PROJECT]` tree | `MIDI`, `DISPLAY`, `SYSTEM`, `Mainte` (`SD CARD FORMAT`, `LOOPER OPTIMIZE`, `FACTORY RESET`), `Version` |
| **SYSTEM** | UTILITY → `SYSTEM` | `Pad Trg Sens`, `Pad Velo`, `Octave`, `Transpose`, `SCALE`, `Knob Mode`, `Knob Trk`, `Sync Src`, `Sync Out`, `Batt Type`, `Demo Mode`, `Load Proj`, `Device ID` |
| **MIDI** | UTILITY → `MIDI` | full §System Settings → MIDI table (`Track1–4 Ch`, `Control Channel`, `Control Rx/Tx OUT/USB`, `RX Start Stop`, `RX Start USB`, `RX Scatter`, `MIDI Rx Auto Channel`, `SyncOut USB`, `Soft Thru`, `USB Thru`) → feeds G2.2/G2.4 |
| **DISPLAY** | UTILITY → `DISPLAY` | `LCD Contrast`, `LED Bright`, `LED Glow`, `Backlight` (G2.3) |

Rules:

1. Every row is a `ParamRow` bound to a descriptor (G1.3) and a **real**
   project/system field (G1.5) — no screen-local copies; writes go through the
   G5.2 `ValueSink` (project + Core 1 push + dirty mark).
2. Screens are gated by context the way the manual gates them (Looper track
   rejects `Sound Src`; triplet scale limits `Step Length`; Looper rejects
   quantize; drum tracks show `MTE`/`SUB` instead of `NOTE`).
3. Every screen has a golden 16×2 text snapshot test (title line + row strings)
   against the manual’s documented wording.

## Acceptance gates

- [ ] Host: for each screen, a snapshot test of the row set (labels, order,
      values) at defaults and at a non-default state, byte-exact 16×2.
- [ ] Host: write-through test — editing a row mutates the project field, marks
      dirty, posts the right IPC command, and survives encode → decode (G3.4).
- [ ] Host: context gating — each documented rejection returns the vendor error
      string and leaves data unchanged.
- [ ] Device: the full manual workflow “set project name → save → set track type
      to Drum + Comp → set track EQ → set `Tx PC` → set clip Scale + Step Length
      → set tempo + metronome → set `Sync Src: MIDI`” is completable on the panel
      with no host tooling.
- [ ] Device: the UTILITY/MIDI screens change real behavior
      (e.g. `RX Scatter: OFF` disables MIDI scatter triggers, G2.2).
- [ ] Device: after a power cycle every edited value is restored (`Load Proj:
      LAST`, G5.3).
