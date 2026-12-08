# Task G4.6 — MFX Library (Types 00–93), Delay/Chorus + Reverb Send Buses, Master Comp/EQ, MFX CTRL

- **Severity:** P0
- **Relates to:** Task 4.6 (`shared/src/fx_params.rs`, `dsp/fx_thru.rs`, `dsp/master_bus.rs`, `core1/src/fx_engine.rs`, `core1/src/fx_swap.rs`) — same scope
- **Depends on:** G4.1, G1.3
- **Blocks:** G3.5 (MFX gates), G4.7, G5.5, G7.3 (clip MFX)
- **Files:** `shared/src/fx_params.rs`, `shared/src/zencore_fmt.rs`, `dsp/` (new kernels), `core1/src/fx_engine.rs`, `core1/src/fx_swap.rs`
- **Spec sources:** manual §Effect Parameters (COMP 3-band, EQ 5-band, MFX,
  Chorus/Delay bus, Reverb bus), §MFX Parameters (index of algorithms, 22 note
  values), §Total Effects (`[SHIFT]`+`[MULTI FX]`), §MFX CTRL;
  `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` §MFX types (32 parameter slots)

## Gap in current code

**Coverage is 12 of 94.** `fx_params.rs:49` `MfxType` has 12 invented values;
the manual’s index is `00 Thru` … `90 Phaser 100` **plus Ver. 1.80 `Exciter`,
`Phonograph`, `JD Multi`** (`Type 00–93`, “one of 93 effects”). Each MFX has 32
parameter slots (ZEN doc §MFX types) with per-type names/ranges — no table exists
(G1.3).

**Only one DSP kernel is compiled** (`fx_thru.rs`: input × gain, 16 lines) —
see G4.1. `dsp/master_bus.rs` (24 lines) sums dry+fx+makeup and hard-clips at
0.99, while its own header claims “5-Band EQ + 3-Band Comp + Soft Limiter”:
**no biquad cascade, no 3-band crossover compressor, no limiter**.
`core1/src/fx_engine.rs` is 38 lines (no effect processing).

Coefficient stubs are parameter-starved: `DelayCoeffs` and `ReverbCoeffs`
(`fx_params.rs:65,92`) are built from ~3 parameters, vs the manual’s
**9 delay/chorus types** (`CHORUS`, `CE-1`, `SDD-320`, `JUNO-106 CHORUS`, `DELAY`,
`T-CTRL DELAY`, `TREMOLO DELAY`, `2TAP PAN DELAY`, `3TAP PAN DELAY`, each with
6–12 parameters incl. `Delay (msec) 1–1300`, `Feedback -98..+98%`, `HF Damp`, pan
and per-tap levels) and **7 reverb types** (`INTEGRA`, `WARM HALL`, `HALL`, `GS`,
`SRV2000`, `SRV2000 NON-LINEAR`, `GM2 REVERB`, each with 5–20 parameters incl.
`Pre Delay`, `Time 0.1–30 s`, `Density`, `Diffusion`, `LF/HF Damp`, `Spread`,
`Size`, EQ bands).

`fx_swap.rs` (58 lines) has the swap FSM skeleton (`SwapPhase`, `request_swap`,
`tick_1ms`) to gate the RAMCLR path, but with one program loaded (G4.1) it swaps
nothing. `zencore_fmt.rs:213` rejects `mfx_type > 90`, so v1.80 types cannot even
be stored. Tempo-sync uses `NOTE_LEN_RATIOS` (22 entries, matching the manual’s
22 note values) — good; key it by parameter id in G1.3.

**No MFX CTRL** (`MFX CTRL Src1–4`, `Dst1–4`, `Sens1–4`) and no
`DRUM COMP 1–6` (per-instrument comp on `DRUM + COMP` tracks).

## Required behavior

1. **Registry (G1.3)**: all 94 types with name, parameter count, per-parameter
   descriptors (name/range/default/enum/tempo-synced flag, 32-slot packing),
   MFX CTRL mapping, and the manual’s category grouping. Relax the `> 90`
   encode/decode limit.
2. **Kernel library, incremental and measured**: implement kernels in the DSP
   program framework (G4.1) behind a `FxKernelId` table. Priority order (the
   manual’s most-used + the ones the SysEx doc has fixtures for):
   Equalizer, Overdrive, Distortion, Compressor, Limiter, Chorus, Flanger,
   Delay, Modulation Delay, Tape Echo, Phasers, Tremolo, Auto Pan, Bit Crusher,
   LOFI Compress, Pitch Shifter, then the rest, each with a golden-vector test
   (impulse + sine sweep + level statistics) and a CPU cost entry (G4.8).
3. **Delay/Chorus send bus**: 9 types with per-type parameters, tempo-sync
   (`Delay (sync sw)` → `NOTE_LEN_RATIOS`), send-level control per track/clip
   (`Dly Send 0–127`), returns into the total-FX chain (G4.7).
4. **Reverb send bus**: 7 types with full parameter sets, `Rev Send` per
   track/clip/pad, returns per manual §Reverb Send Bus.
5. **Master chain** exactly as the manual routes it
   (`MULTI FX` → `SCATTER` → `3-BAND COMP` → `EQ`): a real 5-band biquad cascade
   (ranges per §EQ), a real 3-band compressor (per-band attack/release/
   threshold/ratio/knee/output gain, split freqs 16–16000 Hz, per-band GR meters
   v1.60 → telemetry), and the soft limiter.
6. **`DRUM COMP 1–6`** (`Attack 0.1–100 ms`, `Release 10–1000 ms`,
   `Thres -60–0 dB`, `Ratio 1:1–inf:1`, `Knee 0–30 dB`, `Gain -24..+24 dB`,
   `Out Asgn DRY|MFX`) on `DRUM + COMP` tracks, using `drum_kit::comp_coeffs_from_kcmp`.
7. **MFX CTRL**: `Src1–4` (the 109-value source list) → `Dst1–4` (MFX parameter
   targets) with `Sens1–4`, evaluated in the same mod-matrix code as G4.3, and
   the panel knobs `[SOUND]/[FILTER]/[MOD]/[FX]` + `[C1]–[C4]` (`[FX]` bank) as
   sources (G5.1).
8. **Hot swap** through `fx_swap.rs` with the parameter-zeroing quirk honored
   (SysEx quirk 5, G2.1: type write zeroes params ~150 ms later).

## Acceptance gates

- [ ] Host: registry completeness (94 entries, names byte-match the manual index;
      const-assert counts), and `MfxBlock` with `mfx_type = 93` encodes/decodes.
- [ ] Host: golden vectors per kernel (impulse response tail length, sine sweep
      magnitude at 100 Hz/1 kHz/10 kHz, max level, no NaN/DC) — new kernels
      fail CI without a vector.
- [ ] Host: delay bus — `Delay (msec) 1..1300` and tempo-synced notes produce the
      expected tap times at BPM 90/120/180; `Feedback -98..+98%` is stable
      (no growth) across the full range.
- [ ] Host: comp/EQ — per-band coefficient fixtures vs `sysex` Integra-style
      values (e.g. Hall 1 reverb fixture in `MC707-SYSEX.md`), GR meter ranges.
- [ ] Device: select 10 representative MFX on a track and A/B against a stock
      MC-101 (spectrum + transient capture, ≤ 3 % deviation on level and
      frequency landmarks).
- [ ] Device: MFX type swap mid-playback is click-free (bench listen, 100 swaps);
      `MFX CTRL` maps `[FILTER]` to a MFX parameter audibly.
- [ ] Device: 3-band comp + 5-band EQ audible; per-band GR meters move
      (telemetry print, v1.60 behavior).
