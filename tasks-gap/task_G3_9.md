# Task G3.9 — Arpeggiator (Ver. 1.60) & NOTE SETTING

- **Severity:** P1
- **Relates to:** Phase 3 (no existing task) → incremented ID
- **Depends on:** G3.12, G3.1, G5.2
- **Blocks:** G5.6 (NOTE SETTING screen incl. `ARP` tab)
- **Files:** new `shared/src/arpeggio.rs`, `shared/src/ui_model.rs`, `core0/src/app.rs`
- **Spec sources:** manual §Arpeggiator (Added in Ver. 1.60) and §Complete List of
  Shortcut Keys (“Toggle Arpeggiator ON/OFF: hold `PAD [NOTE]`, or `[EXIT]` +
  `PAD [NOTE]`”)

## Manual contract (verbatim)

- Available in `NOTE` and `CHORD` modes, and playable via external MIDI on `Auto Ch`.
- **Toggle**: hold `[NOTE]`, or hold `[EXIT]` and press `[NOTE]`.
- **Settings**: the `ARP` tab of the `NOTE SETTING` screen (`[SHIFT]` + `[NOTE]`).
- Parameters: `MOTIF` = `UP, DOWN, UP&DOWN, RANDOM, NOTE ORDER, GLISSANDO, CHORD,
  AUTO1, AUTO2, PHRASE` (pattern of held notes, **up to 128 notes remembered in
  `NOTE ORDER`**); `VARIATION` = `1/4, 1/8, 1/4T, 1/16, 1/8T, 1/16T, 1/32, 1/4x2,
  1/8x2, 1/4Tx2, 1/16x2, 1/8Tx2, 1/32x2` (step note value; `x2` = two notes per
  step); `OCTAVE` = `-3..+3`; `HOLD` = `ON/OFF`.

## Gap in current code

There is **no arpeggiator** (grep `arp` case-insensitively across `mc-1r1/**/*.rs`
→ 0 hits). Specifically:

- No key mapping for the toggle: `key_id` (`ui_model.rs:15-37`) has `NOTE = 0x14`
  (used for the pad-mode toggle at `:669`) and no “held `[NOTE]`” handling, no
  `[EXIT]`+`[NOTE]` path, and no `NOTE SETTING` view at all
  (`CoreView` = `Home | ClipLaunch | Scene | StepDetail | Menu | Browser`).
- No motif table, no 128-note `NOTE ORDER` ring, no `VARIATION` note-value table,
  no octave-span logic, no latch (`HOLD`), no `AUTO1/AUTO2/PHRASE` generators,
  no `CHORD` interlock (G3.8), no per-clip arpeggio state, no persistence.
- No integration with the master clock (G3.1) — an arpeggio must run on the
  sequencer’s clock, not a free-running timer, so it stays in phase with clips.

## Required behavior

1. `arpeggio.rs` (pure, no heap): the 10 `MOTIF` values **in the manual's order and
   spelling**; the 13 `VARIATION` note values (reuse the `Scale`/note-value table
   from G3.12 so `x2` doubling is shared code); `note_order` ring buffer of 128
   notes (insertion order, dedup policy = manual); deterministic `RANDOM`/`AUTO1`/
   `AUTO2`/`PHRASE` generators with an explicit seed (seeded PRNG, testable).
2. Engine: arpeggio step clock derived from the master clock at the `VARIATION`
   division; emits `SeqEvent::NoteOn/NoteOff` on the track channel; `OCTAVE`
   `-3..+3` span normalization; `HOLD: ON` latches held notes; external-MIDI
   `Auto Ch` input path (G2.2).
3. Toggle + view wiring: “hold `[NOTE]`” (timing threshold from the panel scan,
   documented and tested) and `[EXIT]`+`[NOTE]` toggle the engine;
   `[SHIFT]`+`[NOTE]` opens `NOTE SETTING` (screen body G5.6) with the `ARP` tab.
4. Real-time recording captures arpeggiated notes into steps (manual: the
   arpeggiator’s notes are recorded like played notes) — journal via G3.2.
5. Per-clip arpeggio state (`MOTIF`, `VARIATION`, `OCTAVE`, `HOLD`) persisted in
   `.mpj` (G3.4 region), with byte-exact round-trip.
6. Polyphony: worst case (`1/32x2` = 64 notes/bar/track) must be budgeted against
   the engine (G4.4); voice-steal policy declared and asserted in a host test.

## Acceptance gates

- [ ] Host: for a fixed held-note set (C4,E4,G4) each `MOTIF` emits the expected
      sequence over 16 steps (golden list per motif); `NOTE ORDER` reproduces
      insertion order for 128 notes (wrap-safe).
- [ ] Host: each `VARIATION` value yields the expected notes-per-bar at BPM 120,
      including the `x2` doubling; `OCTAVE: -3` and `+3` clamp into 0..127.
- [ ] Host: seeded `RANDOM` reproduces byte-identical sequences; toggle state is
      per-track and per-clip.
- [ ] Device: hold `[NOTE]` in NOTE mode → arpeggio runs in phase with the
      sequencer (measure against a click); `HOLD: ON` sustains after pad release.
- [ ] Device: recording an arpeggio pass writes the notes into steps and playback
      reproduces them exactly; `UNDO` removes the pass.
- [ ] Device: `[SHIFT]`+`[NOTE]` reaches the `ARP` tab and edits persist across
      `SAVE PROJECT` (G3.4) and power-cycle.
