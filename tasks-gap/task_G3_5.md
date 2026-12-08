# Task G3.5 — Scatter: Slice Engine, Runtime Bus, Pad-Mode Wiring & Per-Pad Parameters

- **Severity:** P1
- **Relates to:** Task 3.2 (`scatter.rs`) — same scope, unfinished depth
- **Depends on:** 3.2, G4.6, G1.4
- **Blocks:** G5.6, G7.3 (scatter in clips)
- **Files:** `shared/src/scatter.rs`, new `core1/src/scatter_bus.rs`, `dsp/dsp5_scatter.rs`, `shared/src/ui_model.rs`
- **Spec sources:** manual §SCATTER / §Creating a Scatter Clip (all parameters),
  census `InitScatterPage` `0x6009_ECC8` / `DrawScatterStatusLine` `0x6009_EB84`
  (cited in `shared/src/scatter.rs:5`)

## Gap in current code

The **data model is the best-implemented module in the tree**: `scatter.rs` has the
full 24-parameter set (`SPRMask`/`SprIdx` with the v1.71 `MFX1/MFX2` and v1.80
`MIX LEVEL` additions, exact vendor value ranges), 4×16 pad groups, the bus
(`pos/split/scale/length/measure/loop_hold/mfx1/mfx2`), and 10 passing tests.

None of it runs:

- `ScatterBus` is referenced by **1 file** in the whole tree (host test only); no
  Core 1 module consumes it.
- **No slice engine**: nothing converts `pos/split/scale/length` into PCM lane
  triggers, so there is no audible scatter. PCM lanes are not allocated (G4.2).
- `SPRMask` → parameter application is unwired (`SPRVal` has no consumer), and MFX
  gate fields (`mfx_type/gate/source/dest`) have no DSP path.
- **Pad mode Scatter is a no-op**: `ui_model.rs:725` `PadMode::Scatter => {}`.
- MIDI-driven Scatter from the router (`RoutedAction::ScatterPad`, notes 60–75) is
  dropped (`midi_din.rs:233`) — see G2.2.
- The 64-entry per-pad parameter table (`PadParamTable`) exists with
  `set_params`/`param_mask`/`set_param` and is not displayed, edited, or applied.

## Required behavior

1. `core1/src/scatter_bus.rs`: a control-rate engine owning 16 “pad groups × 4
   variations” slice descriptors, driven by `ScatterCtl`/`ScatterBusCtl` (G1.4):
   - `pos` = start position in samples of the source loop, `split` = slice count,
     `scale` + `length` = trigger pattern per master step, `measure` = pattern
     length, `loop_hold` = re-trigger while held;
   - each trigger allocates a PCM lane (`PcmAlloc`) with source = the clip's looper
     region (G4.5) or a one-shot sample (G1.1), rate from `MIX LEVEL`/pitch params;
   - `mfx1`/`mfx2` gates route slices into MFX1/MFX2 sends (`MfxGate` semantics).
2. Apply per-pad `SPRMask`/`SPRVal` overrides at trigger time (pitch, cutoff,
   resonance, attack/decay, LFO rate/depth, pan, mix level, MFX1/2) — the manual's
   “each pad group's parameters are applied to every note in the group”.
3. Pad-mode wiring in `ui_model.rs`: Scatter pads 1–16 → pad groups; `[SHIFT]`+pad
   = variation select (manual); LED color/glow state for active group;
   `[PAD MODE]` entry/exit per manual §Pad Operations.
4. Clip integration: a scatter clip stores the scatter state per clip (`.mpj`
   region, G3.4), and clip load applies it.
5. Host model of the sample-accurate trigger math so the golden vectors in G8.1 are
   reproducible (slice index, lane, rate word, tick) for each of the manual's
   documented `split`/`scale`/`length` combinations.

## Acceptance gates

- [ ] Host: for `split: 8`, `scale: 1/16`, `length: 16`, `pos: 0`, the trigger
      sequence is the exact expected list of (pad group, variation, slice, tick).
- [ ] Host: `SPRMask` bit combinations produce exactly the documented overrides
      (bit-by-bit assertions, incl. bit 14/15 MFX and bit 19 MIX LEVEL).
- [ ] Device: SCATTER clip on a Looper track with a recorded loop: 16 pads give 16
      distinct slice groups; `split` changes audibly change slice density.
- [ ] Device: MIDI notes 60–75 on the Control Channel trigger scatter pads with
      `RX Scatter: ON`, silence with `OFF` (G2.2 gate).
- [ ] Device: MFX gate field routes scatter slices through MFX1 audibly
      (dry/wet comparison).
