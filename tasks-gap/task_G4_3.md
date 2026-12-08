# Task G4.3 — ZEN-Core Tone Parameters → Engine (Envelopes, LFOs, Mod Matrix, Filter, EQ)

- **Severity:** P0
- **Relates to:** Task 4.3 (`tasks/task_4_3.md`, `core1/src/partial_ctl.rs`) — same scope
- **Depends on:** G4.1, G1.3, G1.5
- **Blocks:** G4.4, G4.6 (partial-level MFX sends), G5.5
- **Files:** `core1/src/partial_ctl.rs`, `core1/src/voice_mgr.rs`, `shared/src/mod_engine.rs`, new `core1/src/tone_map.rs`
- **Spec sources:** `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` §PENV/FENV/AENV, §LFO,
  §EQ, §PMT/PTL, §MCTL; `mc707-toolbox/src/zen/zc-env.js`; manual §Tone Track
  Partial Parameters, §Part Parameter (KNOB CTRL)

## Gap in current code

The engine runs on **literal constants**, never on a tone record:

- `core1/src/voice_mgr.rs:71` → `self.partials[i].tick_1ms(dsp, i as u8, note, 1200.0, 1.2)`
  — cutoff and LFO rate are hard-coded; `partial_ctl.rs:29-59` initializes
  `penv/fenv/aenv_params` with fixed values and `:92` uses
  `self.lfo1.tick_1ms(3.5, LfoShape::Sin, 0)` (3.5 Hz sine, fixed).
- **No mapping layer exists**: `ZenTone`/`ZenKit` (decoded in `zencore_fmt.rs`) are
  never read by Core 1 — `C0Cmd::LoadTone` is unserviced (G1.4), and grep shows no
  reference from `core1/` to `zencore_fmt`.
- `eval_mod_matrix` (`mod_engine.rs:323`) models **1 destination per slot**
  (`ModSlot { src_idx, dst_idx, sens, curve }`) with **invented destination indices**
  (`1=pitch, 2=cutoff, 3=reso, 4=amp, 5=pan`). The vendor MCTL row set is
  **1 source → 4 destinations** with 49 destination values (`PCH, CUT, RES, LEV,
  PAN, DLY, REV, PIT-LFO1, PIT-LFO2, TVF-LFO1, …`), each with its own
  polarity/sensitivity — and `zencore_fmt::MctlSlot` already stores
  `dst: [u8; 4]` + `sens: [i8; 4]` correctly. The engine and the record disagree.
- `LfoShape` indices diverge from the vendor table: vendor
  `SIN,TRI,SAW-UP,SAW-DW,SQR,RND,TRP,S&H,CHS,VSIN,STEP` (0–10) vs
  `Sin,Tri,SawUp,SawDn,Sqr,SampleHold,Rand,Trapezoid,Step,Chaos,Bend` — indices
  5–10 mismatch, `VSIN` is missing, `Bend` has no vendor counterpart.
- Envelope shape/model gaps vs the doc: 5-stage ADSR exists (`Adsr5Env`) with the
  time curve `t_ms(x) = 0.5*(2^(x/72)-1)`; the doc's per-env fields (level/slope/
  key-follow per stage, env mode, `FENV` polarity, velocity depth curves) are not
  all consumed, and the filter is a 4-mode SVF (`mode: 0=LPF,1=BPF,2=HPF,3=Notch`)
  vs the vendor `LPF/BPF/HPF/PKG/LPF2/LPF3` set.
- Partial EQ coefficients are computed (`eq3_biquad_coeffs` is imported in
  `partial_ctl.rs:5`) and the values are not written to any DSP program.

## Required behavior

1. **`tone_map.rs`**: the single mapping layer `ZenTone (+ per-part overrides) →
   EnginePatch` (voices, partial plans, env params, LFO params, mod matrix, filter,
   EQ, pan/level, pitch). Field names, ranges, and enum indices must come from the
   G1.3 descriptor table; every conversion (7-bit → float, dB → linear, note value →
   Hz, env time → ms) lives here, in one place, host-tested.
2. **Load path**: `C0Cmd::LoadTone { track, clip, sound_src, tone_ref }` decodes the
   record (`zencore_fmt`) → `EnginePatch` → per-partial DPC writes; `LoadKit` →
   per-instrument plans (G4.4). Ack includes polyphony cost (G1.4).
3. **Mod matrix**: rewrite `eval_mod_matrix` to the vendor structure — 4 MCTL slots,
   each `{ src: 0..108, dst[4]: 0..48, sens[4] }`, destination indices exactly the
   doc's list, polarity handling, curve shaping via `apply_mod_curve`, summed into
   the destination accumulators (pitch, cutoff, reso, level, pan, delay send,
   reverb send, LFO rate/depth targets). Fix `LfoShape` indices + add `VSIN`;
   delete `Bend`.
4. **Envelopes/LFOs**: consume all documented per-env fields (stage levels/times,
   key-follow, velocity depth, env mode, loop/one-shot, `LFO1/2` rate sync + note
   rate + step size + offset + rate detune + `LFO_LOCK` phase lock).
5. **Filter + EQ**: the vendor filter modes (`LPF/BPF/HPF/PKG/LPF2/LPF3`,
   incl. the dual-pole packages) and the partial 3-band EQ coefficients actually
   written into the DSP program (DPC map, G4.1).
6. **Part-parameter overrides** (manual §Part Parameter): the assignable subset
   (`Cutoff`, `Resonance`, `Attack`, `Decay`, `Release`, `Vib Rate/Depth/Delay`,
   `Portament`, `Porta Time`, `Oct Shift`, `Velo Sens`, `Level`, `Pan`, …) applied
   **on top of** the tone record, with the manual's ranges (`-64..+63` etc.).
   Portamento/legato behavior (mono modes, `Legato`, `VoiceAsgn`) belongs here.
7. Kill the literals: `voice_mgr.rs:71` and `partial_ctl.rs:92` constants must be
   gone (a host test asserts a patch change moves the DPC words).

## Acceptance gates

- [ ] Host: matrix-driven parity — for every MCTL source/destination pair, a
      scripted source value produces the documented destination delta (fixture
      vectors, G8.1); `dst[4]` fan-out sums independently.
- [ ] Host: `LfoShape::from_u8` matches the vendor table indices 0..10 exactly
      (and `from_u8(11+)` is defined).
- [ ] Host: envelope time curve + level scaling fixtures from `zc-env.js`
      reproduce within 0.1 ms / 0.1 dB.
- [ ] Host: `tone_map` on a stock tone record (from G1.1 fixtures) → patch with
      every documented non-default field reflected in DPC words (no silent drops;
      assert full coverage of the descriptor list).
- [ ] Device: load 5 factory tones and A/B against a stock MC-101 by
      spectrum capture (pitch, cutoff sweep, LFO rate, env times) at ≤ 3 % error.
- [ ] Device: editing `Cutoff`/`Attack`/`Vib Rate` on the panel changes the sound
      live (G5.5), and part-parameter overrides survive clip change.
