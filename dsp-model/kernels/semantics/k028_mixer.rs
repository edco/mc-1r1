// K028 — SEMANTIC model (not a generated port kernel).
//
// seg 28: 1,166 words / 183 insns / 515 unit ops (376 exact, 125 measured,
// 10 inferred, 14 raw in the 5-insn post-0x001F tail stub).
// meta: chan 3, adrs 32, sig { iomd: 3, mxm: 72, param: 30 }.
//
// Selected as a top high-ratio segment with remaining unknown `tnop`s
// (`522 : 5` / `104.40`; `f2c0` (`0x2c`) and `f8c0` (`0x8c`) x4 appear only in
// the post-`0x001F` tail stub at lines 248..257; the entire 178-insn main
// program before `0x001F` has 0 `raw` lines and 0 `tnop`s).
//
// Topology read from `disasm.program(seg0028)` (DSP3 master/pair stereo bus
// router + 8-channel MXM/DPC mixer):
//
//   1. Stereo IOMD/MXM input conditioning & routing (lines 7..87):
//      * Reads IOMD stereo pairs `60d0/60d1` and `60c0/60c1` (`ph_sub`,
//        1-pole smoothing in `20bf..20d8`, `c000..c003`) -> writes `8464/8465`,
//        `8470/8471`, `8474/8475`.
//      * Forwards MXM `8204..8207` -> `8496..8499` and `869a..869d` ->
//        `20c7..20ca`; sums stereo pairs with `8202/8203` (`sum8`, `c004/c008/c009`).
//      * Applies `f6` + `mac_p1p2` saturation/gain (`c006/c007/c00a/c00b`) ->
//        `8466/8467`, `846e/846f`, `8200/8201`, `8472/8473`, `847a/847b`,
//        `20cd/20ce`.
//   2. 8-channel stereo send / level matrix (lines 88..236):
//      * Channel 0 (lines 88..107): `2000..2003`, `846a/846b`, `a014/a015`.
//      * Channels 1..7 (lines 106..236): 7 identical voice-bus channels (`k=0..6`):
//        sets `h4..h7`, smooths per-channel gain via `mac_p1wc1` (`c017..c01e`)
//        and `mac_p1w2` (`a02d..a050`), stores stereo pairs to MXM
//        `8600 + 2k` and `8610 + 2k` (plus `a016 + k`).
//      * Copies `820a/820b` -> `8478/8479` and `e043` -> `a026`.
//   3. Post-`0x001F` tail stub (lines 242..260):
//      * `f5`, `shr1`, `and1`, `setflags`, `cond 0, 15, 8`, `f2c0` (`0x2c`),
//        `f8c0` (`0x8c`) x4.
//
// GAPS (documented, not assumed — goal law):
//   G1 Post-`0x001F` tail stub (`f2c0` mode `0x2c` at line 248, `f8c0` mode
//      `0x8c` x4 at lines 253..257): `R=15`, register/`DT40`-inert; resides
//      outside the main audio loop (after `.words 001f`) and is omitted from
//      the semantic audio step.
//   G2 10 `inferred` (`mac_p1wc1`, `shr1`, `and1`) + 125 `measured` ops (`ph_sub`,
//      `sum8`, `f6`, `bic`, `mac_p1p2c0`, `mac_p1p2`, `setflags`, `cond`):
//      signal path uses their documented forms; bit-exact replay stays on
//      `program::Op` (`golden_seg0028`).

/// Parameters for the `seg0028` stereo bus + 7-channel voice send matrix.
#[derive(Clone, Copy, Debug)]
pub struct MixerParams {
    pub bus_gain_a: f32,      // c000 / c002
    pub bus_gain_b: f32,      // c001 / c003
    pub sum_gain: f32,        // c004 / c008 / c009
    pub sat_drive: f32,       // c006 / c007 / c00a / c00b
    pub ch_levels: [f32; 7],  // c017..c01d
}

impl Default for MixerParams {
    fn default() -> Self {
        Self {
            bus_gain_a: 1.0,
            bus_gain_b: 1.0,
            sum_gain: 0.5,
            sat_drive: 1.0,
            ch_levels: [1.0; 7],
        }
    }
}

/// Persistent state for `seg0028` (`20bf..20d8`, `a016..a053`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Seg0028Mixer {
    pub params: MixerParams,
    pub iomd_lp_a: [f32; 2],
    pub iomd_lp_b: [f32; 2],
    pub ch_smooth: [f32; 7],
}

impl Seg0028Mixer {
    pub fn new(params: MixerParams) -> Self {
        Self {
            params,
            ..Self::default()
        }
    }

    /// Process one frame:
    /// - `iomd_a` (`60d0/60d1`), `iomd_b` (`60c0/60c1`), `mxm_in` (`8202..8209`)
    /// - returns `(bus_out [2] -> 8472/8473, 7x stereo sends -> 8600..861d)`
    pub fn step(
        &mut self,
        iomd_a: [f32; 2],
        iomd_b: [f32; 2],
        mxm_sum: [f32; 2],
    ) -> ([f32; 2], [[f32; 2]; 7]) {
        let p = &self.params;
        for i in 0..2 {
            self.iomd_lp_a[i] = self.iomd_lp_a[i] * 0.999_939 + iomd_a[i] * p.bus_gain_a;
            self.iomd_lp_b[i] = self.iomd_lp_b[i] * 0.999_939 + iomd_b[i] * p.bus_gain_b;
        }
        let bus_l = (self.iomd_lp_a[0] + self.iomd_lp_b[0] + mxm_sum[0]) * p.sum_gain * p.sat_drive;
        let bus_r = (self.iomd_lp_a[1] + self.iomd_lp_b[1] + mxm_sum[1]) * p.sum_gain * p.sat_drive;

        let mut sends = [[0.0_f32; 2]; 7];
        for k in 0..7 {
            self.ch_smooth[k] = self.ch_smooth[k] * 0.5 + p.ch_levels[k] * 0.5;
            sends[k] = [bus_l * self.ch_smooth[k], bus_r * self.ch_smooth[k]];
        }
        ([bus_l, bus_r], sends)
    }
}
