# Task 4.3 — ZEN-Core Partial Processing (Envelopes, LFOs, Filters, Mod Matrix & Structure)

- **Files:** new `mc-1r1/shared/src/mod_engine.rs` (declare in `lib.rs`), `mc-1r1/core1/src/partial_ctl.rs`, `mc-1r1/dsp/dsp2_filt.rs`, `mc-1r1/tools/build_dsp.py`
- **Depends on:** Task 1.3 (`zencore_fmt.rs` structs), Task 4.1 (multi-DSP runtime & `ENV`/`DPC` writes), Task 4.2 (`dsp0_osc.rs` → `MXM` feeds)
- **Vendor Oracle:** `PatchRecParamCurveA` (`0x0110_4F06`), `PatchRecParamCurveB` (`0x0110_5D1E`), `VoicePresetApply` (`0x0111_0850`), `DspParamFWrite` (`0x0112_2D12`), `PatchNoteOffEnvTrigger` (`0x0110_5728`)
- **Reference Specs:** `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` (`CMN`, `PMT`, `PTL`, `PENV`, `FENV`, `AENV`, `LFO`, `EQ`, `SCMN`, `SPMT`, `SPTL`), `mc707-toolbox/src/zen/zc-env.js`, `zc-data.js`

---

## Goal 1 — Control-Rate (`1 kHz`) Modulation Engine (`mc1r1-shared/src/mod_engine.rs`)

### Vendor Ground Truth & Pitfalls
- **3 multi-stage Envelopes per partial (`ZENCORE-PARAMETERS.md`, `zc-env.js`):**
  - All times `T1..T4` are `0..1023` (vendor `EnvCurveAttackGate`/`Apply` `0x0110_48E4`/`0x0110_4986` packs `{end-fall, end, level, level+span}` through `ParamRangeChkJumpVen` `0x6107_AF34`; use the clean-room exponential curve `t_ms(x) = 0.5 * (2^(x / 72.0) - 1.0)` spanning `0 ms .. ~10 s` at `x=1023`, matching `zc-env.js`).
  - **`PENV` (Pitch Env):** 4 times `T1..T4` (`0..1023`), 5 bipolar levels `L0..L4` (`-511..+511`, init `0, 240, 240, 240, 0`), `DEPTH` (`-100..+100`), `VSENS` (`-100..+100`), `T1_VSENS`/`T4_VSENS`, `VCRV` (`0..7`), `PTL.PENV_TKF` (`-100..+100`).
  - **`FENV` (TVF Env):** 4 times `T1..T4` (`0..1023`), 5 unipolar levels `L0..L4` (`0..1023`), `DEPTH` (`-63..+63`) + `SPTL.FENV_FINE_DEPTH` (`-63..+63`), `VCRV`, `VSENS`, `T1_VSENS`/`T4_VSENS`, `PTL.FENV_TKF`.
  - **`AENV` (TVA Env):** 4 times `T1..T4` (`0..1023`), 3 levels `L1..L3` (`0..1023`, fixed `L0 = 0` start, `L4 = 0` end), `T1_VSENS`/`T4_VSENS`, `PTL.AENV_TKF`, `PTL.ENV_MODE` (`0=NO-SUS` jumps straight to `T4` after `T3`, `1=SUSTAIN` holds `L3` until NoteOff). When `SPTL.ADSR_ENV_SW == 1`, map standard ADSR (`T1=A`, `T2=D`, `L2=L3=S`, `T4=R`, `T3=0`).
  - **Pitfall:** `PTL.DELAY_MODE` (`0=NORMAL`, `1=HOLD`, `2=KEYOFF-NORMAL`, `3=KEYOFF-DECAY`) + `DLY_TIME`/`DLY_TIME_SYNC` delays envelope & oscillator trigger; `KEYOFF-*` fires on NoteOff!
- **Dual LFOs (`LFO1` & `LFO2`) per partial (`zc-data.js` lines 2406–2599):**
  - 11 waveforms (`0..10`): `SIN`, `TRI`, `SAW-UP`, `SAW-DW`, `SQR`, `RND`, `TRP`, `S&H`, `CHS` (chaos), `VSIN` (modified sine), `STEP` (up to `LFO_STEP_MAX + 1` = `1..16` steps, `STEP_1..16` in `-72..+72` semitone/unit scale, per-step `STEP_CURVE_1..16` `0..36`).
  - Controls: `RATE` (`0..1023`) or `RATE_SYNC` (`1`) + `RATE_NOTE` (`0..22`: `1/64T..4` bars using BPM from `C0Cmd::SetTransport`), `OFST` (`-100..+100`), `RATE_DETN` (`0..127`), `DELAY` + `DELAY_KF`, `FADE_MODE` (`ON-IN`, `ON-OUT`, `OFF-IN`, `OFF-OUT`) + `FADE`, `KEY_TRIG` (`OFF`/`ON`), `PHASE_POS` (`0..3` = `0°/90°/180°/270°`), and direct depths `PIT_DEPTH`/`TVF_DEPTH`/`TVA_DEPTH` (`-100..+100`) & `PAN_DEPTH` (`-63..+63`).
  - `CMN.PTL_LFO_LOCK` / `SPMT.PTL_PHS_LOCK`: synchronizes LFO phase across all 4 partials of a voice.
- **Keyfollow & Velocity curves (`PatchRecParamCurveB` `0x0110_5D1E`, `PatchDspProgLaneWrite` `0x0110_A106`):**
  - **Verified keyfollow formula (`0x0110_5D1E`):** `effective_note = usat7(((kf * (note - 60) * 10) + (coarse_sum * 1000) + 60999) / 1000)` where `kf` is `-200..+200` (`100` = 1:1 tracking, `0` = fixed at C4=60). `SPTL.CUTOFF_KF_BP` shifts base point from 60 for filter keyfollow.
  - **Velocity / Mod curves (`0..7`):** `g_awModCurveSrc` (`0x612E_2D44`, byte-verified in Ghidra: 256 B = `128 × u16` LE) implements the exact quadratic scaling table **`round(32768 * (i / 127)^2)`** (`0x0000, 0x0002, 0x0008, ..., 0x8000`). Use Curve `1` = linear, Curve `2` = exact `g_awModCurveSrc` quadratic, and Curves `3..7` = clean-room convex/concave power curves (`v^0.5 .. v^2.5`) + fixed.
  - **Amplitude scaling (`PatchDspProgLaneWrite`):** Roland uses quadratic/exponential level tables (`g_awModCurveSrc[level]`, ~`(level/127)^2`).
- **Portamento, Legato & Analog Feel (`CMN`, `SCMN`):**
  - `PORTA_SW`, `PORTA_MODE` (`NORMAL`/`LEGATO`), `PORTA_TYPE` (`RATE` = constant semitones/sec vs `TIME` = constant glide duration), `PORTA_START` (`PITCH` from current glide vs `NOTE` from last note), `PORTA_TIME` (`0..1023`), `PORTA_CRV` (`0..2`).
  - `ANALOG_FEEL` (`0..127`) + `SCMN.RND_PIT_VAL`/`CONDITION`: per-note subtle pitch/cutoff drift via LCG (`state = state * 0x497D + 1` matching `PatchMonoAlloc`).
- **4-Slot Modulation Matrix (`PTL.MCTL1..4`):**
  - Each of 4 matrix slots has **1 Source** (`0..108`: `OFF`, `CC01..95`, `BEND`, `AFT`, `SYS-CTRL1..4`, `VELOCITY`, `KEYFOLLOW`, `TEMPO`, `LFO1`, `LFO2`, `PIT-ENV`, `TVF-ENV`, `TVA-ENV`) fanning out to **4 independent `(DST, SENS)` pairs** (`DST = 0..48`: `PCH`, `CUT`, `RES`, `LEV`, `PAN`, `DLY`, `REV`, `PIT/TVF/TVA/PAN-LFO1/2`, `LFO1/2-RATE`, env times/depths, `PW`, `PWM`, `FAT`, `XMOD`, `SSAW-DETN`, etc.; `SENS = -63..+63`).
- **`DspParamFWrite` (`0x0112_2D12`):** Vendor Core 1 pushes computed 1 kHz float control outputs directly into indexed DSP parameter slots (`ENVn`/`DPCn`).

### Rust Design
- Pure `#![no_std]`, zero `unsafe` module `mc-1r1/shared/src/mod_engine.rs`:
  - `pub struct MultiStageEnv { stage: EnvStage, level: f32, target: f32, coeff: f32, elapsed_ms: u32 }` with `note_on(params, vel, note)`, `note_off()`, `tick_1khz() -> f32`, `is_finished() -> bool`.
  - `pub struct ZenLfo { phase: f32, step_idx: u8, hold_val: f32, fade_gain: f32, delay_rem_ms: u32, lcg: u32 }` with `trigger(params, note, locked_phase)`, `tick_1khz(params, bpm_x100, gate) -> f32`.
  - `pub struct ModMatrixInputs { pub cc: [f32; 96], pub bend: f32, pub aft: f32, pub sys_ctrl: [f32; 4], pub vel: f32, pub keyfollow: f32, pub tempo: f32, pub lfo1: f32, pub lfo2: f32, pub penv: f32, pub fenv: f32, pub aenv: f32 }`.
  - `pub struct PartialModOutput { pub pitch_cents: f32, pub cutoff_norm: f32, pub reso_norm: f32, pub amp_linear: f32, pub pan: f32, pub pw: f32, pub xmod_depth: f32, pub ssaw_detune: f32, pub rev_send: f32, pub dly_send: f32 }`.
  - `pub fn eval_partial_tick_1khz(state: &mut PartialModState, params: &PartialParams, inputs: &ModMatrixInputs) -> PartialModOutput`.
- **Core 1 glue (`core1/src/partial_ctl.rs`):** Runs `eval_partial_tick_1khz` per active partial at 1 kHz, converts `cutoff_norm`/`reso_norm`/3-band EQ params into biquad/SVF coefficients on Cortex-M4F (hardware FPU!), and writes them via `WriteDspCoefFloatWithEnv` (smooth ramping on `ENV2`/`ENV3`, `env_tc = 2..4` to prevent zipper noise) or `DPC2`/`DPC3`.

---

## Goal 2 — Audio-Rate Multimode Filters, Partial Structures & 3-Band EQ in BMC DSP

### Vendor Ground Truth & Pitfalls
- **Filter Models (`PTL.FILTER_TYPE` & `SPTL`):**
  - `PTL.FILTER_TYPE` (`0..6`): `0=OFF`, `1=LPF` (12/24 dB), `2=BPF`, `3=HPF`, `4=PKG` (peaking), `5=LPF2` (6 dB), `6=LPF3` (12 dB smooth).
  - `SPTL.FILTER_TYPE` (`0=TVF`, `1=VCF`), `SPTL.FILTER_SLOPE` (`-12`/`-18`/`-24` dB/Oct), `SPTL.VCF_TYPE` (`FLAT`, `TYPE-JP`, `TYPE-M` Moog-style ladder, `TYPE-P` Prophet-style), `SPTL.HPF_CUTOFF` (`0..1023`, pre-filter 1-pole HPF), `SPTL.VCF_GC` (resonance bass-loss gain compensation).
- **Partial Structures (`SPMT.STRUCT12` / `SPMT.STRUCT34`, `zc-data.js` lines 2637–2657):**
  - Pairs partials `(1, 2)` and `(3, 4)`: `0=OFF` (parallel), `1=SYNC` (Osc 1 resets Osc 2 phase in `DSP0`), `2=RING` (`RING_OSC1_LEVEL*p1 + RING_OSC2_LEVEL*p2 + RING12_LEVEL*(p1*p2)`), `3=XMOD` (audio-rate linear FM from P1 into P2 phase, `XMOD12_DEPTH` `0..10800` cents), `4=XMOD2` (exponential/2nd-order cross-mod, `XMOD2_12_DEPTH` `0..127`).
- **Per-Partial 3-Band EQ (`EQ`, `zc-data.js` lines 2601–2613):**
  - `SW` (`OFF`/`ON`), Low Shelf (`LO_FREQ` `20..16000` Hz, `LO_GAIN` `-24.0..+24.0` dB in 0.1 dB units), Mid Peaking (`MID_FREQ`, `MID_GAIN`, `MID_Q` `0.5..16.0` in 0.1 units), High Shelf (`HI_FREQ`, `HI_GAIN`).
- **BMC DSP / `s1cc` Filter Pitfalls:**
  - **Never compute `tan`/`sin`/`cos`/`exp` per sample on BMC DSP** for filter or EQ coefficients — compute `g = tan(pi * fc / 44100)` (ZDF-SVF) and biquad `b0,b1,b2,a1,a2` on Core 1 M4F at 1 kHz and pass via `ENV2`/`DPC2`!
  - **SVF / ladder numeric stability:** Clamp normalized `g <= 0.85` (≈ `19.6 kHz` @ 44.1 kHz) and damping `k >= 0.05` (or soft-saturate `tanh` feedback using `x * (27 + x^2) / (27 + 9*x^2)` or `s1_clamp`) so Bank 0 state words never hit `±16.0` saturation on BMC DSP.
  - **Biquad coefficient range:** `a1` reaches `±2.0` (`b0` up to `~4.0` at `+24 dB` EQ boost); pre-scale biquad coefficients by `0.25` on M4F and multiply output by `4.0` (`s1_ldexp(y, 2)`, free scale op in `s1cc`) so `DPC` stays in `[-1.0, 1.0]`!

### Rust Design
- **Core 1 M4F coefficient builder (`shared/src/mod_engine.rs`):**
  - `pub fn svf_coeffs(cutoff_hz: f32, reso_0_1: f32, filter_type: FilterType, slope: FilterSlope) -> SvfCoeffs` (ZDF-SVF `g`, `k`, `a1`, `a2`, `a3`, mix weights `(m_lp, m_bp, m_hp)`).
  - `pub fn eq3_biquad_coeffs(eq: &Eq3Params) -> [BiquadScaled; 3]` (RBJ Audio EQ Cookbook LowShelf / Peak / HighShelf, pre-scaled by `0.25` for unity `DPC`).
- **BMC DSP2 / DSP3 microcode (`mc-1r1/dsp/dsp2_filt.rs`):**
  - Read partial pair `(p_a, p_b)` from `MXM M`/`O` (`8000+v`), apply `STRUCT` (`RING`: `s1_mac2(p_a, g_a, p_b, g_b, p_a * p_b * g_ring)`), run 1-pole pre-HPF → cascaded 2-stage ZDF-SVF (12 dB = 1 stage, 24 dB = 2 stages; optional cubic soft-clip for `VCF`) → 3-band biquad EQ (bypassable via unity coeffs `[0.25, 0, 0, 0, 0]`) → stereo amp/pan (`s1_mac2`) → `MXM Z` (`8400+...`) into `DSP4`.

---

## Verification & Unit Tests
- **Host tests (`make -C mc-1r1 test`):**
  - `env_stages_and_nosus_mode`: step `PENV`/`FENV`/`AENV` through `T1..T4`, verify `SUSTAIN` holds `L3` until `note_off()`, `NO-SUS` proceeds to `T4`, and `AENV` terminates at `0.0`.
  - `lfo_waveforms_and_step_lfo`: verify all 11 LFO shapes stay in `[-1, 1]`, tempo-sync `1/4` at 120 BPM completes 1 cycle in 500 ticks, and `STEP` wraps at `STEP_MAX + 1`.
  - `keyfollow_matches_vendor_curve_b`: verify `kf=100`, `kf=0`, `kf=-100`, `kf=200` against `(kf*(note-60)*10 + 60999)/1000`.
  - `mod_matrix_routing`: verify `MCTL1..4` fans 1 source to 4 destinations with bipolar `SENS` (`-63..+63`) and sums cleanly.
  - `svf_and_eq3_stability`: feed impulse + white noise through Rust reference `dsp2_filt` at `fc = 20 Hz..19 kHz`, `reso = 0..1.0`, `EQ ±24 dB`; assert finite output, zero blow-up, and expected `-3 dB` / `+12 dB` frequency response; verify `s1check.py` SNR `> 85 dB`.
- **On-device verification (MC-101):**
  - Play a ZEN-Core Saw patch with `FENV` sweep, `LFO1` vibrato, `CC 74` cutoff modulation, `RING` structure on Partials 1–2, and `+12 dB` Mid EQ boost; verify smooth, click-free audio matching stock MC-101 v1.82 response.
