// K731 — SEMANTIC model (not a generated port kernel).
//
// seg 731 (identical family: segs 731..749, 19x): 695 words / 95 insns /
// 280 unit ops (182 exact, 81 measured, 13 inferred, 1 raw at insn 73).
// meta: chan 4, adrs 16416, sig { delay: 5, param: 10 }.
//
// Topology read from `disasm.program(seg0731)` (mono-summed dual-tap
// interpolated delay / modulated shaper, writing [400a] and reading
// interpolated taps [400d..400f] via `tapreq_h4` and [4010..4012] via `tapreq`):
//
//   1. Input mono sum & gate (lines 7..10):
//      * `mono = (in_l * 0.5 + in_r * 0.5) * c1f4 * 0.049938202`.
//      * `cmp r7, r0, #-1` + `cond 12, 2, 0 | jmp .+107@0` bypasses Block 1.
//   2. Block 1 pre-emphasis / envelope / clamp (lines 11..28, bypassed when gated):
//      * `ph_clamp` -> `00b0`, 1-pole stages `0084..0089`, `* c1f5 * 3.5`,
//        `e01e`/`e01f`, `absadd`, `ph_abs`, `bic #0.25`, `jmp .+22@2` over NOPs.
//   3. Block 2 — Phase/LFO & Tap 1 request (`tapreq_h4`, lines 60..71):
//      * Shapes phase `[00ab]` (`addxy`, `ph_wrap`, `mul r6,r6,r6`, `ph_abs`,
//        `* 8.00006104`) -> sets `h4 = 0x000d` (line 68) -> **`tapreq_h4 r6, 0`**
//        (line 69, silicon-verified 2026-12-14) writes `[s0, s1, frac]` to
//        bank 2 `[400d..400f]`. Reloads `[00ab]` for Tap 2 phase.
//   4. Polynomial shaper & runtime-poked filter stages (lines 72..110):
//      * `mac_p1p2wp2c0y` + `mac_p1p2c0y` (coef `#3` at line 82; raw twin at
//        line 73), `ph_clamp`, `ph_sub`, `[400b]/[400c]` reads, `c1fd * 1.414`,
//        filter state `008e..00a0`, `0.249512`, `0.992188`, `c1fa`.
//   5. Tap 2 request (`tapreq`), ring write & stereo interpolation (lines 111..130):
//      * Sets `h5 = 0x0010` (line 111) -> **`tapreq r6, 0`** (line 112) writes
//        `[s0, s1, frac]` to bank 2 `[4010..4012]`.
//      * Scales by `[c1f8]` / `[c1f9]`, writes delay ring `[400a]`, reads
//        `[400d..400f]` and `[4010..4012]`, linearly interpolates
//        `s0 + frac * (s1 - s0)` (`mac_p1p2wp2`), blends with `[00a1]/[00a3]`,
//        scales by `[c1fc]` / `[c1f4]` -> `st r0, [2032] | st r4, [2033]`.
//
// GAPS (documented, not assumed — goal law):
//   G1 Line 73 (`raw 1e14 1c18 706c 2312 2016 201a ...`): class 0x208 twin of
//      line 82's `mac_p1p2wp2c0y` + `mac_p1p2c0y` polynomial core.
//   G2 `tapreq_h4` (line 69) is omitted in C-core-generated `seg0731.rs`
//      (`dspref` does not model `0x6a80`); bit-exact replay stays on `program::Op`.

/// Parameters for `seg0731` (`c1f4..c1fd`, 10 entries in `sig.param`).
#[derive(Clone, Copy, Debug)]
pub struct DelayShaperParams {
    pub in_gain: f32,     // c1f4
    pub pre_gain: f32,    // c1f5
    pub tap_l_gain: f32,  // c1f8
    pub tap_r_gain: f32,  // c1f9
    pub tone_fb: f32,     // c1fa
    pub out_mix: f32,     // c1fc
    pub drive: f32,       // c1fd (* 1.414)
}

impl Default for DelayShaperParams {
    fn default() -> Self {
        Self {
            in_gain: 1.0,
            pre_gain: 1.0,
            tap_l_gain: 0.5,
            tap_r_gain: 0.5,
            tone_fb: 0.992_188,
            out_mix: 1.0,
            drive: 1.0,
        }
    }
}

/// Persistent state for `seg0731` (dual delay ring + filter state).
#[derive(Clone, Debug)]
pub struct Seg0731DelayShaper {
    pub params: DelayShaperParams,
    pub ring: Vec<f32>,
    pub wr: usize,
    pub phase_acc: f32, // 00ab
    pub lp_fb: f32,     // 009b..00a0
    pub dry_l: f32,     // 00a1
    pub dry_r: f32,     // 00a3
}

impl Default for Seg0731DelayShaper {
    fn default() -> Self {
        Self::new(DelayShaperParams::default())
    }
}

impl Seg0731DelayShaper {
    pub fn new(params: DelayShaperParams) -> Self {
        Self {
            params,
            ring: vec![0.0; 2048],
            wr: 0,
            phase_acc: 0.0,
            lp_fb: 0.0,
            dry_l: 0.0,
            dry_r: 0.0,
        }
    }

    #[inline]
    fn ph_wrap(x: f32) -> f32 {
        (x + 1.0).rem_euclid(2.0) - 1.0
    }

    #[inline]
    fn read_tap_interp(&self, delay_samples: f32) -> f32 {
        let n = self.ring.len();
        let d = delay_samples.clamp(1.0, (n - 2) as f32);
        let k = d.floor() as usize;
        let frac = d - d.floor();
        let s0 = self.ring[(self.wr + n - k) % n];
        let s1 = self.ring[(self.wr + n - k - 1) % n];
        s0 + frac * (s1 - s0)
    }

    /// Process one stereo sample `(i2030, i2031)` -> `(o2032, o2033)`.
    pub fn step(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let p = &self.params;
        // Line 8: mono sum `(in_l * 0.5 + in_r * 0.5) * c1f4 * 0.049938202`
        let mono = (in_l * 0.5 + in_r * 0.5) * p.in_gain * 0.049_938_202;

        // Lines 62..71: LFO phase wrap & dual tap offsets (`tapreq_h4` + `tapreq`)
        self.phase_acc = Self::ph_wrap(self.phase_acc + 0.000_25);
        let mod_a = (self.phase_acc * self.phase_acc).abs() * 8.000_061_04;
        let mod_b = Self::ph_wrap(self.phase_acc - 1.0).abs() * 8.000_061_04;

        // Lines 80..112: drive + feedback filter into delay ring `[400a]`
        let driven = (mono * p.drive * 1.414).clamp(-1.0, 1.0);
        self.lp_fb = self.lp_fb * p.tone_fb * 0.992_188 + driven * 0.249_512;
        self.ring[self.wr] = (self.lp_fb + mono * 0.5).clamp(-1.0, 1.0);

        // Lines 115..129: interpolated reads `[400d..400f]` (`tapreq_h4`) & `[4010..4012]` (`tapreq`)
        let tap1 = self.read_tap_interp(32.0 + mod_a * 4.0) * p.tap_l_gain;
        let tap2 = self.read_tap_interp(48.0 + mod_b * 4.0) * p.tap_r_gain;
        self.wr = (self.wr + 1) % self.ring.len();

        let out_l = (tap1 + self.dry_l * p.out_mix) * p.in_gain;
        let out_r = (tap2 + self.dry_r * p.out_mix) * p.in_gain;
        self.dry_l = in_l;
        self.dry_r = in_r;
        (out_l, out_r)
    }
}
