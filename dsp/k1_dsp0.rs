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
// Default location rule: new semantic ports live only in `mc-1r1/dsp/` (mirror into
// `roland-plugout-reveng/sdk/bmc_edsl/examples/` only if useful as an e2e test fixture).
//
// 2026-12-23: stereo-pair + layout-table sugar port (see `bmc_edsl::stereo`);
// the original hand-unrolled bodies are kept as `*_baseline` builders so
// `mc-1r1/tools/...`/cargo `sugar_diff_k1` can prove the sugar bit-exact.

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
/// Mono pass-through pair (`81fc -> 85fc`; k2 extends to `85fd`).
pub const PASS_IN: u16 = 0x81fc;
pub const PASS_OUT: u16 = 0x85fc;
/// Indirect register shuttle: source indices `a404..a407`, destinations `a400..a403`.
pub const SHUTTLE_DST: Cells = Cells::at(0xa400, 4);
pub const SHUTTLE_SRC: Cells = Cells::at(0xa404, 4);
/// Filter feedback pair (`stock:1` line 030 region).
pub const FILTER_FB: StereoCells = StereoCells::pair(0x2403);
/// Voice base pointer + curve gain (coefficient page).
pub const VOICE_BASE: u16 = 0xa58e;
pub const CURVE_GAIN: u16 = 0xa64e;

/// Standalone stereo bus mix tail (`stock:1` lines `743..748`) for isolated DSP0 verification.
pub fn build_k1_mix_tail() -> Kernel {
    build_kernel("k1_mix_tail", |k: &mut KernelBuilder| {
        let bus_in = k.view_stereo(BUS_IN);
        let bus_out = k.view_stereo(BUS_ACC);

        let aux = k.slot(0x81fd).get();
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
fn eval_exp_channel(x_in: bmc_edsl::edsl::Sig) -> bmc_edsl::edsl::Sig {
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
        k.slot(0x2403).get(),
    );
    let x_fb = StereoSig::new(
        k.load_indexed(MemBank::Bank6, HReg::H7, 11),
        k.slot(0x2404).get(),
    );

    // 2×2 cross-mix on the pre-shaper values: `mix_L = pre_L*g_L + pre_R*x_R`,
    // `mix_R = pre_R*g_R + pre_L*x_L` (one tree, written once).
    let mix = (pre * g + pre.swap() * x_fb).round();

    k.store_indexed(MemBank::Bank0, HReg::H6, off_l, mix.l());
    k.store_indexed(MemBank::Bank1, HReg::H6, off_r, mix.r());
}

/// 5-way mode dispatch (`stock:1` lines `032..041`), selecting the active
/// Bank-0/1 tap offset pair via sequential `select` steps to keep live pressure low.
fn select_mode_pair(k: &mut KernelBuilder) -> (bmc_edsl::edsl::Sig, bmc_edsl::edsl::Sig) {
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
        let c_a = k.slot(0xa44e).get();
        let c_b = k.slot(0xa48e).get();
        let c_c = k.slot(0xa4ce).get();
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
        let aux = k.slot(0x81fd).get();
        let in_st = k.view_stereo(BUS_IN).get(0);
        let pass_l = k.slot(PASS_IN).get();
        k.view_stereo(BUS_ACC).set(0, (in_st + aux).round());
        k.slot(PASS_OUT).set(pass_l);
    })
}

// =============================================================================
// Original hand-unrolled bodies (differential-test oracles)
// =============================================================================

pub fn build_k1_mix_tail_baseline() -> Kernel {
    build_kernel("k1_mix_tail_baseline", |k: &mut KernelBuilder| {
        let aux = k.slot(0x81fd).get();
        let in_l = k.slot(0x81fe).get();
        let in_r = k.slot(0x81ff).get();
        let pass_l = k.slot(0x81fc).get();

        k.slot(0x85fe).set((in_l + aux).round());
        k.slot(0x85ff).set((in_r + aux).round());
        k.slot(0x85fc).set(pass_l);

        let a4 = k.slot(0xa404).get();
        let a5 = k.slot(0xa405).get();
        let a6 = k.slot(0xa406).get();
        let a7 = k.slot(0xa407).get();
        let r0 = k.load_reg_indirect(MemBank::Bank0, a4);
        let r1 = k.load_reg_indirect(MemBank::Bank0, a5);
        let r2 = k.load_reg_indirect(MemBank::Bank1, a6);
        let r3 = k.load_reg_indirect(MemBank::Bank1, a7);
        k.slot(0xa400).set(r0);
        k.slot(0xa401).set(r1);
        k.slot(0xa402).set(r2);
        k.slot(0xa403).set(r3);
    })
}

pub fn build_k1_exp_curve_baseline() -> Kernel {
    build_kernel("k1_exp_curve_baseline", |k: &mut KernelBuilder| {
        let xl = k.slot(0x2030).get();
        let xr = k.slot(0x2031).get();
        let g = k.slot(0xa64e).get();
        let yl = eval_exp_channel(xl);
        let yr = eval_exp_channel(xr);
        let yl = (g * yl).round().min(imm16(7.9961)).max(imm16(0.0));
        let yr = (g * yr).round().min(imm16(7.9961)).max(imm16(0.0));
        k.slot(0x2032).set(yl);
        k.slot(0x2033).set(yr);
    })
}

pub fn build_k1_dsp0_baseline() -> Kernel {
    build_kernel("k1_dsp0_baseline", |k: &mut KernelBuilder| {
        let base_ptr = k.slot(VOICE_BASE).get();
        k.set_hreg(HReg::H4, base_ptr);
        let in_l = k.load_indexed(MemBank::Bank4, HReg::H4, 0);
        let in_r = k.load_indexed(MemBank::Bank4, HReg::H4, 1);

        let slot_idx = k.read_f5(0);
        let h6_base = (slot_idx * imm16(12.0)).round();
        k.set_hreg(HReg::H6, h6_base);

        let c_a = k.slot(0xa44e).get();
        let c_b = k.slot(0xa48e).get();
        let c_c = k.slot(0xa4ce).get();
        let st_l0 = k.load_indexed(MemBank::Bank0, HReg::H6, 0);
        let st_r0 = k.load_indexed(MemBank::Bank1, HReg::H6, 0);
        let st_l1 = k.load_indexed(MemBank::Bank0, HReg::H6, 1);
        let st_r1 = k.load_indexed(MemBank::Bank1, HReg::H6, 1);

        let fl = (in_l * c_a + st_l0 * c_b + st_l1 * c_c).round();
        let fr = (in_r * c_a + st_r0 * c_b + st_r1 * c_c).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 0, in_l);
        k.store_indexed(MemBank::Bank1, HReg::H6, 0, in_r);
        k.store_indexed(MemBank::Bank0, HReg::H6, 3, fl);
        k.store_indexed(MemBank::Bank1, HReg::H6, 3, fr);

        let (mode_l, mode_r) = select_mode_pair(k);
        k.store_indexed(MemBank::Bank0, HReg::H6, 3, mode_l);
        k.store_indexed(MemBank::Bank1, HReg::H6, 3, mode_r);

        for &(ol, or) in &[(3u8, 3u8), (4u8, 4u8), (5u8, 5u8), (6u8, 6u8)] {
            run_shaper_stage_baseline(k, ol, or);
        }

        let ex_g = k.slot(CURVE_GAIN).get();
        let ex_l = k.load_indexed(MemBank::Bank0, HReg::H6, 3);
        let el = (ex_g * eval_exp_channel(ex_l)).round().min(imm16(7.9961)).max(imm16(0.0));
        k.store_indexed(MemBank::Bank1, HReg::H6, 3, el);
        let ex_r = k.load_indexed(MemBank::Bank1, HReg::H6, 3);
        let er = (ex_g * eval_exp_channel(ex_r)).round().min(imm16(7.9961)).max(imm16(0.0));
        k.store_indexed(MemBank::Bank1, HReg::H6, 4, er);

        let off = k.add_h_mod512(imm16(0.0), HReg::H7);
        k.set_hreg(HReg::H7, off);

        let z = imm16(0.0).round();
        for i in 0u8..14 {
            k.store_indexed(MemBank::Bank0, HReg::H6, i, z);
        }
        for i in 0u8..13 {
            k.store_indexed(MemBank::Bank1, HReg::H6, i, z);
        }

        let aux = k.slot(0x81fd).get();
        let ml = k.slot(0x81fe).get();
        let mr = k.slot(0x81ff).get();
        let pass_l = k.slot(0x81fc).get();
        k.slot(0x85fe).set((ml + aux).round());
        k.slot(0x85ff).set((mr + aux).round());
        k.slot(0x85fc).set(pass_l);
    })
}

fn run_shaper_stage_baseline(k: &mut KernelBuilder, off_l: u8, off_r: u8) {
    let pre_l = k.load_indexed(MemBank::Bank4, HReg::H4, 0);
    let pre_r = k.load_indexed(MemBank::Bank4, HReg::H4, 0);

    let xl0 = k.load_indexed(MemBank::Bank0, HReg::H6, off_l);
    let (ml0, _) = xl0.frexp();
    let cl0 = ml0.clamp_unit();
    let (ml1, _) = cl0.frexp();
    k.store_indexed(MemBank::Bank4, HReg::H4, 0, ml1);

    let xr0 = k.load_indexed(MemBank::Bank1, HReg::H6, off_r);
    let (mr0, _) = xr0.frexp();
    let cr0 = mr0.clamp_unit();
    let (mr1, _) = cr0.frexp();
    k.store_indexed(MemBank::Bank4, HReg::H4, 1, mr1);

    let g_l = k.load_indexed(MemBank::Bank6, HReg::H7, 9);
    let g_r = k.slot(0x2403).get();
    let x_l = k.load_indexed(MemBank::Bank6, HReg::H7, 11);
    let x_r = k.slot(0x2404).get();

    let mix_l = (pre_l * g_l + pre_r * x_r).round();
    let mix_r = (pre_r * g_r + pre_l * x_l).round();

    k.store_indexed(MemBank::Bank0, HReg::H6, off_l, mix_l);
    k.store_indexed(MemBank::Bank1, HReg::H6, off_r, mix_r);
}

#[allow(dead_code)]
fn main() {
    let k = build_k1_dsp0();
    println!(
        "k1_dsp0: {} blocks, {} insts",
        k.blocks.len(),
        k.blocks.iter().map(|b| b.insts.len()).sum::<usize>()
    );
}
