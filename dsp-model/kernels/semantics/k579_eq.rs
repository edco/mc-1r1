// K579 — SEMANTIC model (not a generated port kernel).
//
// segs 579-597 (19x, identical listing, `sig.param = 8`) are a STEREO
// BIQUAD-CASCADE EQ with tapped bands, decoded entirely from
// exact/measured lines (evidence-only grammar; docs/kernels/
// evidence_clean_segments.json).
//
// Structure read from the listing (lane A; lane B = slot window +0x28):
//   4 biquads, direct form I, each split across 2 mac stages:
//     sec0 LP: b0, 2*b0, b0        a1 = -1.91943  a2 = +0.922555
//     sec1 BP: b0, -2*b0, b0       (same denominator: LP->BP cascade)
//     sec2 LP: b0, 2*b0, b0        a1 = -1.31251  a2 = +0.494514
//     sec3 BP: b0, -2*b0, b0       (same denominator)
//   with b0 = 0.000780344, 0.960497, 0.0454999, 0.701757 in order.
//   History rides a rolling slot window (x1,x2,y1,y2 per section);
//   the listing's per-slot ld/st IS the state shift.
//   Output = mixer of TAPS: after sec1, after sec3, final — weights
//   read from coefficient table c1f4..c1f9 (memory, not immediates),
//   which is what the 19 instances vary (param 8).
//
// Bit-exactness requires the core law (quantized writeback, mac
// rounding, program::Op machine); this model reproduces the SIGNAL
// PATH. Validation: golden seg0579.csv (64 samples x 19 seeds).
// Coefficients below are the decoded immediates (exact tier).

/// One biquad, direct form I, state = [x1, x2, y1, y2] (the listing's
/// four history slots).
pub struct Biquad {
    pub b: [f32; 3],
    pub a: [f32; 2], // sign as it enters the accumulation: y += a1*y1 + a2*y2
    st: [f32; 4],
}

impl Biquad {
    pub fn new(b: [f32; 3], a: [f32; 2]) -> Self {
        Biquad { b, a, st: [0.0; 4] }
    }

    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.b[1] * self.st[0] + self.b[2] * self.st[1]
            + self.a[0] * self.st[2]
            + self.a[1] * self.st[3];
        self.st = [x, self.st[0], y, self.st[2]]; // the slot-window shift
        y
    }
}

/// The EQ as the vendor wrote it: cascade LP->BP (pair of denominators),
/// with taps after sec1 and sec3.
pub struct EqChain {
    secs: [Biquad; 4],
}

const fn lp(b0: f32) -> [f32; 3] { [b0, 2.0 * b0, b0] }
const fn bp(b0: f32) -> [f32; 3] { [b0, -2.0 * b0, b0] }

impl EqChain {
    pub fn new() -> Self {
        let (a_hi, a_lo) = ([-1.919_433_6_f32, 0.922_555], [-1.312_514_3, 0.494_513_51]);
        EqChain {
            secs: [
                Biquad::new(lp(0.000_780_344), a_hi),
                Biquad::new(bp(0.960_497), a_hi),
                Biquad::new(lp(0.045_499_86), a_lo),
                Biquad::new(bp(0.701_757_4), a_lo),
            ],
        }
    }

    /// One stereo sample: returns (tap_after_sec1, tap_after_sec3, out),
    /// matching the listing's stores [0086]/[0095]/[00a1] (lane A) and
    /// +0x28 (lane B). The vendor mixer weights these from the
    /// c1f4..c1f9 coefficient table (the parameter the 19 instances vary).
    pub fn run(&mut self, x: f32) -> (f32, f32, f32) {
        let mut cur = self.secs[0].run(x);
        let tap1 = cur;
        cur = self.secs[1].run(cur);
        let tap2 = cur;
        cur = self.secs[2].run(cur);
        cur = self.secs[3].run(cur);
        (tap1, tap2, cur)
    }
}

/// Vendor tail: out = w1*tap1 + w2*tap2 + w3*out, w from the table.
pub fn mix(taps: (f32, f32, f32), w: [f32; 3]) -> f32 {
    taps.0 * w[0] + taps.1 * w[1] + taps.2 * w[2]
}
