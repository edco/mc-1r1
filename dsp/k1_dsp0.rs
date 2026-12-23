// Semantic eDSL port of stock DSP0 segment 1 (`stock:1`, `chan=0`, `adrs=0`, `3,494` hw).
//
// Structure of `stock:1` (`mc-1r1/docs/kernels/stock1_disasm.txt`):
// - Lines `005..031`: stereo input routing (`a58e`/`h4`/`Bank-4`, `h5`/`f5`/`f6`) + filter pair (`2403`/`2404`)
// - Lines `032..041`: 5-way mode dispatch (`jmp` table selecting Bank-0/1 tap offsets `3/4/5/6`)
// - Lines `042..046` (×4 blocks `042..533`): stereo `frexp` → `ph_clamp` → `frexp` soft-clip + 2×2 cross-mix
// - Lines `555..587`: exact Horner `expsplit` curve (`ln(2)/12 = 0.057762265`, clamp `[0, 7.9961]`)
// - Lines `721..739`: indexed voice state zero-clear (`h6 = h5 * 12`, Bank-0 `0..13`, Bank-1 `0..12`)
// - Lines `743..748`: stereo bus mix tail (`85fe = 81fe + 81fd`, `85ff = 81ff + 81fd`, `85fc = 81fc`, `a400..a403`)
//
// 2026-12-23: stereo-pair + layout-table sugar port (see `bmc_edsl::stereo`).
// This file is the source of truth (the `bmc_edsl/examples/` mirror policy is
// retired). The `*_baseline` oracle builders (verbatim hand-unrolled bodies)
// live in `mc-1r1/dsp/baselines/k1_dsp0_baselines.rs`; cargo `sugar_diff_k1`
// proves the sugar bit-exact against them.

use bmc_edsl::edsl::{build_kernel, imm16, imm32, select, KernelBuilder};
use bmc_edsl::ir::{HReg, Kernel, MemBank};
use bmc_edsl::mc101_layout::{VOICE_IN, VOICE_OUT};
use bmc_edsl::stereo::{Cells, StereoCells, StereoSig};

// =============================================================================
// Segment layout table (cross-segment cells come from `bmc_edsl::mc101_layout`)
// =============================================================================

/// Stereo bus mix tail: input accumulator pair + pass cell (`stock:1` 743..748).
pub const BUS_IN: StereoCells = StereoCells::pair(0x81fe);
pub const BUS_ACC: StereoCells = StereoCells::pair(0x85fe);
/// Bus aux summand (the `81fd` accumulator added to both bus sides).
pub const BUS_AUX: Cells = Cells::at(0x81fd, 1);
/// Mono pass-through pair (`81fc -> 85fc`; k2 extends to `85fd`).
pub const PASS_IN: u16 = 0x81fc;
pub const PASS_OUT: u16 = 0x85fc;
/// Indirect register shuttle: source indices `a404..a407`, destinations `a400..a403`.
pub const SHUTTLE_DST: Cells = Cells::at(0xa400, 4);
pub const SHUTTLE_SRC: Cells = Cells::at(0xa404, 4);
/// Input filter tap coefficients (coefficient page, `0x40` pitch):
/// `f = in*C_IN + z1*C_Z1 + z2*C_Z2`.
pub const FILTER_C_IN: Cells = Cells::at(0xa44e, 1);
pub const FILTER_C_Z1: Cells = Cells::at(0xa48e, 1);
pub const FILTER_C_Z2: Cells = Cells::at(0xa4ce, 1);
/// Filter feedback pair (`stock:1` line 030 region).
pub const FILTER_FB: StereoCells = StereoCells::pair(0x2403);
/// Shaper cross-mix coefficients: the `2403`/`2404` cells, single-cell views
/// (the stage interleaves these loads with indexed `h7` loads, so per-cell
/// access keeps the stock emission order).
pub const FILTER_FB_G_R: Cells = Cells::at(0x2403, 1);
pub const FILTER_FB_X_R: Cells = Cells::at(0x2404, 1);
/// Voice base pointer + curve gain (coefficient page).
pub const VOICE_BASE: u16 = 0xa58e;
pub const CURVE_GAIN: u16 = 0xa64e;

/// Standalone stereo bus mix tail (`stock:1` lines `743..748`) for isolated DSP0 verification.
pub fn build_k1_mix_tail() -> Kernel {
    build_kernel("k1_mix_tail", |k: &mut KernelBuilder| {
        let bus_in = k.view_stereo(BUS_IN);
        let bus_out = k.view_stereo(BUS_ACC);

        let aux = k.view(BUS_AUX).get(0);
        let in_st = bus_in.get(0);
        let pass_l = k.slot(PASS_IN).get();

        bus_out.set(0, (in_st + aux).round());
        k.slot(PASS_OUT).set(pass_l);

        // `a400..a403 <- ldreg_b0/b1` (indexed by `a404..a407`).
        let src = k.view(SHUTTLE_SRC);
        let dst = k.view(SHUTTLE_DST);
        let r0 = k.load_reg_indirect(MemBank::Bank0, src.get(0));
        let r1 = k.load_reg_indirect(MemBank::Bank0, src.get(1));
        let r2 = k.load_reg_indirect(MemBank::Bank1, src.get(2));
        let r3 = k.load_reg_indirect(MemBank::Bank1, src.get(3));
        dst.set(0, r0);
        dst.set(1, r1);
        dst.set(2, r2);
        dst.set(3, r3);
    })
}

/// Standalone Horner `expsplit` curve (`stock:1` lines `559..587`) for isolated DSP0 A/B verification.
pub fn build_k1_exp_curve() -> Kernel {
    build_kernel("k1_exp_curve", |k: &mut KernelBuilder| {
        let in_st = k.view_stereo(VOICE_IN);
        let out_st = k.view_stereo(VOICE_OUT);
        let g = k.slot(CURVE_GAIN).get();
        // Channels evaluated one at a time (see `build_k1_dsp0` note), so the
        // pair is only wired at the input and the output store.
        let x = in_st.get(0);
        let yl = eval_exp_channel(x.l());
        let yr = eval_exp_channel(x.r());
        let y = StereoSig::new(
            (g * yl).round().min(imm16(7.9961)).max(imm16(0.0)),
            (g * yr).round().min(imm16(7.9961)).max(imm16(0.0)),
        );
        out_st.set(0, y);
    })
}

/// Exact Horner `expsplit` polynomial from `stock:1` lines `555..587`.
/// Matches `stock:1`'s ROM literals verbatim and clamps to `[0, 7.9961]`.
pub fn eval_exp_channel(x_in: bmc_edsl::edsl::Sig) -> bmc_edsl::edsl::Sig {
    let x_clamped = x_in.min(imm16(35.8));
    let x_scaled = (imm32(0.057_762_265) * x_clamped).round();
    let (e_pow, e_frac) = x_scaled.exp_split();

    let c0 = imm32(2.565_33e-05);
    let c1 = imm32(0.000_282_186_8);
    let c2 = imm32(0.000_705_467_3);
    let c3 = imm32(0.006_349_206_2);
    let c4 = imm32(0.012_698_412_6);
    let c5 = imm32(0.088_888_9);
    let c6 = imm32(0.133_333_21);
    let c7 = imm32(0.666_666_03);
    let c8 = imm16(2.0);
    let c9 = imm16(1.0);

    // `stock:1` lines 562..563 multiply `e_frac^2` by ROM `[e01f] = 0.25`.
    let r2 = (imm16(0.25) * (e_frac * e_frac).round()).round();
    let mut acc = (c0 * e_frac + c1).round();
    acc = (acc * r2 + c2 * e_frac + c3).round();
    acc = (acc * r2 + c4 * e_frac + c5).round();
    acc = (acc * r2 + c6 * e_frac + c7).round();
    acc = (acc * r2 + c7 * e_frac + c8).round();
    acc = (acc * r2 + c9 * e_frac + c9).round();
    (e_pow * acc).round()
}

/// Stereo soft-clip / wave-shaper stage (`stock:1` lines `040..046`).
/// `frexp` → `ph_clamp` → `frexp` writes `B4[h4+0..1]`; the 2×2 cross-mix multiplies
/// the **pre-shaper** `B4[h4+0]` values (`r6`, `r7`), matching `stock:1` lines `045..046`.
fn run_shaper_stage(k: &mut KernelBuilder, off_l: u8, off_r: u8) {
    let pre = StereoSig::new(
        k.load_indexed(MemBank::Bank4, HReg::H4, 0),
        k.load_indexed(MemBank::Bank4, HReg::H4, 0),
    );

    let x = StereoSig::new(
        k.load_indexed(MemBank::Bank0, HReg::H6, off_l),
        k.load_indexed(MemBank::Bank1, HReg::H6, off_r),
    );
    let shaped = x.map(|s| {
        let (m0, _) = s.frexp();
        let (m1, _) = m0.clamp_unit().frexp();
        m1
    });
    k.store_indexed(MemBank::Bank4, HReg::H4, 0, shaped.l());
    k.store_indexed(MemBank::Bank4, HReg::H4, 1, shaped.r());

    let g = StereoSig::new(
        k.load_indexed(MemBank::Bank6, HReg::H7, 9),
        k.view(FILTER_FB_G_R).get(0),
    );
    let x_fb = StereoSig::new(
        k.load_indexed(MemBank::Bank6, HReg::H7, 11),
        k.view(FILTER_FB_X_R).get(0),
    );

    // 2×2 cross-mix on the pre-shaper values: `mix_L = pre_L*g_L + pre_R*x_R`,
    // `mix_R = pre_R*g_R + pre_L*x_L` (one tree, written once).
    let mix = (pre * g + pre.swap() * x_fb).round();

    k.store_indexed(MemBank::Bank0, HReg::H6, off_l, mix.l());
    k.store_indexed(MemBank::Bank1, HReg::H6, off_r, mix.r());
}

/// 5-way mode dispatch (`stock:1` lines `032..041`), selecting the active
/// Bank-0/1 tap offset pair via sequential `select` steps to keep live pressure low.
pub fn select_mode_pair(k: &mut KernelBuilder) -> (bmc_edsl::edsl::Sig, bmc_edsl::edsl::Sig) {
    let mode = k.load_indexed(MemBank::Bank6, HReg::H7, 0);
    let mut sel_l = (k.load_indexed(MemBank::Bank0, HReg::H6, 3)
        - k.load_indexed(MemBank::Bank0, HReg::H6, 5))
    .round();
    let mut sel_r = (k.load_indexed(MemBank::Bank1, HReg::H6, 3)
        - k.load_indexed(MemBank::Bank1, HReg::H6, 5))
    .round();
    for &(m_val, off) in &[(1.0, 6u8), (2.0, 3u8), (3.0, 4u8), (4.0, 5u8)] {
        let m = mode.eq(imm16(m_val));
        let l = k.load_indexed(MemBank::Bank0, HReg::H6, off);
        let r = k.load_indexed(MemBank::Bank1, HReg::H6, off);
        sel_l = select(m, l, sel_l);
        sel_r = select(m, r, sel_r);
    }
    (sel_l, sel_r)
}

/// Full semantic port of `stock:1` (DSP0 routing + filter + 5-way mode select +
/// 4 shaper stages + Horner `expsplit` curve + state zero + stereo bus mix tail).
pub fn build_k1_dsp0() -> Kernel {
    build_kernel("k1_dsp0", |k: &mut KernelBuilder| {
        // Select voice base (`h4` from `a58e`, `h6` from `h5 * 12`).
        let base_ptr = k.slot(VOICE_BASE).get();
        k.set_hreg(HReg::H4, base_ptr);
        let in_st = StereoSig::new(
            k.load_indexed(MemBank::Bank4, HReg::H4, 0),
            k.load_indexed(MemBank::Bank4, HReg::H4, 1),
        );

        let slot_idx = k.read_f5(0);
        let h6_base = (slot_idx * imm16(12.0)).round();
        k.set_hreg(HReg::H6, h6_base);

        // Input filter / feedback pair (`stock:1` lines `015..030`).
        let c_a = k.view(FILTER_C_IN).get(0);
        let c_b = k.view(FILTER_C_Z1).get(0);
        let c_c = k.view(FILTER_C_Z2).get(0);
        let st0 = StereoSig::new(
            k.load_indexed(MemBank::Bank0, HReg::H6, 0),
            k.load_indexed(MemBank::Bank1, HReg::H6, 0),
        );
        let st1 = StereoSig::new(
            k.load_indexed(MemBank::Bank0, HReg::H6, 1),
            k.load_indexed(MemBank::Bank1, HReg::H6, 1),
        );

        // One filter tree, instantiated on the channel pair.
        let f = (in_st * c_a + st0 * c_b + st1 * c_c).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 0, in_st.l());
        k.store_indexed(MemBank::Bank1, HReg::H6, 0, in_st.r());
        k.store_indexed(MemBank::Bank0, HReg::H6, 3, f.l());
        k.store_indexed(MemBank::Bank1, HReg::H6, 3, f.r());

        // 5-way mode dispatch (`032..041`).
        let (mode_l, mode_r) = select_mode_pair(k);
        k.store_indexed(MemBank::Bank0, HReg::H6, 3, mode_l);
        k.store_indexed(MemBank::Bank1, HReg::H6, 3, mode_r);

        // 4 stereo soft-clip / wave-shaper stages (`042..533`).
        for &(ol, or) in &[(3u8, 3u8), (4u8, 4u8), (5u8, 5u8), (6u8, 6u8)] {
            run_shaper_stage(k, ol, or);
        }

        // Exact Horner `expsplit` curve (`555..587`), evaluated one channel at a time
        // so neither channel spans across the other's `expsplit` RMW register tie.
        let ex_g = k.slot(CURVE_GAIN).get();
        let ex_l = k.load_indexed(MemBank::Bank0, HReg::H6, 3);
        let el = (ex_g * eval_exp_channel(ex_l)).round().min(imm16(7.9961)).max(imm16(0.0));
        k.store_indexed(MemBank::Bank1, HReg::H6, 3, el);
        let ex_r = k.load_indexed(MemBank::Bank1, HReg::H6, 3);
        let er = (ex_g * eval_exp_channel(ex_r)).round().min(imm16(7.9961)).max(imm16(0.0));
        k.store_indexed(MemBank::Bank1, HReg::H6, 4, er);

        // Offset index via `f6` (`rD <- rD + h7`).
        let off = k.add_h_mod512(imm16(0.0), HReg::H7);
        k.set_hreg(HReg::H7, off);

        // Zero-clear indexed voice state (`721..739`).
        let z = imm16(0.0).round();
        for i in 0u8..14 {
            k.store_indexed(MemBank::Bank0, HReg::H6, i, z);
        }
        for i in 0u8..13 {
            k.store_indexed(MemBank::Bank1, HReg::H6, i, z);
        }

        // Stereo bus mix tail (`743..748`).
        let aux = k.view(BUS_AUX).get(0);
        let in_st = k.view_stereo(BUS_IN).get(0);
        let pass_l = k.slot(PASS_IN).get();
        k.view_stereo(BUS_ACC).set(0, (in_st + aux).round());
        k.slot(PASS_OUT).set(pass_l);
    })
}
