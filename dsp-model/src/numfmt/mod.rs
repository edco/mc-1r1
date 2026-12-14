#![no_std]

use core::fmt;

// =============================================================================
// 1. Wire / Register Format: 32-bit Base-16 Sign-Magnitude DSP Float
// =============================================================================
//
// Bit layout:
//   [31]    : sign     (0 = positive, 1 = negative; sign-magnitude)
//   [30:29] : exp      (0..=3; scale factor 16^exp = 2^(4*exp))
//   [28:0]  : mantissa (29-bit unsigned integer, NO implicit leading 1)
//
// Value:
//   (-1)^sign * mantissa * 2^(-32 + 4 * exp)
//
// Range per exponent:
//   exp = 0: LSB = 2^-32, max = (2^29 - 1) * 2^-32 ≈   0.125  (-18 dBFS)
//   exp = 1: LSB = 2^-28, max = (2^29 - 1) * 2^-28 ≈   2.0    (1.0 = 0x1000_0000)
//   exp = 2: LSB = 2^-24, max = (2^29 - 1) * 2^-24 ≈  32.0    (1.0 = 0x0100_0000)
//   exp = 3: LSB = 2^-20, max = (2^29 - 1) * 2^-20 ≈ 512.0    (1.0 = 0x0010_0000)

pub const SIGN_BIT: u32 = 1 << 31;
pub const EXP_SHIFT: u32 = 29;
pub const EXP_MASK: u32 = 0x3;
pub const MANT_BITS: u32 = 29;
pub const MANT_MASK: u32 = (1 << MANT_BITS) - 1; // 0x1FFF_FFFF
pub const MAX_EXP: u8 = 3;

/// Exact Q63.64 representation of 1.0 (1 << 64).
pub const ONE_Q64: i128 = 1i128 << 64;

/// Shift converting an exp=0 mantissa LSB (2^-32) to Q64 (2^-64).
const BASE_Q64_SHIFT: u32 = 32;

/// Exact IEEE-754 LSB weights for each exponent (powers of 2 are exact in f64).
const EXP_LSB_F64: [f64; 4] = [
    1.0 / ((1u64 << 32) as f64), // 2^-32
    1.0 / ((1u64 << 28) as f64), // 2^-28
    1.0 / ((1u64 << 24) as f64), // 2^-24
    1.0 / ((1u64 << 20) as f64), // 2^-20
];

/// Raw 32-bit DSP register/memory word. Preserves non-canonical encodings
/// (e.g. exp=2, mant=0x0080_0000 for 0.5) and -0.0 verbatim.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(transparent)]
pub struct DspWord(pub u32);

impl DspWord {
    pub const ZERO: Self = Self(0x0000_0000);
    pub const NEG_ZERO: Self = Self(SIGN_BIT);
    /// Canonical 1.0 at exp = 1, mantissa = 2^28.
    pub const ONE: Self = Self((1 << EXP_SHIFT) | 0x1000_0000);
    /// Maximum positive representable value (~512.0 - 2^-20).
    pub const MAX: Self = Self((3 << EXP_SHIFT) | MANT_MASK);
    /// Maximum negative representable value (~-512.0 + 2^-20).
    pub const MIN: Self = Self(SIGN_BIT | (3 << EXP_SHIFT) | MANT_MASK);

    #[inline]
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    #[inline]
    pub const fn to_raw(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn from_parts(sign: bool, exp: u8, mantissa: u32) -> Self {
        debug_assert!(exp <= MAX_EXP);
        debug_assert!(mantissa <= MANT_MASK);
        let s = if sign { SIGN_BIT } else { 0 };
        let e = ((exp as u32) & EXP_MASK) << EXP_SHIFT;
        let m = mantissa & MANT_MASK;
        Self(s | e | m)
    }

    #[inline]
    pub const fn sign(self) -> bool {
        (self.0 & SIGN_BIT) != 0
    }

    #[inline]
    pub const fn exp(self) -> u8 {
        ((self.0 >> EXP_SHIFT) & EXP_MASK) as u8
    }

    #[inline]
    pub const fn mantissa(self) -> u32 {
        self.0 & MANT_MASK
    }

    #[inline]
    pub const fn is_zero(self) -> bool {
        self.mantissa() == 0
    }

    #[inline]
    pub const fn negate(self) -> Self {
        Self(self.0 ^ SIGN_BIT)
    }

    /// True if the encoding uses the smallest exponent that can hold its value
    /// (and zero uses exp=0). Non-canonical encodings can occur in ROM tables
    /// or after instructions that skip down-normalization.
    #[inline]
    pub const fn is_canonical(self) -> bool {
        let e = self.exp();
        let m = self.mantissa();
        if m == 0 {
            e == 0
        } else if e == 0 {
            true
        } else {
            // Top 4 bits of mantissa must be non-zero; otherwise exp-1 would fit.
            (m >> (MANT_BITS - 4)) != 0
        }
    }

    /// Exact conversion to signed Q63.64 fixed-point (units of 2^-64).
    /// Lossless for all 2^32 bit patterns.
    #[inline]
    pub const fn to_q64(self) -> i128 {
        let shift = BASE_Q64_SHIFT + 4 * (self.exp() as u32);
        let mag = (self.mantissa() as u128) << shift;
        if self.sign() {
            -(mag as i128)
        } else {
            mag as i128
        }
    }

    /// Exact conversion to f64 (29-bit mantissa fits inside f64's 53-bit significand).
    #[inline]
    pub fn to_f64(self) -> f64 {
        let mag = (self.mantissa() as f64) * EXP_LSB_F64[self.exp() as usize];
        if self.sign() { -mag } else { mag }
    }

    /// Convert an f64 into a canonical DspWord using RoundHalfToEven.
    /// Useful for constructing test vectors; never use inside silicon datapath ops.
    pub fn from_f64_nearest(x: f64) -> Self {
        let bits = x.to_bits();
        let sign = (bits >> 63) != 0;
        let raw_exp = ((bits >> 52) & 0x7FF) as i32;
        let raw_frac = bits & 0x000F_FFFF_FFFF_FFFF;

        if raw_exp == 0x7FF {
            // Inf -> saturate; NaN -> zero.
            return if raw_frac == 0 {
                Self::from_parts(sign, MAX_EXP, MANT_MASK)
            } else {
                Self::ZERO
            };
        }
        if raw_exp == 0 {
            // Zero or f64 subnormal (< 2^-1022, far below 2^-64).
            return if sign { Self::NEG_ZERO } else { Self::ZERO };
        }

        let sig = (1u128 << 52) | (raw_frac as u128);
        let unbiased = raw_exp - 1023;
        // Value in Q64 = sig * 2^(unbiased - 52 + 64) = sig * 2^(unbiased + 12).
        let shift = unbiased + 12;
        if shift >= 21 {
            // >= 512.0: saturates max DspWord.
            return Self::from_parts(sign, MAX_EXP, MANT_MASK);
        }

        let mag_q64: u128 = if shift >= 0 {
            sig << (shift as u32)
        } else {
            let r = (-shift) as u32;
            if r >= 128 {
                0
            } else {
                let shifted = sig >> r;
                // Fold dropped bits below 2^-64 into bit 0 as a sticky bit
                // so round-to-even at exp=0 (bit 32) remains exact.
                let sticky = u128::from((sig & ((1u128 << r) - 1)) != 0);
                shifted | sticky
            }
        };

        let val_q64 = if sign {
            -(mag_q64 as i128)
        } else {
            mag_q64 as i128
        };

        DspAlu::new(SiliconProfile::IDEAL_REFERENCE).normalize_and_pack(val_q64, sign, true)
    }
}

impl fmt::Debug for DspWord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "DspWord(0x{:08X} | {}e{} m=0x{:08X} = {:.12})",
            self.0,
            if self.sign() { '-' } else { '+' },
            self.exp(),
            self.mantissa(),
            self.to_f64()
        )
    }
}

// =============================================================================
// 2. Silicon Characterization Parameters
// =============================================================================
// Every enum and field here represents an unverified micro-architectural choice.
// Sweep or probe these against hardware traces until a SINGLE SiliconProfile
// reproduces every instruction bit-for-bit without per-opcode workarounds.

/// VERIFY ON SILICON: How many MSBs of each 29-bit mantissa actually enter
/// the hardware multiplier array.
///
/// Audio DSP multipliers are often asymmetric (e.g. 29x24 or 29x16) to save
/// area on coefficient ports. Bits below the port width are dropped before
/// multiplying.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct MultiplierPorts {
    /// VERIFY ON SILICON: Active mantissa bits on the signal/data port (1..=29).
    pub data_bits: u8,
    /// VERIFY ON SILICON: Active mantissa bits on the coefficient/param port (1..=29).
    pub coeff_bits: u8,
    /// VERIFY ON SILICON: If a port is narrower than 29 bits, are dropped LSBs
    /// simply truncated, or rounded before entering the multiplier?
    pub round_narrowed_port: bool,
}

/// VERIFY ON SILICON: How hardware forms the `(1 - Y)` operand in
/// `mac_p1p2wp2c3[r]` (`dest = r5*C + r6*(1 - Y)`).
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum OneMinusYMode {
    /// Full-precision subtraction `1.0 - Y` on the wide internal grid before
    /// feeding multiplier 2. Preserves 2^-32 bits when `Y` has `exp = 0`.
    ExactBeforeMul,

    /// Computes `1.0 - Y` and re-packs it into a 32-bit `DspWord` before
    /// multiplying by `r6`. When `Y` is tiny (`exp = 0`), `1.0 - Y` sits at
    /// `exp = 1` (LSB = 2^-28), dropping the bottom 4 bits of `Y`.
    RepackToDspWord {
        /// VERIFY ON SILICON: Does the `1 - Y` pre-stage round or truncate when
        /// aligning an `exp = 0` `Y` to `exp = 1`?
        round: bool,
    },

    /// Hardware shortcut: computes `0x1000_0000 - M_eff` directly in unsigned
    /// 29-bit logic, assuming `1.0` is always `0x1000_0000` at `exp = 1`.
    MantissaComplementAtExp1 {
        /// VERIFY ON SILICON: Does the subtractor shift `M_y` by `4*(e_y - 1)`
        /// when `e_y != 1`, or ignore `e_y` completely (raw `0x1000_0000 - M_y`)?
        honor_exponent: bool,
        /// VERIFY ON SILICON: Does the subtractor honor `Y`'s sign bit (so
        /// negative `Y` yields `1 + |Y|`), or treat `Y` as unsigned magnitude?
        honor_sign: bool,
        /// VERIFY ON SILICON: If `Y > 1.0`, does `1 - Y` clamp to 0 or go negative?
        clamp_below_zero: bool,
    },
}

/// VERIFY ON SILICON: How the two products `P1 = r5*C` and `P2 = r6*(1-Y)`
/// are aligned and summed inside the MAC unit.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum AccumulatorModel {
    /// Both products are aligned onto a single fixed-point accumulator grid
    /// spanning `[-2^int_bits, 2^int_bits)` with resolution `2^-frac_bits`.
    ///
    /// VERIFY ON SILICON:
    /// - `frac_bits`: Lowest fractional bit kept in the accumulator (32..=64).
    ///   Classic audio DSPs commonly use 36, 40, 44, 48, or 56 fractional bits.
    /// - `int_bits`: Headroom bits above 2^0 before accumulator saturation
    ///   (max DspWord is 512 = 2^9; max product is 2^18).
    /// - `quantize_per_product`: True if each product is truncated/rounded to
    ///   `frac_bits` BEFORE addition; false if summed at full 64-bit precision
    ///   and truncated after the adder.
    FixedGrid {
        frac_bits: u8,
        int_bits: u8,
        quantize_per_product: bool,
        product_quant_mode: RoundingMode,
        saturate_accumulator: bool,
    },

    /// Floating-point style alignment: the adder has `adder_bits` width
    /// anchored at the nominal exponent `max(e_p1, e_p2)` (where `e_p = e_a + e_b`).
    /// The smaller product is shifted right in 4-bit nibbles before summing.
    ///
    /// VERIFY ON SILICON:
    /// - `adder_bits`: Width of the internal mantissa adder (e.g. 32, 36, 40, 44, 48).
    /// - `sticky_bit`: Whether bits shifted off the right edge of the smaller
    ///   product are OR'd into a sticky guard bit for convergent rounding.
    RelativeBase16Align {
        adder_bits: u8,
        sticky_bit: bool,
    },
}

/// VERIFY ON SILICON: Rounding law applied when reducing precision.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum RoundingMode {
    /// Drop all fractional bits below target LSB (magnitude rounds toward 0).
    /// Natural for sign-magnitude truncation.
    TruncateTowardZero,

    /// Arithmetic right shift on a two's complement accumulator (rounds toward -inf).
    /// Note: differs from `TruncateTowardZero` for negative numbers with non-zero tail!
    FloorTowardNegInf,

    /// Add 0.5 LSB to unsigned magnitude (ties round away from zero).
    /// Most natural hardware implementation in a sign-magnitude datapath.
    RoundHalfAwayFromZero,

    /// Add +0.5 LSB in two's complement, then floor (ties round toward +inf).
    /// Common when rounding occurs in a two's-complement accumulator before
    /// sign-magnitude conversion.
    RoundHalfTowardPlusInf,

    /// IEEE-style convergent rounding (ties round to even LSB). Zero DC bias.
    RoundHalfToEven,

    /// Ties round to odd LSB (rare, sometimes used as cheap sticky substitute).
    RoundHalfToOdd,
}

/// VERIFY ON SILICON: Behavior when rounding `mantissa = 0x1FFF_FFFF` upward
/// overflows 29 bits (`0x2000_0000`) at `exp < 3`.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum RoundOverflowPolicy {
    /// Increment exponent (`exp + 1`) and shift mantissa right by 4 (`0x0200_0000`).
    /// Mathematically continuous across exponent boundaries (0.125, 2.0, 32.0).
    PromoteExponent,

    /// Clamp mantissa to `0x1FFF_FFFF` at the provisionally chosen exponent.
    /// Happens in hardware when exponent selection happens in parallel with
    /// rounding and lacks a post-round carry path back to the exponent mux.
    ClampAtProvisionalExponent,

    /// WRAP, not saturate, at the 512.0 range limit (exp=3 ceiling): the
    /// accumulator MAGNITUDE is taken modulo 512.0 at store time, the sign
    /// bit is kept, and an exact multiple of 512 stores canonical `+0`.
    /// Journal-pinned (k1 dest rows, never re-fit per family):
    ///   `sat_pos`  300.0*2.0 = 600   ->  88.0   (600 mod 512, sign +)
    ///   `sat_neg` -300.0*2.0 = -600  -> -88.0   (sign kept, magnitude wraps)
    ///   `sat_edge` 256.0*2.0 = 512   ->   0.0   (512 mod 512 = 0, +0)
    ///   `max_mant` 511.9990234375    -> unchanged (below the limit)
    /// The overflow flags/latches follow the POST-wrap value (k1 branch
    /// projection evidence).
    WrapMagnitudeMod512,
}

/// VERIFY ON SILICON: Sign and exponent of exact/underflowed zero results.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ZeroPolicy {
    /// Any zero result is canonical `+0.0` (`0x0000_0000`).
    CanonicalPositiveZero,

    /// Preserves negative zero (`0x8000_0000`) when an input/underflowed
    /// accumulator was negative, with `exp = 0`.
    PreserveSignExpZero,
}

/// VERIFY ON SILICON: What the `r` suffix on `mac_p1p2wp2c3r` actually controls.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum RoundFlagScope {
    /// `r` enables rounding only on final writeback normalization.
    WritebackOnly,
    /// `r` enables rounding both when quantizing products/intermediates and on writeback.
    ProductsAndWriteback,
}

/// Complete, falsifiable hardware model configuration.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct SiliconProfile {
    pub mul_ports: MultiplierPorts,
    pub one_minus_y: OneMinusYMode,
    pub accumulator: AccumulatorModel,
    /// VERIFY ON SILICON: Rounding mode when the opcode omits the `r` suffix.
    pub unrounded_mode: RoundingMode,
    /// VERIFY ON SILICON: Rounding mode when the opcode includes the `r` suffix.
    pub rounded_mode: RoundingMode,
    pub round_flag_scope: RoundFlagScope,
    pub round_overflow: RoundOverflowPolicy,
    pub zero_policy: ZeroPolicy,
    /// VERIFY ON SILICON: Does writeback always pick the smallest valid exponent
    /// (`canonical`), or does it keep a floor exponent (not modeled here unless needed)?
    pub canonicalize_writeback: bool,
    /// VERIFY ON SILICON: In the dual-product MAC, when one product is exactly
    /// zero, the nonzero product BYPASSES the alignment adder and reaches
    /// writeback through the single-product quantize path, so its LSB is never
    /// shaved by nominal-exponent alignment.
    /// Journal-pinned (k1 dest rows, pure-product probes):
    ///   `lsb_plus`  1.0*(1+2^-28) -> 0x3000_0001  (product LSB survives,
    ///                                             truncation, no RNE bump)
    ///   `lsb_minus` 1.0*(1-2^-28) -> 0x2FFF_FFFF
    /// while `acc_far` (1+2^-28)*1.0 + 1.0*2^-29 -> 0x3000_0000: with an
    /// addend present the 2^-28 product LSB IS lost to the adder path.
    pub adder_bypass_single_product: bool,
}

impl SiliconProfile {
    /// Mathematical ideal: full 29x29 multipliers, exact Q64 accumulator,
    /// convergent rounding, continuous exponent promotion.
    /// Good baseline to diff hardware traces against.
    pub const IDEAL_REFERENCE: Self = Self {
        mul_ports: MultiplierPorts {
            data_bits: 29,
            coeff_bits: 29,
            round_narrowed_port: false,
        },
        one_minus_y: OneMinusYMode::ExactBeforeMul,
        accumulator: AccumulatorModel::FixedGrid {
            frac_bits: 64,
            int_bits: 24,
            quantize_per_product: false,
            product_quant_mode: RoundingMode::TruncateTowardZero,
            saturate_accumulator: false,
        },
        unrounded_mode: RoundingMode::TruncateTowardZero,
        rounded_mode: RoundingMode::RoundHalfToEven,
        round_flag_scope: RoundFlagScope::WritebackOnly,
        round_overflow: RoundOverflowPolicy::PromoteExponent,
        zero_policy: ZeroPolicy::CanonicalPositiveZero,
        canonicalize_writeback: true,
        adder_bypass_single_product: false,
    };

    /// Plausible classic audio DSP silicon hypothesis:
    /// 29x24 asymmetric multiplier, 44-bit fixed-point accumulator (2^-44 floor),
    /// sign-magnitude half-away-from-zero rounding on `r`, repacked `1 - Y`.
    pub const CLASSIC_AUDIO_DSP_HYPOTHESIS: Self = Self {
        mul_ports: MultiplierPorts {
            data_bits: 29,
            coeff_bits: 24,
            round_narrowed_port: false,
        },
        one_minus_y: OneMinusYMode::RepackToDspWord { round: false },
        accumulator: AccumulatorModel::FixedGrid {
            frac_bits: 44,
            int_bits: 12,
            quantize_per_product: true,
            product_quant_mode: RoundingMode::TruncateTowardZero,
            saturate_accumulator: true,
        },
        unrounded_mode: RoundingMode::TruncateTowardZero,
        rounded_mode: RoundingMode::RoundHalfAwayFromZero,
        round_flag_scope: RoundFlagScope::WritebackOnly,
        round_overflow: RoundOverflowPolicy::PromoteExponent,
        zero_policy: ZeroPolicy::CanonicalPositiveZero,
        canonicalize_writeback: true,
        adder_bypass_single_product: false,
    };

    /// Silicon-verified MC-101 DSP datapath profile (P8-LT2, 2026-12-14):
    /// uniquely identified across all 1,173,744 standard / 6,660,720 exhaustive
    /// profiles against `traces/joint_iter12.csv` (8/9 axes locked; the 9th axis
    /// `adder_bypass_single_product` is mathematically invariant on
    /// `FixedGrid { frac_bits: 44, quantize_per_product: true, TruncateTowardZero }`).
    pub const MC101_SILICON: Self = Self {
        mul_ports: MultiplierPorts {
            data_bits: 29,
            coeff_bits: 29,
            round_narrowed_port: false,
        },
        one_minus_y: OneMinusYMode::ExactBeforeMul,
        accumulator: AccumulatorModel::FixedGrid {
            frac_bits: 44,
            int_bits: 24,
            quantize_per_product: true,
            product_quant_mode: RoundingMode::TruncateTowardZero,
            saturate_accumulator: false,
        },
        unrounded_mode: RoundingMode::TruncateTowardZero,
        rounded_mode: RoundingMode::TruncateTowardZero,
        round_flag_scope: RoundFlagScope::WritebackOnly,
        round_overflow: RoundOverflowPolicy::WrapMagnitudeMod512,
        zero_policy: ZeroPolicy::CanonicalPositiveZero,
        canonicalize_writeback: true,
        adder_bypass_single_product: false,
    };
}

// =============================================================================
// 3. Bit-Accurate ALU Implementation
// =============================================================================

/// Intermediate product carrying both its exact Q64 value and nominal base-16
/// exponent (`e_a + e_b`) for relative-alignment models.
#[derive(Copy, Clone, Debug)]
struct Product {
    val_q64: i128,
    /// Nominal exponent sum `e_a + e_b` (0..=6).
    nominal_exp: u8,
    /// Sign computed via `sign_a ^ sign_b` even if magnitude is zero.
    sign_hint: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct DspAlu {
    pub profile: SiliconProfile,
}

impl DspAlu {
    pub const fn new(profile: SiliconProfile) -> Self {
        Self { profile }
    }

    // -------------------------------------------------------------------------
    // Public Instruction Models
    // -------------------------------------------------------------------------

    /// Models `mac_p1p2wp2c3` (`round = false`) and `mac_p1p2wp2c3r` (`round = true`):
    ///   `dest = r5 * c + r6 * (1 - y)`
    pub fn mac_p1p2wp2c3(
        &self,
        r5: DspWord,
        c: DspWord,
        r6: DspWord,
        y: DspWord,
        round: bool,
    ) -> DspWord {
        let p1 = self.mul_ports_to_product(r5, c);
        let p2 = self.mul_with_one_minus_y(r6, y);
        self.sum_products_and_pack(p1, p2, round)
    }

    /// General dual-MAC: `dest = a * b + c * d`
    pub fn mac_dual(
        &self,
        a: DspWord,
        b: DspWord,
        c: DspWord,
        d: DspWord,
        round: bool,
    ) -> DspWord {
        let p1 = self.mul_ports_to_product(a, b);
        let p2 = self.mul_ports_to_product(c, d);
        if self.profile.adder_bypass_single_product
            && (p1.val_q64 == 0 || p2.val_q64 == 0)
        {
            // Journal-pinned k1 `lsb_plus`/`lsb_minus`: a pure product is
            // not shaved by the alignment adder.
            let p = if p1.val_q64 == 0 { p2 } else { p1 };
            let q = self.quantize_single_product(p, round);
            return self.normalize_and_pack(q, p.sign_hint, round);
        }
        self.sum_products_and_pack(p1, p2, round)
    }

    /// Single multiply: `dest = data * coeff`
    pub fn mul(&self, data: DspWord, coeff: DspWord, round: bool) -> DspWord {
        let p = self.mul_ports_to_product(data, coeff);
        let q = self.quantize_single_product(p, round);
        self.normalize_and_pack(q, p.sign_hint, round)
    }

    /// Addition: `dest = a + b`
    pub fn add(&self, a: DspWord, b: DspWord, round: bool) -> DspWord {
        let p1 = Product {
            val_q64: a.to_q64(),
            nominal_exp: a.exp(),
            sign_hint: a.sign(),
        };
        let p2 = Product {
            val_q64: b.to_q64(),
            nominal_exp: b.exp(),
            sign_hint: b.sign(),
        };
        self.sum_products_and_pack(p1, p2, round)
    }

    /// Subtraction: `dest = a - b`
    pub fn sub(&self, a: DspWord, b: DspWord, round: bool) -> DspWord {
        self.add(a, b.negate(), round)
    }

    // -------------------------------------------------------------------------
    // Internal Datapath Micro-Ops
    // -------------------------------------------------------------------------

    /// Truncate (or round) a 29-bit mantissa to `active_bits` MSBs, keeping it
    /// left-aligned in bits [28:0] (dropped bits become 0).
    fn condition_port(&self, w: DspWord, active_bits: u8) -> DspWord {
        if active_bits >= MANT_BITS as u8 {
            return w;
        }
        let drop = (MANT_BITS as u32) - (active_bits as u32);
        let m = w.mantissa();
        let kept = if self.profile.mul_ports.round_narrowed_port {
            let half = 1u32 << (drop - 1);
            let rounded = (m >> drop) + u32::from((m & ((1u32 << drop) - 1)) >= half);
            let shifted = rounded << drop;
            if shifted > MANT_MASK {
                if w.exp() < MAX_EXP {
                    return DspWord::from_parts(w.sign(), w.exp() + 1, 0x0200_0000);
                } else {
                    MANT_MASK & !((1u32 << drop) - 1)
                }
            } else {
                shifted
            }
        } else {
            m & !((1u32 << drop) - 1)
        };
        DspWord::from_parts(w.sign(), w.exp(), kept)
    }

    /// Exact product of two `DspWord`s after applying multiplier port widths.
    fn mul_ports_to_product(&self, data: DspWord, coeff: DspWord) -> Product {
        let a = self.condition_port(data, self.profile.mul_ports.data_bits);
        let b = self.condition_port(coeff, self.profile.mul_ports.coeff_bits);

        let sign = a.sign() ^ b.sign();
        let nom_exp = a.exp() + b.exp(); // 0..=6
        let prod_u128 = ((a.mantissa() as u128) * (b.mantissa() as u128)) << (4 * nom_exp as u32);
        let val_q64 = if sign {
            -(prod_u128 as i128)
        } else {
            prod_u128 as i128
        };

        Product {
            val_q64,
            nominal_exp: nom_exp,
            sign_hint: sign,
        }
    }

    /// Compute `r6 * (1 - y)` according to `SiliconProfile::one_minus_y`.
    fn mul_with_one_minus_y(&self, r6: DspWord, y: DspWord) -> Product {
        match self.profile.one_minus_y {
            OneMinusYMode::ExactBeforeMul => {
                // Apply data port conditioning to r6.
                let a = self.condition_port(r6, self.profile.mul_ports.data_bits);
                // VERIFY ON SILICON: Does coeff_bits truncate `Y` before `1 - Y`,
                // or truncate `(1 - Y)` after subtraction? Here we condition `Y` first.
                let y_cond = self.condition_port(y, self.profile.mul_ports.coeff_bits);

                // `1.0 - Y` is always an exact multiple of 2^-32 (shift 32 in Q64).
                let omy_q64 = ONE_Q64 - y_cond.to_q64();
                let omy_q32 = omy_q64 >> BASE_Q64_SHIFT; // exact

                let a_signed_m = if a.sign() {
                    -(a.mantissa() as i128)
                } else {
                    a.mantissa() as i128
                };

                // Product in Q64 = (a_m * 2^(-32 + 4*e_a)) * (omy_q32 * 2^-32) * 2^64
                //                = (a_m * omy_q32) << (4 * e_a)
                let val_q64 = (a_signed_m * omy_q32) << (4 * a.exp() as u32);
                let omy_sign = omy_q64 < 0;
                // Nominal exponent of `1 - Y` is at least 1 if near 1.0, or y.exp() if larger.
                let omy_nom_exp = y_cond.exp().max(1);

                Product {
                    val_q64,
                    nominal_exp: a.exp() + omy_nom_exp,
                    sign_hint: a.sign() ^ omy_sign,
                }
            }

            OneMinusYMode::RepackToDspWord { round } => {
                let omy_q64 = ONE_Q64 - y.to_q64();
                let omy_word = self.normalize_and_pack(omy_q64, omy_q64 < 0, round);
                self.mul_ports_to_product(r6, omy_word)
            }

            OneMinusYMode::MantissaComplementAtExp1 {
                honor_exponent,
                honor_sign,
                clamp_below_zero,
            } => {
                // `1.0` at exp=1 is 0x1000_0000 (2^28).
                const ONE_AT_EXP1: i64 = 0x1000_0000;
                let m_y = y.mantissa() as i64;
                let aligned_mag: i64 = if honor_exponent {
                    match y.exp() {
                        0 => m_y >> 4, // Drops bottom 4 bits!
                        1 => m_y,
                        2 => m_y << 4,
                        3 => m_y << 8,
                        _ => unreachable!(),
                    }
                } else {
                    m_y
                };

                let signed_y = if honor_sign && y.sign() {
                    -aligned_mag
                } else {
                    aligned_mag
                };

                let diff = ONE_AT_EXP1 - signed_y;
                let diff = if clamp_below_zero && diff < 0 { 0 } else { diff };

                // Repack diff (in units of 2^-28) into a DspWord (or directly to Q64).
                let diff_q64 = (diff as i128) << (BASE_Q64_SHIFT + 4);
                let omy_word = self.normalize_and_pack(diff_q64, diff < 0, false);
                self.mul_ports_to_product(r6, omy_word)
            }
        }
    }

    fn quantize_single_product(&self, p: Product, round: bool) -> i128 {
        match self.profile.accumulator {
            AccumulatorModel::FixedGrid {
                frac_bits,
                int_bits,
                quantize_per_product,
                product_quant_mode,
                saturate_accumulator,
            } => {
                let mode = if round
                    && self.profile.round_flag_scope == RoundFlagScope::ProductsAndWriteback
                {
                    self.profile.rounded_mode
                } else {
                    product_quant_mode
                };
                let v = if quantize_per_product {
                    quantize_q64_to_frac_bits(p.val_q64, frac_bits, mode)
                } else {
                    p.val_q64
                };
                if saturate_accumulator {
                    clamp_q64_int_bits(v, int_bits)
                } else {
                    v
                }
            }
            AccumulatorModel::RelativeBase16Align { .. } => p.val_q64,
        }
    }

    /// Align and add two products according to `SiliconProfile::accumulator`,
    /// then normalize and pack to `DspWord`.
    fn sum_products_and_pack(&self, p1: Product, p2: Product, round: bool) -> DspWord {
        let sum_q64 = match self.profile.accumulator {
            AccumulatorModel::FixedGrid {
                frac_bits,
                int_bits,
                quantize_per_product,
                product_quant_mode,
                saturate_accumulator,
            } => {
                let p_mode = if round
                    && self.profile.round_flag_scope == RoundFlagScope::ProductsAndWriteback
                {
                    self.profile.rounded_mode
                } else {
                    product_quant_mode
                };

                let (v1, v2) = if quantize_per_product {
                    (
                        quantize_q64_to_frac_bits(p1.val_q64, frac_bits, p_mode),
                        quantize_q64_to_frac_bits(p2.val_q64, frac_bits, p_mode),
                    )
                } else {
                    (p1.val_q64, p2.val_q64)
                };

                let raw_sum = v1 + v2;
                let q_sum = if quantize_per_product {
                    raw_sum
                } else {
                    quantize_q64_to_frac_bits(raw_sum, frac_bits, p_mode)
                };

                if saturate_accumulator {
                    clamp_q64_int_bits(q_sum, int_bits)
                } else {
                    q_sum
                }
            }

            AccumulatorModel::RelativeBase16Align {
                adder_bits,
                sticky_bit,
            } => {
                // Anchor adder MSB at the top of the larger nominal product:
                // max raw product is < 2^58, shifted by 4 * e_max => bit (58 + 4 * e_max).
                let e_max = p1.nominal_exp.max(p2.nominal_exp) as u32;
                let top_bit = 58 + 4 * e_max;
                let lsb_bit = top_bit.saturating_sub(adder_bits as u32);

                let v1 = align_to_bit(p1.val_q64, lsb_bit, sticky_bit);
                let v2 = align_to_bit(p2.val_q64, lsb_bit, sticky_bit);
                v1 + v2
            }
        };

        // VERIFY ON SILICON: Sign hint when two non-zero products cancel to exact 0.
        let sign_hint = if sum_q64 < 0 {
            true
        } else if sum_q64 > 0 {
            false
        } else {
            p1.sign_hint && p2.sign_hint
        };

        self.normalize_and_pack(sum_q64, sign_hint, round)
    }

    /// Normalize a Q63.64 value and pack into a 32-bit `DspWord`.
    pub fn normalize_and_pack(&self, acc_q64: i128, sign_hint: bool, round: bool) -> DspWord {
        if acc_q64 == 0 {
            let sign = match self.profile.zero_policy {
                ZeroPolicy::CanonicalPositiveZero => false,
                ZeroPolicy::PreserveSignExpZero => sign_hint,
            };
            return DspWord::from_parts(sign, 0, 0);
        }

        let is_neg = acc_q64 < 0;
        let mag = acc_q64.unsigned_abs();

        // Hard overflow above exp=3 max (2^(32 + 12 + 29) = 2^73 = 512.0).
        const EXP3_LIMIT: u128 = 1u128 << (BASE_Q64_SHIFT + 4 * (MAX_EXP as u32) + MANT_BITS);
        let mag = if self.profile.round_overflow == RoundOverflowPolicy::WrapMagnitudeMod512
            && mag >= EXP3_LIMIT
        {
            // Journal-pinned k1 family: the magnitude wraps modulo 512.0 at
            // store time (600 -> 88, -600 -> -88, 512 -> +0); sign kept.
            mag % EXP3_LIMIT
        } else {
            mag
        };
        if mag == 0 {
            let sign = match self.profile.zero_policy {
                ZeroPolicy::CanonicalPositiveZero => false,
                ZeroPolicy::PreserveSignExpZero => is_neg,
            };
            return DspWord::from_parts(sign, 0, 0);
        }
        if mag >= EXP3_LIMIT {
            return DspWord::from_parts(is_neg, MAX_EXP, MANT_MASK);
        }

        // Step 1: Select provisional smallest exponent that holds `mag` without overflow.
        let mut exp: u8 = 0;
        while exp < MAX_EXP {
            let limit = 1u128 << (BASE_Q64_SHIFT + 4 * (exp as u32) + MANT_BITS);
            if mag < limit {
                break;
            }
            exp += 1;
        }

        // Step 2: Extract integer mantissa + fractional tail at `exp`'s LSB.
        let shift = BASE_Q64_SHIFT + 4 * (exp as u32);
        let int_part = mag >> shift;
        let frac = mag & ((1u128 << shift) - 1);
        let half = 1u128 << (shift - 1);

        let mode = if round {
            self.profile.rounded_mode
        } else {
            self.profile.unrounded_mode
        };

        let inc = should_round_up(mode, is_neg, int_part, frac, half);
        let mut mant = int_part + u128::from(inc);

        // Step 3: Handle rounding carry past 29 bits (0x1FFF_FFFF + 1 = 0x2000_0000).
        if mant > (MANT_MASK as u128) {
            if exp < MAX_EXP {
                match self.profile.round_overflow {
                    RoundOverflowPolicy::PromoteExponent
                    | RoundOverflowPolicy::WrapMagnitudeMod512 => {
                        exp += 1;
                        // 0x2000_0000 >> 4 == 0x0200_0000 (exact).
                        mant >>= 4;
                    }
                    RoundOverflowPolicy::ClampAtProvisionalExponent => {
                        mant = MANT_MASK as u128;
                    }
                }
            } else if self.profile.round_overflow
                == RoundOverflowPolicy::WrapMagnitudeMod512
            {
                // Rounding pushed the value to exactly 512.0: the wrap arm
                // takes 512 mod 512 = 0 (canonical zero, k1 sat_edge law).
                return DspWord::from_parts(false, 0, 0);
            } else {
                // Overflowed exp=3: saturate to max magnitude.
                mant = MANT_MASK as u128;
            }
        }

        // Step 4: Underflow to zero.
        if mant == 0 {
            let sign = match self.profile.zero_policy {
                ZeroPolicy::CanonicalPositiveZero => false,
                ZeroPolicy::PreserveSignExpZero => is_neg,
            };
            return DspWord::from_parts(sign, 0, 0);
        }

        DspWord::from_parts(is_neg, exp, mant as u32)
    }
}

// =============================================================================
// 4. Low-Level Bit-Quantization Helpers
// =============================================================================

#[inline]
fn should_round_up(mode: RoundingMode, is_neg: bool, int_part: u128, frac: u128, half: u128) -> bool {
    match mode {
        RoundingMode::TruncateTowardZero => false,
        RoundingMode::FloorTowardNegInf => is_neg && frac != 0,
        RoundingMode::RoundHalfAwayFromZero => frac >= half,
        RoundingMode::RoundHalfTowardPlusInf => {
            if is_neg {
                frac > half
            } else {
                frac >= half
            }
        }
        RoundingMode::RoundHalfToEven => frac > half || (frac == half && (int_part & 1) == 1),
        RoundingMode::RoundHalfToOdd => frac > half || (frac == half && (int_part & 1) == 0),
    }
}

/// Quantize a Q63.64 value to `frac_bits` fractional bits (32..=64), returning
/// a Q63.64 value whose bottom `(64 - frac_bits)` bits are zero.
fn quantize_q64_to_frac_bits(val_q64: i128, frac_bits: u8, mode: RoundingMode) -> i128 {
    if frac_bits >= 64 || val_q64 == 0 {
        return val_q64;
    }
    let shift = (64 - frac_bits) as u32;
    let is_neg = val_q64 < 0;
    let mag = val_q64.unsigned_abs();
    let int_part = mag >> shift;
    let frac = mag & ((1u128 << shift) - 1);
    let half = 1u128 << (shift - 1);

    let rounded = (int_part + u128::from(should_round_up(mode, is_neg, int_part, frac, half))) << shift;
    if is_neg {
        -(rounded as i128)
    } else {
        rounded as i128
    }
}

/// Clamp a Q63.64 value to `[-2^int_bits, 2^int_bits - 2^-64]`.
fn clamp_q64_int_bits(val_q64: i128, int_bits: u8) -> i128 {
    if int_bits >= 62 {
        return val_q64;
    }
    let limit = 1i128 << (64 + int_bits as u32);
    if val_q64 >= limit {
        limit - 1
    } else if val_q64 <= -limit {
        -limit
    } else {
        val_q64
    }
}

/// Drop bits below `lsb_bit` in Q64, optionally collapsing dropped non-zero bits
/// into a sticky bit at `lsb_bit - 1` (if `lsb_bit > 0`).
fn align_to_bit(val_q64: i128, lsb_bit: u32, sticky_bit: bool) -> i128 {
    if lsb_bit == 0 || val_q64 == 0 {
        return val_q64;
    }
    let is_neg = val_q64 < 0;
    let mag = val_q64.unsigned_abs();
    let mask = (1u128 << lsb_bit) - 1;
    let dropped = mag & mask;
    let mut kept = mag & !mask;
    if sticky_bit && dropped != 0 {
        // Place sticky bit immediately below `lsb_bit` so it affects tie-breaking
        // without changing the kept LSB value.
        kept |= 1u128 << (lsb_bit - 1);
    }
    if is_neg {
        -(kept as i128)
    } else {
        kept as i128
    }
}

// =============================================================================
// 5. Discriminating Silicon Probe Vectors (Run with `cargo test` / `rustc --test`)
// =============================================================================
// Each test constructs a targeted input vector where two plausible silicon
// implementations produce DIFFERENT 32-bit outputs. Run the exact hex words
// below on the real DSP to collapse each unknown in `SiliconProfile`.

#[cfg(test)]
mod silicon_probes {
    use super::*;

    /// Probe 1: Multiplier coefficient port width.
    /// Multiply `r5 = 1.0` (0x3000_0000) by `c` with a single walking-1 LSB.
    /// Lowest bit of `c` that yields a non-zero output reveals `coeff_bits`.
    #[test]
    fn probe_coeff_port_width() {
        let r5 = DspWord::ONE; // e=1, m=0x1000_0000
        // c = e=1, m=0x0000_0010 (bit 4 set -> dropped if coeff_bits <= 24)
        let c = DspWord::from_parts(false, 1, 0x0000_0010);

        let full_29 = DspAlu::new(SiliconProfile::IDEAL_REFERENCE).mul(r5, c, false);
        let narrow_24 = DspAlu::new(SiliconProfile::CLASSIC_AUDIO_DSP_HYPOTHESIS).mul(r5, c, false);

        assert_eq!(full_29, DspWord::from_parts(false, 0, 0x0000_0100)); // canonicalized to e=0!
        assert_eq!(narrow_24, DspWord::ZERO); // bit 4 dropped by 24-bit coeff port
    }

    /// Probe 2: How `1 - Y` handles a sub-threshold `Y` at `exp = 0`.
    /// `r5 = 0, r6 = 1.0, y = 2^-32` (0x0000_0001).
    /// - ExactBeforeMul with round=true  -> 1.0 (0x3000_0000)
    /// - ExactBeforeMul with round=false -> 1.0 - 2^-28 (0x2FFF_FFFF)
    /// - RepackToDspWord(round=false)    -> 1.0 - 2^-28 (0x2FFF_FFFF)
    /// - MantissaComplement(honor_exp=true)  -> 1.0 (0x3000_0000), because `1 >> 4 == 0`!
    /// - MantissaComplement(honor_exp=false) -> 1.0 - 2^-28 (0x2FFF_FFFF), ignores exp=0!
    #[test]
    fn probe_one_minus_y_at_exp0() {
        let r5 = DspWord::ZERO;
        let c = DspWord::ZERO;
        let r6 = DspWord::ONE;
        let y_tiny = DspWord::from_parts(false, 0, 1); // 2^-32

        let mut p_exact = SiliconProfile::IDEAL_REFERENCE;
        p_exact.one_minus_y = OneMinusYMode::ExactBeforeMul;
        let out_exact_trunc = DspAlu::new(p_exact).mac_p1p2wp2c3(r5, c, r6, y_tiny, false);
        let out_exact_round = DspAlu::new(p_exact).mac_p1p2wp2c3(r5, c, r6, y_tiny, true);

        let mut p_raw_shift = SiliconProfile::IDEAL_REFERENCE;
        p_raw_shift.one_minus_y = OneMinusYMode::MantissaComplementAtExp1 {
            honor_exponent: true,
            honor_sign: true,
            clamp_below_zero: false,
        };
        let out_shift = DspAlu::new(p_raw_shift).mac_p1p2wp2c3(r5, c, r6, y_tiny, false);

        assert_eq!(out_exact_trunc, DspWord::from_parts(false, 1, 0x0FFF_FFFF));
        assert_eq!(out_exact_round, DspWord::ONE);
        assert_eq!(out_shift, DspWord::ONE);
    }

    /// Probe 3: Rounding tie-breaker on exact half-LSB (positive and negative).
    /// Construct `r5 = 1.0 + 0.5*LSB_e1` via `r5 = 1.0, c = 1.0` + `r6 = 2^-29`.
    /// Actually simpler: `a = 1.0` (e=1, 0x1000_0000) + `b = 2^-29` (e=0, 0x0000_0008).
    /// Exact sum = 1.0 + 0.5 LSB at e=1 (even mantissa `0x1000_0000`).
    /// Repeat for negative `-1.0 - 2^-29` to distinguish HalfAwayFromZero vs HalfTowardPlusInf vs Floor.
    #[test]
    fn probe_rounding_tie_breaker() {
        let pos_one = DspWord::ONE; // even mantissa 0x1000_0000
        let half_lsb = DspWord::from_parts(false, 0, 8); // 8 * 2^-32 = 2^-29 = 0.5 LSB at e=1

        let run = |mode: RoundingMode, a: DspWord, b: DspWord| {
            let mut p = SiliconProfile::IDEAL_REFERENCE;
            p.rounded_mode = mode;
            DspAlu::new(p).add(a, b, true)
        };

        // Positive tie on EVEN mantissa:
        assert_eq!(
            run(RoundingMode::RoundHalfToEven, pos_one, half_lsb),
            DspWord::from_parts(false, 1, 0x1000_0000) // stays even
        );
        assert_eq!(
            run(RoundingMode::RoundHalfAwayFromZero, pos_one, half_lsb),
            DspWord::from_parts(false, 1, 0x1000_0001) // rounds up
        );

        // Negative tie (`-1.0 - 2^-29`): separates HalfAwayFromZero vs HalfTowardPlusInf!
        let neg_one = pos_one.negate();
        let neg_half = half_lsb.negate();
        assert_eq!(
            run(RoundingMode::RoundHalfAwayFromZero, neg_one, neg_half),
            DspWord::from_parts(true, 1, 0x1000_0001) // magnitude increases
        );
        assert_eq!(
            run(RoundingMode::RoundHalfTowardPlusInf, neg_one, neg_half),
            DspWord::from_parts(true, 1, 0x1000_0000) // rounds toward +inf -> smaller magnitude
        );
    }

    /// Probe 4: Exponent promotion vs clamp when rounding overflows `0x1FFF_FFFF` at `exp = 0`.
    /// Construct `(0x1FFF_FFFF * 2^-32) + 2^-33` via two products:
    /// `p1 = (e=0, 0x1FFF_FFFF) * 1.0`, `p2 = (e=0, 1) * 0.5`.
    #[test]
    fn probe_round_overflow_at_exp_boundary() {
        let max_e0 = DspWord::from_parts(false, 0, MANT_MASK);
        let one = DspWord::ONE;
        let lsb_e0 = DspWord::from_parts(false, 0, 1); // 2^-32
        let half = DspWord::from_parts(false, 1, 0x0800_0000); // 0.5

        let mut p_promote = SiliconProfile::IDEAL_REFERENCE;
        p_promote.rounded_mode = RoundingMode::RoundHalfAwayFromZero;
        p_promote.round_overflow = RoundOverflowPolicy::PromoteExponent;

        let mut p_clamp = p_promote;
        p_clamp.round_overflow = RoundOverflowPolicy::ClampAtProvisionalExponent;

        assert_eq!(
            DspAlu::new(p_promote).mac_dual(max_e0, one, lsb_e0, half, true),
            DspWord::from_parts(false, 1, 0x0200_0000) // promoted cleanly to 0.125 at e=1
        );
        assert_eq!(
            DspAlu::new(p_clamp).mac_dual(max_e0, one, lsb_e0, half, true),
            DspWord::from_parts(false, 0, MANT_MASK) // clamped at e=0 max
        );
    }

    /// Probe 5: Accumulator fractional floor (`frac_bits`).
    /// Sum `1.0 * 2^-28` with a tiny product `2^-24 * 2^-24 = 2^-48`.
    /// If `frac_bits < 48` (e.g. 44), the tiny term vanishes before rounding;
    /// if `frac_bits >= 48`, it breaks a half-LSB tie on `RoundHalfToEven`!
    #[test]
    fn probe_accumulator_frac_bits_via_tie_break() {
        // r5 * c = 1.0 + 0.5 LSB at e=1: construct directly as
        // p1 = (e=1, 0x1000_0000) + half-LSB? Better:
        // p1 = (e=1, 0x0800_0001) * (e=1, 0x1000_0000) -> 0.5 + 2^-28 (exact)
        // Wait: to land on an exact tie at e=1 (2^-29), use:
        // p1 = (e=1, 0x1000_0001) * 0.5 = 0.5 + 2^-29 (even mantissa 0x0800_0000 + 0.5 LSB)
        // p2 = (e=0, 0x0000_0100) * (e=0, 0x0000_0100) = 2^-24 * 2^-24 = 2^-48.
        let a = DspWord::from_parts(false, 1, 0x1000_0001);
        let half = DspWord::from_parts(false, 1, 0x0800_0000);
        let tiny = DspWord::from_parts(false, 0, 0x0000_0100); // 2^-24

        let mut p_64 = SiliconProfile::IDEAL_REFERENCE;
        p_64.rounded_mode = RoundingMode::RoundHalfToEven;

        let mut p_44 = p_64;
        p_44.accumulator = AccumulatorModel::FixedGrid {
            frac_bits: 44,
            int_bits: 24,
            quantize_per_product: true,
            product_quant_mode: RoundingMode::TruncateTowardZero,
            saturate_accumulator: false,
        };

        // At 64 frac bits, +2^-48 nudges past the exact 0.5 LSB tie -> rounds UP.
        assert_eq!(
            DspAlu::new(p_64).mac_dual(a, half, tiny, tiny, true),
            DspWord::from_parts(false, 1, 0x0800_0001)
        );
        // At 44 frac bits, 2^-48 is truncated to 0 before the adder -> tie stays EVEN.
        assert_eq!(
            DspAlu::new(p_44).mac_dual(a, half, tiny, tiny, true),
            DspWord::from_parts(false, 1, 0x0800_0000)
        );
    }

    /// Probe 6: Non-canonical input preservation.
    /// Feed `Y = 0.5` encoded non-canonically at `exp = 2` (`0x4080_0000`).
    /// If hardware ignores `e_y` in `MantissaComplementAtExp1`, `0x1000_0000 - 0x0080_0000`
    /// gives `0.96875` instead of `0.5`!
    #[test]
    fn probe_non_canonical_y() {
        let r5 = DspWord::ZERO;
        let c = DspWord::ZERO;
        let r6 = DspWord::ONE;
        let non_canon_half = DspWord::from_parts(false, 2, 0x0080_0000); // value = 0.5, exp = 2
        assert!(!non_canon_half.is_canonical());
        assert_eq!(non_canon_half.to_f64(), 0.5);

        let exact = DspAlu::new(SiliconProfile::IDEAL_REFERENCE)
            .mac_p1p2wp2c3(r5, c, r6, non_canon_half, false);

        let mut p_naive_sub = SiliconProfile::IDEAL_REFERENCE;
        p_naive_sub.one_minus_y = OneMinusYMode::MantissaComplementAtExp1 {
            honor_exponent: false,
            honor_sign: false,
            clamp_below_zero: false,
        };
        let naive = DspAlu::new(p_naive_sub).mac_p1p2wp2c3(r5, c, r6, non_canon_half, false);

        assert_eq!(exact, DspWord::from_parts(false, 1, 0x0800_0000)); // 0.5
        assert_eq!(naive, DspWord::from_parts(false, 1, 0x0F80_0000)); // 0.96875!
    }
}

// =============================================================================
// MC-101 integration notes (loop wiring):
//   * The representation law (spec 2, canonical smallest-exponent pack)
//     is DEVICE-MEASURED; the lattice's quantization stages are
//     hypotheses to be falsified by probe evidence (see SURVEY-1 17-20,
//     docs/BENCH.md). A solver profile match is a LAW FIT, not
//     understanding: promotion runs the pre-registered gates + protocol.
//   * Journal bridge: tools/journal_to_vectors.py emits trace CSVs from
//     docs/kernels/probe_journal.jsonl (free device data).
//   * Vol. II (via dsp-model/src/lib.rs header) claims: ops compute the
//     EXACT result, encoded ONCE, truncating toward zero to the smallest
//     fitting exponent; |result| >= 512 wraps mod 512 keeping sign.
//     That is a NAMED PROFILE POINT (single quantization at writeback,
//     truncate, exponent-promoting overflow) - the lattice generalizes it.
// =============================================================================

#[cfg(feature = "std")]
pub mod probe_matrix;

#[cfg(feature = "std")]
pub mod solver;

#[cfg(all(test, feature = "std"))]
mod crosslock_isa_codec {
    use super::DspWord;

    /// GAUGE-LAW LOCK: the numfmt word codec and the ISA number
    /// format (roland-plugout-reveng/asm/isa.py) are ONE convention.
    /// Vectors are grid-exact canonical words validated in Python
    /// (decode/encode self-consistency); here Rust decode and encode
    /// must reproduce them bit-for-bit. A convention drift (the
    /// mirror artifact) fails THIS, not a scan interpretation.
    #[test]
    fn word_codec_matches_isa_vectors() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"),
                           "/tests/data/word_vectors.txt");
        let txt = std::fs::read_to_string(path)
            .expect("missing vectors: run tools/gen_crosslock_vectors.py");
        let mut n = 0;
        for line in txt.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let mut it = line.split_whitespace();
            let w = u32::from_str_radix(it.next().unwrap(), 16).unwrap();
            let bits = u64::from_str_radix(it.next().unwrap(), 16).unwrap();
            let v = f64::from_bits(bits);
            assert_eq!(DspWord::from_raw(w).to_f64().to_bits(), v.to_bits(),
                       "decode lock, word {:#010x}", w);
            assert_eq!(DspWord::from_f64_nearest(v).to_raw(), w,
                       "encode lock, value {}", v);
            n += 1;
        }
        assert!(n >= 40, "vector count {} too low", n);
    }
}
