# Task G3.8 — Chord Mode & Chord Designer (Ver. 1.50, updated 1.71)

- **Severity:** P1
- **Relates to:** Phase 3 (no existing task covers chord logic) → incremented ID
- **Depends on:** G3.12 (scale tables), G1.5 (project `Key`/`Scale`)
- **Blocks:** G3.9 (`Auto Ch`), G5.6, G3.4 (clip/project region)
- **Files:** new `shared/src/chords.rs`, `shared/src/ui_model.rs`, `core0/src/app.rs`
- **Spec sources:** manual §Using Chord Mode & Chord Designer (Ver. 1.50 / 1.71),
  §Complete List of Shortcut Keys (CHORD mode + `CHORD DESIGNER` rows),
  §Making Note Mode Settings

## Manual contract (verbatim from the manual)

- Chords live on **13 specific pads**: `[2]`, `[3]`, `[5]–[7]`, `[9]–[16]` —
  **per project**.
- Enter Chord mode: in `NOTE` mode press `[NOTE]` again (button blinks); press again
  to return. Designer: in `CHORD` mode `[SHIFT]`+`[FILTER]`.
- Designer parameters: `KEY` (root key of the scale), `SCALE`, `ROOT` (root note of
  the chord), `SPREAD` (constituent notes as scale degrees relative to root = 1),
  `>>WRITE PAD` (writes the chord to the selected pad via `[VALUE]`),
  `WRITE ALL TYP1` (Ver. 1.71: generate chords **ascending chromatically in
  parallel** across all chord pads by changing `KEY`), `WRITE ALL TYP2` (Ver. 1.71:
  generate **diatonic chords ascending along `SCALE`** by changing `ROOT`).
- `[SOUND]` previews the chord; hold `[SOUND]` + press a target pad to save directly.

## Gap in current code

Chord mode is a **pad-mode label with no chord logic**:

- `PadMode::Chord` exists (`ui_model.rs:159`), entered by pressing `[NOTE]` in Note
  mode (toggle at `ui_model.rs:669-672`) and labeled `MODE: CHORD` (`:810`) —
  the mode switch itself matches the manual.
- **Chord mode shares Note mode’s pad map verbatim**: `PadMode::Note |
  PadMode::Chord => { let note = octave*12 + pad; … }` (`ui_model.rs:717-721`), so
  pads play **single notes**, not chords, on the wrong pad set (16 linear pads, not
  the manual’s 13).
- **No chord model anywhere** (grep `chord` in `shared/` + `core0/`: the pad-mode
  enum, its label, and the unrelated 4-button “knob chord” gesture at
  `ui_model.rs:495`). No `KEY`/`SCALE`/`ROOT`/`SPREAD` fields, no write-pad /
  write-all operations, no designer screen (`CoreView` = `Home | ClipLaunch | Scene
  | StepDetail | Menu | Browser`), no preview path, no persistence.

## Required behavior

1. `chords.rs` (pure, `no_std`, no heap): 13-slot chord table keyed by the manual's
   pad set (pads 2,3,5–7,9–16 → pad indices 1,2,4,5,6,8..15), each slot
   `{ key, scale, root, spread: [u8; N] }`; scale-aware degree realization using
   G3.12's scale tables; note-set computation with octave normalization into 0..127.
2. `WRITE ALL TYP1` (chromatic parallel by `KEY`) and `WRITE ALL TYP2` (diatonic by
   `ROOT` along `SCALE`) as deterministic generators — both must be pure functions
   of `(current slots, KEY, SCALE)` so parity is testable.
3. Chord-mode pad press → the slot's note set as N `NoteOn`s (+ release on
   pad release), velocity from `Pad Velo` (G2.3), polyphony-bounded (G4.4),
   and real-time-recordable into steps.
4. Designer wiring: `[SHIFT]`+`[FILTER]` in Chord mode → designer view;
   `[VALUE]` edits parameters (needs G5.2’s value editing); `[SOUND]` previews
   (Core 1 note-on with a dedicated preview voice); `[SOUND]`+pad saves; `>>WRITE PAD`
   via `[VALUE]`; journal every write (G3.2).
5. Persistence: 13 slots in the project blob → `.mpj` (G3.4 region) with byte-exact
   round-trip; and `Auto Ch` exposure for the arpeggiator (G3.9).

## Acceptance gates

- [ ] Host: pad→slot mapping is exactly the manual's 13 pads (assert the index list).
- [ ] Host: realization tests — `KEY: C`, `SCALE: Major`, `ROOT` + `SPREAD` produce
      the expected note sets; all 33 scales × 12 roots stay within 0..127;
      `SPREAD` degrees map to scale tones (not semitones).
- [ ] Host: `WRITE ALL TYP1` shifts chromatically in parallel; `WRITE ALL TYP2`
      steps diatonically along `SCALE` — golden slot tables for both.
- [ ] Host: designer writes are one journal entry each; `UNDO` restores the slot.
- [ ] Device: `[NOTE]`×2 → `MODE: CHORD` with the 13 chord pads lit; pads play the
      designed chords (verify against a stock unit via MIDI TX capture, G2.4).
- [ ] Device: `[SHIFT]`+`[FILTER]` opens the designer; `[SOUND]` previews;
      `[SOUND]`+pad saves and the pad audibly changes; project save/load persists it.
