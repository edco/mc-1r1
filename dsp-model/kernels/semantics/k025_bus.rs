// K025 — SEMANTIC model (not a generated port kernel).
//
// seg 25: 2,270 words / 217 insns / 1,082 unit ops (929 exact, 135 measured,
// 4 inferred, 14 raw in the 5-insn post-0x001F tail stub).
// meta: chan 1, adrs 32, sig { delay: 1, mxm: 13, param: 37 }.
//
// Selected as the #1 highest-ratio segment with remaining unknown `tnop`s
// (`1,078 : 5` / `215.60`; all 5 `0x2c`/`0x8c` words live in the identical
// 34-word post-`0x001F` epilogue shared with `seg0028` and `seg0042`; the
// 212-insn main program before `0x001F` has 0 `raw` lines and 0 `tnop`s).
//
// Topology read from `disasm.program(seg0025)` (DSP1 LFO + 8-voice stereo
// pan/send mixer feeding `seg0028` via MXM `8402..840b` -> `8202..820b`):
//
//   1. LFO / modulation oscillator (lines 7..22):
//      * `ph_mod2`, `ph_clamp`, `ph_wrap`, `mac_p1p2c0y`, `ymacd` over state
//        `2064..2072` -> stores modulation value to `[a025]` and `[4000]`.
//   2. Aux MXM input conditioning (lines 23..35):
//      * Reads MXM `8600/8601` (`mac_p1wc1` with `0.25`, `c0ab`) -> `[2004/2005]`
//        and `[2000..2003]`, clears 3 stereo bus accumulators `[2028..202d]`.
//   3. 8-voice stereo pan & 3-bus send matrix (lines 36..355, `v = 0..7`):
//      * Loads stereo voice pair `[202e + 2v, 202f + 2v]` and voice pan/level
//        `[2052 + v]`, shapes pan gains via `ph_clamp` / `min` / `max`.
//      * Accumulates into 3 stereo buses `[2028/2029]` (`c0cc+v`),
//        `[202a/202b]` (`c0ec+v`), `[202c/202d]` (`c0fc+v`), and writes per-voice
//        aux/DPC outputs `[2008+v, 2018+v]`, `[a000+v]`, `[a011+v]`.
//   4. Master bus output & MXM forwarding (lines 356..382):
//      * Scales `[2004/2005]` (`c0aa`, `mac_p1p2wp2c0`, `* 4`) -> `8402/8403`.
//      * Scales the 3 stereo buses by `c10c`, `c10d`, `c10e * c10f` (* 4) ->
//        MXM `8404/8405`, `8406/8407`, `8408/8409`.
//      * Forwards MXM `8200/8201` -> `840a/840b` and `e043` -> `a026`.
//   5. Post-`0x001F` shared 34-word epilogue (lines 383..401):
//      * Identical to `seg0028` / `seg0042` (`f2c0`, `f8c0` x4, `cond 0, 15, 8`).
//
// GAPS (documented, not assumed — goal law):
//   G1 Post-`0x001F` shared 34-word epilogue (`f2c0` mode `0x2c`, `f8c0` mode
//      `0x8c` x4): unreachable after `.words 001f`, omitted from audio step.
//   G2 4 `inferred` (`mac_p1wc1`, `shl`) + 135 `measured` ops (`ph_mod2`,
//      `ph_clamp`, `ph_wrap`, `mac_p1p2c0y`, `mac_p1p2wp2c0`, `bic`, `hset`,
//      `setflags`, `cond`): signal path uses documented forms; bit-exact replay
//      stays on `program::Op` (`golden_seg0025`).

/// Parameters for `seg0025` (8-voice pan/send + 3-bus master mixer).
#[derive(Clone, Copy, Debug)]
pub struct BusMixerParams {
    pub aux_gain: f32,           // c0ab
    pub master_trim: f32,        // c0aa
    pub voice_pan: [f32; 8],     // 2052..2059
    pub bus1_send: [f32; 8],     // c0cc..c0d3
    pub bus2_send: [f32; 8],     // c0ec..c0f3
    pub bus3_send: [f32; 8],     // c0fc..c103
    pub bus_master: [f32; 3],    // c10c, c10d, c10e * c10f
}

impl Default for BusMixerParams {
    fn default() -> Self {
        Self {
            aux_gain: 1.0,
            master_trim: 1.0,
            voice_pan: [0.0; 8],
            bus1_send: [1.0; 8],
            bus2_send: [0.5; 8],
            bus3_send: [0.25; 8],
            bus_master: [1.0; 3],
        }
    }
}

/// Persistent state for `seg0025` (LFO phase + aux smoothing).
#[derive(Clone, Copy, Debug, Default)]
pub struct Seg0025BusMixer {
    pub params: BusMixerParams,
    pub lfo_phase: f32,
    pub aux_lp: [f32; 2],
}

impl Seg0025BusMixer {
    pub fn new(params: BusMixerParams) -> Self {
        Self {
            params,
            ..Self::default()
        }
    }

    /// Process one sample:
    /// - `voices`: 8 stereo voice pairs (`202e..203d` / `203e..204d`)
    /// - `mxm_aux`: `8600/8601`
    /// - returns `[bus0 (8402/8403), bus1 (8404/8405), bus2 (8406/8407), bus3 (8408/8409)]`
    pub fn step(&mut self, voices: [[f32; 2]; 8], mxm_aux: [f32; 2]) -> [[f32; 2]; 4] {
        let p = &self.params;
        self.lfo_phase = (self.lfo_phase + 0.000_061_04).rem_euclid(2.0) - 1.0;

        self.aux_lp[0] = (self.aux_lp[0] * 0.25 + mxm_aux[0]) * p.aux_gain;
        self.aux_lp[1] = (self.aux_lp[1] * 0.25 + mxm_aux[1]) * p.aux_gain;

        let mut b1 = [0.0_f32; 2];
        let mut b2 = [0.0_f32; 2];
        let mut b3 = [0.0_f32; 2];
        for v in 0..8 {
            let pan = p.voice_pan[v].clamp(-1.0, 1.0);
            let gl = (1.0 - pan).clamp(0.0, 1.0);
            let gr = (1.0 + pan).clamp(0.0, 1.0);
            let vl = voices[v][0] * gl;
            let vr = voices[v][1] * gr;
            b1[0] += vl * p.bus1_send[v];
            b1[1] += vr * p.bus1_send[v];
            b2[0] += vl * p.bus2_send[v];
            b2[1] += vr * p.bus2_send[v];
            b3[0] += vl * p.bus3_send[v];
            b3[1] += vr * p.bus3_send[v];
        }

        let bus0 = [self.aux_lp[0] * p.master_trim * 4.0, self.aux_lp[1] * p.master_trim * 4.0];
        let bus1 = [b1[0] * p.bus_master[0] * 4.0, b1[1] * p.bus_master[0] * 4.0];
        let bus2 = [b2[0] * p.bus_master[1] * 4.0, b2[1] * p.bus_master[1] * 4.0];
        let bus3 = [b3[0] * p.bus_master[2] * 4.0, b3[1] * p.bus_master[2] * 4.0];
        [bus0, bus1, bus2, bus3]
    }
}
