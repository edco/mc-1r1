# Task G3.11 — Step-Entry & Step-Edit Utilities (NOTE UTILITY, TR-REC, Tie, Sub-Step, Copy/Paste, First/Last Step)

- **Severity:** P1
- **Relates to:** Task 3.1 (`shared/src/sequencer.rs`) — same scope, unfinished depth
- **Depends on:** 3.1, G3.2, G3.3
- **Blocks:** G5.6
- **Files:** new `shared/src/step_util.rs`, `shared/src/sequencer.rs`, `shared/src/ui_model.rs`
- **Spec sources:** manual §Tone Track Step Recording & Editing, §Drum Track: TR-REC &
  Step Editing, §NOTE UTILITY (Ver. 1.50), §Specifying First Step and Last Step,
  §Copying the Sound or Phrase of a Clip (COPY/PASTE), §Copy/Paste Drum Pad
  (Ver. 1.50), §Duplicate Measure (Ver. 1.30), §Complete List of Shortcut Keys

## Manual contract (verified against the manual)

- **Step Edit** page 1 knobs: `NOTE`, `VEL`, `STA`, `LEN`; page 2 (Ver. 1.60, press
  the same step pad again): `SUB` = `OFF, 1/2, 1/3, 1/4, FLAM` (tone) / `END`
  = `0–99, TIE`; motion page via `[VALUE]`: `SND, FLT, MOD, FX` (`OFF, 0–127`).
  Drum step edit page 1: `VEL, STA, MTE` (mute probability), `SUB`; page 2: `END`.
- **NOTE UTILITY** (in STEP EDIT, `[SHIFT]`+`[FILTER]`): `SHIFT NOTE UP`,
  `SHIFT NOTE DOWN`, `SHIFT NOTE LEFT`, `SHIFT NOTE RIGHT`, `QUANTIZE`.
- **Weak beats**: hold `TRACK SEL [1]–[4]` + press a pad (drum, NOTE mode).
- **Sub-step entry**: hold `[SEQ]` + press a step pad.
- **Tie**: hold a note pad + press pad 4 (`REST/TIE`).
- **Step Input Mode**: hold `[●]` + press a step pad in SEQ mode; auto-advances on
  note release.
- **First/Last step**: `[SHIFT]`+`PAD [SEQ]`; press a pad = Last Step, hold
  `[SHIFT]` + pad = First Step, `[SHIFT]`+`[PROJECT]` clears both.
- **Duplicate Measure** (Ver. 1.30): hold `PAD [SEQ]` + `MEASURE [>]`.
- **COPY menu** (`[SHIFT]`+`[FX]`): copy/paste clip phrase and sound; **Copy/Paste
  Drum Pad** (Ver. 1.50): `[SHIFT]`+`[FX]` in NOTE mode, again to paste.

## Gap in current code

Present and usable: `shift_notes_semi` (`sequencer.rs:522`) and `shift_steps`
(`:534`, cyclic rotation — the two NOTE UTILITY note-shift ops), `substep` /
`mute_prob` / `end` fields with playback handling (`:1068` sub-step fire, `:1095`
mute probability, `:167` `end`), `first_step`/`last_step` fields honored in playback
(`:871-872`).

Missing:

1. **No UI path to any of it.** Grep of `ui_model.rs` shows no
   `Copy`/`Paste`/`FirstStep`/`LastStep`/`ShiftNote`/`Duplicate`/`PadMute`
   `UiAction` at all — every one of the manual’s step utilities is unreachable from
   the panel, and `quantize_all` (G3.3) has no caller either.
2. **No STEP EDIT screen model**: the manual’s page-1/page-2 knob pages, the
   `[VALUE]` note-in-step selector, and “hold `[SOUND]`/`[FILTER]`/`[MOD]`/`[FX]`
   while turning `[VALUE]` for fine adjustments” (only `CoreView::StepDetail { step }`
   exists, a read-only view).
3. **No copy/paste**: neither clip phrase/sound copy (COPY menu), nor drum-pad copy,
   nor step copy. `Sequencer` has no copy API (`grep "pub fn copy"` → 0).
4. **No duplicate measure**, no measure navigation model tied to
   `MEASURE [<]`/`[>]` + `Step Length` beyond `UiInput::SeqStep` LED flashing
   (`ui_model.rs:459-467`).
5. **No weak-beat entry** (TRACK SEL + pad) and **no sub-step entry gesture**; the
   substep field can only be set by host tests.
6. **No tie gesture** (`REST/TIE` pad) and no `END = TIE` encoding documented; the
   `end` field is a `0–99` raw byte with no tie sentinel (manual says `0–99, TIE`).
7. **No First/Last step UI** (fields exist, no setters exposed, no orange/green LED
   states described in `ui_model.rs`).
8. **Step Input Mode** (auto-advance on note release) does not exist.

## Required behavior

1. `step_util.rs` (pure): the NOTE UTILITY set as functions over a clip
   (`shift_note_up/down` (clamped 0..127, Tone only), `shift_note_left/right`
   (reuse `shift_steps`), `quantize` (G3.3)), each journal-able (G3.2) and gated by
   track kind (`SHIFT NOTE UP/DOWN` = Tone track only; reject on Looper).
2. Copy/paste engine: clipboard (1 phrase + 1 drum pad + 1 step) in SDRAM,
   COPY menu model (source/destination clip, phrase vs sound), paste into the
   current clip with undo, and the drum-pad copy in NOTE mode.
3. Step-edit screen model: page 1/2 knob mapping, `[VALUE]` slot selector,
   fine-adjust modifiers, `END: TIE` sentinel (define `END = 0xFF`-style encoding in
   one place and use it in the codec, G3.4).
4. Entry gestures in `ui_model.rs`: weak beats (TRACK SEL + pad), sub-step
   (`[SEQ]` held + step pad), tie (`REST/TIE` pad 4 in NOTE mode), Step Input Mode
   (auto-advance), duplicate measure, first/last step with LED colors
   (first = orange, region = green, per the manual).
5. TR-REC toggle semantics: step pads toggle triggers on a **drum** track in SEQ
   mode (not select-then-edit), with `MTE`/`SUB` defaults.

## Acceptance gates

- [ ] Host: each NOTE UTILITY op on a fixture clip → expected byte-level clip
      state; `SHIFT NOTE UP` at note 127 clamps (no wrap); Looper track → vendor
      error; every op is one undo level.
- [ ] Host: copy/paste round-trip (phrase, sound, drum pad, single step) and paste
      into a clip with a different `Step Length` truncates deterministically.
- [ ] Host: duplicate measure on `Step Length` 16/32/64 produces the expected
      doubled phrase; `END: TIE` ties across the clip end and survives encode →
      decode (G3.4).
- [ ] Device: NOTE UTILITY reachable by `[SHIFT]`+step pad then `[SHIFT]`+`[FILTER]`;
      all five functions behave as the manual describes (LCD strings verbatim).
- [ ] Device: TR-REC toggles drum steps, `[SEQ]`+pad enters a sub-step,
      `TRACK SEL`+pad enters weak beats, and the pad LEDs show the sub-step.
- [ ] Device: first/last step LEDs match the manual (orange first, green region)
      and playback is confined to the region.
