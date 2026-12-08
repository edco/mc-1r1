# Task G3.10 — Motion Recording: Knob Capture, Designer, External CC/Bend, Clear Suite

- **Severity:** P1
- **Relates to:** Task 3.1 (`sequencer.rs` motion lanes) — same scope, unfinished depth
- **Depends on:** 3.1, G1.4, G5.1
- **Blocks:** G3.2 (clear suite journal), G5.6
- **Files:** `shared/src/sequencer.rs`, new `shared/src/motion_design.rs`, `core0/src/app.rs`
- **Spec sources:** manual §Recording Knob Movement in Steps (MOTION) — 8 motion
  lanes, `SOUND/FILTER/MOD/FX` groups, `MOTION DESIGNER`, external
  `Rx` CC/pitch-bend motion (Ver. 1.80), `CLEAR ALL/SOUND/FILTER/MOD/FX`,
  punch-in, `[SHIFT]`+`[PROJECT]`+pad = erase step motion, per-step
  `MOTION ON/OFF`

## Gap in current code

- The **storage** is real: 8 motion lanes × 128 steps, and
  `SeqEvent::MotionParam { track, clip, lane, step, value }` is consumed
  (`core0/src/app.rs:161-172`) to write `SetParam` into Core 1 — the only deep path
  that exists.
- **Capture** is partial: motion is recorded only from `MotionParam` events emitted
  by the sequencer; panel knob moves are captured **only when the app forwards
  `KnobMove`/`KnobPush` actions** (and most knob targets are fake, G5.1). No
  1 kHz sampling loop, no per-lane resolution mapping, no lane→parameter binding
  table from the KNOB ASSIGN model.
- **Playback of recorded motion**: `tick_96ppqn` emits motion for the current step;
  no interpolation between steps, no `MOTION ON/OFF` gate per lane, and
  param-lock (`ParamLock` event, dropped at `app.rs:173`) never applies.
- **No Motion Designer** screen/model (per-step value graph, edit, copy, insert,
  delete), **no external CC/pitch-bend motion recording** (the 1.80 `Rx` list),
  **no MOTION clear suite**, no punch-in recording, no `[SHIFT]`+`[PROJECT]`+pad
  per-step motion erase.

## Required behavior

1. Lane binding: 8 lanes ← KNOB ASSIGN table (G5.1), each lane = `{ param_id,
   group: SOUND|FILTER|MOD|FX }` with vendor parameter ids (G1.3), not the current
   ad-hoc `OSC_WAVE..LFO_DEPTH` list (`synth_state.rs:16-24`).
2. 1 kHz control-rate capture task (Core 0) with per-lane quantized storage
   (vendor resolution: values stored per step with the manual's sub-step grid),
   de-duplication of identical consecutive values, and journaling via G3.2.
3. Playback: per-lane value application at the master-clock resolution with
   interpolation for smooth parameters (cutoff/level) and step-locked for
   discrete ones (wave, mode); param-lock honored; `MOTION ON/OFF` per lane.
4. External motion: Rx CC/pitch-bend (1.80 `Rx` set: `ModWheel, BrthCtrl, FootCtrl,
   Volume, Pan, Exp, Hold-1, RevSend, ChoDlySend, ChPress, P.Bend`) recorded into
   the bound lane when recording is armed for that group.
5. `motion_design.rs`: designer model (per-lane curve over steps: read/edit/insert/
   delete/copy-paste lane, `CLEAR ALL/SOUND/FILTER/MOD/FX`, per-step erase),
   screen body in G5.6.
6. Punch-in: start recording at an arbitrary step (manual §Recording & Quantize
   and step-record docs), and the “motion recorded only while the clip's
   MOTION lane is armed” rule.

## Acceptance gates

- [ ] Host: 8-bar knob sweep at 1 kHz → recorded lane length and value list match
      the vendor resolution model (fixture from a stock SysEx motion dump, G8.1).
- [ ] Host: recorded lane plays back to produce the documented per-step
      `SetParam` sequence, with lock/`MOTION OFF` gates asserted.
- [ ] Host: `CLEAR FILTER` clears only filter-group lanes; undo restores (G3.2).
- [ ] Device: record a filter sweep with `[FILTER]` in real-time; playback reproduces
      the sweep audibly and the MOTION screen shows the curve; `[SHIFT]`+`[PROJECT]`+pad
      erases that step's motion.
- [ ] Device: external CC1 (ModWheel) recorded into the bound lane with
      `Rx ModWheel: ON` and not with `OFF`.
