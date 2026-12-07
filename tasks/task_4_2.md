# Task 4.2 — Unified Oscillator Layer (Hardware PCM Wave Generator + VA / Noise)

- **Files:** `mc-1r1/shared/src/mmio/dsp_lanes.rs`, `mc-1r1/shared/src/osc_math.rs` (declare in `lib.rs`), `mc-1r1/core1/src/pcm_gen.rs`, `mc-1r1/dsp/dsp0_osc.rs`, `mc-1r1/tools/build_dsp.py`
- **Depends on:** Task 1.2 (`wpf_muse`/`spf_muse` parsers), Task 4.1 (multi-DSP runtime & `build_dsp.py`)
- **Vendor Oracle:** `PatchDspProgLaneWrite` (`0x0110_A106`), `PatchDspLaneBoot` (`0x0110_A610`), `PatchRecSlotWalk` (`0x6100_2AA0`), `VoiceLaneCtlValidSet` (`0x0111_19DC`), `DspVoicePairKick` (`0x0111_9282`)
- **Reference Specs:** `mc-1r1/docs/AUDIO_AND_DSP.md` (§3–§4), `mc-101-re/docs/muse_pcmx_sound_table_formats.md` (§3–§4, §7), `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` (`SPTL`), `roland-plugout-reveng/sdk/s1cc/include/s1dsp.h`

---

## Goal 1 — Core 1 Hardware PCM Wave Generator Driver (`Wave ROM` + `ERAM` → `MXM0M`)

### Vendor Ground Truth & Pitfalls
- **Verified Hardware PCM Voice Triad (`slot = 0..511`, hardware-verified audibly on MC-101):**
  - **Param (`0x411C_C000 + slot * 0x20`):**
    - `+0x00`: `0`
    - `+0x04`: `pitch_rate` in linear **4.28 fixed-point** (`0x1000_0000` = 1.0× @ 44.1 kHz).
    - `+0x08`: `0` (read-back ack bit `0x1000_0000` during kill-arm check per `PatchDspLaneBoot`).
    - `+0x0C`: routing word `0x8000_0000 | ((mxm0_slot & 0x1FF) << 8)` — routes voice output to **`MXM0M[mxm0_slot]`** (`0x411D_0000 + mxm0_slot * 4`, DSP0 ISA `8000 + mxm0_slot`).
    - `+0x10`: amplitude word (`wpf.gain * linear_scale` for ROM; `((wUV6 << gain_shift) * master >> 12) << 16` for linear ERAM).
    - `+0x14`: `0` (pair-kick link word in `DspVoicePairKick`: `pair_slot * 0x100`).
    - `+0x18`: `dsp_param` (`wpf.dsp_param`, typically `0x1000_0000`).
    - `+0x1C`: `0x1000_0000` (ROM) or `0` (ERAM, or pair-kick target in `DspVoicePairKick`).
  - **Mail (`0x4118_4000 + slot * 0x20`):**
    - `+0x00`: `ctrl` — bit 27 (`0x0800_0000`) = Forward, bit 28 (`0x1000_0000`) = Reverse, bit 11 (`0x0000_0800`) = **SET** for compressed Wave ROM / **CLEAR** for 16-bit linear ERAM, bit 8 (`0x0000_0100`) = one-shot (`1`) vs loop (`0`).
    - `+0x04`: `base_addr` — physical Wave-Bus byte base:
      - ERAM (64 MiB, CS0): `0x0000_0000..=0x03FF_FFFF`
      - `RolandPCM-EX` (64 MiB, CS1): `0x1000_0000..=0x13FF_FFFF`
      - `RolandPCMX` (`wpf_muse_cmn`, 64 MiB, CS1): `0x1400_0000..=0x17FF_FFFF` (`partition_base + wpf.rom_bank * 0x0100_0000`)
      - `wpf_muse_snsyn` (bank `10`) = `0x1000_0000`, `wpf_muse_ax_jd` (bank `11`) = `0x11D0_0000` (verified from `wromInfo_KY022.bin` in `task_1_2.md`), `wpf_muse_cmn` (bank `8`) = `0x1400_0000`; `wpf_muse_metro` (bank `4`) & `wpf_muse_rpg68` (bank `21`) runtime bases are resolved at Core 1 boot via the verified `SdAppInitCore` (`0x6107_6B14`) / `Core1PostInitB` (`0x0110_E2C8`) scan of the `0x612B_A82C` CS1/CS2 Wave ROM slots against `0x612B_A2CC` (`"RolandRPG68"` entry 24; see `task_1_2.md`).
    - `+0x08` / `+0x0C` / `+0x10`: `wave_start` / `loop_start` / `wave_end` in **24.8 fixed-point byte offsets** (`byte_offset << 8`).
    - `+0x14` / `+0x18` = `0`; `+0x1C` = `0x1000_0000` (ROM) / `0` (ERAM).
  - **Status (`0x411C_0000 + slot * 4`):** Write `(dir << 26) | 0x8000_0000` (`dir = 1` fwd → `0x8400_0000`, `dir = 2` rev → `0x8800_0000`) **last**, after Param + Mail + `dmb()`. Clear bit 31 (`&= 0x7FFF_FFFF`) to stop cleanly; check `VoiceLaneCtlValidSet` (`|= 0x8000_0000`).
- **CRITICAL MINEFIELD — Wave-Bus `0x4110_00E4` Permanent Latch:**
  - Writing an out-of-range `base_addr` (e.g. ARM SDRAM `0x6180_0000`), an unmapped bank, or `loop >= end` / `start >= end` latches `0x4110_00E4 = 0xC000_0000` and `0x4110_00EC |= 0x0800_0000` until a **full board power cycle**.
  - **Mandatory guard (`PatchRecSlotWalk` `0x6100_2AA0`):** For linear ERAM (`ctrl` bit 11 clear), add `0x40` lead-in (`start = s*2 + 0x40`, `end = e*2 + 0x3E`) and enforce a **minimum `0x10`-byte (8-sample) margin** between `start`/`loop` and `end` (in reverse mode, swap `start`/`end` and keep `start >= end + 0x10`).
- **Pitch calculation (`PatchDspProgLaneWrite` `0x0110_A106` & `PatchDspLaneBoot` `0x0110_A610`):**
  - ROM millicents: `delta = (note - wpf.root_key) * 1000 + (coarse_tune_sum) * 1000 + (fine_tune_sum) * 10 + wpf.fine_tune_1 + wpf.fine_tune_2` (units = `0.001` semitones = `0.1` cent; `12000` = 1 octave).
  - Linear 4.28 rate: `rate = round(2^(delta / 12000.0) * 0x1000_0000)` clamped to `0x0001_0000..=0xFFFF_FFFF`.
  - User ERAM sample with native `sample_rate_hz`: `rate = round((sample_rate_hz / 44100.0) * 2^(delta / 12000.0) * 0x1000_0000)`.
- **Stereo pairing:** When `wave_num_r != 0` (or stereo ERAM), arm two consecutive Hardware PCM slots (`slot`, `slot+1`) targeting adjacent `MXM0M` channels (`mxm_l`, `mxm_r`) and kick both status words back-to-back (`VoiceLaneCtlValidSet`).
- **Hardware PCM-Sync phase-reset wiring (decompiled from `DspVoicePairKick` `0x0111_9282`):** Links carrier lane `idx = recA[+0xC] * recA[+0x1F]` to modulator `pair_word = recB[+0xC] * recB[+0x1F] * 0x100` using status word `puCtl = 0x411C_0000 + idx * 4` (`state = (*puCtl & 0x7FFF_FFFF) >> 26`):
  - `state == 1`: assert gate bit `*puCtl |= 0x800` + `dmb()`, then fall into `state in {1, 3}` path.
  - `state in {1, 3}`: write `pair_word` to `0x411C_C014 + idx * 0x20`, set `0x4118_4000[idx * 8] = (v & 0x07FF_FFFF) + 0x2800_0000`, and install state `5` via `*puCtl = (*puCtl & 0x83FF_FFFF) + 0x1400_0000`.
  - Odd active states `state in {0xB, 0xD, 0xF, 0x11, 0x13, 0x15}`: advance `*puCtl = (*puCtl & 0x83FF_FFFF) | (((state + 1) & 0x1F) << 26)` and write `pair_word` to `0x411C_C01C + idx * 0x20`.

### Rust Design
- **Pure `#![no_std]` helpers (`shared/src/osc_math.rs` + `shared/src/mmio/dsp_lanes.rs`):**
  - `pub struct PcmVoiceDesc { pub base_addr: u32, pub ctrl: u32, pub start_24_8: u32, pub loop_24_8: u32, pub end_24_8: u32, pub pitch_rate_4_28: u32, pub gain_word: u32, pub dsp_param: u32, pub mxm0_slot: u16, pub dir_bits: u8 }`
  - `pub fn validate_pcm_desc(d: &PcmVoiceDesc) -> Result<(), PcmBoundsError>`: rejects any `base_addr` outside ERAM (`0x0000_0000..0x0400_0000`) or valid Wave ROM (`0x1000_0000..0x1800_0000`, extendable via `wromInfo`), enforces `mxm0_slot < 512`, `0x10`-byte separation guard, and forward/reverse monotonicity.
  - `pub fn pitch_millicents_to_rate_4_28(millicents: i32, sample_rate_hz: u32) -> u32` (uses `f32`/`exp2` approximation or 256-entry LUT with linear interp, zero `std`).
  - `pub fn wpf_to_pcm_desc(wpf: &WpfRecord, partition_base: u32, note: u8, detune_millicents: i32, gain_q15: u16, mxm0_slot: u16) -> Result<PcmVoiceDesc, PcmBoundsError>`.
- **Core 1 driver (`core1/src/pcm_gen.rs`):**
  - `pub unsafe fn arm_pcm_lane(slot: u16, desc: &PcmVoiceDesc) -> Result<(), PcmBoundsError>`: calls `validate_pcm_desc` **before any MMIO write**, clears status bit 31, writes Param (`0x411C_C000`), Mail (`0x4118_4000`), `dmb()`, then Status (`0x411C_0000`).
  - `pub unsafe fn update_pcm_pitch_gain(slot: u16, rate_4_28: u32, gain_word: u32)` (live 1 kHz updates for pitch bend / LFO / AENV without retriggering).
  - `pub unsafe fn stop_pcm_lane(slot: u16)` (clears bit 31 of `0x411C_0000 + slot * 4`).

---

## Goal 2 — ZEN-Core VA & Noise Oscillators in BMC DSP Microcode

### Vendor Ground Truth & Pitfalls
- **`SPTL` Oscillator modes (`ZENCORE-PARAMETERS.md` `SPTL`):**
  - `OSC_TYPE` (`0..4`): `0=PCM`, `1=VA`, `2=PCM-Sync`, `3=SuperSAW`, `4=Noise`.
  - `VA_FORM` (`0..8`): `0=SAW`, `1=SQR` (with `PW` `0..127` & `PWM_DEPTH` `-63..63`), `2=TRI`, `3=SIN`, `4=RAMP`, `5=JUNO`, `6=TRI2`, `7=TRI3`, `8=SIN2`; plus `VA_INVERT_SW`, `FAT` (`0..127`), `OSC_ATT` (`0..255`).
  - `SuperSAW`: 7 detuned sawtooth oscillators controlled by `SSAW_DETUNE` (`0..127`) using classic Roland JP-8000 detune ratios (`[-1.0, -0.629, -0.195, 0.0, +0.195, +0.629, +1.0]` scaled by a clean-room quadratic/exponential `SSAW_DETUNE` curve matching `g_awModCurveSrc`).
  - `Noise`: White/Pink noise via a deterministic 24-bit LCG/LFSR in DSP Bank 0 state (per `memory_banks_dma.md` L274/L369, Bank 7 `E013` is undocumented in Roland JX programs; an explicit DSP LFSR guarantees bit-identical, reproducible noise across all DSP cores).
- **`s1cc` / BMC DSP compiler pitfalls (`s1dsp.h`, `s1cc_compiler_internals.md`, `tools/build_dsp.py`):**
  - **Only constant-iteration loops:** `clang`/`rustc` must fully unroll voice loops; no dynamic loop bounds.
  - **Unity `DPC` scaling:** Profiling shim (`DPC_SHIM_C`) MUST span `[-1.0, 1.0]` (or `[0, 1]`) for every `dpc(slot)` so `s1cc` keeps unity scale `s = 1.0`; otherwise Core 1 M4F IEEE-754 writes will be silently rescaled.
  - **Speculated branches:** Avoid `select` over unbounded expressions (e.g. `t / dt` in PolyBLEP) without `s1_range(x, lo, hi)` or guarded clamping, or `s1cc`'s range profiler explodes the polynomial scale.
  - **Register budget:** BMC DSP has 8 regs (`r0..r7`); prefer `s1_wrap`, `s1_tri`, `s1_clamp`, `s1_abs`, `s1_mac2`, `s1_sum3` intrinsics to minimize VLIW instruction count and avoid Bank 0 spills.
  - **PolyBLEP anti-aliasing:** Use branchless `polyblep(phase, dt)` (phase in `[-1, 1)`, `dt = 2*f/44100` from `DPC0`) for Saw/Square/Ramp/Juno; `s1_tri(phase)` for Triangle; degree-5 minimax `sin(pi*x)` for Sine.

### Rust Design
- **Core 1 M4F ↔ DSP0/DSP1 `DPC` per-voice parameter layout (8 floats/voice slot):**
  - `dpc(8*v + 0)`: `phase_inc` (`2.0 * freq_hz / 44_100.0`, includes pitch bend/PENV/LFO/drift)
  - `dpc(8*v + 1)`: `osc_mode` (packed selector or continuous crossfade weights: `w_pcm`, `w_saw`, `w_sqr`, `w_tri`, `w_sin`, `w_noise`)
  - `dpc(8*v + 2)`: `pw` (pulse width `-0.95..+0.95`, modulated by `PWM_DEPTH` + LFO)
  - `dpc(8*v + 3)`: `ssaw_detune` (detune step for SuperSAW secondary phases)
  - `dpc(8*v + 4)`: `pcm_gain` (scales `MXM0M[v]` hardware PCM input; `0.0` for pure VA)
  - `dpc(8*v + 5)`: `va_gain` (scales VA/Noise output * `OSC_ATT` * polarity `VA_INVERT_SW`)
  - `dpc(8*v + 6)`: `sync_ratio` (for hard-sync / PCM-Sync master-to-slave phase ratio)
  - `dpc(8*v + 7)`: `noise_gain`
- **DSP0 / DSP1 microcode (`mc-1r1/dsp/dsp0_osc.rs`):**
  - Per voice `v`: read `pcm_in = mxm0_in(v)` (hardware PCM sample from `MXM0M[8000+v]`), step VA phase with `s1_wrap(phase + inc)`, compute waveform + PolyBLEP correction, mix `out = pcm_in * pcm_gain + va_out * va_gain + noise * noise_gain`, store to `MXM Z` (`8400 + v`) for `DSP2` (and `DSP1` → `DSP3`).
  - Keep a separate SuperSAW kernel variant (or allocate 7 consecutive phase states across a voice pair) if VLIW instruction budget per DSP exceeds 1024 words at 44.1 kHz.

---

## Verification & Unit Tests
- **Host tests (`make -C mc-1r1 test`):**
  - `pcm_bounds_validator_rejects_latch_hazards`: verify `0x6180_0000` (ARM SDRAM), `0x0400_0000` (past ERAM), `loop == end`, `end - start < 0x10`, and `mxm0_slot >= 512` all return `Err(PcmBoundsError)`.
  - `pitch_rate_accuracy`: `delta = 0` → `0x1000_0000`, `+12000` (+1 oct) → `0x2000_0000`, `-12000` (-1 oct) → `0x0800_0000`, `+7000` (perfect fifth) within 0.05 cents of `2^(7/12)`.
  - `s1check.py` offline SNR check on `dsp0_osc.rs` (`> 85 dB` SNR vs native Rust reference across Saw, Square/PWM, Triangle, Sine).
- **On-device verification (MC-101):**
  - Trigger `wpf_muse_cmn` Grand Piano (`cmn[9]` @ `0x1400_0000`) and verify exact A440 tuning with `root_key` + `fine_tune_1`/`2` against a chromatic tuner.
  - Trigger VA Saw, Square (sweep `PW`), Triangle, Sine, SuperSAW, and Noise at C3–C6; verify clean pitch tracking and zero Wave-Bus latch (`0x4110_00E4 & 0xC000_0000 == 0`).
