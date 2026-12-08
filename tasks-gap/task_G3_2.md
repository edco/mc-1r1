# Task G3.2 — Undo / Redo (Ver. 1.80) & Phrase Clear Suite

- **Severity:** P1
- **Relates to:** Task 3.1 (`shared/src/sequencer.rs`) — same scope, unfinished depth
- **Depends on:** 3.1, G1.5
- **Blocks:** G3.3, G3.10, G3.11, G5.2
- **Files:** new `shared/src/undo_log.rs`, `shared/src/sequencer.rs`, `shared/src/ui_model.rs`
- **Spec sources:** manual §Undo / Redo (Added in Ver. 1.80), §Complete List of Shortcut
  Keys (Phrase Editing row), §Error Message List (`Can't UNDO` / `Can't REDO`),
  §Recording Knob Movement in Steps (MOTION) (`CLEAR ALL/SOUND/FILTER/MOD/FX`)

## Gap in current code

- `UiAction::Undo` / `UiAction::Redo` exist (`ui_model.rs:254-255`) and the key
  chords are wired (`[EXIT]`+`MEASURE [<]` / `[>]` → `ui_model.rs:553/555`), and
  `UiError::CantUndo/CantRedo` strings exist (`ui/errors.rs:17-18,38-39`) — **there
  is no undo state anywhere**: `Sequencer` (`sequencer.rs:644-663`) has no history
  field, and `core0/src/app.rs:292` swallows both actions in `_ => {}`.
- Clear suite is absent: MOTION `CLEAR ALL/SOUND/FILTER/MOD/FX`, clip phrase clear,
  per-step motion delete, scene delete exists only as `Sequencer::delete_scene`.
- No “switching tracks or clips clears the undo buffer” rule; no “cannot be used
  during real-time recording” rule.

## Required behavior

1. `undo_log.rs`: fixed-capacity (10-level) ring journal. To bound RAM, journal
   **deltas**, not clip snapshots: `{ clip_ref, step, slot, field, old, new }` with
   coalescing for drag-style edits (knob sweeps, step drags) within one gesture
   (`begin_gesture()`/`end_gesture()`), and a “barrier” entry for whole-phrase ops
   (clear, shift, quantize, paste) that stores the minimal before-state needed
   (e.g. the affected step range).
2. Undo granularity per the manual: “undoes the last step inputted/erased in step
   recording, **or** the recorded step and motion state in real-time recording” —
   so a real-time recording pass is one journal entry including motion lanes.
3. Rules to implement exactly:
   - max 10 levels; overflow drops the oldest;
   - switching track **or** clip clears the buffer;
   - disabled while real-time recording is armed/active;
   - `Can't UNDO` / `Can't REDO` overlay (`UiError::OVERLAY_MS` = 1500 ms).
4. Redo stack: redo entries are produced by undo ops; any new edit clears redo.
5. Clear suite (shared with MOTION screen, G5.6): `CLEAR ALL`, `CLEAR SOUND`,
   `CLEAR FILTER`, `CLEAR MOD`, `CLEAR FX`, per-step motion delete
   (`[SHIFT]`+`[PROJECT]`+step pad), clip phrase clear via `[CLEAR]`+pad combos
   (manual §Common Section 1: `[PROJECT]` shifted = `[CLEAR]`).
6. Every clear is journal-able (so it can be undone) and marks the project dirty.

## Acceptance gates

- [ ] Host: 10-step scripted edit sequence, then 10 undos → byte-identical clip state;
      10 redos → byte-identical again; 11th undo yields `CantUndo`.
- [ ] Host: track switch and clip switch mid-session flush the journal (assert empty).
- [ ] Host: undo during real-time record arm is refused and reports `CantUndo`.
- [ ] Host: a knob-sweep gesture (200 sub-edits) is one journal entry and consumes 1 level.
- [ ] Device: step-record 8 notes, `UNDO` removes the last, `REDO` restores; LCD shows
      `UNDO` / `REDO` per the manual's key table.
- [ ] Device: `MOTION → CLEAR FILTER` silences filter motion only; `UNDO` restores it.
