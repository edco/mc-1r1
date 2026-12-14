// K042 — SEMANTIC model (not a generated port kernel).
//
// seg 42: 15,683 words / 1,608 insns / 8,188 unit ops (7,148 exact, 681
// measured, 10 inferred, 300 raw across 76 lines at isa_sha 415de12b).
// meta: chan 5, adrs 32, sig { iomd: 24, mxm: 24, param: 670, mailbox: 514 }.
//
// Topology read from `disasm.program(seg0042)` (DSP5 master output bus
// summer, Bank-1 indexed 16-channel matrix/EQ, peak-hold metering, and IOMD
// DAC output):
//
//   1. Bank-5 LUT & mailbox init (lines 7..160):
//      * Reads `e040`, loads 16 bank-5 LUT entries (`ldb5h7` `0..15`) and
//        mailbox block (`ac10..ac2b`) into bank-1 workspace (`2065..212e`).
//   2. MXM gather & pre-scaling (lines 162..270):
//      * Reads MXM `8266..827b` and `82b8/82b9` from upstream DSPs, scales by
//        `c17a..c19c` into `212a..215a`, and writes `8268..8277`.
//   3. Bank-1 indexed 16-channel matrix & EQ (lines 270..2780):
//      * Uses `hset h4/h5/h6` + `ldb1idx_h4`/`ldb1idx_h5`/`ldb1idx_h6`
//        (`0x60/0x64/0x68`) over `2521..255f` (`c167..c16f`), updating
//        `20f0..20fe` and accumulating into `2400..243f`.
//   4. 16-tap `addxy` + `sum8` collapse & peak metering (lines 2781..2936):
//      * Collapses `2400..243f` (`[2400+i] + [2420+i]` pairs via `addxy` and
//        `sum8`) into `2584..2595`.
//      * Updates 20 peak-hold meters (`absy` gated by `cond 4, 5, 2` ->
//        `a006..a019`) and writes `[2584..258b] * 0.25` to `[f000]`.
//   5. Master IOMD DAC output (lines 2937..2948) + shared stub (2949..2967):
//      * Outputs 4 stereo IOMD buses (`6090/6091`, `60a0/60a1`, `6080/6081`,
//        `6020/6021`), stores `e043 -> a01a`, then `.words 001f` + shared
//        34-word Bank-0/Bank-2 clearing stub.
//
// GAPS (documented, not assumed — goal law):
//   G1 76 `raw` lines: `0db3..0dbf` (`ldb5h7` 3..15) / `ac10..ac2b` (`st`) init
//      lines + 3 lines in the shared post-`0x001F` stub.
//   G2 10 `inferred` + 681 `measured` ops: bit-exact replay stays on
//      `program::Op` (`golden_seg0042`).

/// Master output parameters for `seg0042`.
#[derive(Clone, Copy, Debug)]
pub struct MasterOutParams {
    pub mxm_trim: f32,
    pub bus_gains: [f32; 4], // 6090/91, 60a0/a1, 6080/81, 6020/21
}

impl Default for MasterOutParams {
    fn default() -> Self {
        Self {
            mxm_trim: 1.0,
            bus_gains: [1.0; 4],
        }
    }
}

/// Persistent state for `seg0042` (16-channel matrix `2400..243f` + 20 meters `a006..a019`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Seg0042Master {
    pub params: MasterOutParams,
    pub meters: [f32; 20], // a006..a019
    pub f000_out: [f32; 8], // [2584..258b] * 0.25
}

impl Seg0042Master {
    pub fn new(params: MasterOutParams) -> Self {
        Self {
            params,
            ..Self::default()
        }
    }

    /// Process one frame:
    /// - `quads`: 16x 4-channel bank-1 matrix stems (`2400..243f`, collapsed via `addxy` + `sum8`)
    /// - returns 4 stereo IOMD output buses `[6090/91, 60a0/a1, 6080/81, 6020/21]`
    pub fn step(&mut self, quads: [[f32; 4]; 16]) -> [[f32; 2]; 4] {
        let mut bus_l = 0.0_f32;
        let mut bus_r = 0.0_f32;
        for (i, q) in quads.iter().enumerate() {
            // Lines 2880..2898: `addxy` + `sum8` over 4-word bank-1 slices -> `2584..2595`
            let collapsed = (q[0] + q[1] + q[2] + q[3]) * self.params.mxm_trim;
            if i & 1 == 0 {
                bus_l += collapsed;
            } else {
                bus_r += collapsed;
            }
            if i < 8 {
                self.f000_out[i] = collapsed * 0.25;
            }
            // Lines 2905..2926: `absy` peak-hold update into `a006..a019`
            self.meters[i] = self.meters[i].max(collapsed.abs());
        }

        let mut outs = [[0.0_f32; 2]; 4];
        for (b, g) in self.params.bus_gains.iter().enumerate() {
            outs[b] = [bus_l * g, bus_r * g];
        }
        outs
    }
}
