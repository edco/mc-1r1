// K845 — SEMANTIC model (not a generated port kernel).
//
// seg 845 (identical family: segs 845..863, 19x): 288 words / 80 insns /
// 104 unit ops (83 exact, 21 measured, 0 inferred, 0 raw at isa_sha 415de12b).
// meta: chan 4, adrs 16416, sig { param: 9 }.
//
// Topology read from `disasm.program(seg0845)` (envelope-modulated oscillator
// / ring-modulator + runtime-poked stereo Direct-Form-I biquad):
//
//   1. Input & detector pre-mix (lines 7..11):
//      * `in_l = [2030] * c1f4`, `in_r = [2031] * c1f4`.
//      * `mac_p1w` combines `in_l`, `in_r`, and `bic(in_r, #0.024969101)`.
//   2. DC-blocking HPF + rectifier + 2-pole LPF (lines 12..15):
//      * HPF (`-0.999023438`, `0.998046875`, `0.999023438`, state `0080..0082`)
//        -> `ph_clamp` -> `ph_abs`.
//      * 2-pole LPF (`0.0009765625`, `0.998046875`, state `0081..0084`).
//   3. Drive/threshold & odd-power polynomial (lines 16..26):
//      * `x = (env * (c1f6 * 32) * c1f7 + c1f5).clamp(0.0011597, 1.558655)`.
//      * Evaluates `poly(x)` over `x, x^2, x^3, x^5` using runtime-poked
//        immediates (`#1`, `#0` in RAM, `mac_p1` / `mac_p1p2c3`).
//   4. `pow2 r0, 0` (`0.5`) + 2-tap gain smoother (lines 27..32):
//      * `pow2 r0, 0` loads `r0 = 0.5`; `ld r1, [0087]`, `ld r2, [0088]` read
//        the Bank-0 ring-shifted history of `[0086]`.
//      * `mac_p1p2c0y` (`3e-5`), `ymacd` (x2), `ph_clamp` -> `[0086]`,
//        scaled `* 2` into `r3`.
//   5. Modulated dry/wet mix (lines 33..38):
//      * Reloads `in_l = [2030] * c1f4`, `in_r = [2031] * c1f4`.
//      * `wet = in * (r3 * c1f8 * c1f9)`, `ymacd` adds `in + c1f9 * wet`,
//        scaled by `bic(in_r, #1)`.
//   6. Runtime-poked stereo Direct-Form-I biquad (lines 39..55):
//      * State `0089..008c` (L: `x1, x2, y1, y2`) and `008d..0090` (R), with
//        6 runtime-poked `bic` coefficients (RAM defaults `#1, #0, #0, #1, #0, #0`
//        = unity pass-through).
//      * Scaled by `[c1fa]` (`out_gain`) -> `st r0, [2032] | st r1, [2033]`.
//
// GAPS (documented, not assumed — goal law):
//   G1 Lines 23..26 and 39..52 use runtime-poked RAM immediates (0 in ROM).
//   G2 Bit-exact quantization/rounding stays on `program::Op` (`golden_seg0845`).

/// Parameters for `seg0845` (`c1f4..c1fa` + runtime-poked polynomial/biquad).
#[derive(Clone, Copy, Debug)]
pub struct ModParams {
    pub pre_gain: f32,      // c1f4
    pub env_bias: f32,      // c1f5
    pub env_drive: f32,     // c1f6 (* 32)
    pub env_scale: f32,     // c1f7
    pub mod_depth_a: f32,   // c1f8
    pub mod_depth_b: f32,   // c1f9
    pub out_gain: f32,      // c1fa
    pub poly_c1: f32,       // poked line 23 (#1 in ROM)
    pub biquad_b: [f32; 3], // poked lines 38, 39, 42
    pub biquad_a: [f32; 2], // poked lines 45, 49
}

impl Default for ModParams {
    fn default() -> Self {
        Self {
            pre_gain: 1.0,
            env_bias: 0.0,
            env_drive: 0.5,
            env_scale: 1.0,
            mod_depth_a: 1.0,
            mod_depth_b: 1.0,
            out_gain: 1.0,
            poly_c1: 1.0,
            biquad_b: [1.0, 0.0, 0.0],
            biquad_a: [0.0, 0.0],
        }
    }
}

/// Persistent state for `seg0845` (`0080..0090`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Seg0845ModBiquad {
    pub params: ModParams,
    pub hpf_x1: f32,      // 0080
    pub hpf_y1: f32,      // 0081
    pub lpf_y1: f32,      // 0083
    pub lpf_y2: f32,      // 0084
    pub osc_z1: f32,      // 0087 (ring-shifted from 0086)
    pub osc_z2: f32,      // 0088 (ring-shifted from 0087)
    pub bq_l: [f32; 4],   // 0089..008c (x1, x2, y1, y2)
    pub bq_r: [f32; 4],   // 008d..0090 (x1, x2, y1, y2)
}

impl Seg0845ModBiquad {
    pub fn new(params: ModParams) -> Self {
        Self {
            params,
            ..Self::default()
        }
    }

    #[inline]
    fn ph_clamp(x: f32) -> f32 {
        x.clamp(-1.0, 1.0)
    }

    /// Process one stereo sample `(i2030, i2031)` -> `(o2032, o2033)`.
    pub fn step(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let p = &self.params;
        let xl = in_l * p.pre_gain;
        let xr = in_r * p.pre_gain;

        // 1-2. Detector pre-mix -> DC-block HPF -> |.| -> 2-pole LPF (`0080..0084`)
        let det_in = (xl + xr) * (xr * 0.024_969_101);
        let hpf = Self::ph_clamp(det_in * -0.999_023_44 + self.hpf_y1 * 0.998_046_9 + self.hpf_x1 * 0.999_023_44);
        self.hpf_x1 = Self::ph_clamp(-det_in);
        self.hpf_y1 = hpf.abs();
        self.lpf_y1 = self.lpf_y1 * 0.998_046_9 + hpf.abs() * 0.000_976_562_5;
        self.lpf_y2 = self.lpf_y2 * 0.000_976_562_5 + self.lpf_y1;

        // 3. Drive/threshold & odd-power polynomial (`[0.0011597, 1.558655]`)
        let x = (self.lpf_y2 * (p.env_drive * 32.0) * p.env_scale + p.env_bias)
            .clamp(0.001_159_7, 1.558_655);
        let poly = p.poly_c1 * x;

        // 4. `pow2 r0, 0` (0.5) + 2-tap smoother (`0086..0088`)
        let s0 = 0.5_f32 + self.osc_z1 * 3e-5 - self.osc_z2;
        let s1 = Self::ph_clamp(s0 + poly * self.osc_z1);
        let s2 = Self::ph_clamp(s1 + poly * self.osc_z2);
        self.osc_z2 = self.osc_z1;
        self.osc_z1 = s1;
        let mod_gain = s2 * 2.0;

        // 5. Modulated dry/wet mix
        let wet_l = xl * mod_gain * p.mod_depth_a * p.mod_depth_b;
        let wet_r = xr * mod_gain * p.mod_depth_a * p.mod_depth_b;
        let mix_l = xl + p.mod_depth_b * wet_l;
        let mix_r = xr + p.mod_depth_b * wet_r;

        // 6. Runtime-poked stereo Direct-Form-I biquad (`0089..0090`)
        let yl = p.biquad_b[0] * mix_l
            + p.biquad_b[1] * self.bq_l[0]
            + p.biquad_b[2] * self.bq_l[1]
            + p.biquad_a[0] * self.bq_l[2]
            + p.biquad_a[1] * self.bq_l[3];
        self.bq_l = [mix_l, self.bq_l[0], yl, self.bq_l[2]];

        let yr = p.biquad_b[0] * mix_r
            + p.biquad_b[1] * self.bq_r[0]
            + p.biquad_b[2] * self.bq_r[1]
            + p.biquad_a[0] * self.bq_r[2]
            + p.biquad_a[1] * self.bq_r[3];
        self.bq_r = [mix_r, self.bq_r[0], yr, self.bq_r[2]];

        (yl * p.out_gain, yr * p.out_gain)
    }
}
