// K028 — SEMANTIC model (not a generated port kernel).
//
// seg 28: 1,166 words / 183 insns / 515 unit ops (377 exact, 131 measured,
// 10 inferred, 7 raw across 3 lines in the post-0x001F stub at isa_sha 415de12b).
// meta: chan 3, adrs 32, sig { iomd: 3, mxm: 72, param: 30 }.
//
// Topology read from `disasm.program(seg0028)` (DSP3 stereo IOMD/MXM bus
// conditioner + 8-slot insert-FX dispatch & dry/wet crossfade router):
//
//   1. IOMD/MXM input DC-servo & pre-mix (lines 7..36):
//      * Reads IOMD `60d0/60d1` (`ph_sub` + `6.104e-5` integrator, `c002/c000`)
//        -> `8464/8465`; `60c0/60c1` -> `20d5/20d7`.
//      * Scales MXM `8676/8677` (`c001/c003`) -> `8470/8471` (`* 0.25` -> `20bd/20be`).
//      * Mixes MXM `8208/8209` (`c005`) -> `8474/8475`, `20b9/20ba`, and forwards
//        `8204..8207` -> `8496..8499` and `869a..869d` -> `20c7..20ca`.
//   2. `sum8` stereo cross-mix & `f6`/biquad saturation (lines 41..89):
//      * Sums `8202/8203` with `20c7..20ca` (`sum8`, `c008/c004/c009`), runs
//        `f6` + `mac_p1p2` (`c006/c007/c00a/c00b`) -> `8466..847b`, `8200/8201`,
//        `20cd/20ce`.
//   3. 8 insert-FX sub-slot dispatches & dry/wet split (lines 90..236):
//      * Slot 0 (lines 90..107): dispatches `.slot @0 047e` (`cond 0, 10, 0`),
//        scales `2002/2003` by `c015` -> `846a/846b`, updates `a014/a015`.
//      * Slots 1..7 (lines 106..236, `k = 0..6`): dispatches 7 consecutive
//        `0x580`-word sub-slots (`0b00, 1080, 1600, 1b80, 2100, 2680, 2c00, 3180, 3700`)
//        reading `2008+8k` and writing `200a+8k`.
//      * Computes `w = a02d+5k + c017+k` (`mac_p1wc1`), then splits dry/wet:
//        `dry = in * (1 - w)` (`mac_p1w2`) -> `8600 + 2k`, `wet = in * w` (`mul`)
//        -> `8610 + 2k` (plus `a016 + k`).
//   4. Tail forwarding & post-`0x001F` stub (lines 237..260):
//      * Copies `820a/820b` -> `8478/8479` and `e043` -> `a026`, then `.words 001f`
//        followed by the shared 34-word Bank-0/Bank-2 clearing stub.
//
// GAPS (documented, not assumed — goal law):
//   G1 Sub-slots `047e..3700` are invoked dynamically via `cond 0, 10, 0` and
//      modeled here as an optional stereo callback.
//   G2 Post-`0x001F` 34-word clearing stub (`stidx_h7` `0x2c`, `f8c0` `0x8c` x4)
//      runs only when dispatched separately; bit-exact replay stays on `golden_seg0028`.

/// Parameters for `seg0028` (`c000..c02e` + `a02d..a050` dry/wet weights).
#[derive(Clone, Copy, Debug)]
pub struct InsertMixerParams {
    pub dc_gain_a: f32,         // c002
    pub dc_gain_b: f32,         // c001 / c003
    pub sum_gain: f32,          // c004 / c008 / c009
    pub sat_drive: f32,         // c006 / c007 / c00a / c00b
    pub wet_mix: [f32; 7],      // c017..c01d + a02d..a04b
}

impl Default for InsertMixerParams {
    fn default() -> Self {
        Self {
            dc_gain_a: 1.0,
            dc_gain_b: 1.0,
            sum_gain: 0.5,
            sat_drive: 1.0,
            wet_mix: [0.5; 7],
        }
    }
}

/// Persistent state for `seg0028` (DC-servo integrators `20d1..20d8`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Seg0028InsertRouter {
    pub params: InsertMixerParams,
    pub dc_a: [f32; 2],
    pub dc_b: [f32; 2],
}

impl Seg0028InsertRouter {
    pub fn new(params: InsertMixerParams) -> Self {
        Self {
            params,
            ..Self::default()
        }
    }

    /// Process one frame:
    /// - `iomd_a` (`60d0/60d1`), `iomd_b` (`60c0/60c1`), `mxm_sum` (`8202/8203`)
    /// - `slot_fn`: sub-slot processor for the 7 insert-FX slots (`0b00..3180`)
    /// - returns `(bus_out [2] -> 847a/847b, dry [7] -> 8600..860d, wet [7] -> 8610..861d)`
    pub fn step<F>(
        &mut self,
        iomd_a: [f32; 2],
        iomd_b: [f32; 2],
        mxm_sum: [f32; 2],
        mut slot_fn: F,
    ) -> ([f32; 2], [[f32; 2]; 7], [[f32; 2]; 7])
    where
        F: FnMut(usize, [f32; 2]) -> [f32; 2],
    {
        let p = &self.params;
        let mut cond_a = [0.0_f32; 2];
        let mut cond_b = [0.0_f32; 2];
        for i in 0..2 {
            let da = iomd_a[i] - self.dc_a[i];
            self.dc_a[i] += da * 6.104e-5;
            cond_a[i] = da * p.dc_gain_a;

            let db = iomd_b[i] - self.dc_b[i];
            self.dc_b[i] += db * 6.104e-5;
            cond_b[i] = db * p.dc_gain_b;
        }

        let bus = [
            (cond_a[0] + cond_b[0] + mxm_sum[0]) * p.sum_gain * p.sat_drive,
            (cond_a[1] + cond_b[1] + mxm_sum[1]) * p.sum_gain * p.sat_drive,
        ];

        let mut dry = [[0.0_f32; 2]; 7];
        let mut wet = [[0.0_f32; 2]; 7];
        for k in 0..7 {
            let fx = slot_fn(k, bus);
            let w = p.wet_mix[k].clamp(0.0, 1.0);
            // Lines 118..122: `mac_p1w2` (`in * (1 - w)`) -> 8600+2k, `mul` (`in * w`) -> 8610+2k
            dry[k] = [fx[0] * (1.0 - w), fx[1] * (1.0 - w)];
            wet[k] = [fx[0] * w, fx[1] * w];
        }
        (bus, dry, wet)
    }
}
