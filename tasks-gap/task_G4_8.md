# Task G4.8 — Metronome, Count-In, Panic Semantics, DSP CPU Budget & VLIW Slot Plan

- **Severity:** P1
- **Relates to:** Task 4.8 (not an existing task id) → incremented ID
- **Depends on:** G4.1, G4.7, G3.1
- **Blocks:** G5.4 (TEMPO screen), G5.7 (shortcut keys)
- **Files:** `core1/src/metronome.rs`, `core1/src/dsp_runtime.rs`, `core1/src/main.rs`, `tools/build_dsp.py`
- **Spec sources:** manual §Tempo Settings & Metronome (`Metronome: ON/OFF`,
  `MetPos`, `Count-In Stp`), §Complete List of Shortcut Keys (panic / all-sound-off),
  `mc-1r1/docs/AUDIO_AND_DSP.md` (VLIW slot budget), PLAN.md §5.7

## Gap in current code

- `core1/src/metronome.rs` is **36 lines**: a state struct + `tick_ppqn(ticks_per_beat)
  -> Option<bool>` (beat detection). It is **not called from the dispatcher**
  (`C0Cmd::MetronomeTrig` is unserviced, G1.4), it has no sound synthesis, no
  routing (`MetPos`, G4.7), and no count-in.
- `SeqEvent::Metronome` is emitted by the sequencer and dropped in `app.rs:173`.
- **No panic semantics beyond notes-off**: `UiAction::PanicAllNotesOff` exists
  (`ui_model.rs`) and `C0Cmd::AllNotesOff { track_mask }` is serviced
  (`core1/src/main.rs:341`), but the manual’s all-sound-off path (notes off +
  sustain cleared + MFX tails muted + looper behavior) is not modeled, and the
  SysEx CC123/CC120 path (quirk 7, G2.1) has no engine-side effect.
- **No CPU accounting**: `dsp_runtime.rs` enables DSP0..5
  (`0x4110_0004 = 0x2700_7FFF`) with no per-program slot budget, no measured
  permille, and no admission control — so the MFX library (G4.6) and 32-voice
  polyphony (G4.4) have no capacity contract.

## Required behavior

1. **Metronome voice**: a DSP-side click (or PCM lane, G4.2) with accent on
   beat 1 of the bar, level from settings, routed per `MetPos`
   (`fx_params::MetPos`, G4.7), triggered from `C0Cmd::MetronomeCtl` (G1.4) at
   the sequencer’s tick (not a wall timer).
2. **Count-in** (`Count-In Stp`): N steps of click before playback starts,
   with `MidiStart` emitted **after** the count-in (G2.4) and the metronome
   muted afterwards per the manual.
3. **Panic / all-sound-off** semantics as one operation: notes off per track
   mask, sustain/latched notes cleared (G3.9 `HOLD`), arpeggio cleared (G3.9),
   MFX/looper tail policy documented, and the manual’s key combination
   (shortcut table) mapped.
4. **DSP capacity model**: for each program (G4.1 manifest) record instruction
   slots and measured cost; add a runtime **permille meter** (the census
   CPU-usage mechanism, PLAN §5.7 probe) and an admission policy:
   reject/steal when a patch + MFX + looper combination exceeds budget,
   reported via telemetry (G1.4) with a user-visible condition.
5. **Build-time guard**: `build_dsp.py` asserts each program fits its channel’s
   instruction RAM and the aggregate VLIW schedule (fail the build, not the device).
6. **Watchdog policy**: per-program liveness (G4.1) with a documented recovery
   (unload + reload safe program) and a census counter.

## Acceptance gates

- [ ] Host: metronome tick placement per `MstrScale`/`MstrStepLen` (golden tick
      list), accent pattern per beats-per-bar, count-in length and post-count-in
      `MidiStart` ordering.
- [ ] Host: capacity model — a worst-case manifest (32 partials + 4 MFX + comp +
      EQ) is predicted over budget and the admission policy degrades in the
      documented order.
- [ ] Device: metronome audible on beat, accent on 1, routed per `MetPos`
      (`PHONES` silent on MIX OUT, bench-verified, G4.7).
- [ ] Device: `Count-In Stp: 4` gives 4 clicks, then playback + one MIDI Start
      (captured on DIN, G2.4).
- [ ] Device: panic during a dense 32-voice jam silences all tracks in ≤ 20 ms
      (scope), leaves no stuck lane/partial (telemetry), and playback resumes.
- [ ] Device: 30-min stress (poly + MFX + looper + scatter) with CPU permille
      telemetry logged — no watchdog, no audio dropouts, meter matches the model
      within 10 %.
