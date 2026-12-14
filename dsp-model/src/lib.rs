//! G9.3 port harness — bit-exact model of the S1/RAW DSP arithmetic.
//!
//! Law sources (VERIFIED): Vol. II ch. 2 §1 (RAW format: 32-bit
//! sign-magnitude, 2-bit scale `s`, value = (−1)^S · M / 2^(32−4s),
//! s ∈ 0..3 → ranges <1/8, <2, <32, <512), §3 (ops compute the EXACT
//! result, encoded ONCE, truncating toward zero to the smallest exponent
//! in which the mantissa fits in 29 bits; |result| ≥ 512 wraps the
//! magnitude mod 512 keeping the sign). Op semantics: Vol. II ch. 4
//! §548–553 (alu_a), §590–597 (ph unit, MAC).
//!
//! Ground truth: `golden/*.csv` generated from the device-verified
//! vendor emulator (`roland-plugout-reveng/examples/from_scratch/emu`);
//! mantissas are limited to 24 bits at generation time so the emulator's
//! doubles stay exact and the vectors express the hardware law, not the
//! emulator's rounding.

#![cfg_attr(not(feature = "std"), no_std)]

/// Datapath hypothesis lattice (Q63.64-exact core + parameterized
/// quantization stages + solver). All hardware assumptions are
/// `VERIFY ON SILICON`-flagged; see module docs.
pub mod numfmt;

/// Exact intermediate: value = num / 2^e (signed numerator).
pub type Frac = (i128, u32);

/// RAW word → exact rational (Vol. II ch. 2 §1).
pub fn decode(w: u32) -> Frac {
    let s = (w >> 29) & 3;
    let m = (w & 0x1FFF_FFFF) as i128;
    let num = if w >> 31 != 0 { -m } else { m };
    (num, 32 - 4 * s)
}

/// Exact rational → RAW word, applying the §3 encoding law: modulo-512
/// overflow with sign kept, then the smallest scale `s` whose truncated
/// (toward zero) mantissa fits in 29 bits.
pub fn encode(num: i128, e: u32) -> u32 {
    let neg = num < 0;
    let mut mag = num.unsigned_abs();
    mag %= 512u128 << e; // |v| >= 512 -> mod 512, sign kept
    for s in 0..4u32 {
        let es = 32 - 4 * s;
        let m = if es >= e {
            mag << (es - e)
        } else {
            mag >> (e - es) // positive >> = truncate toward zero
        };
        if m < (1 << 29) {
            return ((neg as u32) << 31) | (s << 29) | m as u32;
        }
    }
    // After mod 512, s=3 (range < 512) always fits.
    unreachable!()
}

fn align(n: i128, from: u32, to: u32) -> i128 {
    n << (to - from)
}

// ---- alu_a (Vol. II ch. 4 §548–553) -------------------------------------

/// `addxy D, X, Y`: rD <- rX + Y
pub fn addxy(x: Frac, y: Frac) -> Frac {
    let e = x.1.max(y.1);
    (align(x.0, x.1, e) + align(y.0, y.1, e), e)
}

/// `subxy D, X, Y`: rD <- Y - X
pub fn subxy(x: Frac, y: Frac) -> Frac {
    let e = x.1.max(y.1);
    (align(y.0, y.1, e) - align(x.0, x.1, e), e)
}

/// `mul D, X, Y`: rD <- rX * Y
pub fn mul(x: Frac, y: Frac) -> Frac {
    (x.0 * y.0, x.1 + y.1)
}

/// `mac_p1 D, W, X, Y`: rD <- rX*Y + W
pub fn mac_p1(w: Frac, x: Frac, y: Frac) -> Frac {
    let e = x.1 + y.1;
    (align(w.0, w.1, e) + x.0 * y.0, e)
}

/// `mac_p1p2 D, W, X, Y, Z, V`: rD <- rX*Y + rZ*V + W
pub fn mac_p1p2(w: Frac, x: Frac, y: Frac, z: Frac, v: Frac) -> Frac {
    let e = (x.1 + y.1).max(z.1 + v.1).max(w.1);
    (
        align(w.0, w.1, e) + align(x.0 * y.0, x.1 + y.1, e) + align(z.0 * v.0, z.1 + v.1, e),
        e,
    )
}

/// `ymacd D, X, Y`: rD <- Y + rX*rD
pub fn ymacd(d: Frac, x: Frac, y: Frac) -> Frac {
    let e = x.1 + d.1;
    (align(y.0, y.1, e) + x.0 * d.0, e)
}

// ---- phase unit (Vol. II ch. 4 §581–588, measured) ----------------------

/// Exact floor division (denominator positive).
fn floor_div(n: i128, d: u32) -> i128 {
    let dv = 1i128 << d;
    let q = n / dv;
    if n % dv != 0 && n < 0 {
        q - 1
    } else {
        q
    }
}

/// `ph_add D, X, Y`: rD <- rD + rY (plain add; wrap is a separate op)
pub fn ph_add(d: Frac, y: Frac) -> Frac {
    addxy(d, y)
}

/// `ph_sub D, X, Y`: rD <- rD - rY
pub fn ph_sub(d: Frac, y: Frac) -> Frac {
    subxy(y, d) // D = Y - X form, swap
}

/// `ph_abs D, X, Y`: rD <- |rY|
pub fn ph_abs(y: Frac) -> Frac {
    (y.0.abs(), y.1)
}

/// `ph_clamp D, X, Y`: rD <- clamp(rY, -1, 1)
pub fn ph_clamp(y: Frac) -> Frac {
    let (n, e) = y;
    let one = 1i128 << e;
    if n > one {
        (one, e)
    } else if n < -one {
        (-one, e)
    } else {
        y
    }
}

/// `ph_wrap D, X, Y`: rD <- wrap(rY) into [-1, 1)
pub fn ph_wrap(y: Frac) -> Frac {
    let (n, e) = y;
    // k = floor((y + 1) / 2)
    let k = floor_div(n + (1 << e), e + 1);
    (n - (k << (e + 1)), e)
}

/// `ph_tri D, X, Y`: rD <- 1 - 2*|wrap(-rY - 1.5)|
pub fn ph_tri(y: Frac) -> Frac {
    let (n, e) = y;
    let t = (-2 * n - 3 * (1i128 << e), e + 1); // -y - 1.5
    let w = ph_wrap(t);
    let mag = (w.0.abs(), w.1);
    // 1 - 2*|w|
    let e2 = mag.1;
    ((1i128 << e2) - 2 * mag.0, e2)
}

/// `ph_mod2 D, X, Y`: rD <- (rY mod 2) / 2, result in [0, 1)
pub fn ph_mod2(y: Frac) -> Frac {
    let (n, e) = y;
    let m = 1i128 << (e + 1); // 2 as num/2^e
    let r = n.rem_euclid(m);
    (r, e + 1)
}

/// `ph_neg D, X, Y`: rD <- -rY
pub fn ph_neg(y: Frac) -> Frac {
    (-y.0, y.1)
}

pub mod program;

/// KPROG_111 kernel port: the vendor biquad-cascade program transcribed to
/// a Rust op table (generated; `tools/gen_prog_kernel.py 111`), executed by
/// `program::Core` and validated per-sample against the vendor core.
pub mod k111 {
    include!("../kernels/k111.rs");
}

pub mod k113 {
    include!("../kernels/k113.rs");
}

pub mod k094 {
    include!("../kernels/k094.rs");
}

pub mod k063 {
    include!("../kernels/k063.rs");
}

pub mod k090 {
    include!("../kernels/k090.rs");
}

pub mod k114 {
    include!("../kernels/k114.rs");
}

pub mod k019 {
    include!("../kernels/k019.rs");
}

pub mod k092 {
    include!("../kernels/k092.rs");
}

pub mod seg0675 {
    include!("../kernels/seg0675.rs");
}

pub mod seg0590 {
    include!("../kernels/seg0590.rs");
}

pub mod seg0559 {
    include!("../kernels/seg0559.rs");
}

/// Apply one golden op to the 8 registers (RAW words); returns the new
/// register file. Operand layout per mnemonic (Vol. II ch. 4). Every
/// register leaves the unit canonical: the C core re-quantizes all 8
/// registers after each instruction (dspcore.c:83), so pass-throughs
/// round-trip through `encode(decode(w))` (values on the RAW grid are
/// fixed points; the word is the canonical smallest-exponent form).
pub fn apply(op: &str, r: &[u32; 8]) -> [u32; 8] {
    let f: [Frac; 8] = core::array::from_fn(|i| decode(r[i]));
    let mut out = r.map(|w| encode(decode(w).0, decode(w).1));
    let d = match op {
        "addxy" => encode(addxy(f[0], f[1]).0, addxy(f[0], f[1]).1),
        "subxy" => encode(subxy(f[0], f[1]).0, subxy(f[0], f[1]).1),
        "mul" => encode(mul(f[0], f[1]).0, mul(f[0], f[1]).1),
        "ymacd" => encode(ymacd(f[3], f[0], f[1]).0, ymacd(f[3], f[0], f[1]).1),
        "macp1" => encode(mac_p1(f[1], f[2], f[0]).0, mac_p1(f[1], f[2], f[0]).1),
        "macp1p2" => encode(mac_p1p2(f[6], f[2], f[0], f[1], f[5]).0, mac_p1p2(f[6], f[2], f[0], f[1], f[5]).1),
        "ph_add" => encode(ph_add(f[3], f[1]).0, ph_add(f[3], f[1]).1),
        "ph_sub" => encode(ph_sub(f[3], f[1]).0, ph_sub(f[3], f[1]).1),
        "ph_abs" => encode(ph_abs(f[1]).0, ph_abs(f[1]).1),
        "ph_clamp" => encode(ph_clamp(f[1]).0, ph_clamp(f[1]).1),
        "ph_wrap" => encode(ph_wrap(f[1]).0, ph_wrap(f[1]).1),
        "ph_tri" => encode(ph_tri(f[1]).0, ph_tri(f[1]).1),
        "ph_mod2" => encode(ph_mod2(f[1]).0, ph_mod2(f[1]).1),
        "ph_neg" => encode(ph_neg(f[1]).0, ph_neg(f[1]).1),
        // newton r7 register form: inert on silicon (2026-12-10 probes) —
        // no register written; the harness "result" is the r3 pass-through.
        "newton7" => encode(f[3].0, f[3].1),
        _ => panic!("unknown op {op}"),
    };
    out[3] = d;
    out
}

pub mod seg0750 {
    include!("../kernels/seg0750.rs");
}

pub mod seg0560 {
    include!("../kernels/seg0560.rs");
}

pub mod seg0561 {
    include!("../kernels/seg0561.rs");
}

pub mod seg0562 {
    include!("../kernels/seg0562.rs");
}

pub mod seg1301 {
    include!("../kernels/seg1301.rs");
}

pub mod seg0674 {
    include!("../kernels/seg0674.rs");
}

pub mod seg1130 {
    include!("../kernels/seg1130.rs");
}

pub mod seg0997 {
    include!("../kernels/seg0997.rs");
}

pub mod seg0676 {
    include!("../kernels/seg0676.rs");
}

pub mod seg0998 {
    include!("../kernels/seg0998.rs");
}

pub mod seg0617 {
    include!("../kernels/seg0617.rs");
}

pub mod seg0618 {
    include!("../kernels/seg0618.rs");
}

pub mod seg0294 {
    include!("../kernels/seg0294.rs");
}

pub mod seg0503 {
    include!("../kernels/seg0503.rs");
}

pub mod seg1567 {
    include!("../kernels/seg1567.rs");
}

pub mod seg0788 {
    include!("../kernels/seg0788.rs");
}

pub mod seg0275 {
    include!("../kernels/seg0275.rs");
}

pub mod seg0276 {
    include!("../kernels/seg0276.rs");
}

pub mod seg0465 {
    include!("../kernels/seg0465.rs");
}

pub mod seg0313 {
    include!("../kernels/seg0313.rs");
}

pub mod seg0484 {
    include!("../kernels/seg0484.rs");
}

pub mod seg0295 {
    include!("../kernels/seg0295.rs");
}

pub mod seg0504 {
    include!("../kernels/seg0504.rs");
}

pub mod seg0485 {
    include!("../kernels/seg0485.rs");
}

pub mod seg0505 {
    include!("../kernels/seg0505.rs");
}

pub mod seg0598 {
    include!("../kernels/seg0598.rs");
}

pub mod seg0599 {
    include!("../kernels/seg0599.rs");
}

pub mod seg1035 {
    include!("../kernels/seg1035.rs");
}

pub mod seg1054 {
    include!("../kernels/seg1054.rs");
}

pub mod seg0789 {
    include!("../kernels/seg0789.rs");
}

pub mod seg0790 {
    include!("../kernels/seg0790.rs");
}

pub mod seg0791 {
    include!("../kernels/seg0791.rs");
}

pub mod seg0792 {
    include!("../kernels/seg0792.rs");
}

pub mod seg0296 {
    include!("../kernels/seg0296.rs");
}

pub mod seg0297 {
    include!("../kernels/seg0297.rs");
}

pub mod seg0298 {
    include!("../kernels/seg0298.rs");
}

pub mod seg0506 {
    include!("../kernels/seg0506.rs");
}

pub mod seg0600 {
    include!("../kernels/seg0600.rs");
}

pub mod seg1302 {
    include!("../kernels/seg1302.rs");
}

pub mod seg0507 {
    include!("../kernels/seg0507.rs");
}

pub mod seg0314 {
    include!("../kernels/seg0314.rs");
}

pub mod seg1456 {
    include!("../kernels/seg1456.rs");
}

pub mod seg0563 {
    include!("../kernels/seg0563.rs");
}

pub mod seg1457 {
    include!("../kernels/seg1457.rs");
}

pub mod seg0999 {
    include!("../kernels/seg0999.rs");
}

pub mod seg0677 {
    include!("../kernels/seg0677.rs");
}

pub mod seg1036 {
    include!("../kernels/seg1036.rs");
}

pub mod seg0678 {
    include!("../kernels/seg0678.rs");
}

pub mod seg0064 {
    include!("../kernels/seg0064.rs");
}

pub mod seg0277 {
    include!("../kernels/seg0277.rs");
}

pub mod seg1055 {
    include!("../kernels/seg1055.rs");
}

pub mod seg1131 {
    include!("../kernels/seg1131.rs");
}

pub mod seg1037 {
    include!("../kernels/seg1037.rs");
}

pub mod seg1320 {
    include!("../kernels/seg1320.rs");
}

pub mod seg1303 {
    include!("../kernels/seg1303.rs");
}

pub mod seg1038 {
    include!("../kernels/seg1038.rs");
}

pub mod seg0466 {
    include!("../kernels/seg0466.rs");
}

pub mod seg0351 {
    include!("../kernels/seg0351.rs");
}

pub mod seg0807 {
    include!("../kernels/seg0807.rs");
}

pub mod seg0352 {
    include!("../kernels/seg0352.rs");
}

pub mod seg0808 {
    include!("../kernels/seg0808.rs");
}

pub mod seg0809 {
    include!("../kernels/seg0809.rs");
}

pub mod seg0810 {
    include!("../kernels/seg0810.rs");
}

pub mod seg0353 {
    include!("../kernels/seg0353.rs");
}

pub mod seg0332 {
    include!("../kernels/seg0332.rs");
}

pub mod seg0333 {
    include!("../kernels/seg0333.rs");
}

pub mod seg0334 {
    include!("../kernels/seg0334.rs");
}

pub mod seg0335 {
    include!("../kernels/seg0335.rs");
}

pub mod seg0354 {
    include!("../kernels/seg0354.rs");
}

pub mod seg0336 {
    include!("../kernels/seg0336.rs");
}

pub mod seg0355 {
    include!("../kernels/seg0355.rs");
}

pub mod seg0389 {
    include!("../kernels/seg0389.rs");
}

pub mod seg0811 {
    include!("../kernels/seg0811.rs");
}

pub mod seg0024 {
    include!("../kernels/seg0024.rs");
}

pub mod seg0027 {
    include!("../kernels/seg0027.rs");
}

pub mod seg0038 {
    include!("../kernels/seg0038.rs");
}

pub mod seg0040 {
    include!("../kernels/seg0040.rs");
}

pub mod seg0041 {
    include!("../kernels/seg0041.rs");
}

pub mod seg0048 {
    include!("../kernels/seg0048.rs");
}

pub mod seg0059 {
    include!("../kernels/seg0059.rs");
}

pub mod seg0060 {
    include!("../kernels/seg0060.rs");
}

pub mod seg0061 {
    include!("../kernels/seg0061.rs");
}

pub mod seg0062 {
    include!("../kernels/seg0062.rs");
}

pub mod seg0063 {
    include!("../kernels/seg0063.rs");
}

pub mod seg0065 {
    include!("../kernels/seg0065.rs");
}

pub mod seg0066 {
    include!("../kernels/seg0066.rs");
}

pub mod seg0067 {
    include!("../kernels/seg0067.rs");
}

pub mod seg0068 {
    include!("../kernels/seg0068.rs");
}

pub mod seg0069 {
    include!("../kernels/seg0069.rs");
}

pub mod seg0070 {
    include!("../kernels/seg0070.rs");
}

pub mod seg0071 {
    include!("../kernels/seg0071.rs");
}

pub mod seg0072 {
    include!("../kernels/seg0072.rs");
}

pub mod seg0073 {
    include!("../kernels/seg0073.rs");
}

pub mod seg0074 {
    include!("../kernels/seg0074.rs");
}

pub mod seg0075 {
    include!("../kernels/seg0075.rs");
}

pub mod seg0076 {
    include!("../kernels/seg0076.rs");
}

pub mod seg0077 {
    include!("../kernels/seg0077.rs");
}

pub mod seg0078 {
    include!("../kernels/seg0078.rs");
}

pub mod seg0079 {
    include!("../kernels/seg0079.rs");
}

pub mod seg0080 {
    include!("../kernels/seg0080.rs");
}

pub mod seg0081 {
    include!("../kernels/seg0081.rs");
}

pub mod seg0082 {
    include!("../kernels/seg0082.rs");
}

pub mod seg0083 {
    include!("../kernels/seg0083.rs");
}

pub mod seg0084 {
    include!("../kernels/seg0084.rs");
}

pub mod seg0085 {
    include!("../kernels/seg0085.rs");
}

pub mod seg0086 {
    include!("../kernels/seg0086.rs");
}

pub mod seg0087 {
    include!("../kernels/seg0087.rs");
}

pub mod seg0088 {
    include!("../kernels/seg0088.rs");
}

pub mod seg0089 {
    include!("../kernels/seg0089.rs");
}

pub mod seg0090 {
    include!("../kernels/seg0090.rs");
}

pub mod seg0091 {
    include!("../kernels/seg0091.rs");
}

pub mod seg0092 {
    include!("../kernels/seg0092.rs");
}

pub mod seg0093 {
    include!("../kernels/seg0093.rs");
}

pub mod seg0094 {
    include!("../kernels/seg0094.rs");
}

pub mod seg0095 {
    include!("../kernels/seg0095.rs");
}

pub mod seg0096 {
    include!("../kernels/seg0096.rs");
}

pub mod seg0097 {
    include!("../kernels/seg0097.rs");
}

pub mod seg0098 {
    include!("../kernels/seg0098.rs");
}

pub mod seg0099 {
    include!("../kernels/seg0099.rs");
}

pub mod seg0100 {
    include!("../kernels/seg0100.rs");
}

pub mod seg0101 {
    include!("../kernels/seg0101.rs");
}

pub mod seg0102 {
    include!("../kernels/seg0102.rs");
}

pub mod seg0103 {
    include!("../kernels/seg0103.rs");
}

pub mod seg0104 {
    include!("../kernels/seg0104.rs");
}

pub mod seg0105 {
    include!("../kernels/seg0105.rs");
}

pub mod seg0106 {
    include!("../kernels/seg0106.rs");
}

pub mod seg0107 {
    include!("../kernels/seg0107.rs");
}

pub mod seg0108 {
    include!("../kernels/seg0108.rs");
}

pub mod seg0109 {
    include!("../kernels/seg0109.rs");
}

pub mod seg0110 {
    include!("../kernels/seg0110.rs");
}

pub mod seg0111 {
    include!("../kernels/seg0111.rs");
}

pub mod seg0112 {
    include!("../kernels/seg0112.rs");
}

pub mod seg0113 {
    include!("../kernels/seg0113.rs");
}

pub mod seg0114 {
    include!("../kernels/seg0114.rs");
}

pub mod seg0115 {
    include!("../kernels/seg0115.rs");
}

pub mod seg0116 {
    include!("../kernels/seg0116.rs");
}

pub mod seg0117 {
    include!("../kernels/seg0117.rs");
}

pub mod seg0118 {
    include!("../kernels/seg0118.rs");
}

pub mod seg0119 {
    include!("../kernels/seg0119.rs");
}

pub mod seg0120 {
    include!("../kernels/seg0120.rs");
}

pub mod seg0121 {
    include!("../kernels/seg0121.rs");
}

pub mod seg0122 {
    include!("../kernels/seg0122.rs");
}

pub mod seg0123 {
    include!("../kernels/seg0123.rs");
}

pub mod seg0124 {
    include!("../kernels/seg0124.rs");
}

pub mod seg0125 {
    include!("../kernels/seg0125.rs");
}

pub mod seg0126 {
    include!("../kernels/seg0126.rs");
}

pub mod seg0127 {
    include!("../kernels/seg0127.rs");
}

pub mod seg0128 {
    include!("../kernels/seg0128.rs");
}

pub mod seg0129 {
    include!("../kernels/seg0129.rs");
}

pub mod seg0130 {
    include!("../kernels/seg0130.rs");
}

pub mod seg0131 {
    include!("../kernels/seg0131.rs");
}

pub mod seg0132 {
    include!("../kernels/seg0132.rs");
}

pub mod seg0133 {
    include!("../kernels/seg0133.rs");
}

pub mod seg0134 {
    include!("../kernels/seg0134.rs");
}

pub mod seg0135 {
    include!("../kernels/seg0135.rs");
}

pub mod seg0136 {
    include!("../kernels/seg0136.rs");
}

pub mod seg0137 {
    include!("../kernels/seg0137.rs");
}

pub mod seg0138 {
    include!("../kernels/seg0138.rs");
}

pub mod seg0139 {
    include!("../kernels/seg0139.rs");
}

pub mod seg0140 {
    include!("../kernels/seg0140.rs");
}

pub mod seg0141 {
    include!("../kernels/seg0141.rs");
}

pub mod seg0142 {
    include!("../kernels/seg0142.rs");
}

pub mod seg0143 {
    include!("../kernels/seg0143.rs");
}

pub mod seg0144 {
    include!("../kernels/seg0144.rs");
}

pub mod seg0145 {
    include!("../kernels/seg0145.rs");
}

pub mod seg0146 {
    include!("../kernels/seg0146.rs");
}

pub mod seg0147 {
    include!("../kernels/seg0147.rs");
}

pub mod seg0148 {
    include!("../kernels/seg0148.rs");
}

pub mod seg0149 {
    include!("../kernels/seg0149.rs");
}

pub mod seg0150 {
    include!("../kernels/seg0150.rs");
}

pub mod seg0151 {
    include!("../kernels/seg0151.rs");
}

pub mod seg0152 {
    include!("../kernels/seg0152.rs");
}

pub mod seg0153 {
    include!("../kernels/seg0153.rs");
}

pub mod seg0154 {
    include!("../kernels/seg0154.rs");
}

pub mod seg0155 {
    include!("../kernels/seg0155.rs");
}

pub mod seg0156 {
    include!("../kernels/seg0156.rs");
}

pub mod seg0157 {
    include!("../kernels/seg0157.rs");
}

pub mod seg0158 {
    include!("../kernels/seg0158.rs");
}

pub mod seg0159 {
    include!("../kernels/seg0159.rs");
}

pub mod seg0160 {
    include!("../kernels/seg0160.rs");
}

pub mod seg0161 {
    include!("../kernels/seg0161.rs");
}

pub mod seg0162 {
    include!("../kernels/seg0162.rs");
}

pub mod seg0163 {
    include!("../kernels/seg0163.rs");
}

pub mod seg0164 {
    include!("../kernels/seg0164.rs");
}

pub mod seg0165 {
    include!("../kernels/seg0165.rs");
}

pub mod seg0166 {
    include!("../kernels/seg0166.rs");
}

pub mod seg0167 {
    include!("../kernels/seg0167.rs");
}

pub mod seg0168 {
    include!("../kernels/seg0168.rs");
}

pub mod seg0169 {
    include!("../kernels/seg0169.rs");
}

pub mod seg0170 {
    include!("../kernels/seg0170.rs");
}

pub mod seg0171 {
    include!("../kernels/seg0171.rs");
}

pub mod seg0172 {
    include!("../kernels/seg0172.rs");
}

pub mod seg0173 {
    include!("../kernels/seg0173.rs");
}

pub mod seg0174 {
    include!("../kernels/seg0174.rs");
}

pub mod seg0175 {
    include!("../kernels/seg0175.rs");
}

pub mod seg0176 {
    include!("../kernels/seg0176.rs");
}

pub mod seg0177 {
    include!("../kernels/seg0177.rs");
}

pub mod seg0178 {
    include!("../kernels/seg0178.rs");
}

pub mod seg0179 {
    include!("../kernels/seg0179.rs");
}

pub mod seg0180 {
    include!("../kernels/seg0180.rs");
}

pub mod seg0181 {
    include!("../kernels/seg0181.rs");
}

pub mod seg0182 {
    include!("../kernels/seg0182.rs");
}

pub mod seg0183 {
    include!("../kernels/seg0183.rs");
}

pub mod seg0184 {
    include!("../kernels/seg0184.rs");
}

pub mod seg0185 {
    include!("../kernels/seg0185.rs");
}

pub mod seg0186 {
    include!("../kernels/seg0186.rs");
}

pub mod seg0187 {
    include!("../kernels/seg0187.rs");
}

pub mod seg0188 {
    include!("../kernels/seg0188.rs");
}

pub mod seg0189 {
    include!("../kernels/seg0189.rs");
}

pub mod seg0190 {
    include!("../kernels/seg0190.rs");
}

pub mod seg0191 {
    include!("../kernels/seg0191.rs");
}

pub mod seg0192 {
    include!("../kernels/seg0192.rs");
}

pub mod seg0193 {
    include!("../kernels/seg0193.rs");
}

pub mod seg0194 {
    include!("../kernels/seg0194.rs");
}

pub mod seg0195 {
    include!("../kernels/seg0195.rs");
}

pub mod seg0196 {
    include!("../kernels/seg0196.rs");
}

pub mod seg0197 {
    include!("../kernels/seg0197.rs");
}

pub mod seg0198 {
    include!("../kernels/seg0198.rs");
}

pub mod seg0199 {
    include!("../kernels/seg0199.rs");
}

pub mod seg0200 {
    include!("../kernels/seg0200.rs");
}

pub mod seg0201 {
    include!("../kernels/seg0201.rs");
}

pub mod seg0202 {
    include!("../kernels/seg0202.rs");
}

pub mod seg0203 {
    include!("../kernels/seg0203.rs");
}

pub mod seg0204 {
    include!("../kernels/seg0204.rs");
}

pub mod seg0205 {
    include!("../kernels/seg0205.rs");
}

pub mod seg0206 {
    include!("../kernels/seg0206.rs");
}

pub mod seg0207 {
    include!("../kernels/seg0207.rs");
}

pub mod seg0208 {
    include!("../kernels/seg0208.rs");
}

pub mod seg0209 {
    include!("../kernels/seg0209.rs");
}

pub mod seg0210 {
    include!("../kernels/seg0210.rs");
}

pub mod seg0211 {
    include!("../kernels/seg0211.rs");
}

pub mod seg0212 {
    include!("../kernels/seg0212.rs");
}

pub mod seg0213 {
    include!("../kernels/seg0213.rs");
}

pub mod seg0214 {
    include!("../kernels/seg0214.rs");
}

pub mod seg0215 {
    include!("../kernels/seg0215.rs");
}

pub mod seg0216 {
    include!("../kernels/seg0216.rs");
}

pub mod seg0217 {
    include!("../kernels/seg0217.rs");
}

pub mod seg0218 {
    include!("../kernels/seg0218.rs");
}

pub mod seg0219 {
    include!("../kernels/seg0219.rs");
}

pub mod seg0220 {
    include!("../kernels/seg0220.rs");
}

pub mod seg0221 {
    include!("../kernels/seg0221.rs");
}

pub mod seg0222 {
    include!("../kernels/seg0222.rs");
}

pub mod seg0223 {
    include!("../kernels/seg0223.rs");
}

pub mod seg0224 {
    include!("../kernels/seg0224.rs");
}

pub mod seg0225 {
    include!("../kernels/seg0225.rs");
}

pub mod seg0226 {
    include!("../kernels/seg0226.rs");
}

pub mod seg0227 {
    include!("../kernels/seg0227.rs");
}

pub mod seg0228 {
    include!("../kernels/seg0228.rs");
}

pub mod seg0229 {
    include!("../kernels/seg0229.rs");
}

pub mod seg0230 {
    include!("../kernels/seg0230.rs");
}

pub mod seg0231 {
    include!("../kernels/seg0231.rs");
}

pub mod seg0232 {
    include!("../kernels/seg0232.rs");
}

pub mod seg0233 {
    include!("../kernels/seg0233.rs");
}

pub mod seg0234 {
    include!("../kernels/seg0234.rs");
}

pub mod seg0235 {
    include!("../kernels/seg0235.rs");
}

pub mod seg0236 {
    include!("../kernels/seg0236.rs");
}

pub mod seg0256 {
    include!("../kernels/seg0256.rs");
}

pub mod seg0257 {
    include!("../kernels/seg0257.rs");
}

pub mod seg0258 {
    include!("../kernels/seg0258.rs");
}

pub mod seg0259 {
    include!("../kernels/seg0259.rs");
}

pub mod seg0260 {
    include!("../kernels/seg0260.rs");
}

pub mod seg0261 {
    include!("../kernels/seg0261.rs");
}

pub mod seg0262 {
    include!("../kernels/seg0262.rs");
}

pub mod seg0263 {
    include!("../kernels/seg0263.rs");
}

pub mod seg0264 {
    include!("../kernels/seg0264.rs");
}

pub mod seg0265 {
    include!("../kernels/seg0265.rs");
}

pub mod seg0266 {
    include!("../kernels/seg0266.rs");
}

pub mod seg0267 {
    include!("../kernels/seg0267.rs");
}

pub mod seg0268 {
    include!("../kernels/seg0268.rs");
}

pub mod seg0269 {
    include!("../kernels/seg0269.rs");
}

pub mod seg0270 {
    include!("../kernels/seg0270.rs");
}

pub mod seg0271 {
    include!("../kernels/seg0271.rs");
}

pub mod seg0272 {
    include!("../kernels/seg0272.rs");
}

pub mod seg0273 {
    include!("../kernels/seg0273.rs");
}

pub mod seg0274 {
    include!("../kernels/seg0274.rs");
}

pub mod seg0278 {
    include!("../kernels/seg0278.rs");
}

pub mod seg0279 {
    include!("../kernels/seg0279.rs");
}

pub mod seg0280 {
    include!("../kernels/seg0280.rs");
}

pub mod seg0281 {
    include!("../kernels/seg0281.rs");
}

pub mod seg0282 {
    include!("../kernels/seg0282.rs");
}

pub mod seg0283 {
    include!("../kernels/seg0283.rs");
}

pub mod seg0284 {
    include!("../kernels/seg0284.rs");
}

pub mod seg0285 {
    include!("../kernels/seg0285.rs");
}

pub mod seg0286 {
    include!("../kernels/seg0286.rs");
}

pub mod seg0287 {
    include!("../kernels/seg0287.rs");
}

pub mod seg0288 {
    include!("../kernels/seg0288.rs");
}

pub mod seg0289 {
    include!("../kernels/seg0289.rs");
}

pub mod seg0290 {
    include!("../kernels/seg0290.rs");
}

pub mod seg0291 {
    include!("../kernels/seg0291.rs");
}

pub mod seg0292 {
    include!("../kernels/seg0292.rs");
}

pub mod seg0293 {
    include!("../kernels/seg0293.rs");
}

pub mod seg0299 {
    include!("../kernels/seg0299.rs");
}

pub mod seg0300 {
    include!("../kernels/seg0300.rs");
}

pub mod seg0301 {
    include!("../kernels/seg0301.rs");
}

pub mod seg0302 {
    include!("../kernels/seg0302.rs");
}

pub mod seg0303 {
    include!("../kernels/seg0303.rs");
}

pub mod seg0304 {
    include!("../kernels/seg0304.rs");
}

pub mod seg0305 {
    include!("../kernels/seg0305.rs");
}

pub mod seg0306 {
    include!("../kernels/seg0306.rs");
}

pub mod seg0307 {
    include!("../kernels/seg0307.rs");
}

pub mod seg0308 {
    include!("../kernels/seg0308.rs");
}

pub mod seg0309 {
    include!("../kernels/seg0309.rs");
}

pub mod seg0310 {
    include!("../kernels/seg0310.rs");
}

pub mod seg0311 {
    include!("../kernels/seg0311.rs");
}

pub mod seg0312 {
    include!("../kernels/seg0312.rs");
}

pub mod seg0315 {
    include!("../kernels/seg0315.rs");
}

pub mod seg0316 {
    include!("../kernels/seg0316.rs");
}

pub mod seg0317 {
    include!("../kernels/seg0317.rs");
}

pub mod seg0318 {
    include!("../kernels/seg0318.rs");
}

pub mod seg0319 {
    include!("../kernels/seg0319.rs");
}

pub mod seg0320 {
    include!("../kernels/seg0320.rs");
}

pub mod seg0321 {
    include!("../kernels/seg0321.rs");
}

pub mod seg0322 {
    include!("../kernels/seg0322.rs");
}

pub mod seg0323 {
    include!("../kernels/seg0323.rs");
}

pub mod seg0324 {
    include!("../kernels/seg0324.rs");
}

pub mod seg0325 {
    include!("../kernels/seg0325.rs");
}

pub mod seg0326 {
    include!("../kernels/seg0326.rs");
}

pub mod seg0327 {
    include!("../kernels/seg0327.rs");
}

pub mod seg0328 {
    include!("../kernels/seg0328.rs");
}

pub mod seg0329 {
    include!("../kernels/seg0329.rs");
}

pub mod seg0330 {
    include!("../kernels/seg0330.rs");
}

pub mod seg0331 {
    include!("../kernels/seg0331.rs");
}

pub mod seg0337 {
    include!("../kernels/seg0337.rs");
}

pub mod seg0338 {
    include!("../kernels/seg0338.rs");
}

pub mod seg0339 {
    include!("../kernels/seg0339.rs");
}

pub mod seg0340 {
    include!("../kernels/seg0340.rs");
}

pub mod seg0341 {
    include!("../kernels/seg0341.rs");
}

pub mod seg0342 {
    include!("../kernels/seg0342.rs");
}

pub mod seg0343 {
    include!("../kernels/seg0343.rs");
}

pub mod seg0344 {
    include!("../kernels/seg0344.rs");
}

pub mod seg0345 {
    include!("../kernels/seg0345.rs");
}

pub mod seg0346 {
    include!("../kernels/seg0346.rs");
}

pub mod seg0347 {
    include!("../kernels/seg0347.rs");
}

pub mod seg0348 {
    include!("../kernels/seg0348.rs");
}

pub mod seg0349 {
    include!("../kernels/seg0349.rs");
}

pub mod seg0350 {
    include!("../kernels/seg0350.rs");
}

pub mod seg0356 {
    include!("../kernels/seg0356.rs");
}

pub mod seg0357 {
    include!("../kernels/seg0357.rs");
}

pub mod seg0358 {
    include!("../kernels/seg0358.rs");
}

pub mod seg0359 {
    include!("../kernels/seg0359.rs");
}

pub mod seg0360 {
    include!("../kernels/seg0360.rs");
}

pub mod seg0361 {
    include!("../kernels/seg0361.rs");
}

pub mod seg0362 {
    include!("../kernels/seg0362.rs");
}

pub mod seg0363 {
    include!("../kernels/seg0363.rs");
}

pub mod seg0364 {
    include!("../kernels/seg0364.rs");
}

pub mod seg0365 {
    include!("../kernels/seg0365.rs");
}

pub mod seg0366 {
    include!("../kernels/seg0366.rs");
}

pub mod seg0367 {
    include!("../kernels/seg0367.rs");
}

pub mod seg0368 {
    include!("../kernels/seg0368.rs");
}

pub mod seg0369 {
    include!("../kernels/seg0369.rs");
}

pub mod seg0370 {
    include!("../kernels/seg0370.rs");
}

pub mod seg0371 {
    include!("../kernels/seg0371.rs");
}

pub mod seg0372 {
    include!("../kernels/seg0372.rs");
}

pub mod seg0373 {
    include!("../kernels/seg0373.rs");
}

pub mod seg0374 {
    include!("../kernels/seg0374.rs");
}

pub mod seg0375 {
    include!("../kernels/seg0375.rs");
}

pub mod seg0376 {
    include!("../kernels/seg0376.rs");
}

pub mod seg0377 {
    include!("../kernels/seg0377.rs");
}

pub mod seg0378 {
    include!("../kernels/seg0378.rs");
}

pub mod seg0379 {
    include!("../kernels/seg0379.rs");
}

pub mod seg0380 {
    include!("../kernels/seg0380.rs");
}

pub mod seg0381 {
    include!("../kernels/seg0381.rs");
}

pub mod seg0382 {
    include!("../kernels/seg0382.rs");
}

pub mod seg0383 {
    include!("../kernels/seg0383.rs");
}

pub mod seg0384 {
    include!("../kernels/seg0384.rs");
}

pub mod seg0385 {
    include!("../kernels/seg0385.rs");
}

pub mod seg0386 {
    include!("../kernels/seg0386.rs");
}

pub mod seg0387 {
    include!("../kernels/seg0387.rs");
}

pub mod seg0388 {
    include!("../kernels/seg0388.rs");
}

pub mod seg0390 {
    include!("../kernels/seg0390.rs");
}

pub mod seg0391 {
    include!("../kernels/seg0391.rs");
}

pub mod seg0392 {
    include!("../kernels/seg0392.rs");
}

pub mod seg0393 {
    include!("../kernels/seg0393.rs");
}

pub mod seg0394 {
    include!("../kernels/seg0394.rs");
}

pub mod seg0395 {
    include!("../kernels/seg0395.rs");
}

pub mod seg0396 {
    include!("../kernels/seg0396.rs");
}

pub mod seg0397 {
    include!("../kernels/seg0397.rs");
}

pub mod seg0398 {
    include!("../kernels/seg0398.rs");
}

pub mod seg0399 {
    include!("../kernels/seg0399.rs");
}

pub mod seg0400 {
    include!("../kernels/seg0400.rs");
}

pub mod seg0401 {
    include!("../kernels/seg0401.rs");
}

pub mod seg0402 {
    include!("../kernels/seg0402.rs");
}

pub mod seg0403 {
    include!("../kernels/seg0403.rs");
}

pub mod seg0404 {
    include!("../kernels/seg0404.rs");
}

pub mod seg0405 {
    include!("../kernels/seg0405.rs");
}

pub mod seg0406 {
    include!("../kernels/seg0406.rs");
}

pub mod seg0407 {
    include!("../kernels/seg0407.rs");
}

pub mod seg0408 {
    include!("../kernels/seg0408.rs");
}

pub mod seg0409 {
    include!("../kernels/seg0409.rs");
}

pub mod seg0410 {
    include!("../kernels/seg0410.rs");
}

pub mod seg0411 {
    include!("../kernels/seg0411.rs");
}

pub mod seg0412 {
    include!("../kernels/seg0412.rs");
}

pub mod seg0413 {
    include!("../kernels/seg0413.rs");
}

pub mod seg0414 {
    include!("../kernels/seg0414.rs");
}

pub mod seg0415 {
    include!("../kernels/seg0415.rs");
}

pub mod seg0416 {
    include!("../kernels/seg0416.rs");
}

pub mod seg0417 {
    include!("../kernels/seg0417.rs");
}

pub mod seg0418 {
    include!("../kernels/seg0418.rs");
}

pub mod seg0419 {
    include!("../kernels/seg0419.rs");
}

pub mod seg0420 {
    include!("../kernels/seg0420.rs");
}

pub mod seg0421 {
    include!("../kernels/seg0421.rs");
}

pub mod seg0422 {
    include!("../kernels/seg0422.rs");
}

pub mod seg0423 {
    include!("../kernels/seg0423.rs");
}

pub mod seg0424 {
    include!("../kernels/seg0424.rs");
}

pub mod seg0425 {
    include!("../kernels/seg0425.rs");
}

pub mod seg0426 {
    include!("../kernels/seg0426.rs");
}

pub mod seg0427 {
    include!("../kernels/seg0427.rs");
}

pub mod seg0428 {
    include!("../kernels/seg0428.rs");
}

pub mod seg0429 {
    include!("../kernels/seg0429.rs");
}

pub mod seg0430 {
    include!("../kernels/seg0430.rs");
}

pub mod seg0431 {
    include!("../kernels/seg0431.rs");
}

pub mod seg0432 {
    include!("../kernels/seg0432.rs");
}

pub mod seg0433 {
    include!("../kernels/seg0433.rs");
}

pub mod seg0434 {
    include!("../kernels/seg0434.rs");
}

pub mod seg0435 {
    include!("../kernels/seg0435.rs");
}

pub mod seg0436 {
    include!("../kernels/seg0436.rs");
}

pub mod seg0437 {
    include!("../kernels/seg0437.rs");
}

pub mod seg0438 {
    include!("../kernels/seg0438.rs");
}

pub mod seg0439 {
    include!("../kernels/seg0439.rs");
}

pub mod seg0440 {
    include!("../kernels/seg0440.rs");
}

pub mod seg0441 {
    include!("../kernels/seg0441.rs");
}

pub mod seg0442 {
    include!("../kernels/seg0442.rs");
}

pub mod seg0443 {
    include!("../kernels/seg0443.rs");
}

pub mod seg0444 {
    include!("../kernels/seg0444.rs");
}

pub mod seg0445 {
    include!("../kernels/seg0445.rs");
}

pub mod seg0446 {
    include!("../kernels/seg0446.rs");
}

pub mod seg0447 {
    include!("../kernels/seg0447.rs");
}

pub mod seg0448 {
    include!("../kernels/seg0448.rs");
}

pub mod seg0449 {
    include!("../kernels/seg0449.rs");
}

pub mod seg0450 {
    include!("../kernels/seg0450.rs");
}

pub mod seg0451 {
    include!("../kernels/seg0451.rs");
}

pub mod seg0452 {
    include!("../kernels/seg0452.rs");
}

pub mod seg0453 {
    include!("../kernels/seg0453.rs");
}

pub mod seg0454 {
    include!("../kernels/seg0454.rs");
}

pub mod seg0455 {
    include!("../kernels/seg0455.rs");
}

pub mod seg0456 {
    include!("../kernels/seg0456.rs");
}

pub mod seg0457 {
    include!("../kernels/seg0457.rs");
}

pub mod seg0458 {
    include!("../kernels/seg0458.rs");
}

pub mod seg0459 {
    include!("../kernels/seg0459.rs");
}

pub mod seg0460 {
    include!("../kernels/seg0460.rs");
}

pub mod seg0461 {
    include!("../kernels/seg0461.rs");
}

pub mod seg0462 {
    include!("../kernels/seg0462.rs");
}

pub mod seg0463 {
    include!("../kernels/seg0463.rs");
}

pub mod seg0464 {
    include!("../kernels/seg0464.rs");
}

pub mod seg0467 {
    include!("../kernels/seg0467.rs");
}

pub mod seg0468 {
    include!("../kernels/seg0468.rs");
}

pub mod seg0469 {
    include!("../kernels/seg0469.rs");
}

pub mod seg0470 {
    include!("../kernels/seg0470.rs");
}

pub mod seg0471 {
    include!("../kernels/seg0471.rs");
}

pub mod seg0472 {
    include!("../kernels/seg0472.rs");
}

pub mod seg0473 {
    include!("../kernels/seg0473.rs");
}

pub mod seg0474 {
    include!("../kernels/seg0474.rs");
}

pub mod seg0475 {
    include!("../kernels/seg0475.rs");
}

pub mod seg0476 {
    include!("../kernels/seg0476.rs");
}

pub mod seg0477 {
    include!("../kernels/seg0477.rs");
}

pub mod seg0478 {
    include!("../kernels/seg0478.rs");
}

pub mod seg0479 {
    include!("../kernels/seg0479.rs");
}

pub mod seg0480 {
    include!("../kernels/seg0480.rs");
}

pub mod seg0481 {
    include!("../kernels/seg0481.rs");
}

pub mod seg0482 {
    include!("../kernels/seg0482.rs");
}

pub mod seg0483 {
    include!("../kernels/seg0483.rs");
}

pub mod seg0486 {
    include!("../kernels/seg0486.rs");
}

pub mod seg0487 {
    include!("../kernels/seg0487.rs");
}

pub mod seg0488 {
    include!("../kernels/seg0488.rs");
}

pub mod seg0489 {
    include!("../kernels/seg0489.rs");
}

pub mod seg0490 {
    include!("../kernels/seg0490.rs");
}

pub mod seg0491 {
    include!("../kernels/seg0491.rs");
}

pub mod seg0492 {
    include!("../kernels/seg0492.rs");
}

pub mod seg0493 {
    include!("../kernels/seg0493.rs");
}

pub mod seg0494 {
    include!("../kernels/seg0494.rs");
}

pub mod seg0495 {
    include!("../kernels/seg0495.rs");
}

pub mod seg0496 {
    include!("../kernels/seg0496.rs");
}

pub mod seg0497 {
    include!("../kernels/seg0497.rs");
}

pub mod seg0498 {
    include!("../kernels/seg0498.rs");
}

pub mod seg0499 {
    include!("../kernels/seg0499.rs");
}

pub mod seg0500 {
    include!("../kernels/seg0500.rs");
}

pub mod seg0501 {
    include!("../kernels/seg0501.rs");
}

pub mod seg0502 {
    include!("../kernels/seg0502.rs");
}

pub mod seg0508 {
    include!("../kernels/seg0508.rs");
}

pub mod seg0509 {
    include!("../kernels/seg0509.rs");
}

pub mod seg0510 {
    include!("../kernels/seg0510.rs");
}

pub mod seg0511 {
    include!("../kernels/seg0511.rs");
}

pub mod seg0512 {
    include!("../kernels/seg0512.rs");
}

pub mod seg0513 {
    include!("../kernels/seg0513.rs");
}

pub mod seg0514 {
    include!("../kernels/seg0514.rs");
}

pub mod seg0515 {
    include!("../kernels/seg0515.rs");
}

pub mod seg0516 {
    include!("../kernels/seg0516.rs");
}

pub mod seg0517 {
    include!("../kernels/seg0517.rs");
}

pub mod seg0518 {
    include!("../kernels/seg0518.rs");
}

pub mod seg0519 {
    include!("../kernels/seg0519.rs");
}

pub mod seg0520 {
    include!("../kernels/seg0520.rs");
}

pub mod seg0521 {
    include!("../kernels/seg0521.rs");
}

pub mod seg0522 {
    include!("../kernels/seg0522.rs");
}

pub mod seg0523 {
    include!("../kernels/seg0523.rs");
}

pub mod seg0524 {
    include!("../kernels/seg0524.rs");
}

pub mod seg0525 {
    include!("../kernels/seg0525.rs");
}

pub mod seg0526 {
    include!("../kernels/seg0526.rs");
}

pub mod seg0527 {
    include!("../kernels/seg0527.rs");
}

pub mod seg0528 {
    include!("../kernels/seg0528.rs");
}

pub mod seg0529 {
    include!("../kernels/seg0529.rs");
}

pub mod seg0530 {
    include!("../kernels/seg0530.rs");
}

pub mod seg0531 {
    include!("../kernels/seg0531.rs");
}

pub mod seg0532 {
    include!("../kernels/seg0532.rs");
}

pub mod seg0533 {
    include!("../kernels/seg0533.rs");
}

pub mod seg0534 {
    include!("../kernels/seg0534.rs");
}

pub mod seg0535 {
    include!("../kernels/seg0535.rs");
}

pub mod seg0536 {
    include!("../kernels/seg0536.rs");
}

pub mod seg0537 {
    include!("../kernels/seg0537.rs");
}

pub mod seg0538 {
    include!("../kernels/seg0538.rs");
}

pub mod seg0539 {
    include!("../kernels/seg0539.rs");
}

pub mod seg0540 {
    include!("../kernels/seg0540.rs");
}

pub mod seg0541 {
    include!("../kernels/seg0541.rs");
}

pub mod seg0542 {
    include!("../kernels/seg0542.rs");
}

pub mod seg0543 {
    include!("../kernels/seg0543.rs");
}

pub mod seg0544 {
    include!("../kernels/seg0544.rs");
}

pub mod seg0545 {
    include!("../kernels/seg0545.rs");
}

pub mod seg0546 {
    include!("../kernels/seg0546.rs");
}

pub mod seg0547 {
    include!("../kernels/seg0547.rs");
}

pub mod seg0548 {
    include!("../kernels/seg0548.rs");
}

pub mod seg0549 {
    include!("../kernels/seg0549.rs");
}

pub mod seg0550 {
    include!("../kernels/seg0550.rs");
}

pub mod seg0551 {
    include!("../kernels/seg0551.rs");
}

pub mod seg0552 {
    include!("../kernels/seg0552.rs");
}

pub mod seg0553 {
    include!("../kernels/seg0553.rs");
}

pub mod seg0554 {
    include!("../kernels/seg0554.rs");
}

pub mod seg0555 {
    include!("../kernels/seg0555.rs");
}

pub mod seg0556 {
    include!("../kernels/seg0556.rs");
}

pub mod seg0557 {
    include!("../kernels/seg0557.rs");
}

pub mod seg0558 {
    include!("../kernels/seg0558.rs");
}

pub mod seg0564 {
    include!("../kernels/seg0564.rs");
}

pub mod seg0565 {
    include!("../kernels/seg0565.rs");
}

pub mod seg0566 {
    include!("../kernels/seg0566.rs");
}

pub mod seg0567 {
    include!("../kernels/seg0567.rs");
}

pub mod seg0568 {
    include!("../kernels/seg0568.rs");
}

pub mod seg0569 {
    include!("../kernels/seg0569.rs");
}

pub mod seg0570 {
    include!("../kernels/seg0570.rs");
}

pub mod seg0571 {
    include!("../kernels/seg0571.rs");
}

pub mod seg0572 {
    include!("../kernels/seg0572.rs");
}

pub mod seg0573 {
    include!("../kernels/seg0573.rs");
}

pub mod seg0574 {
    include!("../kernels/seg0574.rs");
}

pub mod seg0575 {
    include!("../kernels/seg0575.rs");
}

pub mod seg0576 {
    include!("../kernels/seg0576.rs");
}

pub mod seg0577 {
    include!("../kernels/seg0577.rs");
}

pub mod seg0578 {
    include!("../kernels/seg0578.rs");
}

pub mod seg0579 {
    include!("../kernels/seg0579.rs");
}

pub mod seg0580 {
    include!("../kernels/seg0580.rs");
}

pub mod seg0581 {
    include!("../kernels/seg0581.rs");
}

pub mod seg0582 {
    include!("../kernels/seg0582.rs");
}

pub mod seg0583 {
    include!("../kernels/seg0583.rs");
}

pub mod seg0584 {
    include!("../kernels/seg0584.rs");
}

pub mod seg0585 {
    include!("../kernels/seg0585.rs");
}

pub mod seg0586 {
    include!("../kernels/seg0586.rs");
}

pub mod seg0587 {
    include!("../kernels/seg0587.rs");
}

pub mod seg0588 {
    include!("../kernels/seg0588.rs");
}

pub mod seg0589 {
    include!("../kernels/seg0589.rs");
}

pub mod seg0591 {
    include!("../kernels/seg0591.rs");
}

pub mod seg0592 {
    include!("../kernels/seg0592.rs");
}

pub mod seg0593 {
    include!("../kernels/seg0593.rs");
}

pub mod seg0594 {
    include!("../kernels/seg0594.rs");
}

pub mod seg0595 {
    include!("../kernels/seg0595.rs");
}

pub mod seg0596 {
    include!("../kernels/seg0596.rs");
}

pub mod seg0597 {
    include!("../kernels/seg0597.rs");
}

pub mod seg0601 {
    include!("../kernels/seg0601.rs");
}

pub mod seg0602 {
    include!("../kernels/seg0602.rs");
}

pub mod seg0603 {
    include!("../kernels/seg0603.rs");
}

pub mod seg0604 {
    include!("../kernels/seg0604.rs");
}

pub mod seg0605 {
    include!("../kernels/seg0605.rs");
}

pub mod seg0606 {
    include!("../kernels/seg0606.rs");
}

pub mod seg0607 {
    include!("../kernels/seg0607.rs");
}

pub mod seg0608 {
    include!("../kernels/seg0608.rs");
}

pub mod seg0609 {
    include!("../kernels/seg0609.rs");
}

pub mod seg0610 {
    include!("../kernels/seg0610.rs");
}

pub mod seg0611 {
    include!("../kernels/seg0611.rs");
}

pub mod seg0612 {
    include!("../kernels/seg0612.rs");
}

pub mod seg0613 {
    include!("../kernels/seg0613.rs");
}

pub mod seg0614 {
    include!("../kernels/seg0614.rs");
}

pub mod seg0615 {
    include!("../kernels/seg0615.rs");
}

pub mod seg0616 {
    include!("../kernels/seg0616.rs");
}

pub mod seg0619 {
    include!("../kernels/seg0619.rs");
}

pub mod seg0620 {
    include!("../kernels/seg0620.rs");
}

pub mod seg0621 {
    include!("../kernels/seg0621.rs");
}

pub mod seg0622 {
    include!("../kernels/seg0622.rs");
}

pub mod seg0623 {
    include!("../kernels/seg0623.rs");
}

pub mod seg0624 {
    include!("../kernels/seg0624.rs");
}

pub mod seg0625 {
    include!("../kernels/seg0625.rs");
}

pub mod seg0626 {
    include!("../kernels/seg0626.rs");
}

pub mod seg0627 {
    include!("../kernels/seg0627.rs");
}

pub mod seg0628 {
    include!("../kernels/seg0628.rs");
}

pub mod seg0629 {
    include!("../kernels/seg0629.rs");
}

pub mod seg0630 {
    include!("../kernels/seg0630.rs");
}

pub mod seg0631 {
    include!("../kernels/seg0631.rs");
}

pub mod seg0632 {
    include!("../kernels/seg0632.rs");
}

pub mod seg0633 {
    include!("../kernels/seg0633.rs");
}

pub mod seg0634 {
    include!("../kernels/seg0634.rs");
}

pub mod seg0635 {
    include!("../kernels/seg0635.rs");
}

pub mod seg0636 {
    include!("../kernels/seg0636.rs");
}

pub mod seg0637 {
    include!("../kernels/seg0637.rs");
}

pub mod seg0638 {
    include!("../kernels/seg0638.rs");
}

pub mod seg0639 {
    include!("../kernels/seg0639.rs");
}

pub mod seg0640 {
    include!("../kernels/seg0640.rs");
}

pub mod seg0641 {
    include!("../kernels/seg0641.rs");
}

pub mod seg0642 {
    include!("../kernels/seg0642.rs");
}

pub mod seg0643 {
    include!("../kernels/seg0643.rs");
}

pub mod seg0644 {
    include!("../kernels/seg0644.rs");
}

pub mod seg0645 {
    include!("../kernels/seg0645.rs");
}

pub mod seg0646 {
    include!("../kernels/seg0646.rs");
}

pub mod seg0647 {
    include!("../kernels/seg0647.rs");
}

pub mod seg0648 {
    include!("../kernels/seg0648.rs");
}

pub mod seg0649 {
    include!("../kernels/seg0649.rs");
}

pub mod seg0650 {
    include!("../kernels/seg0650.rs");
}

pub mod seg0651 {
    include!("../kernels/seg0651.rs");
}

pub mod seg0652 {
    include!("../kernels/seg0652.rs");
}

pub mod seg0653 {
    include!("../kernels/seg0653.rs");
}

pub mod seg0654 {
    include!("../kernels/seg0654.rs");
}

pub mod seg0655 {
    include!("../kernels/seg0655.rs");
}

pub mod seg0656 {
    include!("../kernels/seg0656.rs");
}

pub mod seg0657 {
    include!("../kernels/seg0657.rs");
}

pub mod seg0658 {
    include!("../kernels/seg0658.rs");
}

pub mod seg0659 {
    include!("../kernels/seg0659.rs");
}

pub mod seg0660 {
    include!("../kernels/seg0660.rs");
}

pub mod seg0661 {
    include!("../kernels/seg0661.rs");
}

pub mod seg0662 {
    include!("../kernels/seg0662.rs");
}

pub mod seg0663 {
    include!("../kernels/seg0663.rs");
}

pub mod seg0664 {
    include!("../kernels/seg0664.rs");
}

pub mod seg0665 {
    include!("../kernels/seg0665.rs");
}

pub mod seg0666 {
    include!("../kernels/seg0666.rs");
}

pub mod seg0667 {
    include!("../kernels/seg0667.rs");
}

pub mod seg0668 {
    include!("../kernels/seg0668.rs");
}

pub mod seg0669 {
    include!("../kernels/seg0669.rs");
}

pub mod seg0670 {
    include!("../kernels/seg0670.rs");
}

pub mod seg0671 {
    include!("../kernels/seg0671.rs");
}

pub mod seg0672 {
    include!("../kernels/seg0672.rs");
}

pub mod seg0673 {
    include!("../kernels/seg0673.rs");
}

pub mod seg0679 {
    include!("../kernels/seg0679.rs");
}

pub mod seg0680 {
    include!("../kernels/seg0680.rs");
}

pub mod seg0681 {
    include!("../kernels/seg0681.rs");
}

pub mod seg0682 {
    include!("../kernels/seg0682.rs");
}

pub mod seg0683 {
    include!("../kernels/seg0683.rs");
}

pub mod seg0684 {
    include!("../kernels/seg0684.rs");
}

pub mod seg0685 {
    include!("../kernels/seg0685.rs");
}

pub mod seg0686 {
    include!("../kernels/seg0686.rs");
}

pub mod seg0687 {
    include!("../kernels/seg0687.rs");
}

pub mod seg0688 {
    include!("../kernels/seg0688.rs");
}

pub mod seg0689 {
    include!("../kernels/seg0689.rs");
}

pub mod seg0690 {
    include!("../kernels/seg0690.rs");
}

pub mod seg0691 {
    include!("../kernels/seg0691.rs");
}

pub mod seg0692 {
    include!("../kernels/seg0692.rs");
}

pub mod seg0693 {
    include!("../kernels/seg0693.rs");
}

pub mod seg0694 {
    include!("../kernels/seg0694.rs");
}

pub mod seg0695 {
    include!("../kernels/seg0695.rs");
}

pub mod seg0696 {
    include!("../kernels/seg0696.rs");
}

pub mod seg0697 {
    include!("../kernels/seg0697.rs");
}

pub mod seg0698 {
    include!("../kernels/seg0698.rs");
}

pub mod seg0699 {
    include!("../kernels/seg0699.rs");
}

pub mod seg0700 {
    include!("../kernels/seg0700.rs");
}

pub mod seg0701 {
    include!("../kernels/seg0701.rs");
}

pub mod seg0702 {
    include!("../kernels/seg0702.rs");
}

pub mod seg0703 {
    include!("../kernels/seg0703.rs");
}

pub mod seg0704 {
    include!("../kernels/seg0704.rs");
}

pub mod seg0705 {
    include!("../kernels/seg0705.rs");
}

pub mod seg0706 {
    include!("../kernels/seg0706.rs");
}

pub mod seg0707 {
    include!("../kernels/seg0707.rs");
}

pub mod seg0708 {
    include!("../kernels/seg0708.rs");
}

pub mod seg0709 {
    include!("../kernels/seg0709.rs");
}

pub mod seg0710 {
    include!("../kernels/seg0710.rs");
}

pub mod seg0711 {
    include!("../kernels/seg0711.rs");
}

pub mod seg0731 {
    include!("../kernels/seg0731.rs");
}

pub mod seg0732 {
    include!("../kernels/seg0732.rs");
}

pub mod seg0733 {
    include!("../kernels/seg0733.rs");
}

pub mod seg0734 {
    include!("../kernels/seg0734.rs");
}

pub mod seg0735 {
    include!("../kernels/seg0735.rs");
}

pub mod seg0736 {
    include!("../kernels/seg0736.rs");
}

pub mod seg0737 {
    include!("../kernels/seg0737.rs");
}

pub mod seg0738 {
    include!("../kernels/seg0738.rs");
}

pub mod seg0739 {
    include!("../kernels/seg0739.rs");
}

pub mod seg0740 {
    include!("../kernels/seg0740.rs");
}

pub mod seg0741 {
    include!("../kernels/seg0741.rs");
}

pub mod seg0742 {
    include!("../kernels/seg0742.rs");
}

pub mod seg0743 {
    include!("../kernels/seg0743.rs");
}

pub mod seg0744 {
    include!("../kernels/seg0744.rs");
}

pub mod seg0745 {
    include!("../kernels/seg0745.rs");
}

pub mod seg0746 {
    include!("../kernels/seg0746.rs");
}

pub mod seg0747 {
    include!("../kernels/seg0747.rs");
}

pub mod seg0748 {
    include!("../kernels/seg0748.rs");
}

pub mod seg0749 {
    include!("../kernels/seg0749.rs");
}

pub mod seg0751 {
    include!("../kernels/seg0751.rs");
}

pub mod seg0752 {
    include!("../kernels/seg0752.rs");
}

pub mod seg0753 {
    include!("../kernels/seg0753.rs");
}

pub mod seg0754 {
    include!("../kernels/seg0754.rs");
}

pub mod seg0755 {
    include!("../kernels/seg0755.rs");
}

pub mod seg0756 {
    include!("../kernels/seg0756.rs");
}

pub mod seg0757 {
    include!("../kernels/seg0757.rs");
}

pub mod seg0758 {
    include!("../kernels/seg0758.rs");
}

pub mod seg0759 {
    include!("../kernels/seg0759.rs");
}

pub mod seg0760 {
    include!("../kernels/seg0760.rs");
}

pub mod seg0761 {
    include!("../kernels/seg0761.rs");
}

pub mod seg0762 {
    include!("../kernels/seg0762.rs");
}

pub mod seg0763 {
    include!("../kernels/seg0763.rs");
}

pub mod seg0764 {
    include!("../kernels/seg0764.rs");
}

pub mod seg0765 {
    include!("../kernels/seg0765.rs");
}

pub mod seg0766 {
    include!("../kernels/seg0766.rs");
}

pub mod seg0767 {
    include!("../kernels/seg0767.rs");
}

pub mod seg0768 {
    include!("../kernels/seg0768.rs");
}

pub mod seg0769 {
    include!("../kernels/seg0769.rs");
}

pub mod seg0770 {
    include!("../kernels/seg0770.rs");
}

pub mod seg0771 {
    include!("../kernels/seg0771.rs");
}

pub mod seg0772 {
    include!("../kernels/seg0772.rs");
}

pub mod seg0773 {
    include!("../kernels/seg0773.rs");
}

pub mod seg0774 {
    include!("../kernels/seg0774.rs");
}

pub mod seg0775 {
    include!("../kernels/seg0775.rs");
}

pub mod seg0776 {
    include!("../kernels/seg0776.rs");
}

pub mod seg0777 {
    include!("../kernels/seg0777.rs");
}

pub mod seg0778 {
    include!("../kernels/seg0778.rs");
}

pub mod seg0779 {
    include!("../kernels/seg0779.rs");
}

pub mod seg0780 {
    include!("../kernels/seg0780.rs");
}

pub mod seg0781 {
    include!("../kernels/seg0781.rs");
}

pub mod seg0782 {
    include!("../kernels/seg0782.rs");
}

pub mod seg0783 {
    include!("../kernels/seg0783.rs");
}

pub mod seg0784 {
    include!("../kernels/seg0784.rs");
}

pub mod seg0785 {
    include!("../kernels/seg0785.rs");
}

pub mod seg0786 {
    include!("../kernels/seg0786.rs");
}

pub mod seg0787 {
    include!("../kernels/seg0787.rs");
}

pub mod seg0793 {
    include!("../kernels/seg0793.rs");
}

pub mod seg0794 {
    include!("../kernels/seg0794.rs");
}

pub mod seg0795 {
    include!("../kernels/seg0795.rs");
}

pub mod seg0796 {
    include!("../kernels/seg0796.rs");
}

pub mod seg0797 {
    include!("../kernels/seg0797.rs");
}

pub mod seg0798 {
    include!("../kernels/seg0798.rs");
}

pub mod seg0799 {
    include!("../kernels/seg0799.rs");
}

pub mod seg0800 {
    include!("../kernels/seg0800.rs");
}

pub mod seg0801 {
    include!("../kernels/seg0801.rs");
}

pub mod seg0802 {
    include!("../kernels/seg0802.rs");
}

pub mod seg0803 {
    include!("../kernels/seg0803.rs");
}

pub mod seg0804 {
    include!("../kernels/seg0804.rs");
}

pub mod seg0805 {
    include!("../kernels/seg0805.rs");
}

pub mod seg0806 {
    include!("../kernels/seg0806.rs");
}

pub mod seg0812 {
    include!("../kernels/seg0812.rs");
}

pub mod seg0813 {
    include!("../kernels/seg0813.rs");
}

pub mod seg0814 {
    include!("../kernels/seg0814.rs");
}

pub mod seg0815 {
    include!("../kernels/seg0815.rs");
}

pub mod seg0816 {
    include!("../kernels/seg0816.rs");
}

pub mod seg0817 {
    include!("../kernels/seg0817.rs");
}

pub mod seg0818 {
    include!("../kernels/seg0818.rs");
}

pub mod seg0819 {
    include!("../kernels/seg0819.rs");
}

pub mod seg0820 {
    include!("../kernels/seg0820.rs");
}

pub mod seg0821 {
    include!("../kernels/seg0821.rs");
}

pub mod seg0822 {
    include!("../kernels/seg0822.rs");
}

pub mod seg0823 {
    include!("../kernels/seg0823.rs");
}

pub mod seg0824 {
    include!("../kernels/seg0824.rs");
}

pub mod seg0825 {
    include!("../kernels/seg0825.rs");
}

pub mod seg0826 {
    include!("../kernels/seg0826.rs");
}

pub mod seg0827 {
    include!("../kernels/seg0827.rs");
}

pub mod seg0828 {
    include!("../kernels/seg0828.rs");
}

pub mod seg0829 {
    include!("../kernels/seg0829.rs");
}

pub mod seg0830 {
    include!("../kernels/seg0830.rs");
}

pub mod seg0831 {
    include!("../kernels/seg0831.rs");
}

pub mod seg0832 {
    include!("../kernels/seg0832.rs");
}

pub mod seg0833 {
    include!("../kernels/seg0833.rs");
}

pub mod seg0834 {
    include!("../kernels/seg0834.rs");
}

pub mod seg0835 {
    include!("../kernels/seg0835.rs");
}

pub mod seg0836 {
    include!("../kernels/seg0836.rs");
}

pub mod seg0837 {
    include!("../kernels/seg0837.rs");
}

pub mod seg0838 {
    include!("../kernels/seg0838.rs");
}

pub mod seg0839 {
    include!("../kernels/seg0839.rs");
}

pub mod seg0840 {
    include!("../kernels/seg0840.rs");
}

pub mod seg0841 {
    include!("../kernels/seg0841.rs");
}

pub mod seg0842 {
    include!("../kernels/seg0842.rs");
}

pub mod seg0843 {
    include!("../kernels/seg0843.rs");
}

pub mod seg0844 {
    include!("../kernels/seg0844.rs");
}

pub mod seg0845 {
    include!("../kernels/seg0845.rs");
}

pub mod seg0846 {
    include!("../kernels/seg0846.rs");
}

pub mod seg0847 {
    include!("../kernels/seg0847.rs");
}

pub mod seg0848 {
    include!("../kernels/seg0848.rs");
}

pub mod seg0849 {
    include!("../kernels/seg0849.rs");
}

pub mod seg0850 {
    include!("../kernels/seg0850.rs");
}

pub mod seg0851 {
    include!("../kernels/seg0851.rs");
}

pub mod seg0852 {
    include!("../kernels/seg0852.rs");
}

pub mod seg0853 {
    include!("../kernels/seg0853.rs");
}

pub mod seg0854 {
    include!("../kernels/seg0854.rs");
}

pub mod seg0855 {
    include!("../kernels/seg0855.rs");
}

pub mod seg0856 {
    include!("../kernels/seg0856.rs");
}

pub mod seg0857 {
    include!("../kernels/seg0857.rs");
}

pub mod seg0858 {
    include!("../kernels/seg0858.rs");
}

pub mod seg0859 {
    include!("../kernels/seg0859.rs");
}

pub mod seg0860 {
    include!("../kernels/seg0860.rs");
}

pub mod seg0861 {
    include!("../kernels/seg0861.rs");
}

pub mod seg0862 {
    include!("../kernels/seg0862.rs");
}

pub mod seg0863 {
    include!("../kernels/seg0863.rs");
}

pub mod seg0864 {
    include!("../kernels/seg0864.rs");
}

pub mod seg0865 {
    include!("../kernels/seg0865.rs");
}

pub mod seg0866 {
    include!("../kernels/seg0866.rs");
}

pub mod seg0867 {
    include!("../kernels/seg0867.rs");
}

pub mod seg0868 {
    include!("../kernels/seg0868.rs");
}

pub mod seg0869 {
    include!("../kernels/seg0869.rs");
}

pub mod seg0870 {
    include!("../kernels/seg0870.rs");
}

pub mod seg0871 {
    include!("../kernels/seg0871.rs");
}

pub mod seg0872 {
    include!("../kernels/seg0872.rs");
}

pub mod seg0873 {
    include!("../kernels/seg0873.rs");
}

pub mod seg0874 {
    include!("../kernels/seg0874.rs");
}

pub mod seg0875 {
    include!("../kernels/seg0875.rs");
}

pub mod seg0876 {
    include!("../kernels/seg0876.rs");
}

pub mod seg0877 {
    include!("../kernels/seg0877.rs");
}

pub mod seg0878 {
    include!("../kernels/seg0878.rs");
}

pub mod seg0879 {
    include!("../kernels/seg0879.rs");
}

pub mod seg0880 {
    include!("../kernels/seg0880.rs");
}

pub mod seg0881 {
    include!("../kernels/seg0881.rs");
}

pub mod seg0882 {
    include!("../kernels/seg0882.rs");
}

pub mod seg0883 {
    include!("../kernels/seg0883.rs");
}

pub mod seg0884 {
    include!("../kernels/seg0884.rs");
}

pub mod seg0885 {
    include!("../kernels/seg0885.rs");
}

pub mod seg0886 {
    include!("../kernels/seg0886.rs");
}

pub mod seg0887 {
    include!("../kernels/seg0887.rs");
}

pub mod seg0888 {
    include!("../kernels/seg0888.rs");
}

pub mod seg0889 {
    include!("../kernels/seg0889.rs");
}

pub mod seg0891 {
    include!("../kernels/seg0891.rs");
}

pub mod seg0892 {
    include!("../kernels/seg0892.rs");
}

pub mod seg0893 {
    include!("../kernels/seg0893.rs");
}

pub mod seg0894 {
    include!("../kernels/seg0894.rs");
}

pub mod seg0895 {
    include!("../kernels/seg0895.rs");
}

pub mod seg0896 {
    include!("../kernels/seg0896.rs");
}

pub mod seg0897 {
    include!("../kernels/seg0897.rs");
}

pub mod seg0898 {
    include!("../kernels/seg0898.rs");
}

pub mod seg0899 {
    include!("../kernels/seg0899.rs");
}

pub mod seg0900 {
    include!("../kernels/seg0900.rs");
}

pub mod seg0901 {
    include!("../kernels/seg0901.rs");
}

pub mod seg0902 {
    include!("../kernels/seg0902.rs");
}

pub mod seg0903 {
    include!("../kernels/seg0903.rs");
}

pub mod seg0904 {
    include!("../kernels/seg0904.rs");
}

pub mod seg0905 {
    include!("../kernels/seg0905.rs");
}

pub mod seg0906 {
    include!("../kernels/seg0906.rs");
}

pub mod seg0907 {
    include!("../kernels/seg0907.rs");
}

pub mod seg0908 {
    include!("../kernels/seg0908.rs");
}

pub mod seg0909 {
    include!("../kernels/seg0909.rs");
}

pub mod seg0910 {
    include!("../kernels/seg0910.rs");
}

pub mod seg0911 {
    include!("../kernels/seg0911.rs");
}

pub mod seg0912 {
    include!("../kernels/seg0912.rs");
}

pub mod seg0913 {
    include!("../kernels/seg0913.rs");
}

pub mod seg0914 {
    include!("../kernels/seg0914.rs");
}

pub mod seg0915 {
    include!("../kernels/seg0915.rs");
}

pub mod seg0916 {
    include!("../kernels/seg0916.rs");
}

pub mod seg0917 {
    include!("../kernels/seg0917.rs");
}

pub mod seg0918 {
    include!("../kernels/seg0918.rs");
}

pub mod seg0919 {
    include!("../kernels/seg0919.rs");
}

pub mod seg0920 {
    include!("../kernels/seg0920.rs");
}

pub mod seg0921 {
    include!("../kernels/seg0921.rs");
}

pub mod seg0922 {
    include!("../kernels/seg0922.rs");
}

pub mod seg0923 {
    include!("../kernels/seg0923.rs");
}

pub mod seg0924 {
    include!("../kernels/seg0924.rs");
}

pub mod seg0925 {
    include!("../kernels/seg0925.rs");
}

pub mod seg0926 {
    include!("../kernels/seg0926.rs");
}

pub mod seg0927 {
    include!("../kernels/seg0927.rs");
}

pub mod seg0928 {
    include!("../kernels/seg0928.rs");
}

pub mod seg0929 {
    include!("../kernels/seg0929.rs");
}

pub mod seg0930 {
    include!("../kernels/seg0930.rs");
}

pub mod seg0931 {
    include!("../kernels/seg0931.rs");
}

pub mod seg0932 {
    include!("../kernels/seg0932.rs");
}

pub mod seg0933 {
    include!("../kernels/seg0933.rs");
}

pub mod seg0934 {
    include!("../kernels/seg0934.rs");
}

pub mod seg0935 {
    include!("../kernels/seg0935.rs");
}

pub mod seg0936 {
    include!("../kernels/seg0936.rs");
}

pub mod seg0937 {
    include!("../kernels/seg0937.rs");
}

pub mod seg0938 {
    include!("../kernels/seg0938.rs");
}

pub mod seg0939 {
    include!("../kernels/seg0939.rs");
}

pub mod seg0940 {
    include!("../kernels/seg0940.rs");
}

pub mod seg0941 {
    include!("../kernels/seg0941.rs");
}

pub mod seg0942 {
    include!("../kernels/seg0942.rs");
}

pub mod seg0943 {
    include!("../kernels/seg0943.rs");
}

pub mod seg0944 {
    include!("../kernels/seg0944.rs");
}

pub mod seg0945 {
    include!("../kernels/seg0945.rs");
}

pub mod seg0946 {
    include!("../kernels/seg0946.rs");
}

pub mod seg0947 {
    include!("../kernels/seg0947.rs");
}

pub mod seg0948 {
    include!("../kernels/seg0948.rs");
}

pub mod seg0949 {
    include!("../kernels/seg0949.rs");
}

pub mod seg0950 {
    include!("../kernels/seg0950.rs");
}

pub mod seg0951 {
    include!("../kernels/seg0951.rs");
}

pub mod seg0952 {
    include!("../kernels/seg0952.rs");
}

pub mod seg0953 {
    include!("../kernels/seg0953.rs");
}

pub mod seg0954 {
    include!("../kernels/seg0954.rs");
}

pub mod seg0955 {
    include!("../kernels/seg0955.rs");
}

pub mod seg0956 {
    include!("../kernels/seg0956.rs");
}

pub mod seg0957 {
    include!("../kernels/seg0957.rs");
}

pub mod seg0958 {
    include!("../kernels/seg0958.rs");
}

pub mod seg0959 {
    include!("../kernels/seg0959.rs");
}

pub mod seg0960 {
    include!("../kernels/seg0960.rs");
}

pub mod seg0961 {
    include!("../kernels/seg0961.rs");
}

pub mod seg0962 {
    include!("../kernels/seg0962.rs");
}

pub mod seg0963 {
    include!("../kernels/seg0963.rs");
}

pub mod seg0964 {
    include!("../kernels/seg0964.rs");
}

pub mod seg0965 {
    include!("../kernels/seg0965.rs");
}

pub mod seg0966 {
    include!("../kernels/seg0966.rs");
}

pub mod seg0967 {
    include!("../kernels/seg0967.rs");
}

pub mod seg0968 {
    include!("../kernels/seg0968.rs");
}

pub mod seg0969 {
    include!("../kernels/seg0969.rs");
}

pub mod seg0970 {
    include!("../kernels/seg0970.rs");
}

pub mod seg0971 {
    include!("../kernels/seg0971.rs");
}

pub mod seg0972 {
    include!("../kernels/seg0972.rs");
}

pub mod seg0973 {
    include!("../kernels/seg0973.rs");
}

pub mod seg0974 {
    include!("../kernels/seg0974.rs");
}

pub mod seg0975 {
    include!("../kernels/seg0975.rs");
}

pub mod seg0976 {
    include!("../kernels/seg0976.rs");
}

pub mod seg0977 {
    include!("../kernels/seg0977.rs");
}

pub mod seg0978 {
    include!("../kernels/seg0978.rs");
}

pub mod seg0979 {
    include!("../kernels/seg0979.rs");
}

pub mod seg0980 {
    include!("../kernels/seg0980.rs");
}

pub mod seg0981 {
    include!("../kernels/seg0981.rs");
}

pub mod seg0982 {
    include!("../kernels/seg0982.rs");
}

pub mod seg0983 {
    include!("../kernels/seg0983.rs");
}

pub mod seg0984 {
    include!("../kernels/seg0984.rs");
}

pub mod seg0985 {
    include!("../kernels/seg0985.rs");
}

pub mod seg0986 {
    include!("../kernels/seg0986.rs");
}

pub mod seg0987 {
    include!("../kernels/seg0987.rs");
}

pub mod seg0988 {
    include!("../kernels/seg0988.rs");
}

pub mod seg0989 {
    include!("../kernels/seg0989.rs");
}

pub mod seg0990 {
    include!("../kernels/seg0990.rs");
}

pub mod seg0991 {
    include!("../kernels/seg0991.rs");
}

pub mod seg0992 {
    include!("../kernels/seg0992.rs");
}

pub mod seg0993 {
    include!("../kernels/seg0993.rs");
}

pub mod seg0994 {
    include!("../kernels/seg0994.rs");
}

pub mod seg0995 {
    include!("../kernels/seg0995.rs");
}

pub mod seg0996 {
    include!("../kernels/seg0996.rs");
}

pub mod seg1000 {
    include!("../kernels/seg1000.rs");
}

pub mod seg1001 {
    include!("../kernels/seg1001.rs");
}

pub mod seg1002 {
    include!("../kernels/seg1002.rs");
}

pub mod seg1003 {
    include!("../kernels/seg1003.rs");
}

pub mod seg1004 {
    include!("../kernels/seg1004.rs");
}

pub mod seg1005 {
    include!("../kernels/seg1005.rs");
}

pub mod seg1006 {
    include!("../kernels/seg1006.rs");
}

pub mod seg1007 {
    include!("../kernels/seg1007.rs");
}

pub mod seg1008 {
    include!("../kernels/seg1008.rs");
}

pub mod seg1009 {
    include!("../kernels/seg1009.rs");
}

pub mod seg1010 {
    include!("../kernels/seg1010.rs");
}

pub mod seg1011 {
    include!("../kernels/seg1011.rs");
}

pub mod seg1012 {
    include!("../kernels/seg1012.rs");
}

pub mod seg1013 {
    include!("../kernels/seg1013.rs");
}

pub mod seg1014 {
    include!("../kernels/seg1014.rs");
}

pub mod seg1015 {
    include!("../kernels/seg1015.rs");
}

pub mod seg1016 {
    include!("../kernels/seg1016.rs");
}

pub mod seg1017 {
    include!("../kernels/seg1017.rs");
}

pub mod seg1018 {
    include!("../kernels/seg1018.rs");
}

pub mod seg1019 {
    include!("../kernels/seg1019.rs");
}

pub mod seg1020 {
    include!("../kernels/seg1020.rs");
}

pub mod seg1021 {
    include!("../kernels/seg1021.rs");
}

pub mod seg1022 {
    include!("../kernels/seg1022.rs");
}

pub mod seg1023 {
    include!("../kernels/seg1023.rs");
}

pub mod seg1024 {
    include!("../kernels/seg1024.rs");
}

pub mod seg1025 {
    include!("../kernels/seg1025.rs");
}

pub mod seg1026 {
    include!("../kernels/seg1026.rs");
}

pub mod seg1027 {
    include!("../kernels/seg1027.rs");
}

pub mod seg1028 {
    include!("../kernels/seg1028.rs");
}

pub mod seg1029 {
    include!("../kernels/seg1029.rs");
}

pub mod seg1030 {
    include!("../kernels/seg1030.rs");
}

pub mod seg1031 {
    include!("../kernels/seg1031.rs");
}

pub mod seg1032 {
    include!("../kernels/seg1032.rs");
}

pub mod seg1033 {
    include!("../kernels/seg1033.rs");
}

pub mod seg1034 {
    include!("../kernels/seg1034.rs");
}

pub mod seg1039 {
    include!("../kernels/seg1039.rs");
}

pub mod seg1040 {
    include!("../kernels/seg1040.rs");
}

pub mod seg1041 {
    include!("../kernels/seg1041.rs");
}

pub mod seg1042 {
    include!("../kernels/seg1042.rs");
}

pub mod seg1043 {
    include!("../kernels/seg1043.rs");
}

pub mod seg1044 {
    include!("../kernels/seg1044.rs");
}

pub mod seg1045 {
    include!("../kernels/seg1045.rs");
}

pub mod seg1046 {
    include!("../kernels/seg1046.rs");
}

pub mod seg1047 {
    include!("../kernels/seg1047.rs");
}

pub mod seg1048 {
    include!("../kernels/seg1048.rs");
}

pub mod seg1049 {
    include!("../kernels/seg1049.rs");
}

pub mod seg1050 {
    include!("../kernels/seg1050.rs");
}

pub mod seg1051 {
    include!("../kernels/seg1051.rs");
}

pub mod seg1052 {
    include!("../kernels/seg1052.rs");
}

pub mod seg1053 {
    include!("../kernels/seg1053.rs");
}

pub mod seg1056 {
    include!("../kernels/seg1056.rs");
}

pub mod seg1057 {
    include!("../kernels/seg1057.rs");
}

pub mod seg1058 {
    include!("../kernels/seg1058.rs");
}

pub mod seg1059 {
    include!("../kernels/seg1059.rs");
}

pub mod seg1060 {
    include!("../kernels/seg1060.rs");
}

pub mod seg1061 {
    include!("../kernels/seg1061.rs");
}

pub mod seg1062 {
    include!("../kernels/seg1062.rs");
}

pub mod seg1063 {
    include!("../kernels/seg1063.rs");
}

pub mod seg1064 {
    include!("../kernels/seg1064.rs");
}

pub mod seg1065 {
    include!("../kernels/seg1065.rs");
}

pub mod seg1066 {
    include!("../kernels/seg1066.rs");
}

pub mod seg1067 {
    include!("../kernels/seg1067.rs");
}

pub mod seg1068 {
    include!("../kernels/seg1068.rs");
}

pub mod seg1069 {
    include!("../kernels/seg1069.rs");
}

pub mod seg1070 {
    include!("../kernels/seg1070.rs");
}

pub mod seg1071 {
    include!("../kernels/seg1071.rs");
}

pub mod seg1072 {
    include!("../kernels/seg1072.rs");
}

pub mod seg1073 {
    include!("../kernels/seg1073.rs");
}

pub mod seg1074 {
    include!("../kernels/seg1074.rs");
}

pub mod seg1075 {
    include!("../kernels/seg1075.rs");
}

pub mod seg1076 {
    include!("../kernels/seg1076.rs");
}

pub mod seg1077 {
    include!("../kernels/seg1077.rs");
}

pub mod seg1078 {
    include!("../kernels/seg1078.rs");
}

pub mod seg1079 {
    include!("../kernels/seg1079.rs");
}

pub mod seg1080 {
    include!("../kernels/seg1080.rs");
}

pub mod seg1081 {
    include!("../kernels/seg1081.rs");
}

pub mod seg1082 {
    include!("../kernels/seg1082.rs");
}

pub mod seg1083 {
    include!("../kernels/seg1083.rs");
}

pub mod seg1084 {
    include!("../kernels/seg1084.rs");
}

pub mod seg1085 {
    include!("../kernels/seg1085.rs");
}

pub mod seg1086 {
    include!("../kernels/seg1086.rs");
}

pub mod seg1087 {
    include!("../kernels/seg1087.rs");
}

pub mod seg1088 {
    include!("../kernels/seg1088.rs");
}

pub mod seg1089 {
    include!("../kernels/seg1089.rs");
}

pub mod seg1090 {
    include!("../kernels/seg1090.rs");
}

pub mod seg1091 {
    include!("../kernels/seg1091.rs");
}

pub mod seg1092 {
    include!("../kernels/seg1092.rs");
}

pub mod seg1093 {
    include!("../kernels/seg1093.rs");
}

pub mod seg1094 {
    include!("../kernels/seg1094.rs");
}

pub mod seg1095 {
    include!("../kernels/seg1095.rs");
}

pub mod seg1096 {
    include!("../kernels/seg1096.rs");
}

pub mod seg1097 {
    include!("../kernels/seg1097.rs");
}

pub mod seg1098 {
    include!("../kernels/seg1098.rs");
}

pub mod seg1099 {
    include!("../kernels/seg1099.rs");
}

pub mod seg1100 {
    include!("../kernels/seg1100.rs");
}

pub mod seg1101 {
    include!("../kernels/seg1101.rs");
}

pub mod seg1102 {
    include!("../kernels/seg1102.rs");
}

pub mod seg1103 {
    include!("../kernels/seg1103.rs");
}

pub mod seg1104 {
    include!("../kernels/seg1104.rs");
}

pub mod seg1105 {
    include!("../kernels/seg1105.rs");
}

pub mod seg1106 {
    include!("../kernels/seg1106.rs");
}

pub mod seg1107 {
    include!("../kernels/seg1107.rs");
}

pub mod seg1108 {
    include!("../kernels/seg1108.rs");
}

pub mod seg1109 {
    include!("../kernels/seg1109.rs");
}

pub mod seg1110 {
    include!("../kernels/seg1110.rs");
}

pub mod seg1111 {
    include!("../kernels/seg1111.rs");
}

pub mod seg1112 {
    include!("../kernels/seg1112.rs");
}

pub mod seg1113 {
    include!("../kernels/seg1113.rs");
}

pub mod seg1114 {
    include!("../kernels/seg1114.rs");
}

pub mod seg1115 {
    include!("../kernels/seg1115.rs");
}

pub mod seg1116 {
    include!("../kernels/seg1116.rs");
}

pub mod seg1117 {
    include!("../kernels/seg1117.rs");
}

pub mod seg1118 {
    include!("../kernels/seg1118.rs");
}

pub mod seg1119 {
    include!("../kernels/seg1119.rs");
}

pub mod seg1120 {
    include!("../kernels/seg1120.rs");
}

pub mod seg1121 {
    include!("../kernels/seg1121.rs");
}

pub mod seg1122 {
    include!("../kernels/seg1122.rs");
}

pub mod seg1123 {
    include!("../kernels/seg1123.rs");
}

pub mod seg1124 {
    include!("../kernels/seg1124.rs");
}

pub mod seg1125 {
    include!("../kernels/seg1125.rs");
}

pub mod seg1126 {
    include!("../kernels/seg1126.rs");
}

pub mod seg1127 {
    include!("../kernels/seg1127.rs");
}

pub mod seg1128 {
    include!("../kernels/seg1128.rs");
}

pub mod seg1129 {
    include!("../kernels/seg1129.rs");
}

pub mod seg1132 {
    include!("../kernels/seg1132.rs");
}

pub mod seg1133 {
    include!("../kernels/seg1133.rs");
}

pub mod seg1134 {
    include!("../kernels/seg1134.rs");
}

pub mod seg1135 {
    include!("../kernels/seg1135.rs");
}

pub mod seg1136 {
    include!("../kernels/seg1136.rs");
}

pub mod seg1137 {
    include!("../kernels/seg1137.rs");
}

pub mod seg1138 {
    include!("../kernels/seg1138.rs");
}

pub mod seg1139 {
    include!("../kernels/seg1139.rs");
}

pub mod seg1140 {
    include!("../kernels/seg1140.rs");
}

pub mod seg1141 {
    include!("../kernels/seg1141.rs");
}

pub mod seg1142 {
    include!("../kernels/seg1142.rs");
}

pub mod seg1143 {
    include!("../kernels/seg1143.rs");
}

pub mod seg1144 {
    include!("../kernels/seg1144.rs");
}

pub mod seg1145 {
    include!("../kernels/seg1145.rs");
}

pub mod seg1146 {
    include!("../kernels/seg1146.rs");
}

pub mod seg1147 {
    include!("../kernels/seg1147.rs");
}

pub mod seg1148 {
    include!("../kernels/seg1148.rs");
}

pub mod seg1149 {
    include!("../kernels/seg1149.rs");
}

pub mod seg1150 {
    include!("../kernels/seg1150.rs");
}

pub mod seg1151 {
    include!("../kernels/seg1151.rs");
}

pub mod seg1152 {
    include!("../kernels/seg1152.rs");
}

pub mod seg1153 {
    include!("../kernels/seg1153.rs");
}

pub mod seg1154 {
    include!("../kernels/seg1154.rs");
}

pub mod seg1155 {
    include!("../kernels/seg1155.rs");
}

pub mod seg1156 {
    include!("../kernels/seg1156.rs");
}

pub mod seg1157 {
    include!("../kernels/seg1157.rs");
}

pub mod seg1158 {
    include!("../kernels/seg1158.rs");
}

pub mod seg1159 {
    include!("../kernels/seg1159.rs");
}

pub mod seg1160 {
    include!("../kernels/seg1160.rs");
}

pub mod seg1161 {
    include!("../kernels/seg1161.rs");
}

pub mod seg1162 {
    include!("../kernels/seg1162.rs");
}

pub mod seg1163 {
    include!("../kernels/seg1163.rs");
}

pub mod seg1164 {
    include!("../kernels/seg1164.rs");
}

pub mod seg1165 {
    include!("../kernels/seg1165.rs");
}

pub mod seg1166 {
    include!("../kernels/seg1166.rs");
}

pub mod seg1167 {
    include!("../kernels/seg1167.rs");
}

pub mod seg1168 {
    include!("../kernels/seg1168.rs");
}

pub mod seg1169 {
    include!("../kernels/seg1169.rs");
}

pub mod seg1170 {
    include!("../kernels/seg1170.rs");
}

pub mod seg1171 {
    include!("../kernels/seg1171.rs");
}

pub mod seg1172 {
    include!("../kernels/seg1172.rs");
}

pub mod seg1173 {
    include!("../kernels/seg1173.rs");
}

pub mod seg1174 {
    include!("../kernels/seg1174.rs");
}

pub mod seg1175 {
    include!("../kernels/seg1175.rs");
}

pub mod seg1176 {
    include!("../kernels/seg1176.rs");
}

pub mod seg1177 {
    include!("../kernels/seg1177.rs");
}

pub mod seg1178 {
    include!("../kernels/seg1178.rs");
}

pub mod seg1179 {
    include!("../kernels/seg1179.rs");
}

pub mod seg1180 {
    include!("../kernels/seg1180.rs");
}

pub mod seg1181 {
    include!("../kernels/seg1181.rs");
}

pub mod seg1182 {
    include!("../kernels/seg1182.rs");
}

pub mod seg1183 {
    include!("../kernels/seg1183.rs");
}

pub mod seg1184 {
    include!("../kernels/seg1184.rs");
}

pub mod seg1185 {
    include!("../kernels/seg1185.rs");
}

pub mod seg1186 {
    include!("../kernels/seg1186.rs");
}

pub mod seg1187 {
    include!("../kernels/seg1187.rs");
}

pub mod seg1188 {
    include!("../kernels/seg1188.rs");
}

pub mod seg1189 {
    include!("../kernels/seg1189.rs");
}

pub mod seg1190 {
    include!("../kernels/seg1190.rs");
}

pub mod seg1191 {
    include!("../kernels/seg1191.rs");
}

pub mod seg1192 {
    include!("../kernels/seg1192.rs");
}

pub mod seg1193 {
    include!("../kernels/seg1193.rs");
}

pub mod seg1194 {
    include!("../kernels/seg1194.rs");
}

pub mod seg1195 {
    include!("../kernels/seg1195.rs");
}

pub mod seg1196 {
    include!("../kernels/seg1196.rs");
}

pub mod seg1197 {
    include!("../kernels/seg1197.rs");
}

pub mod seg1198 {
    include!("../kernels/seg1198.rs");
}

pub mod seg1199 {
    include!("../kernels/seg1199.rs");
}

pub mod seg1200 {
    include!("../kernels/seg1200.rs");
}

pub mod seg1201 {
    include!("../kernels/seg1201.rs");
}

pub mod seg1202 {
    include!("../kernels/seg1202.rs");
}

pub mod seg1203 {
    include!("../kernels/seg1203.rs");
}

pub mod seg1204 {
    include!("../kernels/seg1204.rs");
}

pub mod seg1205 {
    include!("../kernels/seg1205.rs");
}

pub mod seg1206 {
    include!("../kernels/seg1206.rs");
}

pub mod seg1207 {
    include!("../kernels/seg1207.rs");
}

pub mod seg1208 {
    include!("../kernels/seg1208.rs");
}

pub mod seg1209 {
    include!("../kernels/seg1209.rs");
}

pub mod seg1210 {
    include!("../kernels/seg1210.rs");
}

pub mod seg1211 {
    include!("../kernels/seg1211.rs");
}

pub mod seg1212 {
    include!("../kernels/seg1212.rs");
}

pub mod seg1213 {
    include!("../kernels/seg1213.rs");
}

pub mod seg1214 {
    include!("../kernels/seg1214.rs");
}

pub mod seg1215 {
    include!("../kernels/seg1215.rs");
}

pub mod seg1216 {
    include!("../kernels/seg1216.rs");
}

pub mod seg1217 {
    include!("../kernels/seg1217.rs");
}

pub mod seg1218 {
    include!("../kernels/seg1218.rs");
}

pub mod seg1219 {
    include!("../kernels/seg1219.rs");
}

pub mod seg1220 {
    include!("../kernels/seg1220.rs");
}

pub mod seg1221 {
    include!("../kernels/seg1221.rs");
}

pub mod seg1222 {
    include!("../kernels/seg1222.rs");
}

pub mod seg1223 {
    include!("../kernels/seg1223.rs");
}

pub mod seg1224 {
    include!("../kernels/seg1224.rs");
}

pub mod seg1225 {
    include!("../kernels/seg1225.rs");
}

pub mod seg1226 {
    include!("../kernels/seg1226.rs");
}

pub mod seg1227 {
    include!("../kernels/seg1227.rs");
}

pub mod seg1228 {
    include!("../kernels/seg1228.rs");
}

pub mod seg1229 {
    include!("../kernels/seg1229.rs");
}

pub mod seg1230 {
    include!("../kernels/seg1230.rs");
}

pub mod seg1231 {
    include!("../kernels/seg1231.rs");
}

pub mod seg1232 {
    include!("../kernels/seg1232.rs");
}

pub mod seg1233 {
    include!("../kernels/seg1233.rs");
}

pub mod seg1234 {
    include!("../kernels/seg1234.rs");
}

pub mod seg1235 {
    include!("../kernels/seg1235.rs");
}

pub mod seg1236 {
    include!("../kernels/seg1236.rs");
}

pub mod seg1237 {
    include!("../kernels/seg1237.rs");
}

pub mod seg1238 {
    include!("../kernels/seg1238.rs");
}

pub mod seg1239 {
    include!("../kernels/seg1239.rs");
}

pub mod seg1240 {
    include!("../kernels/seg1240.rs");
}

pub mod seg1241 {
    include!("../kernels/seg1241.rs");
}

pub mod seg1242 {
    include!("../kernels/seg1242.rs");
}

pub mod seg1243 {
    include!("../kernels/seg1243.rs");
}

pub mod seg1244 {
    include!("../kernels/seg1244.rs");
}

pub mod seg1245 {
    include!("../kernels/seg1245.rs");
}

pub mod seg1246 {
    include!("../kernels/seg1246.rs");
}

pub mod seg1247 {
    include!("../kernels/seg1247.rs");
}

pub mod seg1248 {
    include!("../kernels/seg1248.rs");
}

pub mod seg1249 {
    include!("../kernels/seg1249.rs");
}

pub mod seg1250 {
    include!("../kernels/seg1250.rs");
}

pub mod seg1251 {
    include!("../kernels/seg1251.rs");
}

pub mod seg1252 {
    include!("../kernels/seg1252.rs");
}

pub mod seg1253 {
    include!("../kernels/seg1253.rs");
}

pub mod seg1254 {
    include!("../kernels/seg1254.rs");
}

pub mod seg1255 {
    include!("../kernels/seg1255.rs");
}

pub mod seg1256 {
    include!("../kernels/seg1256.rs");
}

pub mod seg1257 {
    include!("../kernels/seg1257.rs");
}

pub mod seg1258 {
    include!("../kernels/seg1258.rs");
}

pub mod seg1259 {
    include!("../kernels/seg1259.rs");
}

pub mod seg1260 {
    include!("../kernels/seg1260.rs");
}

pub mod seg1261 {
    include!("../kernels/seg1261.rs");
}

pub mod seg1262 {
    include!("../kernels/seg1262.rs");
}

pub mod seg1263 {
    include!("../kernels/seg1263.rs");
}

pub mod seg1264 {
    include!("../kernels/seg1264.rs");
}

pub mod seg1265 {
    include!("../kernels/seg1265.rs");
}

pub mod seg1266 {
    include!("../kernels/seg1266.rs");
}

pub mod seg1267 {
    include!("../kernels/seg1267.rs");
}

pub mod seg1268 {
    include!("../kernels/seg1268.rs");
}

pub mod seg1269 {
    include!("../kernels/seg1269.rs");
}

pub mod seg1270 {
    include!("../kernels/seg1270.rs");
}

pub mod seg1271 {
    include!("../kernels/seg1271.rs");
}

pub mod seg1272 {
    include!("../kernels/seg1272.rs");
}

pub mod seg1273 {
    include!("../kernels/seg1273.rs");
}

pub mod seg1274 {
    include!("../kernels/seg1274.rs");
}

pub mod seg1275 {
    include!("../kernels/seg1275.rs");
}

pub mod seg1276 {
    include!("../kernels/seg1276.rs");
}

pub mod seg1277 {
    include!("../kernels/seg1277.rs");
}

pub mod seg1278 {
    include!("../kernels/seg1278.rs");
}

pub mod seg1279 {
    include!("../kernels/seg1279.rs");
}

pub mod seg1280 {
    include!("../kernels/seg1280.rs");
}

pub mod seg1281 {
    include!("../kernels/seg1281.rs");
}

pub mod seg1282 {
    include!("../kernels/seg1282.rs");
}

pub mod seg1283 {
    include!("../kernels/seg1283.rs");
}

pub mod seg1284 {
    include!("../kernels/seg1284.rs");
}

pub mod seg1285 {
    include!("../kernels/seg1285.rs");
}

pub mod seg1286 {
    include!("../kernels/seg1286.rs");
}

pub mod seg1287 {
    include!("../kernels/seg1287.rs");
}

pub mod seg1288 {
    include!("../kernels/seg1288.rs");
}

pub mod seg1289 {
    include!("../kernels/seg1289.rs");
}

pub mod seg1290 {
    include!("../kernels/seg1290.rs");
}

pub mod seg1291 {
    include!("../kernels/seg1291.rs");
}

pub mod seg1292 {
    include!("../kernels/seg1292.rs");
}

pub mod seg1293 {
    include!("../kernels/seg1293.rs");
}

pub mod seg1294 {
    include!("../kernels/seg1294.rs");
}

pub mod seg1295 {
    include!("../kernels/seg1295.rs");
}

pub mod seg1296 {
    include!("../kernels/seg1296.rs");
}

pub mod seg1297 {
    include!("../kernels/seg1297.rs");
}

pub mod seg1298 {
    include!("../kernels/seg1298.rs");
}

pub mod seg1299 {
    include!("../kernels/seg1299.rs");
}

pub mod seg1300 {
    include!("../kernels/seg1300.rs");
}

pub mod seg1304 {
    include!("../kernels/seg1304.rs");
}

pub mod seg1305 {
    include!("../kernels/seg1305.rs");
}

pub mod seg1306 {
    include!("../kernels/seg1306.rs");
}

pub mod seg1307 {
    include!("../kernels/seg1307.rs");
}

pub mod seg1308 {
    include!("../kernels/seg1308.rs");
}

pub mod seg1309 {
    include!("../kernels/seg1309.rs");
}

pub mod seg1310 {
    include!("../kernels/seg1310.rs");
}

pub mod seg1311 {
    include!("../kernels/seg1311.rs");
}

pub mod seg1312 {
    include!("../kernels/seg1312.rs");
}

pub mod seg1313 {
    include!("../kernels/seg1313.rs");
}

pub mod seg1314 {
    include!("../kernels/seg1314.rs");
}

pub mod seg1315 {
    include!("../kernels/seg1315.rs");
}

pub mod seg1316 {
    include!("../kernels/seg1316.rs");
}

pub mod seg1317 {
    include!("../kernels/seg1317.rs");
}

pub mod seg1318 {
    include!("../kernels/seg1318.rs");
}

pub mod seg1319 {
    include!("../kernels/seg1319.rs");
}

pub mod seg1321 {
    include!("../kernels/seg1321.rs");
}

pub mod seg1322 {
    include!("../kernels/seg1322.rs");
}

pub mod seg1323 {
    include!("../kernels/seg1323.rs");
}

pub mod seg1324 {
    include!("../kernels/seg1324.rs");
}

pub mod seg1325 {
    include!("../kernels/seg1325.rs");
}

pub mod seg1326 {
    include!("../kernels/seg1326.rs");
}

pub mod seg1327 {
    include!("../kernels/seg1327.rs");
}

pub mod seg1328 {
    include!("../kernels/seg1328.rs");
}

pub mod seg1329 {
    include!("../kernels/seg1329.rs");
}

pub mod seg1330 {
    include!("../kernels/seg1330.rs");
}

pub mod seg1331 {
    include!("../kernels/seg1331.rs");
}

pub mod seg1332 {
    include!("../kernels/seg1332.rs");
}

pub mod seg1333 {
    include!("../kernels/seg1333.rs");
}

pub mod seg1334 {
    include!("../kernels/seg1334.rs");
}

pub mod seg1335 {
    include!("../kernels/seg1335.rs");
}

pub mod seg1336 {
    include!("../kernels/seg1336.rs");
}

pub mod seg1337 {
    include!("../kernels/seg1337.rs");
}

pub mod seg1338 {
    include!("../kernels/seg1338.rs");
}

pub mod seg1339 {
    include!("../kernels/seg1339.rs");
}

pub mod seg1340 {
    include!("../kernels/seg1340.rs");
}

pub mod seg1341 {
    include!("../kernels/seg1341.rs");
}

pub mod seg1342 {
    include!("../kernels/seg1342.rs");
}

pub mod seg1343 {
    include!("../kernels/seg1343.rs");
}

pub mod seg1344 {
    include!("../kernels/seg1344.rs");
}

pub mod seg1345 {
    include!("../kernels/seg1345.rs");
}

pub mod seg1346 {
    include!("../kernels/seg1346.rs");
}

pub mod seg1347 {
    include!("../kernels/seg1347.rs");
}

pub mod seg1348 {
    include!("../kernels/seg1348.rs");
}

pub mod seg1349 {
    include!("../kernels/seg1349.rs");
}

pub mod seg1350 {
    include!("../kernels/seg1350.rs");
}

pub mod seg1351 {
    include!("../kernels/seg1351.rs");
}

pub mod seg1352 {
    include!("../kernels/seg1352.rs");
}

pub mod seg1353 {
    include!("../kernels/seg1353.rs");
}

pub mod seg1354 {
    include!("../kernels/seg1354.rs");
}

pub mod seg1355 {
    include!("../kernels/seg1355.rs");
}

pub mod seg1356 {
    include!("../kernels/seg1356.rs");
}

pub mod seg1357 {
    include!("../kernels/seg1357.rs");
}

pub mod seg1358 {
    include!("../kernels/seg1358.rs");
}

pub mod seg1359 {
    include!("../kernels/seg1359.rs");
}

pub mod seg1360 {
    include!("../kernels/seg1360.rs");
}

pub mod seg1361 {
    include!("../kernels/seg1361.rs");
}

pub mod seg1362 {
    include!("../kernels/seg1362.rs");
}

pub mod seg1363 {
    include!("../kernels/seg1363.rs");
}

pub mod seg1364 {
    include!("../kernels/seg1364.rs");
}

pub mod seg1365 {
    include!("../kernels/seg1365.rs");
}

pub mod seg1366 {
    include!("../kernels/seg1366.rs");
}

pub mod seg1367 {
    include!("../kernels/seg1367.rs");
}

pub mod seg1368 {
    include!("../kernels/seg1368.rs");
}

pub mod seg1369 {
    include!("../kernels/seg1369.rs");
}

pub mod seg1370 {
    include!("../kernels/seg1370.rs");
}

pub mod seg1371 {
    include!("../kernels/seg1371.rs");
}

pub mod seg1372 {
    include!("../kernels/seg1372.rs");
}

pub mod seg1373 {
    include!("../kernels/seg1373.rs");
}

pub mod seg1374 {
    include!("../kernels/seg1374.rs");
}

pub mod seg1375 {
    include!("../kernels/seg1375.rs");
}

pub mod seg1376 {
    include!("../kernels/seg1376.rs");
}

pub mod seg1377 {
    include!("../kernels/seg1377.rs");
}

pub mod seg1378 {
    include!("../kernels/seg1378.rs");
}

pub mod seg1379 {
    include!("../kernels/seg1379.rs");
}

pub mod seg1380 {
    include!("../kernels/seg1380.rs");
}

pub mod seg1381 {
    include!("../kernels/seg1381.rs");
}

pub mod seg1382 {
    include!("../kernels/seg1382.rs");
}

pub mod seg1383 {
    include!("../kernels/seg1383.rs");
}

pub mod seg1384 {
    include!("../kernels/seg1384.rs");
}

pub mod seg1385 {
    include!("../kernels/seg1385.rs");
}

pub mod seg1386 {
    include!("../kernels/seg1386.rs");
}

pub mod seg1387 {
    include!("../kernels/seg1387.rs");
}

pub mod seg1388 {
    include!("../kernels/seg1388.rs");
}

pub mod seg1389 {
    include!("../kernels/seg1389.rs");
}

pub mod seg1390 {
    include!("../kernels/seg1390.rs");
}

pub mod seg1391 {
    include!("../kernels/seg1391.rs");
}

pub mod seg1392 {
    include!("../kernels/seg1392.rs");
}

pub mod seg1393 {
    include!("../kernels/seg1393.rs");
}

pub mod seg1394 {
    include!("../kernels/seg1394.rs");
}

pub mod seg1395 {
    include!("../kernels/seg1395.rs");
}

pub mod seg1396 {
    include!("../kernels/seg1396.rs");
}

pub mod seg1397 {
    include!("../kernels/seg1397.rs");
}

pub mod seg1398 {
    include!("../kernels/seg1398.rs");
}

pub mod seg1399 {
    include!("../kernels/seg1399.rs");
}

pub mod seg1400 {
    include!("../kernels/seg1400.rs");
}

pub mod seg1401 {
    include!("../kernels/seg1401.rs");
}

pub mod seg1402 {
    include!("../kernels/seg1402.rs");
}

pub mod seg1403 {
    include!("../kernels/seg1403.rs");
}

pub mod seg1404 {
    include!("../kernels/seg1404.rs");
}

pub mod seg1405 {
    include!("../kernels/seg1405.rs");
}

pub mod seg1406 {
    include!("../kernels/seg1406.rs");
}

pub mod seg1407 {
    include!("../kernels/seg1407.rs");
}

pub mod seg1408 {
    include!("../kernels/seg1408.rs");
}

pub mod seg1409 {
    include!("../kernels/seg1409.rs");
}

pub mod seg1410 {
    include!("../kernels/seg1410.rs");
}

pub mod seg1411 {
    include!("../kernels/seg1411.rs");
}

pub mod seg1412 {
    include!("../kernels/seg1412.rs");
}

pub mod seg1413 {
    include!("../kernels/seg1413.rs");
}

pub mod seg1414 {
    include!("../kernels/seg1414.rs");
}

pub mod seg1415 {
    include!("../kernels/seg1415.rs");
}

pub mod seg1416 {
    include!("../kernels/seg1416.rs");
}

pub mod seg1417 {
    include!("../kernels/seg1417.rs");
}

pub mod seg1418 {
    include!("../kernels/seg1418.rs");
}

pub mod seg1419 {
    include!("../kernels/seg1419.rs");
}

pub mod seg1420 {
    include!("../kernels/seg1420.rs");
}

pub mod seg1421 {
    include!("../kernels/seg1421.rs");
}

pub mod seg1422 {
    include!("../kernels/seg1422.rs");
}

pub mod seg1423 {
    include!("../kernels/seg1423.rs");
}

pub mod seg1424 {
    include!("../kernels/seg1424.rs");
}

pub mod seg1425 {
    include!("../kernels/seg1425.rs");
}

pub mod seg1426 {
    include!("../kernels/seg1426.rs");
}

pub mod seg1427 {
    include!("../kernels/seg1427.rs");
}

pub mod seg1428 {
    include!("../kernels/seg1428.rs");
}

pub mod seg1429 {
    include!("../kernels/seg1429.rs");
}

pub mod seg1430 {
    include!("../kernels/seg1430.rs");
}

pub mod seg1431 {
    include!("../kernels/seg1431.rs");
}

pub mod seg1432 {
    include!("../kernels/seg1432.rs");
}

pub mod seg1433 {
    include!("../kernels/seg1433.rs");
}

pub mod seg1434 {
    include!("../kernels/seg1434.rs");
}

pub mod seg1435 {
    include!("../kernels/seg1435.rs");
}

pub mod seg1436 {
    include!("../kernels/seg1436.rs");
}

pub mod seg1437 {
    include!("../kernels/seg1437.rs");
}

pub mod seg1438 {
    include!("../kernels/seg1438.rs");
}

pub mod seg1439 {
    include!("../kernels/seg1439.rs");
}

pub mod seg1440 {
    include!("../kernels/seg1440.rs");
}

pub mod seg1441 {
    include!("../kernels/seg1441.rs");
}

pub mod seg1442 {
    include!("../kernels/seg1442.rs");
}

pub mod seg1443 {
    include!("../kernels/seg1443.rs");
}

pub mod seg1444 {
    include!("../kernels/seg1444.rs");
}

pub mod seg1445 {
    include!("../kernels/seg1445.rs");
}

pub mod seg1446 {
    include!("../kernels/seg1446.rs");
}

pub mod seg1447 {
    include!("../kernels/seg1447.rs");
}

pub mod seg1448 {
    include!("../kernels/seg1448.rs");
}

pub mod seg1449 {
    include!("../kernels/seg1449.rs");
}

pub mod seg1450 {
    include!("../kernels/seg1450.rs");
}

pub mod seg1451 {
    include!("../kernels/seg1451.rs");
}

pub mod seg1452 {
    include!("../kernels/seg1452.rs");
}

pub mod seg1453 {
    include!("../kernels/seg1453.rs");
}

pub mod seg1454 {
    include!("../kernels/seg1454.rs");
}

pub mod seg1455 {
    include!("../kernels/seg1455.rs");
}

pub mod seg1458 {
    include!("../kernels/seg1458.rs");
}

pub mod seg1459 {
    include!("../kernels/seg1459.rs");
}

pub mod seg1460 {
    include!("../kernels/seg1460.rs");
}

pub mod seg1462 {
    include!("../kernels/seg1462.rs");
}

pub mod seg1464 {
    include!("../kernels/seg1464.rs");
}

pub mod seg1466 {
    include!("../kernels/seg1466.rs");
}

pub mod seg1468 {
    include!("../kernels/seg1468.rs");
}

pub mod seg1470 {
    include!("../kernels/seg1470.rs");
}

pub mod seg1472 {
    include!("../kernels/seg1472.rs");
}

pub mod seg1473 {
    include!("../kernels/seg1473.rs");
}

pub mod seg1474 {
    include!("../kernels/seg1474.rs");
}

pub mod seg1475 {
    include!("../kernels/seg1475.rs");
}

pub mod seg1476 {
    include!("../kernels/seg1476.rs");
}

pub mod seg1477 {
    include!("../kernels/seg1477.rs");
}

pub mod seg1478 {
    include!("../kernels/seg1478.rs");
}

pub mod seg1479 {
    include!("../kernels/seg1479.rs");
}

pub mod seg1480 {
    include!("../kernels/seg1480.rs");
}

pub mod seg1481 {
    include!("../kernels/seg1481.rs");
}

pub mod seg1482 {
    include!("../kernels/seg1482.rs");
}

pub mod seg1483 {
    include!("../kernels/seg1483.rs");
}

pub mod seg1484 {
    include!("../kernels/seg1484.rs");
}

pub mod seg1485 {
    include!("../kernels/seg1485.rs");
}

pub mod seg1486 {
    include!("../kernels/seg1486.rs");
}

pub mod seg1487 {
    include!("../kernels/seg1487.rs");
}

pub mod seg1488 {
    include!("../kernels/seg1488.rs");
}

pub mod seg1489 {
    include!("../kernels/seg1489.rs");
}

pub mod seg1490 {
    include!("../kernels/seg1490.rs");
}

pub mod seg1491 {
    include!("../kernels/seg1491.rs");
}

pub mod seg1492 {
    include!("../kernels/seg1492.rs");
}

pub mod seg1493 {
    include!("../kernels/seg1493.rs");
}

pub mod seg1494 {
    include!("../kernels/seg1494.rs");
}

pub mod seg1495 {
    include!("../kernels/seg1495.rs");
}

pub mod seg1496 {
    include!("../kernels/seg1496.rs");
}

pub mod seg1497 {
    include!("../kernels/seg1497.rs");
}

pub mod seg1498 {
    include!("../kernels/seg1498.rs");
}

pub mod seg1499 {
    include!("../kernels/seg1499.rs");
}

pub mod seg1500 {
    include!("../kernels/seg1500.rs");
}

pub mod seg1501 {
    include!("../kernels/seg1501.rs");
}

pub mod seg1502 {
    include!("../kernels/seg1502.rs");
}

pub mod seg1503 {
    include!("../kernels/seg1503.rs");
}

pub mod seg1504 {
    include!("../kernels/seg1504.rs");
}

pub mod seg1505 {
    include!("../kernels/seg1505.rs");
}

pub mod seg1506 {
    include!("../kernels/seg1506.rs");
}

pub mod seg1507 {
    include!("../kernels/seg1507.rs");
}

pub mod seg1508 {
    include!("../kernels/seg1508.rs");
}

pub mod seg1509 {
    include!("../kernels/seg1509.rs");
}

pub mod seg1510 {
    include!("../kernels/seg1510.rs");
}

pub mod seg1511 {
    include!("../kernels/seg1511.rs");
}

pub mod seg1512 {
    include!("../kernels/seg1512.rs");
}

pub mod seg1513 {
    include!("../kernels/seg1513.rs");
}

pub mod seg1514 {
    include!("../kernels/seg1514.rs");
}

pub mod seg1515 {
    include!("../kernels/seg1515.rs");
}

pub mod seg1516 {
    include!("../kernels/seg1516.rs");
}

pub mod seg1517 {
    include!("../kernels/seg1517.rs");
}

pub mod seg1518 {
    include!("../kernels/seg1518.rs");
}

pub mod seg1519 {
    include!("../kernels/seg1519.rs");
}

pub mod seg1520 {
    include!("../kernels/seg1520.rs");
}

pub mod seg1521 {
    include!("../kernels/seg1521.rs");
}

pub mod seg1522 {
    include!("../kernels/seg1522.rs");
}

pub mod seg1523 {
    include!("../kernels/seg1523.rs");
}

pub mod seg1524 {
    include!("../kernels/seg1524.rs");
}

pub mod seg1525 {
    include!("../kernels/seg1525.rs");
}

pub mod seg1526 {
    include!("../kernels/seg1526.rs");
}

pub mod seg1527 {
    include!("../kernels/seg1527.rs");
}

pub mod seg1528 {
    include!("../kernels/seg1528.rs");
}

pub mod seg1529 {
    include!("../kernels/seg1529.rs");
}

pub mod seg1530 {
    include!("../kernels/seg1530.rs");
}

pub mod seg1531 {
    include!("../kernels/seg1531.rs");
}

pub mod seg1532 {
    include!("../kernels/seg1532.rs");
}

pub mod seg1533 {
    include!("../kernels/seg1533.rs");
}

pub mod seg1534 {
    include!("../kernels/seg1534.rs");
}

pub mod seg1535 {
    include!("../kernels/seg1535.rs");
}

pub mod seg1536 {
    include!("../kernels/seg1536.rs");
}

pub mod seg1537 {
    include!("../kernels/seg1537.rs");
}

pub mod seg1538 {
    include!("../kernels/seg1538.rs");
}

pub mod seg1539 {
    include!("../kernels/seg1539.rs");
}

pub mod seg1540 {
    include!("../kernels/seg1540.rs");
}

pub mod seg1541 {
    include!("../kernels/seg1541.rs");
}

pub mod seg1542 {
    include!("../kernels/seg1542.rs");
}

pub mod seg1543 {
    include!("../kernels/seg1543.rs");
}

pub mod seg1544 {
    include!("../kernels/seg1544.rs");
}

pub mod seg1545 {
    include!("../kernels/seg1545.rs");
}

pub mod seg1546 {
    include!("../kernels/seg1546.rs");
}

pub mod seg1547 {
    include!("../kernels/seg1547.rs");
}

pub mod seg1548 {
    include!("../kernels/seg1548.rs");
}

pub mod seg1549 {
    include!("../kernels/seg1549.rs");
}

pub mod seg1550 {
    include!("../kernels/seg1550.rs");
}

pub mod seg1551 {
    include!("../kernels/seg1551.rs");
}

pub mod seg1552 {
    include!("../kernels/seg1552.rs");
}

pub mod seg1553 {
    include!("../kernels/seg1553.rs");
}

pub mod seg1554 {
    include!("../kernels/seg1554.rs");
}

pub mod seg1555 {
    include!("../kernels/seg1555.rs");
}

pub mod seg1556 {
    include!("../kernels/seg1556.rs");
}

pub mod seg1557 {
    include!("../kernels/seg1557.rs");
}

pub mod seg1558 {
    include!("../kernels/seg1558.rs");
}

pub mod seg1559 {
    include!("../kernels/seg1559.rs");
}

pub mod seg1560 {
    include!("../kernels/seg1560.rs");
}

pub mod seg1561 {
    include!("../kernels/seg1561.rs");
}

pub mod seg1562 {
    include!("../kernels/seg1562.rs");
}

pub mod seg1563 {
    include!("../kernels/seg1563.rs");
}

pub mod seg1564 {
    include!("../kernels/seg1564.rs");
}

pub mod seg1565 {
    include!("../kernels/seg1565.rs");
}

pub mod seg1566 {
    include!("../kernels/seg1566.rs");
}

pub mod seg0005 {
    include!("../kernels/seg0005.rs");
}

pub mod seg0006 {
    include!("../kernels/seg0006.rs");
}

pub mod seg0007 {
    include!("../kernels/seg0007.rs");
}

pub mod seg0008 {
    include!("../kernels/seg0008.rs");
}

pub mod seg0009 {
    include!("../kernels/seg0009.rs");
}

pub mod seg0010 {
    include!("../kernels/seg0010.rs");
}

pub mod seg0011 {
    include!("../kernels/seg0011.rs");
}

pub mod seg0012 {
    include!("../kernels/seg0012.rs");
}

pub mod seg0013 {
    include!("../kernels/seg0013.rs");
}

pub mod seg0014 {
    include!("../kernels/seg0014.rs");
}

pub mod seg0015 {
    include!("../kernels/seg0015.rs");
}

pub mod seg0016 {
    include!("../kernels/seg0016.rs");
}

pub mod seg0017 {
    include!("../kernels/seg0017.rs");
}

pub mod seg0018 {
    include!("../kernels/seg0018.rs");
}

pub mod seg0019 {
    include!("../kernels/seg0019.rs");
}

pub mod seg0020 {
    include!("../kernels/seg0020.rs");
}

pub mod seg0021 {
    include!("../kernels/seg0021.rs");
}

pub mod seg0022 {
    include!("../kernels/seg0022.rs");
}

pub mod seg0023 {
    include!("../kernels/seg0023.rs");
}

pub mod seg0026 {
    include!("../kernels/seg0026.rs");
}

pub mod seg0029 {
    include!("../kernels/seg0029.rs");
}

pub mod seg0030 {
    include!("../kernels/seg0030.rs");
}

pub mod seg0031 {
    include!("../kernels/seg0031.rs");
}

pub mod seg0032 {
    include!("../kernels/seg0032.rs");
}

pub mod seg0033 {
    include!("../kernels/seg0033.rs");
}

pub mod seg0034 {
    include!("../kernels/seg0034.rs");
}

pub mod seg0035 {
    include!("../kernels/seg0035.rs");
}

pub mod seg0036 {
    include!("../kernels/seg0036.rs");
}

pub mod seg0037 {
    include!("../kernels/seg0037.rs");
}

pub mod seg0039 {
    include!("../kernels/seg0039.rs");
}

pub mod seg0043 {
    include!("../kernels/seg0043.rs");
}

pub mod seg0044 {
    include!("../kernels/seg0044.rs");
}

pub mod seg0045 {
    include!("../kernels/seg0045.rs");
}

pub mod seg0046 {
    include!("../kernels/seg0046.rs");
}

pub mod seg0047 {
    include!("../kernels/seg0047.rs");
}

pub mod seg1461 {
    include!("../kernels/seg1461.rs");
}

pub mod seg1463 {
    include!("../kernels/seg1463.rs");
}

pub mod seg1465 {
    include!("../kernels/seg1465.rs");
}

pub mod seg1467 {
    include!("../kernels/seg1467.rs");
}

pub mod seg1469 {
    include!("../kernels/seg1469.rs");
}

pub mod seg1471 {
    include!("../kernels/seg1471.rs");
}




pub mod seg0712 {
    include!("../kernels/seg0712.rs");
}

pub mod seg0713 {
    include!("../kernels/seg0713.rs");
}

pub mod seg0714 {
    include!("../kernels/seg0714.rs");
}

pub mod seg0715 {
    include!("../kernels/seg0715.rs");
}

pub mod seg0716 {
    include!("../kernels/seg0716.rs");
}

pub mod seg0717 {
    include!("../kernels/seg0717.rs");
}

pub mod seg0718 {
    include!("../kernels/seg0718.rs");
}

pub mod seg0719 {
    include!("../kernels/seg0719.rs");
}

pub mod seg0720 {
    include!("../kernels/seg0720.rs");
}

pub mod seg0721 {
    include!("../kernels/seg0721.rs");
}

pub mod seg0722 {
    include!("../kernels/seg0722.rs");
}

pub mod seg0723 {
    include!("../kernels/seg0723.rs");
}

pub mod seg0724 {
    include!("../kernels/seg0724.rs");
}

pub mod seg0725 {
    include!("../kernels/seg0725.rs");
}

pub mod seg0726 {
    include!("../kernels/seg0726.rs");
}

pub mod seg0727 {
    include!("../kernels/seg0727.rs");
}

pub mod seg0728 {
    include!("../kernels/seg0728.rs");
}

pub mod seg0729 {
    include!("../kernels/seg0729.rs");
}

pub mod seg0730 {
    include!("../kernels/seg0730.rs");
}

pub mod seg0049 {
    include!("../kernels/seg0049.rs");
}

pub mod seg0050 {
    include!("../kernels/seg0050.rs");
}

pub mod seg0051 {
    include!("../kernels/seg0051.rs");
}

pub mod seg0052 {
    include!("../kernels/seg0052.rs");
}

pub mod seg0053 {
    include!("../kernels/seg0053.rs");
}

pub mod seg0054 {
    include!("../kernels/seg0054.rs");
}

pub mod seg0055 {
    include!("../kernels/seg0055.rs");
}

pub mod seg0056 {
    include!("../kernels/seg0056.rs");
}

pub mod seg0057 {
    include!("../kernels/seg0057.rs");
}

pub mod seg0058 {
    include!("../kernels/seg0058.rs");
}

pub mod seg0237 {
    include!("../kernels/seg0237.rs");
}

pub mod seg0238 {
    include!("../kernels/seg0238.rs");
}

pub mod seg0239 {
    include!("../kernels/seg0239.rs");
}

pub mod seg0240 {
    include!("../kernels/seg0240.rs");
}

pub mod seg0241 {
    include!("../kernels/seg0241.rs");
}

pub mod seg0242 {
    include!("../kernels/seg0242.rs");
}

pub mod seg0243 {
    include!("../kernels/seg0243.rs");
}

pub mod seg0244 {
    include!("../kernels/seg0244.rs");
}

pub mod seg0245 {
    include!("../kernels/seg0245.rs");
}

pub mod seg0246 {
    include!("../kernels/seg0246.rs");
}

pub mod seg0247 {
    include!("../kernels/seg0247.rs");
}

pub mod seg0248 {
    include!("../kernels/seg0248.rs");
}

pub mod seg0249 {
    include!("../kernels/seg0249.rs");
}

pub mod seg0250 {
    include!("../kernels/seg0250.rs");
}

pub mod seg0251 {
    include!("../kernels/seg0251.rs");
}

pub mod seg0252 {
    include!("../kernels/seg0252.rs");
}

pub mod seg0253 {
    include!("../kernels/seg0253.rs");
}

pub mod seg0254 {
    include!("../kernels/seg0254.rs");
}

pub mod seg0255 {
    include!("../kernels/seg0255.rs");
}

pub mod seg0890 {
    include!("../kernels/seg0890.rs");
}

pub mod seg0001 {
    include!("../kernels/seg0001.rs");
}

pub mod seg0002 {
    include!("../kernels/seg0002.rs");
}

pub mod seg0003 {
    include!("../kernels/seg0003.rs");
}

pub mod seg0025 {
    include!("../kernels/seg0025.rs");
}

pub mod seg0001_s1 {
    include!("../kernels/seg0001_s1.rs");
}

pub mod seg0001_s2 {
    include!("../kernels/seg0001_s2.rs");
}

pub mod seg0002_s1 {
    include!("../kernels/seg0002_s1.rs");
}

pub mod seg0002_s2 {
    include!("../kernels/seg0002_s2.rs");
}

pub mod seg0003_s1 {
    include!("../kernels/seg0003_s1.rs");
}

pub mod seg0004_s1 {
    include!("../kernels/seg0004_s1.rs");
}

pub mod seg0025_s1 {
    include!("../kernels/seg0025_s1.rs");
}

pub mod seg0028_s1 {
    include!("../kernels/seg0028_s1.rs");
}

pub mod seg0042_s1 {
    include!("../kernels/seg0042_s1.rs");
}

pub mod seg0028 {
    include!("../kernels/seg0028.rs");
}

pub mod seg0004 {
    include!("../kernels/seg0004.rs");
}

pub mod seg0042 {
    include!("../kernels/seg0042.rs");
}
