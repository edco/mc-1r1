# Task G3.1 — Sequencer Event Plumbing & Master-Clock Truth

- **Severity:** P0
- **Relates to:** Task 3.1 (`shared/src/sequencer.rs`) — same scope, unfinished depth
- **Depends on:** 3.1, G1.4, G1.5
- **Blocks:** G3.3, G3.5, G3.6, G3.9, G3.10, G3.12, G4.5, G4.8, G5.4
- **Files:** `core0/src/app.rs`, `shared/src/sequencer.rs`, `shared/src/ipc_msg.rs`
- **Spec sources:** manual §Tempo Settings & Metronome (`BPM`, `MstrScale`,
  `MstrStepLen`), §Saving and Recalling a Scene (commit on next master clock),
  §Selecting a Clip (Ver. 1.30 PLAY/EDIT split), §System Settings → MIDI (`Sync Src`)

## Gap in current code

`Sequencer::tick_96ppqn` (line 912) emits a rich `SeqEvent` set
(`sequencer.rs:586-604`: `MidiClock`, `MidiStart`, `MidiStop`, `Metronome`, `NoteOn`,
`NoteOff`, `ParamLock`, `MotionParam`, `PitchBend`, `SceneChanged`, `LooperTrig`,
`LooperStop`), and it is well-tested. **The consumer throws almost all of it away:**
`core0/src/app.rs:144-173` handles `NoteOn`, `NoteOff`, `MotionParam` and ends with
`_ => {}` (line 173).

Consequences:

- No MIDI clock/transport out (see G2.4).
- No metronome (`SeqEvent::Metronome` dropped; `core1/src/metronome.rs` never
  triggered).
- No pitch bend to the engine, no param locks, no scene-change application,
  no looper triggers, no `ScatterCtl` bus updates.
- Clip/scene commit timing: `queue_clip` / `queued_scene` are applied on the
  sequencer's own cycle counter, which is **not** the manual's master-clock cycle
  (`MstrScale` + `MstrStepLen` 2–128); `ProjectState` exposes neither (G1.5).
- Clock source: `MasterClock::ext_clock_pulse` (`sequencer.rs:150`) has no callers, so
  `Sync Src: AUTO/MIDI/USB` is inert; `tick_24ppqn` (line 1182) is unused.
- `seq_task` paces with `embassy_time::Timer::after_micros(...)` clamped to
  1500–20000 µs (`app.rs:133-137`) — that clamp silently changes tempo at the
  extremes (BPM 40 needs 15,625 µs @96 PPQN: fine; BPM 300 needs 2,083 µs: fine;
  the clamp is harmless today, but the drift-vs-sample-clock law is undefined).
  The clock must derive from the audio sample clock, not a wall timer, for
  sample-accurate loop alignment.

## Required behavior

1. Consume every `SeqEvent`: pitch bend → Core 1, metronome → Core 1
   (`MetronomeCtl`/`MetronomeTrig`), param lock & motion → `SetParam`/motion lanes,
   `SceneChanged` → apply scene state to project + LEDs, `LooperTrig`/`LooperStop` →
   looper engine (G4.5), scatter bus events → `ScatterCtl` (G3.5).
2. Implement the master-clock cycle as the unit of clip/scene commit: cycle length =
   `MstrStepLen` steps at `MstrScale` resolution; clip changes, scene recalls, and
   scene-chain advance commit on cycle boundaries (manual §Selecting a Clip,
   §Saving and Recalling a Scene, §Scene Chain).
3. External sync: `ext_clock_pulse` from the MIDI router (24 PPQN) drives
   `tick_24ppqn`; `Sync Src: AUTO` locks to present clock and falls back to internal
   when it stops (with the vendor's timeout); `INT` ignores it.
4. Clock source law: derive the 96 PPQN tick from the BMC/audio sample counter
   (`0x4110_0030` family) so tempo is sample-locked; keep the Embassy task as the
   scheduler, not as the timebase.
5. Transport states: play/stop, restart-pattern (`[SHIFT]`+`[▶]`), count-in with
   metronome then MIDI Start (manual `Count-In Stp`), and “force return to pattern
   start” during playback.
6. Swing/shuffle ownership: `swing_pct` (project) vs per-clip `shuffle` — resolve to
   the manual's model (clip `Shuffle` `-50..+50`) and remove the invented
   `swing_pct: 50..75` semantic if it has no vendor basis.

## Acceptance gates

- [ ] Host: golden transport traces — start at BPM 120 with `MstrScale: 1/16`,
      `MstrStepLen: 16` yields clip/scene commits on the expected tick numbers
      (asserted sequence of `SeqEvent`s over 8 bars).
- [ ] Host: `Sync Src: MIDI` test — feed 24 PPQN at a tempo offset and assert the
      sequencer follows within 1 tick; clock loss > vendor timeout falls back to INT.
- [ ] Host: count-in produces `Metronome` events for `Count-In Stp` steps and
      exactly one `MidiStart` after them.
- [ ] Device: two MC-101s (one stock, one mc-1r1) MIDI-synced over DIN play a 4-bar
      loop in phase for 10 minutes (no drift: measure step-LED phase with a scope/
      camera, < 1 ms slip per minute).
- [ ] Device: metronome audible and routed per `MetPos` (G4.8); MIDI Start reaches a
      hardware synth after count-in, not during it.
- [ ] Static: `app.rs` contains no `_ => {}` in the `SeqEvent` match (exhaustive).
