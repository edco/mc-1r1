// K042 — SEMANTIC model (not a generated port kernel).
//
// seg 42: 15,683 words / 1,608 insns / 8,188 unit ops (7,115 exact, 589
// measured, 51 inferred, 433 raw across 94 lines).
// meta: chan 5, adrs 32, sig { iomd: 24, mxm: 24, param: 670, mailbox: 514 }.
//
// Selected as #2 highest-ratio segment with remaining unknown `tnop`s
// (`7,939 : 69` / `115.06`; shares the 34-word post-`0x001F` epilogue with
// `seg0025` and `seg0028` at lines 2949..2967).
//
// Topology read from `disasm.program(seg0042)` (DSP5 master bus summer,
// multi-band/channel EQ & matrix, peak metering, and IOMD DAC output):
//
//   1. Table & mailbox init (lines 7..160):
//      * Reads `e040`, loads bank-5 LUTs (`ldb5h7` `0..15`) and parameter/
//        mailbox block (`ac10..ac2b`) into bank-1 workspace (`2065..212e`).
//   2. MXM bus gather & pre-scaling (lines 162..270):
//      * Reads MXM `8266..827b`, `82b8/82b9` from upstream DSPs, scales by
//        `c17a..c19c` into `212a..215a`, and writes `8268..8277`.
//   3. 8-channel / multi-stage matrix & EQ (lines 270..2780):
//      * Processes 8 stereo channels (`20f0..20fe` with `jmp .+272@2` bypass
//        gates at lines 2596..2687), accumulating into `2400..243f`.
//   4. 16-tap `sum8` / `addxy` collapse & peak metering (lines 2781..2936):
//      * Collapses `2400..243f` via `addxy` + `sum8` into `2584..2595`.
//      * Updates 20-channel peak-hold meters (`absy` -> `a006..a019`).
//      * Writes `[2584..258b] * 0.25` to hardware port `[f000]`.
//   5. Master IOMD DAC output (lines 2937..2948) + shared epilogue (2949..2967):
//      * Outputs 4 stereo IOMD buses: `6090/6091`, `60a0/60a1`, `6080/6081`,
//        and `6020/6021` (main stereo DAC), then `e043 -> a01a` and `.words 001f`.
//
// GAPS (documented, not assumed — goal law):
//   G1 94 `raw` lines: 89 init/table lines (`0db3..0dbf` `ldb5h7` 3..15,
//      `ac10..ac2b` `st`, `0x00f0`/`0x01e8` class-layout mismatches) + 5 lines
//      in the shared post-`0x001F` epilogue (`f2c0` `0x2c`, `f8c0` `0x8c` x4).
//   G2 51 `inferred` + 589 `measured` ops (`sum8`, `absy`, `and1i`, `xor1`,
//      `ldb5h7`, `setflags`, `cond`, `hset`): signal path uses documented
//      forms; bit-exact replay stays on `program::Op` (`golden_seg0042`).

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

/// Persistent state for `seg0042` (20 peak-hold meters `a006..a019`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Seg0042Master {
    pub params: MasterOutParams,
    pub meters: [f32; 20],
}

impl Seg0042Master {
    pub fn new(params: MasterOutParams) -> Self {
        Self {
            params,
            meters: [0.0; 20],
        }
    }

    /// Process one frame:
    /// - `mxm_stems`: 8 stereo MXM/matrix stems (`2400..243f`)
    /// - returns 4 stereo IOMD output buses `[6090/91, 60a0/a1, 6080/81, 6020/21]`
    pub fn step(&mut self, mxm_stems: [[f32; 2]; 8]) -> [[f32; 2]; 4] {
        let mut sum = [0.0_f32; 2];
        for (i, stem) in mxm_stems.iter().enumerate() {
            let l = stem[0] * self.params.mxm_trim;
            let r = stem[1] * self.params.mxm_trim;
            sum[0] += l;
            sum[1] += r;
            self.meters[2 * i] = self.meters[2 * i].max(l.abs());
            self.meters[2 * i + 1] = self.meters[2 * i + 1].max(r.abs());
        }
        let mut outs = [[0.0_f32; 2]; 4];
        for (b, g) in self.params.bus_gains.iter().enumerate() {
            outs[b] = [sum[0] * g, sum[1] * g];
        }
        outs
    }
}
