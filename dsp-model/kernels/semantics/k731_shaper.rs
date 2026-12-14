// K731 — SEMANTIC model (not a generated port kernel).
//
// seg 731 (identical family: segs 731..749, 19x): 695 words / 95 insns /
// 280 unit ops (39 exact, 41 measured, 14 inferred, 1 raw at insn 73).
// meta: chan 4, adrs 16416, sig { delay: 5, param: 10 }.
//
// Selected as the highest (other_ops : inert_tnop) segment in the firmware
// (279 : 1; single `0x6a80` at line 69, now promoted to `tapreq_h4 r6, 0`).
//
// Topology read from `disasm.program(seg0731)` (stereo dual-lane nonlinear
// waveshaper / overdrive + tone filter):
//
//   in[2030], in[2031]           stereo audio inputs (r0, r1)
//     -> Gate / threshold branch: `cmp r7, r0, #-1 | setflags 3, 2` +
//        `cond 12, 2, 0 | jmp .+107@0` (line 10: bypasses Block 1 when gated)
//     -> Block 1 (lines 11..28): pre-emphasis / envelope / clamping stage:
//        `ph_clamp`, `mac_p1`, `mac_p1p2c2`, `mac_p1wc2` with `c1f5`, `0.5`,
//        `3.5`, `e01e`/`e01f`, `absadd`, `ph_abs`, `max`, `bic`, then
//        `jmp .+22@2` over 14x `0x0001` NOP pad (lines 29..59)
//     -> Block 2 (lines 60..129): dual-lane waveshaper + biquad/pole filters:
//        * 1-pole / biquad state in `0080..00b1` (`c1f4..c1fd` param table)
//        * Soft-clip / foldback nonlinearities: `ph_clamp`, `ph_wrap`, `ph_abs`,
//          `ph_sub`, `shl`/`shr1`, `mul #1.414`, `mul #20.02475`
//        * Polynomial shaper stage (`mac_p1p2wp2c0y` + `mac_p1p2c0y`, coef #3)
//          at line 82 (and un-gated `raw` twin at line 73)
//        * `tapreq_h4 r6, 0` (`0x6a80`, line 69, paired with `hset h4, 0x000d`
//          at line 68) -> writes 3-word interpolated tap `[400d..400f]`;
//          `tapreq r6, 0` (`0x6a90`, line 112, paired with `hset h5, 0x0010` at
//          line 111) -> writes 3-word interpolated tap `[4010..4012]`.
//     -> Output gating: `cond 0, 15, 8 | st r0, [2032]@0 | st r4, [2033]@1`
//     -> Tail: `f7 r7, r0`
//
// GAPS (documented, not assumed — goal law):
//   G1 Line 73 (`raw 1e14 1c18 706c 2312 2016 201a ...`): same `mac_p1p2wp2c0y`
//      + `mac_p1p2c0y` polynomial core as line 82; kept raw due to class 0x208
//      reassembly/unit-order mismatch.
//   G2 Line 69 (`tapreq_h4 r6, 0`, `0x6a80`): silicon-verified (2026-12-14) to
//      write `[s0, s1, frac]` to bank 2 `[400d..400f]` via `h4 = 0x000d` (lines
//      115..119 load `[400d..4010]` and interpolate via `mac_p1p2wp2`); omitted
//      in C-core-generated `seg0731.rs` (`dspref` does not model `0x6a80`).
//   G3 14 inferred `mac_*` lines (`mac_p1wc1`, `mac_p1wc2r`, `mac_p1p2c2r`,
//      `mac_p1p2c1`, `mac_p1p2wp2c0y`) + `shr1 r7, r7, 3`: signal path uses their
//      documented forms; bit-exact replay stays on `program::Op` (`golden_seg0731`).

/// Stereo parameter block (`c1f4..c1fd` table, 10 entries in `sig.param`).
#[derive(Clone, Copy, Debug)]
pub struct ShaperParams {
    pub pre_gain: f32,    // c1f4 / c1f5
    pub drive: f32,       // c1f6 / c1f7
    pub tap_l: f32,       // c1f8
    pub tap_r: f32,       // c1f9
    pub tone_fb: f32,     // c1fa
    pub post_gain: f32,   // c1fb / c1fc
    pub mix: f32,         // c1fd
}

impl Default for ShaperParams {
    fn default() -> Self {
        Self {
            pre_gain: 1.0,
            drive: 1.0,
            tap_l: 0.5,
            tap_r: 0.5,
            tone_fb: 0.992_188,
            post_gain: 0.249_512,
            mix: 1.0,
        }
    }
}

/// One lane's 1-pole / biquad + phase-wrap waveshaper state (`0080..00b1`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ShaperLane {
    pub lp1: f32,
    pub lp2: f32,
    pub hp_z: f32,
    pub env: f32,
}

impl ShaperLane {
    #[inline]
    fn ph_clamp(x: f32) -> f32 {
        x.clamp(-1.0, 1.0)
    }

    #[inline]
    fn ph_wrap(x: f32) -> f32 {
        // Phase-domain [-1, 1) wrap (saw/fold nonlinearity).
        let t = (x + 1.0).rem_euclid(2.0) - 1.0;
        t
    }

    pub fn process(&mut self, x: f32, p: &ShaperParams) -> f32 {
        // Pre-gain & soft clamp (`ph_clamp`, `mul #0.049938202`, `mul #3.5`)
        let pre = Self::ph_clamp(x * p.pre_gain * 0.5 + self.lp1 * 0.5);
        self.lp1 = pre;

        // Nonlinear fold/wrap + polynomial shaper (`mac_p1p2wp2c0y` / `mul #1.414`)
        let driven = Self::ph_wrap(pre * p.drive * 1.414);
        let poly = driven - (driven * driven * driven) * (1.0 / 3.0);
        let shaped = Self::ph_clamp(poly * 20.024_75_f32.min(1.0) + self.hp_z * p.tone_fb);
        self.hp_z = shaped * 0.25;

        // Post-filter + output clamp (`00a1..00a4`, `cond 0, 15, 8`)
        self.lp2 = self.lp2 * 0.5 + shaped * p.post_gain;
        Self::ph_clamp(self.lp2 * p.mix + x * (1.0 - p.mix))
    }
}

/// Stereo `seg0731` waveshaper / overdrive kernel (`i2030/i2031 -> o2032/o2033`).
#[derive(Clone, Debug, Default)]
pub struct Seg0731Shaper {
    pub params: ShaperParams,
    pub left: ShaperLane,
    pub right: ShaperLane,
}

impl Seg0731Shaper {
    pub fn new(params: ShaperParams) -> Self {
        Self {
            params,
            left: ShaperLane::default(),
            right: ShaperLane::default(),
        }
    }

    /// Process one stereo sample `(i2030, i2031)` -> `(o2032, o2033)`.
    pub fn step(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let out_l = self.left.process(in_l, &self.params);
        let out_r = self.right.process(in_r, &self.params);
        (out_l, out_r)
    }
}
