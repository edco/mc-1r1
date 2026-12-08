# Task G3.12 — Pad Layouts, Scale Table, Octave/Transpose & Pad Mutes

- **Severity:** P0
- **Relates to:** Task 3.2 (`ui_model.rs` pad handling) — same scope, unfinished depth
- **Depends on:** G1.5
- **Blocks:** G3.8, G3.9, G3.11, G5.6
- **Files:** new `shared/src/pad_map.rs`, `shared/src/ui_model.rs`, `shared/src/synth_state.rs`
- **Spec sources:** manual §Pad Operations / §Using Note Mode (`PAD [NOTE]`)
  (tone chromatic 2-row layout, drum 16-instrument layout, looper pitch layout,
  pad mutes), §Making Note Mode Settings (`Pad Velo`, `Octave -5..+5`,
  `Transpose -6..+6`, `SCALE`), §List of Scales (Ver. 1.20), §Using Clip Mode

## Gap in current code (all three pad maps diverge from the manual)

| Mode | Manual | Code |
| :--- | :--- | :--- |
| **CLIP** | The 16 clips of the **selected track** → pads `[1]–[16]` | 4×4 grid across tracks: `track = (pad/4).min(NUM_TRACKS-1)`, `clip = pad%4` (`ui_model.rs:706-707`) |
| **NOTE (tone)** | 2-row layout: pads 1–8 = `OCT- C# D# REST/TIE F# G# A# OCT+`, pads 9–16 = `C D E F G A B C`, filtered by `SCALE`, shifted by `Octave -5..+5` / `Transpose -6..+6` | Linear `note = octave*12 + pad` for all 16 pads (`ui_model.rs:718`), octave clamped `0..8` (not `-5..+5` relative), no scale filter, no transpose, pads 1/4/8 not special |
| **NOTE (drum)** | 16 drum instruments → pads 1–16 + track/clip pad mutes | Same linear note map (`:717`); **no drum-instrument pad map**, **no pad mutes** (grep `Mute` in `ui_model.rs` → 0 hits) |
| **LOOPER** | Pads trigger pitch shifts of the sample, pad 1 = `OCT-`, pad 8 = `OCT+`, range `-2..+2` octaves | Looper track has no pad behavior at all (G4.5) |
| **CHORD** | 13 chords on pads 2,3,5–7,9–16 | Shares the note map (G3.8) |
| **SCATTER** | 16 pad groups, `[SHIFT]`+pad = variation; step sub-mode (`MOMENTARY`/`ALTERNATE`) | `PadMode::Scatter => {}` — a no-op (`ui_model.rs:725`) (G3.5) |

Also missing:

- **No scale table.** `StepScale` (`sequencer.rs:28`) is the 6-value **step grid**
  enum; the manual’s performance `SCALE` (Ver. 1.20) is a 34-row table
  (Chromatic, Aeolian, Ionian, Dorian, Phrygian, Lydian, Mixolydian, Locrian, minor
  pentatonic, blues, bebop, harmonic/melodic minor, altered, whole tone, two
  diminished, gypsy, Romanian, Spanish 8, four Indian thaats, Arabic, Egyptian,
  Chinese, Pelog, Hirajoshi, Miyakobushi, Ryukyu) **plus `Guitar`/`Violin`
  fingerboard modes**. None of it exists, and no project/clip field stores it (G1.5).
- **No pad-mute model**: track mute (`TRACK SEL` + pad) and clip mute
  (hold `PAD [NOTE]` + pad) are both absent from `Sequencer` and the UI.
- **No NOTE SETTING** view for `Pad Velo` / `Octave` / `Transpose` / `SCALE`
  (`[SHIFT]`+`[NOTE]`), and the `SCALE`-dependent octave-shift gesture
  (hold `[NOTE]` + `OCT-`/`OCT+`) is absent.

## Required behavior

1. `pad_map.rs` (pure): a per-track-kind, per-pad-mode mapping
   `fn pad_note(track_kind, mode, pad, &NoteSetting, &ScaleTable) -> PadNote`,
   where `PadNote = Note(u8) | OctDown | OctUp | RestTie | Chord(u8) | Clip(u8)
   | Instrument(u8) | PitchShift(i8)`, so every mode is one table, testable in host
   tests, and the LEDs come from the same table.
2. The 34-scale table + `Guitar`/`Violin` modes as const data (bitmasks per scale,
   generated from the manual’s table verbatim), used for pad filtering, chord
   realization (G3.8), arpeggiator (G3.9), and clip key/scale transposition (G1.5).
3. `Octave` (`-5..+5`) and `Transpose` (`-6..+6`) semantics: base note = C4 + 
   octave*12 + scale-degree mapping + transpose; out-of-range pads are dark
   (no note) — matching the “lit pads” wording in the manual.
4. Pad mutes: per-track (`TRACK SEL`+pad) and per-clip (hold `[NOTE]`+pad) bitmaps
   in `Sequencer` (G1.5), applied in `tick_96ppqn`, muted pads shown with the
   vendor’s mute LED state, persisted in `.mpj` (G3.4).
5. Clip-mode map = 16 clips of the selected track, with the manual’s LED states
   (empty = blinking white on press, playing = green, selected, muted — cross-check
   §Creating a Clip and §Common Section 1); the current 4×4 grid becomes an
   explicit alternative view only if the vendor has one (verify; do not keep both
   silently).
6. NOTE SETTING model (`Pad Velo`, `Octave`, `Transpose`, `SCALE`) with
   `[SHIFT]`+`[NOTE]` entry; screen body in G5.6.

## Acceptance gates

- [ ] Host: pad→note tables for every (track kind, mode, SCALE, Octave, Transpose)
      combination in a matrix test; tone layout equals the manual’s 2-row layout
      exactly (pads 1/8 = OCT−/OCT+, pad 4 = REST/TIE).
- [ ] Host: the 34 scale bitmasks equal the manual’s check-mark table
      (auto-generated + diff test); `Guitar`/`Violin` produce fingerboard layouts.
- [ ] Host: pad mutes — track mute silences the instrument on every clip,
      clip mute only the current clip; both survive encode → decode (G3.4).
- [ ] Device: CLIP mode shows the selected track’s 16 clips; NOTE mode on a tone
      track plays the manual layout (compare note numbers via MIDI TX, G2.4).
- [ ] Device: drum pad mute via `TRACK SEL`+pad silences that instrument across the
      track; `PAD [NOTE]`+pad mutes for the clip only.
- [ ] Device: `SCALE: Major` darkens non-scale pads; `Octave: +5` / `-5` and
      `Transpose: ±6` move the lit window as documented.
