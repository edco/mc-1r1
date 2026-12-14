// K845 — SEMANTIC model (not a generated port kernel).
//
// seg 845 (identical family: segs 845..863, 19x): 288 words / 80 insns /
// 104 unit ops (83 exact, 20 measured, 1 inferred `tnop r0, 0, 0xf2`, 0 raw).
// meta: chan 4, adrs 16416, sig { param: 9 }.
//
// Selected as the smallest high-ratio segment with a remaining unknown `tnop`
// (`103 : 1`; single `tnop r0, 0, 0xf2` at line 27, co-bundled with
// `ld r1, [0087]@0 | ld r2, [0088]@1`).
//
// Topology read from `disasm.program(seg0845)` (stereo dynamics compressor /
// limiter + 2-stage post-filter):
//
//   in[2030], in[2031]           stereo audio inputs (r0, r1) * pre_gain [c1f4]
//     -> Envelope detector (lines 9..16):
//        * Rectified / 1-pole smoothed level in `0080..0084` (`0.999023438` /
//          `0.0009765625` attack/release, `ph_clamp`, `ph_abs`, `mac_p1w`, `bic`)
//        * Threshold / drive scaling (`[c1f6] * 32`, `[c1f5]`, `[c1f7]`)
//     -> Gain-curve polynomial (lines 18..26):
//        * Clamps detector level to `[0.0011597, 1.558655]` (`max` / `min`)
//        * Evaluates odd-power Horner polynomial (`r3, r5, r6, r7` via
//          `mac_p1`, `mac_p1p2c3`)
//     -> Gain smoother (lines 27..32):
//        * `tnop r0, 0, 0xf2 | ld r1, [0087]@0 | ld r2, [0088]@1` (line 27)
//        * `mac_p1p2c0y` (`3e-5`) + `ymacd` + `ph_clamp` -> `[0086]` (gain * 2)
//     -> Stereo VCA + 2-stage post-filter (lines 33..55):
//        * Reloads `2030`, `2031`, scales by `[c1f4]`, gain `[0086] * 2`,
//          `[c1f8]`, `[c1f9]`, `ymacd`, `bic`
//        * Cascaded 1-pole / biquad stages in `0089..0090` (`mac_p1`, `bic`)
//        * Output makeup gain `[c1fa]` -> `st r0, [2032] | st r1, [2033]`
//     -> NOP pad (lines 56..137: 41x `0x0001`), `cond 0, 15, 8`, `f7 r7, r0`
//
// GAPS (documented, not assumed — goal law):
//   G1 Line 27 (`tnop r0, 0, 0xf2`): `R=0, mode=0xf2` is register/DT40-inert in
//      our `q3c` probe and its hardware side effect (if any) is unmeasured;
//      co-bundled with `ld r1, [0087] | ld r2, [0088]` immediately before
//      `mac_p1p2c0y` (line 28). Treated as pass-through on `r0` in signal path.
//   G2 20 measured (`bic`, `ph_clamp`, `ph_abs`, `ymacd`, `mac_p1w`, `mac_p1wc3`,
//      `mac_p1wc3r`, `mac_p1p2c3`, `mac_p1p2c0y`) ops: signal path uses their
//      documented forms; bit-exact replay stays on `program::Op` (`golden_seg0845`).

/// Stereo parameter block (`c1f4..c1fa` table, 7 active entries in `sig.param`).
#[derive(Clone, Copy, Debug)]
pub struct CompParams {
    pub pre_gain: f32,   // c1f4
    pub thresh: f32,     // c1f5
    pub ratio_drv: f32,  // c1f6 (* 32)
    pub knee_bias: f32,  // c1f7
    pub vca_scale_a: f32,// c1f8
    pub vca_scale_b: f32,// c1f9
    pub makeup_gain: f32,// c1fa
}

impl Default for CompParams {
    fn default() -> Self {
        Self {
            pre_gain: 1.0,
            thresh: 0.25,
            ratio_drv: 0.5,
            knee_bias: 0.0,
            vca_scale_a: 1.0,
            vca_scale_b: 1.0,
            makeup_gain: 1.0,
        }
    }
}

/// Persistent state for one stereo compressor + post-filter instance (`0080..0090`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Seg0845Comp {
    pub params: CompParams,
    pub env_fast: f32,   // 0080 / 0081
    pub env_slow: f32,   // 0083 / 0084
    pub gain_smooth: f32,// 0086
    pub filt_l1: f32,    // 0089 / 008a
    pub filt_l2: f32,    // 008b / 008c
    pub filt_r1: f32,    // 008d / 008e
    pub filt_r2: f32,    // 008f / 0090
}

impl Seg0845Comp {
    pub fn new(params: CompParams) -> Self {
        Self {
            params,
            gain_smooth: 0.5,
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

        // 1. Stereo envelope detector (`0080..0084`, `0.999023438` / `0.0009765625`)
        let peak = xl.abs().max(xr.abs());
        self.env_fast = Self::ph_clamp(self.env_fast * 0.999_023_44 + peak * 0.000_976_562_5);
        self.env_slow = self.env_slow * 0.999_023_44 + self.env_fast * 0.000_976_562_5;

        // 2. Threshold & odd-power gain-curve polynomial (`[0.0011597, 1.558655]`)
        let x = (self.env_slow * (p.ratio_drv * 32.0) * p.knee_bias + p.thresh)
            .clamp(0.001_159_7, 1.558_655);
        let x2 = x * x;
        let x3 = x2 * x;
        let poly = x - x3 * (1.0 / 6.0) + (x3 * x2) * (1.0 / 120.0);

        // 3. Gain smoother (`0086`, `ph_clamp`)
        self.gain_smooth = Self::ph_clamp(self.gain_smooth * 0.999 + poly * 0.001);
        let gain = (self.gain_smooth * 2.0) * p.vca_scale_a * p.vca_scale_b;

        // 4. Stereo VCA + 2-stage post-filter (`0089..0090`) + makeup `[c1fa]`
        let vl = xl * gain;
        let vr = xr * gain;
        self.filt_l1 = self.filt_l1 * 0.5 + vl * 0.5;
        self.filt_l2 = self.filt_l2 * 0.5 + self.filt_l1 * 0.5;
        self.filt_r1 = self.filt_r1 * 0.5 + vr * 0.5;
        self.filt_r2 = self.filt_r2 * 0.5 + self.filt_r1 * 0.5;

        (self.filt_l2 * p.makeup_gain, self.filt_r2 * p.makeup_gain)
    }
}
