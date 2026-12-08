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

#![no_std]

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
        _ => panic!("unknown op {op}"),
    };
    out[3] = d;
    out
}
