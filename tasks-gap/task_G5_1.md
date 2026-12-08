# Task G5.1 — State & UI Model: KNOB ASSIGN Table, Part-Parameter Ids, 19-Color Palette, Persistence

- **Severity:** P0
- **Relates to:** Task 5.1 (`shared/src/synth_state.rs`) — same scope, unfinished depth
- **Depends on:** G1.3, G1.5
- **Blocks:** G3.10 (motion lanes), G4.4, G5.2, G5.4, G5.5
- **Files:** `shared/src/synth_state.rs`, `shared/src/ui_model.rs`, `core0/src/app.rs`
- **Spec sources:** manual §Assigning Parameters to the Knobs (KNOB ASSIGN) incl.
  the assignable-parameter list, §COLOR (`19 colors`), §System Settings (`Knob
  Mode`, `Knob Trk`), §Track Operations (`Color`)

## Gap in current code

**The assignable-parameter set is invented.** `KnobTarget`
(`synth_state.rs:884`, 27 values: `Off, Cutoff, Resonance, Attack, Decay, Release,
Level, Pan, DelaySend, ReverbSend, LfoRate, LfoPitchDepth, LfoFiltDepth,
LfoAmpDepth, MfxCtrl1–4, EqLow/Mid/High, PitchCoarse, PitchFine, Portamento,
CompThresh, ScatterDepth, TotalMfx`).
The manual’s list is
`No Assign, Level, Pan, Coarse Tune, Fine Tune, Portament, Porta Time, Cutoff,
Resonance, Attack, Decay, Release, Vib Rate, Vib Depth, Vib Delay, Oct Shift,
Delay Send, Reverb Send, Pitch Bend, Pitch Chrom, Pitch Fine, Pitch Shift,
Reverse, SYS-Ctrl1–4` — missing from the code: `Vib *` (as named), `Oct Shift`,
`Porta Time`, `Pitch Bend`, the 4 Looper parameters, and `SYS-Ctrl1–4`;
extra/invented: `Lfo*Depth`, `Eq*`, `CompThresh`, `ScatterDepth`, `TotalMfx`,
and `MfxCtrl1–4` (which is a **separate** feature: `MFX CTRL Src1–4`).

**Knob control is broken end-to-end.**

- `KnobAssignTable` lives in `UiState` (`ui_model.rs:327`), is written by the
  `[SOUND]/[FILTER]/[MOD]/[FX]` + knob gesture (`:752-762`), and
  `UiAction::AssignKnob` is swallowed by `app.rs:292` `_ => {}` → assignments are
  **never persisted** (not in `ProjectState`/`SystemConfig`) and lost on reboot.
- `app.rs:269-277` maps only 4 targets (`Cutoff, Resonance, Attack, Release`) to
  `param_id`s; **every other target falls into `_ => param_id::FILTER_CUTOFF`** —
  so 22 of 27 knob positions silently sweep the filter cutoff.
- The `SetParam` opcode it posts is unserviced by Core 1 (G1.4) → **no knob on the
  panel has an audible effect today**.
- `param_id` (10 constants, `synth_state.rs:16-24`) is not the vendor part-parameter
  id space (G1.3), and `Decay` has no `param_id` at all.
- `SystemConfig::knob_trk` exists (`synth_state.rs:1055`) but the UI uses its own
  `UiState::knob_trk` (`ui_model.rs:325,501`), and `ToggleKnobTrk` is swallowed →
  the setting is not persisted and not shared with the app.

**Colors: 9 vs 19.** `TrackColor` (`synth_state.rs:869-879`) has 9 values;
the manual specifies **19 colors** (§COLOR, and `Color | 19 colors` for pads),
with pad-mode-specific color assignments (`Note`, `Octave`, `Play`, `Stay`,
`Stop`) and LED RGB mapping.

## Required behavior

1. Replace `KnobTarget` with the manual’s assignable list, **derived from the
   G1.3 part-parameter table** (one source of truth: `param_id` ↔ label ↔ range ↔
   `KNOB ASSIGN` index), including the Looper parameters and `SYS-Ctrl1–4`, and
   keep the on-device enum indices aligned with the vendor’s parameter ids.
2. Move the assign table into the **project** (per-track × 4 knobs) and the
   `[FX]`-bank global controls (the manual: `[FX]` assigns `C1–C4` to track 1–4
   FX parameters) → persisted in `.mpj` (G3.4), applied to Core 1 via
   `SetParam`/`SetZenParam` (G1.4) with `LoadProj` replay.
3. Delete the `_ => FILTER_CUTOFF` fallback: knob → parameter routing must be
   total (a host test asserts every `KnobTarget` maps to exactly one vendor
   parameter and no target routes to an unrelated one).
4. `Knob Mode` (linear/skip/catch) and `Knob Trk` (single/multi) semantics kept
   in `SystemConfig` as the single source (UI reads it, `knob_catch` already
   implements the catch behavior), persisted and shared.
5. `TrackColor` → the vendor 19-color enum with (a) the fader/pad LED RGB words,
   (b) the pad-mode color assignment table (`Note`/`Octave`/`Play`/`Stay`/`Stop`),
   (c) the project “RED + palette” color model from §Track Operations.
6. Motion-lane binding must consume this table (G3.10) and MFX CTRL sources
   (G4.6) — one table, three consumers.

## Acceptance gates

- [ ] Host: `KnobTarget` set == the manual’s assignable list (const assert,
      labels byte-match), and `KnobTarget → param_id` is total and injective.
- [ ] Host: assign table round-trips through `ProjectState` encode/decode and the
      `.mpj` codec (G3.4); `Knob Trk`/`Knob Mode` persist.
- [ ] Host: 19 colors → LED RGB word table complete (no unmapped index);
      pad-mode assignment table covers every pad mode in `PadMode`.
- [ ] Device: assign `[MOD]` knob → `Resonance`, move it, hear resonance change
      (proves G1.4 `SetParam` + G4.3 mapping); re-assign to `Vib Depth` and
      confirm no cutoff movement (regression for `_ => FILTER_CUTOFF`).
- [ ] Device: assignments survive `SAVE PROJECT` + power-cycle; `Knob Trk: MULTI`
      controls 4 tracks' parameters from `C1–C4` per manual; 19 colors visible
      on pads and faders.
