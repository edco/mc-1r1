// K025 — SEMANTIC model (not a generated port kernel).
//
// seg 25: 2,270 words / 217 insns / 1,082 unit ops (930 exact, 141 measured,
// 4 inferred, 7 raw across 3 lines in the post-0x001F stub at isa_sha 415de12b).
// meta: chan 1, adrs 32, sig { delay: 1, mxm: 13, param: 37 }.
//
// Topology read from `disasm.program(seg0025)` (DSP1 LFO + 16-voice stereo
// cross-feed pan/balance & 4-send / 3-bus master mixer feeding `seg0028` via
// MXM `8402..840b` -> `8202..820b`):
//
//   1. Coupled/damped LFO & comparator (lines 7..22):
//      * `mac_p1p2c0y`, `ymacd`, `ph_mod2`, `ph_clamp`, `ph_wrap`, `cmp`,
//        `bic #1` over state `2064..2072` -> stores to `[a025]` and `[4000]`.
//   2. Aux MXM input conditioning (lines 23..35):
//      * Reads MXM `8600/8601` (`mac_p1wc1` with `0.25`, `c0ab`) -> `[2004/2005]`
//        and `[2000..2003]`, clears bus accumulators `[2028..202d]`.
//   3. 16-channel stereo cross-feed balance & 4-send matrix (lines 36..355, `v = 0..15`):
//      * Loads stereo pair `[202e + 2v, 202f + 2v]` and balance `p = [2052 + v]`
//        (Note: `v = 15` reads `[204e]` on line 355).
//      * Cross-feed balance law (lines 36..42):
//          `g_ll = (1 - p).clamp(0, 1)`, `g_lr = (-p).clamp(0, 1)`
//          `g_rr = (1 + p).clamp(0, 1)`, `g_rl = (p).clamp(0, 1)`
//          `L' = (L * g_ll + R * g_lr) * trim[v]` (`c0bc + v`)
//          `R' = (R * g_rr + L * g_rl) * trim[v]` (`c0bc + v`)
//      * Accumulates with 4 send tables (`c0cc+v`, `c0dc+v`, `c0ec+v`, `c0fc+v`)
//        into `[2028/2029]`, `[202a/202b]`, `[202c/202d]`, plus per-voice aux
//        `[2008+v, 2018+v]`, `[a000+v]`, `[a011+v]`.
//   4. Master bus output & MXM forwarding (lines 356..382):
//      * `mac_p1p2wp2c0` + `* 4` on `[2004/2005]` (`c0aa`) -> `8402/8403`.
//      * Scales `[2028/2029]` (`c10c * 4`) -> `8404/8405`, `[202a/202b]`
//        (`c10d * 4`) -> `8406/8407`, `[202c/202d]` (`c10e * c10f * 4`) -> `8408/8409`.
//      * Forwards `8200/8201` -> `840a/840b` and `e043` -> `a026`.
//   5. Post-`0x001F` shared 34-word clearing stub (lines 383..401).
//
// GAPS (documented, not assumed — goal law):
//   G1 Post-`0x001F` 34-word clearing stub (`stidx_h7` `0x2c`, `f8c0` `0x8c` x4)
//      is omitted from the main audio step; bit-exact replay stays on `golden_seg0025`.

/// Parameters for `seg0025` (16-channel cross-feed balance + 3-bus master mixer).
#[derive(Clone, Copy, Debug)]
pub struct BusMixerParams {
    pub aux_gain: f32,            // c0ab
    pub master_trim: f32,         // c0aa
    pub voice_pan: [f32; 16],     // 2052..2061 (16 channels)
    pub voice_trim: [f32; 16],    // c0bc..c0cb
    pub bus1_send: [f32; 16],     // c0cc..c0db
    pub bus2_send: [f32; 16],     // c0dc..c0eb
    pub bus3_send: [f32; 16],     // c0ec..c0fb
    pub bus4_send: [f32; 16],     // c0fc..c10b
    pub bus_master: [f32; 4],     // c10c, c10d, c10e, c10f
}

impl Default for BusMixerParams {
    fn default() -> Self {
        Self {
            aux_gain: 1.0,
            master_trim: 1.0,
            voice_pan: [0.0; 16],
            voice_trim: [1.0; 16],
            bus1_send: [1.0; 16],
            bus2_send: [0.5; 16],
            bus3_send: [0.25; 16],
            bus4_send: [0.0; 16],
            bus_master: [1.0; 4],
        }
    }
}

/// Persistent state for `seg0025` (LFO state + aux smoothing).
#[derive(Clone, Copy, Debug, Default)]
pub struct Seg0025BusMixer {
    pub params: BusMixerParams,
    pub lfo_x: f32,
    pub lfo_y: f32,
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
    /// - `voices`: 16 stereo voice pairs (`202e..204d`)
    /// - `mxm_aux`: `8600/8601`
    /// - returns `[8402/8403, 8404/8405, 8406/8407, 8408/8409]`
    pub fn step(&mut self, voices: [[f32; 2]; 16], mxm_aux: [f32; 2]) -> [[f32; 2]; 4] {
        let p = &self.params;
        // Coupled/damped LFO step (lines 9..22)
        let nx = (self.lfo_x + 0.062_679_11 * self.lfo_y).clamp(-1.0, 1.0);
        self.lfo_y = (self.lfo_y - 0.062_679_11 * nx).clamp(-1.0, 1.0);
        self.lfo_x = nx;

        self.aux_lp[0] = (self.aux_lp[0] * 0.25 + mxm_aux[0]) * p.aux_gain;
        self.aux_lp[1] = (self.aux_lp[1] * 0.25 + mxm_aux[1]) * p.aux_gain;

        let mut b28 = [0.0_f32; 2];
        let mut b2a = [0.0_f32; 2];
        let mut b2c = [0.0_f32; 2];

        for v in 0..16 {
            let pan = p.voice_pan[v];
            let g_ll = (1.0 - pan).clamp(0.0, 1.0);
            let g_lr = (-pan).clamp(0.0, 1.0);
            let g_rr = (1.0 + pan).clamp(0.0, 1.0);
            let g_rl = pan.clamp(0.0, 1.0);

            let l = (voices[v][0] * g_ll + voices[v][1] * g_lr) * p.voice_trim[v];
            let r = (voices[v][1] * g_rr + voices[v][0] * g_rl) * p.voice_trim[v];

            b28[0] += l * (p.bus1_send[v] + p.bus3_send[v]);
            b28[1] += r * (p.bus1_send[v] + p.bus3_send[v]);
            b2a[0] += l * p.bus2_send[v];
            b2a[1] += r * p.bus2_send[v];
            b2c[0] += l * p.bus4_send[v];
            b2c[1] += r * p.bus4_send[v];
        }

        let bus0 = [self.aux_lp[0] * p.master_trim * 4.0, self.aux_lp[1] * p.master_trim * 4.0];
        let bus1 = [b28[0] * p.bus_master[0] * 4.0, b28[1] * p.bus_master[0] * 4.0];
        let bus2 = [b2a[0] * p.bus_master[1] * 4.0, b2a[1] * p.bus_master[1] * 4.0];
        let bus3 = [
            b2c[0] * p.bus_master[2] * p.bus_master[3] * 4.0,
            b2c[1] * p.bus_master[2] * p.bus_master[3] * 4.0,
        ];
        [bus0, bus1, bus2, bus3]
    }
}
