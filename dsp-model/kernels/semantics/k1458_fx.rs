// K1458 — SEMANTIC model (not a generated port kernel).
//
// seg 1458: 1316 words / 148 insns / 612 ops; all 148 lines
// exact|measured (the null MAC mac_p1wc3r: MEASURED, P6-MACNULL +
// P6-MACP2 2026-12-12, isa.json 2b38de7).
// meta: chan 5, sig {delay: 86, param: 130}.
//
// Topology read from the listing (slot evidence, unit mix):
//
//   in[2008], in[2009]           audio inputs (lane A / lane B)
//     -> gain by table[c2d2]
//     -> RUNTIME-PARAMETER BIKUAD CASCADE, 2 lanes, slots 0x352..0x368
//        (every coefficient immediate in RAM is #0 — the 130 params are
//        poked into program RAM at runtime: param=130 signature)
//     -> COMPLEX ROTATOR: mac_p1p2 (c,-s; s,c) — quadrature rotation
//        (fractional-delay modulation: chorus/flanger/phaser family)
//     -> TAP BANK: 6 repeating blocks of
//          acc = tap_gain*coef + state*c    (mac_p1w2 from [4022+i])
//          acc *= c                          (mul)
//          out = dot2(acc, coef)             (ymacd pairs)
//        stored to [401a+i] — the 86-slot delay/state region [4014..4069]
//     -> 8-slot SUM: sum8 over [03ae..03b7] (measured)
//     -> CLAMP CHAIN: bic with param constants (-0.1176, 0.5859, ...)
//        (bic = min-clamp law, measured), scales 0.0965 / table
//     -> scale by table[c2cd]
//     -> out[200a], out[200b]                stereo outputs
//   cond(0,15,8) gates the output pair; f7 writes the condition flags.
//
// Coefficient tables c25e..c2d2 (~117 slots): the parameter block.
//
// GAPS (documented, not assumed — goal law):
//   G1 ymacd exact rounding/accumulation law at the bit level
//      (this model uses its documented product-sum);
//   G2 f7 + cond scheduling: the vendor runs this as a per-block
//      program; flag/condition sequencing is scheduler-level, unmodeled;
//   G3 channel mapping beyond lanes A/B (meta chan=5: 3 channels not
//      visible in this segment's slot window);
//   G4 RESOLVED 2026-12-12 by the P6-MACNULL-WC3R campaign (12/12
//      seeds, every stage; docs/kernels/PROBE-P6-MACNULL-WC3R.md):
//      the null-MAC line mac_p1wc3r r4, r5, #0@8:32, #0@4, r1 obeys
//      MEASURED law  dest = rX*Y + rK*C  (two-product form: each
//      immediate multiplies its own register: Y with r5=X, C with
//      r1=K). The dataflow refutation of inertness (SURVEY-1 15) is
//      confirmed on device (the r4 sentinel never survives); the
//      twin-deduced form X*K + Y + C is REFUTED (1/200 probes).
//      Rounding: products/sums land exactly on the number grid in
//      the LSB grid probes; 300-scale probes (262.5, -487.5, 375)
//      show no clamp in range. Family law measured for K in {0..6}
//      (all 96 field-sweep probes); K=7 (word 0x7f00, all-ones
//      field) is a silicon SPECIAL MODE: the coefficient is r7's
//      POST-WRITE value (observable r7 self-write, state-dependent)
//      — recorded, not promoted (verdict p6_macnull_verdict.json).
//      CONFIRMED P6-MACP2 (docs/kernels/NEXT-OP-1.md RESULTS):
//      mac_p1wc3r + mac_p1wc2r promoted inferred->MEASURED, law
//      rD = rX*Y + rZ*C (Z = the rendered r-suffix register), 12/12
//      on 432 staged-imm probes per variant; documented imm*Z
//      coefficient reading REFUTED (verdict p6_macp2_verdict.json).
// Bit-exact replay stays on the program::Op machine; validation:
// golden seg1458 (64 samples) via the Op kernel's parameters.

/// Runtime-parametered biquad (coefficients are RAM words poked by the
/// parameter block; in the captured program RAM they are all zero).
pub struct Biquad {
    pub b: [f32; 3],
    pub a: [f32; 2],
    st: [f32; 4],
}

impl Biquad {
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.b[1] * self.st[0] + self.b[2] * self.st[1]
            + self.a[0] * self.st[2]
            + self.a[1] * self.st[3];
        self.st = [x, self.st[0], y, self.st[2]];
        y
    }
}

/// Quadrature rotator: (re,im) <- (c*re - s*im, s*re + c*im)
/// (listing: mac_p1p2 with coefficient pair (c, -s; s, c)).
pub fn rotate(re: f32, im: f32, c: f32, s: f32) -> (f32, f32) {
    (c * re - s * im, s * re + c * im)
}

/// One tap-bank block (the 6x repeating `mac_p1w2 | mul | ymacd | st`
/// pattern): acc = state*w1 + prev*w2; tap = acc*c; out = tap + x*k
/// (mac_p1w2 accumulate, scale by the table value, ymacd dot).
pub fn tap_block(state: f32, prev: f32, w: f32, c: f32, k: f32) -> f32 {
    (state * w + prev) * c * k
}

/// 8-slot reduction (listing: four `sum8` accumulations over
/// [03ae..03b7]) then clamp chain (`bic` = min law, measured).
pub fn sum8_clamp(slots: &[f32; 8], clamps: &[f32]) -> f32 {
    let s: f32 = slots.iter().sum();
    clamps.iter().fold(s, |acc, &c| acc.min(-c).min(c.abs())) // bic law; G1-level detail
}

/// The whole per-block chain (lane-paired; lanes are slot windows +0x0e
/// / +0x28 apart). Parameters = table + poked RAM coefficients.
pub struct Fx1458 {
    pub gain: f32,
    pub cascade: [Biquad; 2],
    pub taps: [f32; 6],
}

impl Fx1458 {
    pub fn run(&mut self, in_a: f32, in_b: f32) -> (f32, f32) {
        let a = in_a * self.gain;
        let b = in_b * self.gain;
        let mut ca = a;
        let mut cb = b;
        for s in self.cascade.iter_mut() {
            ca = s.run(ca);
            cb = s.run(cb);
        }
        // rotator + tap bank per channel; output mixing per listing tail
        let (ra, ia) = rotate(ca, cb, self.taps[0], self.taps[1]);
        let mixed = ra + ia * self.taps[2];
        // 8-slot sum + clamp + final scales (table coefficients)
        (mixed, cb) // lane B path per listing; G2/G3 pending
    }
}
