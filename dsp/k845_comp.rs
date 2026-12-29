// Playbook worked example (`mc-1r1/docs/EDSL-PORTING-PLAYBOOK.md` Rung 0).
// This file is the source of truth; bmc_edsl differential tests include it
// directly (2026-12-23: the old `bmc_edsl/examples/` copies were removed).
// SEG_0845 — Faithful semantic Rust eDSL port of stock MC-101 DSP4 segment 845
// (chan 4 = DSP4; 288 stock halfwords / 80 insns; 61 exact + 19 measured, 0 raw).
//
// Signal flow (matching `disasm.program(seg845)` lines 6..54):
//   1. Stereo input pre-gain (`[2030]/[2031] * [c1f4]`) -> mono detector sum (`* 0.024969100952148438`)
//   2. DC-blocking HPF (`0080..0082`, `-0.9990234375 / 0.998046875 / 0.9990234375`) -> `|.|`
//      -> 1-pole LPF (`0083..0085`, `0.000_976_562_5 / 0.998_046_875`)
//   3. Drive/threshold (`* (env_drive * 32) * env_scale + env_bias`, clamped `[0.00115966796875, 1.55865478515625]`)
//      -> degree-5 runtime-poked polynomial (`c0..c5`, stock defaults `c1 = 1.0`, others `0.0`)
//   4. 2-tap resonant/gain smoother (`0086..0088`):
//      `s0 = 0.5 + z1 * 2.9981136322021484e-5 - z2`
//      `s1 = clamp_unit(z1 + poly * s0)` -> `[0086]`
//      `s2 = clamp_unit(z2 + poly * s1)` -> `[0087]`
//      `mod_gain = s1 * 2.0`
//   5. Stereo modulated wet/dry mix: `mix = wet + x * mod_depth_b` (`wet = x * mod_gain * mod_depth_a`)
//   6. Stereo 2-stage poked biquad (`0089..008c` L, `008d..0090` R) -> `* [c1fa]` -> `[2032]/[2033]`.
//
// 2026-12-23: `seg0845` is the STEREO-PAIR + LAYOUT-TABLE port of this segment
// (see `bmc_edsl::stereo`): named cell descriptors at the top, one expression
// tree per channel pair. The oracle builder `seg0845_baseline` (verbatim
// hand-unrolled `_l`/`_r` body) lives in `mc-1r1/dsp/baselines/
// k845_comp_baselines.rs`; the differential tests (`tests/stereo_sugar.rs`)
// prove the sugar port bit-exact against it.

use bmc_edsl::combinators::dot2;
use bmc_edsl::mc101_layout::{VOICE_IN, VOICE_OUT};
use bmc_edsl::prelude::*;

// =============================================================================
// Segment layout table (names = stock bundle-stream semantics).
// Cross-segment cells (VOICE_IN/VOICE_OUT) come from `bmc_edsl::mc101_layout`.
// =============================================================================

/// Host env/mod parameters, contiguous: pre_gain, env_bias, env_drive,
/// env_scale, mod_depth_a, mod_depth_b, out_gain (`0xc1f4..0xc1fa`).
pub const ENV_PARAMS: Cells = Cells::at(0xc1f4, 7);

/// DC-blocking HPF + envelope LPF state (`0080..0085`).
pub const ENV_STATE: Cells = Cells::at(0x0080, 6);
/// 2-tap gain smoother state (`0086..0088`).
pub const SMOOTH_STATE: Cells = Cells::at(0x0086, 3);
/// 2-stage biquad state: L `0089..008c`, R `008d..0090` (stock stride = len).
pub const BQ_STATE: StereoCells = StereoCells::at(0x0089, 4);

pub fn seg0845() -> Kernel {
    build_kernel("seg0845", |k| {
        let in_st = k.view_stereo(VOICE_IN);
        let out_st = k.view_stereo(VOICE_OUT);
        let p = k.view(ENV_PARAMS);
        let env = k.view(ENV_STATE);
        let sm = k.view(SMOOTH_STATE);
        let bq = k.view_stereo(BQ_STATE);

        // Runtime-poked immediates (stock template defaults: poly_c1 = 1.0, b0 = a0 = 1.0, rest 0.0)
        let poly_c0 = k.poked32("poly_c0", 0.0);
        let poly_c1 = k.poked32("poly_c1", 1.0);
        let poly_c2 = k.poked32("poly_c2", 0.0);
        let poly_c3 = k.poked32("poly_c3", 0.0);
        let poly_c4 = k.poked32("poly_c4", 0.0);
        let poly_c5 = k.poked32("poly_c5", 0.0);

        let bq_b0 = k.poked32("bq_b0", 1.0);
        let bq_b1 = k.poked32("bq_b1", 0.0);
        let bq_b2 = k.poked32("bq_b2", 0.0);
        let bq_a0 = k.poked32("bq_a0", 1.0);
        let bq_a1 = k.poked32("bq_a1", 0.0);
        let bq_a2 = k.poked32("bq_a2", 0.0);

        // 1. Stereo pre-gain + detector mono mix (lines 6..11)
        let pre_gain = p.get(0);
        let audio = (in_st.get(0) * pre_gain).round();

        let det_k = 0.024_969_100_952_148_438;
        let det_in = dot2(audio.l(), det_k, audio.r(), det_k).round();
        let det_clamped = det_in.clamp_unit();

        // 2. DC-blocking HPF -> |.| -> 1-pole LPF (lines 10..15)
        let hpf_prev = dot2(env.get(1), -0.999_023_437_5, env.get(2), 0.998_046_875).round();
        let hpf = (det_clamped * 0.999_023_437_5 + hpf_prev).round();
        env.set(0, det_clamped);
        env.set(1, hpf);

        let hpf_abs = hpf.abs();
        let lpf_prev = dot2(env.get(4), 0.000_976_562_5, env.get(5), 0.998_046_875).round();
        let lpf = (hpf_abs * 0.000_976_562_5 + lpf_prev).round();
        env.set(3, hpf_abs);
        env.set(4, lpf);

        // 3. Drive/threshold & degree-5 polynomial (lines 14..25)
        let env_drive = p.get(2);
        let drive = (env_drive * 32.0).round();
        let env_scaled = (lpf * drive).round();
        let env_scale = p.get(3);
        let env_bias = p.get(1);
        let x = (env_scaled * env_scale + env_bias)
            .round()
            .clamp(0.001_159_667_968_75, 1.558_654_785_156_25);

        let x2 = (x * x).round();
        let x3 = (x2 * x).round();
        let p01 = (x * poly_c1 + poly_c0).round();
        let p03 = (dot2(x2, poly_c2, x3, poly_c3) + p01).round();
        let x4 = (x3 * x).round();
        let x5 = (x2 * x3).round();
        let poly = (dot2(x4, poly_c4, x5, poly_c5) + p03).round();

        // 4. 2-tap smoother (lines 26..32):
        //    `pow2 r0, 0` = 0.5, `mac_p1p2c0y` computes `s0 = 0.5 + z1 * 2.9981136322021484e-5 - z2`
        let z1 = sm.get(1);
        let z2 = sm.get(2);
        let s0 = (z1 * 2.998_113_632_202_148_4e-5 - z2 + 0.5).round();
        let s1 = (z1 + poly * s0).round().clamp_unit();
        sm.set(0, s1);
        let s2 = (z2 + poly * s1).round().clamp_unit();
        sm.set(1, s2);
        let mod_gain = (s1 * 2.0).round();

        // 5. Stereo modulated mix (lines 33..37)
        let mod_depth_a = p.get(4);
        let mod_depth_b = p.get(5);
        let wet = ((audio * mod_gain).round() * mod_depth_a).round();
        let mix = (wet + audio * mod_depth_b).round();

        // 6. Stereo 2-stage poked biquad -> output gain (lines 38..54)
        let z1 = bq.get(1);
        let z2 = bq.get(2);
        let z3 = bq.get(3);

        bq.set(0, mix);

        let s1 = (((mix * bq_b0).round() + z1 * bq_b1).round() + z2 * bq_b2).round();
        bq.set(1, s1);

        let s2 = (((s1 * bq_a0).round() + z2 * bq_a1).round() + z3 * bq_a2).round();
        bq.set(2, s2);

        let out_gain = p.get(6);
        out_st.set(0, s2 * out_gain);
    })
}

