// Semantic eDSL port of stock DSP0 segment 1 (`stock:1`, `chan=0`, `adrs=0`, 751 bundles / 3,494 hw).
//
// Full multi-block `Program` (`build_k1_program`) + standalone slice kernels
// (`build_k1_dsp0`, `build_k1_exp_curve`, `build_k1_mix_tail`).
//
// Template families of `stock:1` (`mc-1r1/target/dsp-artifacts/disasm/seg1.s`):
// 1. B02 (`005..014`): Filter Bypass/Thru (`B4[[a58e]+0..1]` -> `B4[(h5<<2)+0x0100+0..1]`).
// 2. B03 (Mono) / B04 (Stereo) (`015..078`): Param-cache updates (`a44e`->`B6[4..5]`,
//    `a48e`->`B6[0..1]`), Chamberlin 2-pole SVF (`B0/B1[3..6]` = LP/BP/HP/IN),
//    5-way mode switch on `[a4ce]` (`0=LP-HP, 1=IN, 2=LP, 3=BP, 4=HP`), +-4.0 clamp,
//    write `B4[(h5<<2)+0x0100+0..1]`, 2x2 cross-mix (`B6[9],[2403],B6[11],[2404]`).
// 3. B05+B06, B07+B08, B09+B10, B11+B12 (`079..541`): 4x TVF 4-Pole Ladder OR
//    Dual-Cascaded SVF engine (B05/B07 read `B6[4..5]`; B09/B11 read `B6[6..7]`):
//    pre-filter ring-mod (`B4[(h5<<2)+0x0180+0..1]`), `ph_mod2` dither (`B0[12]`),
//    2x2 cross-mix (`B6[8..11]`), 1-pole DC blocker (`B0[13]`, `B1[12]`, `[cc11]`, `[cc12]`),
//    branch on `[a4ce] > 6` -> Dual-SVF (Stage 1 + `[a50e]`-guarded Stage 2 + +-4.0 clamp)
//    else -> 4-Pole TVF Ladder (coeff cache `B6[0..3]`, parabolic soft-saturator
//    `c*(2-|c|)*drive`, 4 cascaded 1-pole integrators, 3-way slope switch on `[a50e]`:
//    12/18/24 dB with gain `[cc16]*k + 1`).
// 4. B13 (Mono) / B14 (Stereo) (`542..652`): Exp Pitch/Mod Curve (`expsplit` Horner +
//    2-mode input/output clamp on `[a5ce]` -> `B6[[a60e]+2..3]`, dry `x*[a68e]` -> `B4`).
// 5. B15 (Mono) / B16 (Stereo) (`653..690`): DC-Blocked Linear Mod-to-Bank6
//    (1-pole DC blocker `0.001` + `ymacd` + `[-0.499, 0.499]` clamp -> `B6[[a60e]+2..3]`).
// 6. B17-B22 (`691..750`): B17 zero `B6[h7+4..7]`, B18 NOP passthrough, Epilogue
//    (`call mix_tail`, `[a00c]`-guarded `h5=[a00b]; call zero_clear; [a00c]=[e000]`,
//    `[a008]=[e043]`), `zero_clear` (`h6 = h5 * 16`, clears `B0[0..13]=0, B1[0..12]=0`),
//    `mix_tail` (`85fe=81fe+81fd, 85ff=81ff+81fd, 85fc=81fc`, `a400..a403` shuttle).
//
// The `*_baseline` oracle builders live in `mc-1r1/dsp/baselines/k1_dsp0_baselines.rs`;
// cargo `sugar_diff_k1` proves the sugar slices bit-exact and exercises `build_k1_program`.

use bmc_edsl::combinators::{dot2, dot2_stereo};
use bmc_edsl::edsl::{build_kernel, imm16, imm32, KernelBuilder, Sig};
use bmc_edsl::ir::{HReg, Kernel, MemBank};
use bmc_edsl::mc101_layout::{
    DPC_SHUTTLE_DST, DPC_SHUTTLE_SRC, MXM_BUS_AUX, MXM_BUS_IN, MXM_BUS_OUT, MXM_BUS_PASS_IN,
    MXM_BUS_PASS_OUT, VOICE_IN, VOICE_OUT,
};
use bmc_edsl::program::Program;
use bmc_edsl::stereo::{Cells, IndexedView, StereoCells, StereoIndexedView, StereoSig};

// =============================================================================
// Segment layout table (cross-segment cells come from `bmc_edsl::mc101_layout`)
// =============================================================================

/// Stereo bus mix tail: input accumulator pair + pass cell (`stock:1` 743..748).
pub const BUS_IN: StereoCells = MXM_BUS_IN;
pub const BUS_ACC: StereoCells = MXM_BUS_OUT;
/// Bus aux summand (the `81fd` accumulator added to both bus sides).
pub const BUS_AUX: Cells = Cells::at(MXM_BUS_AUX, 1);
/// Mono pass-through pair (`81fc -> 85fc`; k2 extends to `85fd`).
pub const PASS_IN: u16 = MXM_BUS_PASS_IN;
pub const PASS_OUT: u16 = MXM_BUS_PASS_OUT.base;
/// Indirect register shuttle: source indices `a404..a407`, destinations `a400..a403`.
pub const SHUTTLE_DST: Cells = DPC_SHUTTLE_DST;
pub const SHUTTLE_SRC: Cells = DPC_SHUTTLE_SRC;

/// Input filter tap coefficients / voice control page (`0x40` pitch).
pub const FILTER_C_IN: Cells = Cells::at(0xa44e, 1);
pub const FILTER_C_Z1: Cells = Cells::at(0xa48e, 1);
pub const FILTER_C_Z2: Cells = Cells::at(0xa4ce, 1);

/// Shaper cross-mix coefficients (`2403`/`2404` Bank-1 scratch mirrors of `B6[8]`/`B6[10]`).
pub const FILTER_FB_G_R: Cells = Cells::at(0x2403, 1);
pub const FILTER_FB_X_R: Cells = Cells::at(0x2404, 1);

/// Voice parameter / pointer cells (Bank-5 DPC page).
pub const PARAM_CACHE_A: u16 = 0xa44e;
pub const PARAM_CACHE_B: u16 = 0xa48e;
pub const FILTER_MODE: u16 = 0xa4ce;
pub const FILTER_SLOPE: u16 = 0xa50e;
pub const FILTER_PHASE_AUX: u16 = 0xa54e;
pub const VOICE_BASE: u16 = 0xa58e;
pub const CURVE_MODE: u16 = 0xa5ce;
pub const MOD_DST_BASE: u16 = 0xa60e;
pub const CURVE_GAIN: u16 = 0xa64e;
pub const DRY_GAIN: u16 = 0xa68e;

/// Global Bank-6 constants used by TVF / Dual-SVF / Exp / Lin blocks
/// (inside DSP0's 1,024-cell `ENV0` aperture `0xC000..0xC3FF`).
pub const CONST_RING_GAIN: u16 = 0xc310;
pub const CONST_DC_ALPHA: u16 = 0xc311;
pub const CONST_DC_OUT: u16 = 0xc312;
pub const CONST_MOD_SCALE: u16 = 0xc313;
pub const CONST_TVF_COMP: u16 = 0xc316;

/// Epilogue control / status cells (Bank-5 DPC + Bank-7 ROM).
pub const EPILOGUE_HEARTBEAT: u16 = 0xa008;
pub const EPILOGUE_RESET_VOICE: u16 = 0xa00b;
pub const EPILOGUE_RESET_FLAG: u16 = 0xa00c;
/// Standalone `Program` block-dispatch selector (Bank-5 spare cell, unused by stock:1):
///   0 = B18 NOP, 1 = B02 bypass, 2 = B03 SVF mono, 3 = B04 SVF stereo,
///   4 = B05 TVF/DualSVF mono (B6[4..5]), 5 = B07 TVF/DualSVF stereo (B6[4..5]),
///   6 = B09 TVF/DualSVF mono (B6[6..7]), 7 = B11 TVF/DualSVF stereo (B6[6..7]),
///   8 = B13 exp mono, 9 = B14 exp stereo, 10 = B15 lin mod mono,
///   11 = B16 lin mod stereo, 12 = B17 clear B6[h7+4..7].
pub const K1_BLOCK_SEL: u16 = 0xa00d;

pub const ROM_ZERO: u16 = 0xe000;
pub const ROM_HEARTBEAT: u16 = 0xe043;

/// Bank-4 output base offsets in `HReg` 1/16384 index units.
const B4_OUT_BASE_F64: f64 = 0x0100 as f64 / 16384.0;
const B4_RM_BASE_F64: f64 = 0x0180 as f64 / 16384.0;
const B6_CLEAR_OFF_F64: f64 = 4.0 / 16384.0;

/// Voice state stereo indexed view: `Bank0[h6 + i]` (L) / `Bank1[h6 + i]` (R).
const VOICE_STATE: StereoIndexedView =
    StereoIndexedView::new(MemBank::Bank0, MemBank::Bank1, HReg::H6, 0, 0);
/// Bank-4 indexed view via `h4`.
const B4_H4: IndexedView = IndexedView::new(MemBank::Bank4, HReg::H4, 0);
/// Bank-6 indexed view via `h7`.
const B6_H7: IndexedView = IndexedView::new(MemBank::Bank6, HReg::H7, 0);
/// Bank-6 indexed view via `h4`.
const B6_H4: IndexedView = IndexedView::new(MemBank::Bank6, HReg::H4, 0);

// =============================================================================
// Shared helpers
// =============================================================================

/// Compute `h4 = (h5 << 2) + base_offset` using hardware `f5` (`read_f5`).
fn set_h4_voice_b4_ptr(k: &mut KernelBuilder, base_f64: f64) {
    let h5 = k.read_f5(9);
    let ptr = (h5.shl(2) + imm32(base_f64)).round();
    k.set_hreg(HReg::H4, ptr);
}

/// Load mono (`B4[in_ptr+0]` duplicated) or stereo (`B4[in_ptr+0..1]`) input.
fn load_voice_input(k: &mut KernelBuilder, stereo: bool) -> StereoSig {
    let in_ptr = k.slot(VOICE_BASE).get();
    k.set_hreg(HReg::H4, in_ptr);
    let l = B4_H4.get(k, 0);
    let r = if stereo { B4_H4.get(k, 1) } else { l };
    StereoSig::new(l, r)
}

/// Optional param-cache update guarded by `[a44e] != 0`:
/// copies `B6[h7 + b6_off .. b6_off + 1]` into `B0/B1[h6 + 0]` and `B4[B5[h5 + 14] + 0..1]`.
fn emit_param_cache_a44e(k: &mut KernelBuilder, b6_off: u16) {
    let gate = k.slot(PARAM_CACHE_A).get();
    k.branch(
        gate.ne(imm16(0.0)),
        move |k| {
            let p = StereoSig::new(B6_H7.get(k, b6_off), B6_H7.get(k, b6_off + 1));
            VOICE_STATE.set(k, 0, p);
            let b4_dst = k.load_indexed(MemBank::Bank5, HReg::H5, 14);
            k.set_hreg(HReg::H4, b4_dst);
            B4_H4.set(k, 0, p.l());
            B4_H4.set(k, 1, p.r());
        },
        |_k| {},
    );
}

/// Exact Horner `expsplit` polynomial from `stock:1` lines `555..587` (with input clamp).
/// Matches `stock:1`'s ROM literals verbatim.
pub fn eval_exp_channel_clamped(x_in: Sig, in_max: f64) -> Sig {
    let x_clamped = x_in.min(imm16(in_max));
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

/// Exact Horner `expsplit` polynomial from `stock:1` lines `555..587` (default `35.8` clamp).
pub fn eval_exp_channel(x_in: Sig) -> Sig {
    eval_exp_channel_clamped(x_in, 35.8)
}

/// 5-way SVF mode select over `VOICE_STATE[base..base+4]` (`LP, BP, HP, IN`):
/// `0 = LP - HP`, `1 = IN`, `2 = LP`, `3 = BP`, `4 = HP`.
fn select_svf_mode(k: &mut KernelBuilder, mode: Sig, base: u16) -> StereoSig {
    let mut sel = (VOICE_STATE.get(k, base) - VOICE_STATE.get(k, base + 2)).round();
    for &(m_val, off) in &[
        (1.0, base + 3),
        (2.0, base),
        (3.0, base + 1),
        (4.0, base + 2),
    ] {
        let m = mode.eq(imm16(m_val));
        let tap = VOICE_STATE.get(k, off);
        sel = tap.select(m, sel);
    }
    sel
}

/// 5-way mode dispatch (`stock:1` lines `032..041`), selecting the active
/// Bank-0/1 tap offset pair via sequential `select` steps to keep live pressure low.
pub fn select_mode_pair(k: &mut KernelBuilder) -> StereoSig {
    let mode = B6_H7.get(k, 0);
    select_svf_mode(k, mode, 3)
}

/// One Chamberlin 2-pole stereo SVF stage operating on `VOICE_STATE[state_base..state_base+4]`
/// (`LP`, `BP`, `HP`, `IN`) with cutoff/damping cached at `VOICE_STATE[coeff_slot]` (`B0=f, B1=q`)
/// refreshed from `B6[h7 + b6_coeff_off .. +1]` when `[a48e] != 0`.
fn emit_svf_stage(
    k: &mut KernelBuilder,
    x_in: StereoSig,
    coeff_slot: u16,
    b6_coeff_off: u16,
    state_base: u16,
) {
    let gate = k.slot(PARAM_CACHE_B).get();
    k.branch(
        gate.ne(imm16(0.0)),
        move |k| {
            let fq = StereoSig::new(B6_H7.get(k, b6_coeff_off), B6_H7.get(k, b6_coeff_off + 1));
            VOICE_STATE.set(k, coeff_slot, fq);
        },
        |_k| {},
    );
    let fq = VOICE_STATE.get(k, coeff_slot);
    let f = fq.l();
    let q = fq.r();

    let lp_old = VOICE_STATE.get(k, state_base);
    let bp_old = VOICE_STATE.get(k, state_base + 1);

    VOICE_STATE.set(k, state_base + 3, x_in);
    let lp_new = (bp_old * f + lp_old).round();
    let damp = (bp_old * q + lp_new).round();
    let hp_new = (x_in - damp).round();
    let bp_new = (hp_new * f + bp_old).round();

    VOICE_STATE.set(k, state_base, lp_new);
    VOICE_STATE.set(k, state_base + 1, bp_new);
    VOICE_STATE.set(k, state_base + 2, hp_new);
}

/// +-4.0 soft-clip (`frexp(-2) -> ph_clamp -> frexp(+2)` = `shr(2) -> clamp_unit -> shl(2)`).
fn clamp_pm4(s: StereoSig) -> StereoSig {
    s.shr(2).clamp_unit().shl(2)
}

/// Emit `mix_tail` body (`stock:1` lines `743..748`).
fn emit_mix_tail_body(k: &mut KernelBuilder) {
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
}

// =============================================================================
// Standalone slice kernels (proven bit-exact against `k1_dsp0_baselines.rs`)
// =============================================================================

/// Standalone stereo bus mix tail (`stock:1` lines `743..748`) for isolated DSP0 verification.
pub fn build_k1_mix_tail() -> Kernel {
    build_kernel("k1_mix_tail", emit_mix_tail_body)
}

/// Standalone Horner `expsplit` curve (`stock:1` lines `559..587`) for isolated DSP0 A/B verification.
pub fn build_k1_exp_curve() -> Kernel {
    build_kernel("k1_exp_curve", |k: &mut KernelBuilder| {
        let in_st = k.view_stereo(VOICE_IN);
        let out_st = k.view_stereo(VOICE_OUT);
        let g = k.slot(CURVE_GAIN).get();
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

/// Stereo soft-clip / wave-shaper stage (`stock:1` lines `040..046`).
/// `frexp` -> `ph_clamp` -> `frexp` writes `B4[h4+0..1]`; the 2x2 cross-mix multiplies
/// the **pre-shaper** stereo `B4[h4+0..1]` values.
fn run_shaper_stage(k: &mut KernelBuilder, x: StereoSig, off: u16) {
    let pre = StereoSig::new(B4_H4.get(k, 0), B4_H4.get(k, 1));

    let shaped = x.map(|s| {
        let (m0, _) = s.frexp();
        let (m1, _) = m0.clamp_unit().frexp();
        m1
    });
    B4_H4.set(k, 0, shaped.l());
    B4_H4.set(k, 1, shaped.r());

    let g = StereoSig::new(B6_H7.get(k, 9), k.view(FILTER_FB_G_R).get(0));
    let x_fb = StereoSig::new(B6_H7.get(k, 11), k.view(FILTER_FB_X_R).get(0));

    // 2x2 cross-mix on the pre-shaper values: `mix_L = pre_L*g_L + pre_R*x_R`,
    // `mix_R = pre_R*g_R + pre_L*x_L`.
    let mix = (pre * g + pre.swap() * x_fb).round();
    VOICE_STATE.set(k, off, mix);
}

/// Single-block semantic slice of `stock:1` (routing + filter + 5-way mode select +
/// 4 shaper stages + Horner `expsplit` curve + state zero + stereo bus mix tail).
pub fn build_k1_dsp0() -> Kernel {
    build_kernel("k1_dsp0", |k: &mut KernelBuilder| {
        // Select voice base (`h4` from `a58e`, `h6` from `h5 * 16`).
        let base_ptr = k.slot(VOICE_BASE).get();
        k.set_hreg(HReg::H4, base_ptr);
        let in_st = StereoSig::new(B4_H4.get(k, 0), B4_H4.get(k, 1));

        let slot_idx = k.read_f5(0);
        let h6_base = (slot_idx * imm16(16.0)).round();
        k.set_hreg(HReg::H6, h6_base);

        // Input filter / feedback pair (`stock:1` lines `015..030`).
        let c_a = k.view(FILTER_C_IN).get(0);
        let c_b = k.view(FILTER_C_Z1).get(0);
        let c_c = k.view(FILTER_C_Z2).get(0);
        let st0 = VOICE_STATE.get(k, 0);
        let st1 = VOICE_STATE.get(k, 1);

        let f = (dot2_stereo(in_st, c_a, st0, c_b) + st1 * c_c).round();
        VOICE_STATE.set(k, 0, in_st);
        VOICE_STATE.set(k, 3, f);

        // 5-way mode dispatch (`032..041`), feeding stage 0 directly (no `h6+3` round-trip).
        let mode = select_mode_pair(k);
        run_shaper_stage(k, mode, 3);
        for off in 4u16..=6 {
            let x = VOICE_STATE.get(k, off);
            run_shaper_stage(k, x, off);
        }

        // Exact Horner `expsplit` curve (`555..587`), evaluated one channel at a time
        // so neither channel spans across the other's `expsplit` RMW register tie.
        let ex_g = k.slot(CURVE_GAIN).get();
        let ex_l = VOICE_STATE.l.get(k, 3);
        let el = (ex_g * eval_exp_channel(ex_l))
            .round()
            .min(imm16(7.9961))
            .max(imm16(0.0));
        VOICE_STATE.r.set(k, 3, el);
        let ex_r = VOICE_STATE.r.get(k, 3);
        let er = (ex_g * eval_exp_channel(ex_r))
            .round()
            .min(imm16(7.9961))
            .max(imm16(0.0));
        VOICE_STATE.r.set(k, 4, er);

        // Zero-clear indexed voice state (`721..739`: `B0[0..13]=0, B1[0..12]=0`).
        let z = imm16(0.0).round();
        k.clear_run(MemBank::Bank0, HReg::H6, 14, z);
        k.clear_run(MemBank::Bank1, HReg::H6, 13, z);

        // Stereo bus mix tail (`743..748`).
        let aux = k.view(BUS_AUX).get(0);
        let bus_in = k.view_stereo(BUS_IN).get(0);
        let pass_l = k.slot(PASS_IN).get();
        k.view_stereo(BUS_ACC).set(0, (bus_in + aux).round());
        k.slot(PASS_OUT).set(pass_l);
    })
}

// =============================================================================
// Full multi-block `Program` builders for all 6 template families of `stock:1`
// =============================================================================

/// Family 1 — B02: Filter Bypass / Thru (`seg1.s` lines 005..014).
fn emit_b02_bypass(k: &mut KernelBuilder) {
    let x = load_voice_input(k, true);
    set_h4_voice_b4_ptr(k, B4_OUT_BASE_F64);
    B4_H4.set(k, 0, x.l());
    B4_H4.set(k, 1, x.r());
}

/// Family 2 — B03 (Mono) / B04 (Stereo): 2-Pole Chamberlin SVF + 5-way mode +
/// +-4.0 clamp + Bank-4 writeback + 2x2 cross-mix (`seg1.s` lines 015..078).
fn emit_svf_block(k: &mut KernelBuilder, stereo: bool) {
    let x_in = load_voice_input(k, stereo);
    emit_param_cache_a44e(k, 4);

    // Mirror `B6[h7+8]` -> `[2403]`, `B6[h7+10]` -> `[2404]` for cross-mix.
    let g_r = B6_H7.get(k, 8);
    let x_r = B6_H7.get(k, 10);
    k.view(FILTER_FB_G_R).set(0, g_r);
    k.view(FILTER_FB_X_R).set(0, x_r);

    // Chamberlin 2-pole SVF (`B0/B1[3..6]` = LP/BP/HP/IN).
    emit_svf_stage(k, x_in, 1, 0, 3);

    // 5-way mode dispatch on `[a4ce]` (`0=LP-HP, 1=IN, 2=LP, 3=BP, 4=HP`).
    let mode = k.slot(FILTER_MODE).get();
    let sel = select_svf_mode(k, mode, 3);
    let out = clamp_pm4(sel);

    set_h4_voice_b4_ptr(k, B4_OUT_BASE_F64);
    B4_H4.set(k, 0, out.l());
    B4_H4.set(k, 1, out.r());

    // 2x2 cross-mix on pre-filter input (`B6[9], [2403], B6[11], [2404]`),
    // stored to `B0/B1[h6+14]` (beyond `0..13` cleared by `zero_clear`).
    let pre = load_voice_input(k, stereo);
    let g = StereoSig::new(B6_H7.get(k, 9), k.view(FILTER_FB_G_R).get(0));
    let x_fb = StereoSig::new(k.view(FILTER_FB_X_R).get(0), B6_H7.get(k, 11));
    let mix = (pre * g + pre.swap() * x_fb).round();
    VOICE_STATE.set(k, 14, mix);
}

/// One channel of the 4-pole bilinear TVF ladder (`seg1.s` lines 186..235).
/// L uses offsets `(3, 4, 5)` + `B0[11]`; R uses offsets `(7, 8, 9)` + `B1[11]`.
fn emit_tvf_ladder_channel(
    k: &mut KernelBuilder,
    x: Sig,
    g: Sig,
    g1: Sig,
    drive: Sig,
    k_fb: Sig,
    is_right: bool,
) {
    let base: u16 = if is_right { 7 } else { 3 };
    let fb_bank = if is_right { MemBank::Bank1 } else { MemBank::Bank0 };
    let fb_prev = k.load_indexed(fb_bank, HReg::H6, 11);

    // Feedback subtraction + parabolic soft-saturator: `c * (2 - |c|) * drive`.
    let u = (x - fb_prev * k_fb).round();
    let c = (u * imm16(0.5)).round().clamp_unit();
    let sat = ((c * drive).round() * (imm16(2.0) - c.abs()).round()).round();

    // 4 cascaded bilinear 1-pole integrators:
    //   `y_i = (x_i + x_i_prev) * g + y_i_prev * g1`
    let z0 = VOICE_STATE.l.get(k, base);
    let z1 = VOICE_STATE.r.get(k, base);
    let y1 = dot2((sat + z0).round(), g, z1, g1).round();
    VOICE_STATE.l.set(k, base, sat);
    VOICE_STATE.r.set(k, base, y1);

    let z2 = VOICE_STATE.l.get(k, base + 1);
    let y2 = dot2((y1 + z1).round(), g, z2, g1).round();
    VOICE_STATE.l.set(k, base + 1, y2);

    let z3 = VOICE_STATE.r.get(k, base + 1);
    let y3 = dot2((y2 + z2).round(), g, z3, g1).round();
    VOICE_STATE.r.set(k, base + 1, y3);

    let z4 = VOICE_STATE.l.get(k, base + 2);
    let y4 = dot2((y3 + z3).round(), g, z4, g1).round();
    VOICE_STATE.l.set(k, base + 2, y4);

    // Store 4-pole feedback tap for next sample.
    k.store_indexed(fb_bank, HReg::H6, 11, y4);
}

/// Family 3 — B05+B06, B07+B08, B09+B10, B11+B12: shared TVF 4-Pole Ladder OR
/// Dual-Cascaded SVF core. Caller loads mono/stereo input into `VOICE_STATE[14]`
/// and runs `emit_param_cache_a44e(k, 4 | 6)` before calling (1-level call ABI).
fn emit_tvf_or_dual_svf_core(k: &mut KernelBuilder) {
    let x_raw = VOICE_STATE.get(k, 14);

    // Pre-filter ring-mod (`B4[(h5<<2)+0x0180+0..1]`) + `ph_mod2` dither (`B0[12]`).
    set_h4_voice_b4_ptr(k, B4_RM_BASE_F64);
    let rm = StereoSig::new(B4_H4.get(k, 0), B4_H4.get(k, 1));
    let dither_state = VOICE_STATE.l.get(k, 12).mod2();
    VOICE_STATE.l.set(k, 12, dither_state);
    let dither = (dither_state * imm32(1.525_88e-05)).round();

    let prod = (x_raw * rm).round();
    let rm_a = B6_H7.get(k, 14);
    let rm_b = B6_H7.get(k, 15);
    let rm_g = k.slot(CONST_RING_GAIN).get();
    let x_rm = (dot2_stereo(x_raw, rm_a, rm, rm_b).round() + prod * rm_g).round();

    // 2x2 cross-mix (`B6[h7+8..11]`).
    let m8 = B6_H7.get(k, 8);
    let m9 = B6_H7.get(k, 9);
    let m10 = B6_H7.get(k, 10);
    let m11 = B6_H7.get(k, 11);
    let x_mix = (x_rm * StereoSig::new(m9, m8) + x_rm.swap() * StereoSig::new(m10, m11)).round();

    // 1-pole DC blocker (`B0[13]` L, `B1[12]` R, `[cc11]`, `[cc12]`) + dither.
    let dc_prev = StereoSig::new(VOICE_STATE.l.get(k, 13), VOICE_STATE.r.get(k, 12));
    let dc_alpha = k.slot(CONST_DC_ALPHA).get();
    let dc_out_g = k.slot(CONST_DC_OUT).get();
    let diff = (x_mix - dc_prev).round();
    let dc_next = (diff * dc_alpha + dc_prev).round();
    VOICE_STATE.l.set(k, 13, dc_next.l());
    VOICE_STATE.r.set(k, 12, dc_next.r());
    let x_dc = (diff * dc_out_g + dither).round();

    // Branch on `[a4ce] > 6`: Dual-Cascaded SVF vs 4-Pole TVF Ladder.
    let mode = k.slot(FILTER_MODE).get();
    k.branch(
        mode.gt(imm16(6.0)),
        move |k| {
            // Dual-Cascaded SVF: mode index `mode - 7` selects 0..4 (`LP-HP, IN, LP, BP, HP`).
            let svf_mode = (mode - imm16(7.0)).round();
            emit_svf_stage(k, x_dc, 1, 0, 3);
            let s1 = select_svf_mode(k, svf_mode, 3);

            // Stage 2 guarded by `[a50e] != 0` (24 dB dual-SVF vs 12 dB single-SVF).
            let stage2_en = k.slot(FILTER_SLOPE).get();
            k.branch(
                stage2_en.ne(imm16(0.0)),
                move |k| {
                    emit_svf_stage(k, s1, 2, 2, 7);
                    let s2 = select_svf_mode(k, svf_mode, 7);
                    VOICE_STATE.set(k, 15, s2);
                },
                move |k| {
                    VOICE_STATE.set(k, 15, s1);
                },
            );
            let out_pre = VOICE_STATE.get(k, 15);
            let out = clamp_pm4(out_pre);
            set_h4_voice_b4_ptr(k, B4_OUT_BASE_F64);
            B4_H4.set(k, 0, out.l());
            B4_H4.set(k, 1, out.r());
            k.slot(FILTER_PHASE_AUX).set(imm16(0.0));
        },
        move |k| {
            // 4-Pole TVF Ladder: refresh coeff cache `B6[0..3]` when `[a48e] != 0`.
            let gate = k.slot(PARAM_CACHE_B).get();
            k.branch(
                gate.ne(imm16(0.0)),
                |k| {
                    let c0 = B6_H7.get(k, 0); // g
                    let c1 = B6_H7.get(k, 1); // g1
                    let c2 = B6_H7.get(k, 2); // drive
                    let c3 = B6_H7.get(k, 3); // k_fb
                    VOICE_STATE.l.set(k, 1, c0);
                    VOICE_STATE.l.set(k, 2, c1);
                    VOICE_STATE.r.set(k, 1, c2);
                    VOICE_STATE.r.set(k, 2, c3);
                },
                |_k| {},
            );
            let g_l = VOICE_STATE.l.get(k, 1);
            let g1_l = VOICE_STATE.l.get(k, 2);
            let drive_l = VOICE_STATE.r.get(k, 1);
            let k_fb_l = VOICE_STATE.r.get(k, 2);
            emit_tvf_ladder_channel(k, x_dc.l(), g_l, g1_l, drive_l, k_fb_l, false);

            let g_r = VOICE_STATE.l.get(k, 1);
            let g1_r = VOICE_STATE.l.get(k, 2);
            let drive_r = VOICE_STATE.r.get(k, 1);
            let k_fb_r = VOICE_STATE.r.get(k, 2);
            emit_tvf_ladder_channel(k, x_dc.r(), g_r, g1_r, drive_r, k_fb_r, true);

            // 3-way slope switch on `[a50e]` (0 = 12 dB / 2-pole, 1 = 18 dB / 3-pole, 2 = 24 dB / 4-pole)
            // scaled by gain compensation `[cc16] * k_fb + 1.0`.
            let slope = k.slot(FILTER_SLOPE).get();
            let k_fb_c = VOICE_STATE.r.get(k, 2);
            let comp = (k.slot(CONST_TVF_COMP).get() * k_fb_c + imm16(1.0)).round();

            let p12 = StereoSig::new(VOICE_STATE.l.get(k, 4), VOICE_STATE.l.get(k, 8));
            let p18 = StereoSig::new(VOICE_STATE.r.get(k, 4), VOICE_STATE.r.get(k, 8));
            let p24 = StereoSig::new(VOICE_STATE.l.get(k, 5), VOICE_STATE.l.get(k, 9));

            let sel_18_24 = p18.select(slope.eq(imm16(1.0)), p24);
            let sel = p12.select(slope.eq(imm16(0.0)), sel_18_24);
            let out = (sel * comp).round();

            set_h4_voice_b4_ptr(k, B4_OUT_BASE_F64);
            B4_H4.set(k, 0, out.l());
            B4_H4.set(k, 1, out.r());
            k.slot(FILTER_PHASE_AUX).set(imm16(0.0));
        },
    );
}

/// Family 4 — B13 (Mono) / B14 (Stereo): Exp Pitch/Mod Curve (`seg1.s` lines 542..652).
fn emit_exp_mod_block(k: &mut KernelBuilder, stereo: bool) {
    let x = load_voice_input(k, stereo);
    let dry_g = k.slot(DRY_GAIN).get();
    let dry = (x * dry_g).round();

    set_h4_voice_b4_ptr(k, B4_OUT_BASE_F64);
    B4_H4.set(k, 0, dry.l());
    B4_H4.set(k, 1, dry.r());

    let mod_scale = k.slot(CONST_MOD_SCALE).get();
    let dst_base = k.slot(MOD_DST_BASE).get();
    k.set_hreg(HReg::H4, dst_base);
    let base_off = StereoSig::new(B6_H4.get(k, 0), B6_H4.get(k, 1));
    let m = (dry * mod_scale + base_off).round();

    let curve_mode = k.slot(CURVE_MODE).get();
    let gain = k.slot(CURVE_GAIN).get();
    k.branch(
        curve_mode.eq(imm16(0.0)),
        move |k| {
            // Mode 0: clamp input `<= 35.8`, scale by `[a64e]`, clamp output `[0.0, 7.9961]`.
            let yl = (gain * eval_exp_channel_clamped(m.l(), 35.8))
                .round()
                .min(imm16(7.9961))
                .max(imm16(0.0));
            let yr = (gain * eval_exp_channel_clamped(m.r(), 35.8))
                .round()
                .min(imm16(7.9961))
                .max(imm16(0.0));
            B6_H4.set(k, 2, yl);
            B6_H4.set(k, 3, yr);
        },
        move |k| {
            // Mode != 0: clamp input `<= 107.94`, scale by `[a64e]`, add `4.768e-07`, clamp `[-0.499, 0.499]`.
            let yl = ((gain * eval_exp_channel_clamped(m.l(), 107.94)).round()
                + imm32(4.768e-07))
            .round()
            .min(imm16(0.499))
            .max(imm16(-0.499));
            let yr = ((gain * eval_exp_channel_clamped(m.r(), 107.94)).round()
                + imm32(4.768e-07))
            .round()
            .min(imm16(0.499))
            .max(imm16(-0.499));
            B6_H4.set(k, 2, yl);
            B6_H4.set(k, 3, yr);
        },
    );

    emit_param_cache_a44e(k, 4);
}

/// Family 5 — B15 (Mono) / B16 (Stereo): DC-Blocked Linear Mod-to-Bank6 (`seg1.s` lines 653..690).
fn emit_lin_mod_block(k: &mut KernelBuilder, stereo: bool) {
    let x = load_voice_input(k, stereo);
    let dry_g = k.slot(DRY_GAIN).get();
    let dry = (x * dry_g).round();

    set_h4_voice_b4_ptr(k, B4_OUT_BASE_F64);
    B4_H4.set(k, 0, dry.l());
    B4_H4.set(k, 1, dry.r());

    // 1-pole DC blocker (`alpha = 0.001`), state in `B0[13]` (L), `B1[12]` (R).
    let dc_prev = StereoSig::new(VOICE_STATE.l.get(k, 13), VOICE_STATE.r.get(k, 12));
    let diff = (dry - dc_prev).round();
    let dc_next = (diff * imm32(0.001) + dc_prev).round();
    VOICE_STATE.l.set(k, 13, dc_next.l());
    VOICE_STATE.r.set(k, 12, dc_next.r());

    // Scale by `[cc13]`, `ymacd` with `B6[[a60e]+0..1]`, clamp `[-0.499, 0.499]` -> `B6[[a60e]+2..3]`.
    let mod_scale = k.slot(CONST_MOD_SCALE).get();
    let s = (diff * mod_scale).round();
    let dst_base = k.slot(MOD_DST_BASE).get();
    k.set_hreg(HReg::H4, dst_base);
    let b = StereoSig::new(B6_H4.get(k, 0), B6_H4.get(k, 1));
    let y = (b + s * b).round().clamp(imm16(-0.499), imm16(0.499));
    B6_H4.set(k, 2, y.l());
    B6_H4.set(k, 3, y.r());

    emit_param_cache_a44e(k, 4);
}

/// Family 6a — B17: Zero `B6[h7 + 4..7]` (`seg1.s` lines 691..699).
fn emit_b17_clear_b6(k: &mut KernelBuilder) {
    let ptr = k.add_h_mod512(imm32(B6_CLEAR_OFF_F64), HReg::H7);
    k.set_hreg(HReg::H4, ptr);
    let z = imm16(0.0);
    k.clear_run(MemBank::Bank6, HReg::H4, 4, z);
}

/// Family 6b — B20 `zero_clear`: `h6 = h5 * 16`, clear `B0[0..13]=0, B1[0..12]=0`.
fn emit_zero_clear(k: &mut KernelBuilder) {
    let h5 = k.read_f5(9);
    let h6 = (h5 * imm32(16.0)).round();
    k.set_hreg(HReg::H6, h6);
    let z = imm16(0.0);
    k.clear_run(MemBank::Bank0, HReg::H6, 14, z);
    k.clear_run(MemBank::Bank1, HReg::H6, 13, z);
}

/// Full multi-block `Program` implementing all 6 template families of DSP0 `stock:1`
/// (B02 bypass, B03/B04 SVF, B05-B12 TVF 4-pole ladder / Dual-SVF, B13/B14 exp curve,
/// B15/B16 linear DC-block mod, B17 clear B6, B18 NOP, B19-B22 epilogue + guarded
/// `zero_clear` with `h6 = h5 * 16` + `mix_tail` + `a400..a403` shuttle).
pub fn build_k1_program() -> Program {
    let mut prog = Program::new("k1_dsp0_prog");

    let sub_b02_bypass = prog.define_sub("b02_bypass", emit_b02_bypass);
    let sub_b03_svf_mono = prog.define_sub("b03_svf_mono", |k| emit_svf_block(k, false));
    let sub_b04_svf_stereo = prog.define_sub("b04_svf_stereo", |k| emit_svf_block(k, true));
    let sub_tvf_core = prog.define_sub("tvf_dual_svf_core", emit_tvf_or_dual_svf_core);
    let sub_b13_exp_mono = prog.define_sub("b13_exp_mono", |k| emit_exp_mod_block(k, false));
    let sub_b14_exp_stereo = prog.define_sub("b14_exp_stereo", |k| emit_exp_mod_block(k, true));
    let sub_b15_lin_mono = prog.define_sub("b15_lin_mono", |k| emit_lin_mod_block(k, false));
    let sub_b16_lin_stereo = prog.define_sub("b16_lin_stereo", |k| emit_lin_mod_block(k, true));
    let sub_b17_clear_b6 = prog.define_sub("b17_clear_b6", emit_b17_clear_b6);
    let sub_zero_clear = prog.define_sub("zero_clear", emit_zero_clear);
    let sub_mix_tail = prog.define_sub("mix_tail", emit_mix_tail_body);

    prog.set_main(move |k| {
        // Compute voice state base `h6 = h5 * 16` from current voice slot `h5`.
        let h5 = k.read_f5(9);
        k.set_hreg(HReg::H6, (h5 * imm32(16.0)).round());

        // Dispatch active template block selected by `[K1_BLOCK_SEL]` (`0` = B18 NOP).
        // Blocks 4..=7 (B05/B07/B09/B11) share `tvf_dual_svf_core` (1-level call,
        // keeping total PRAM well under DSP0's 4,096-halfword limit).
        let sel = k.slot(K1_BLOCK_SEL).get();
        let tvf_sub = sub_tvf_core.clone();
        k.branch(
            sel.ge(imm16(4.0)),
            move |k| {
                k.branch(
                    sel.le(imm16(7.0)),
                    move |k| {
                        let x_m = load_voice_input(k, false);
                        let x_s = load_voice_input(k, true);
                        let x_sel = x_s.select(sel.eq(imm16(5.0)), x_s.select(sel.eq(imm16(7.0)), x_m));
                        VOICE_STATE.set(k, 14, x_sel);
                        k.branch(
                            sel.ge(imm16(6.0)),
                            |k| emit_param_cache_a44e(k, 6),
                            |k| emit_param_cache_a44e(k, 4),
                        );
                        k.call(&tvf_sub);
                    },
                    move |k| {
                        k.switch_call(
                            sel,
                            &[
                                (8.0, &sub_b13_exp_mono),
                                (9.0, &sub_b14_exp_stereo),
                                (10.0, &sub_b15_lin_mono),
                                (11.0, &sub_b16_lin_stereo),
                                (12.0, &sub_b17_clear_b6),
                            ],
                            None,
                        );
                    },
                );
            },
            move |k| {
                k.switch_call(
                    sel,
                    &[
                        (1.0, &sub_b02_bypass),
                        (2.0, &sub_b03_svf_mono),
                        (3.0, &sub_b04_svf_stereo),
                    ],
                    None,
                );
            },
        );

        // Epilogue (B19): `call mix_tail`, `[a00c]`-guarded `zero_clear`, heartbeat `[a008]=[e043]`.
        k.call(&sub_mix_tail);

        let reset_flag = k.slot(EPILOGUE_RESET_FLAG).get();
        let zero_sub = sub_zero_clear.clone();
        k.branch(
            reset_flag.ne(imm16(0.0)),
            move |k| {
                let rst_voice = k.slot(EPILOGUE_RESET_VOICE).get();
                k.set_hreg(HReg::H5, rst_voice);
                k.call(&zero_sub);
                let z = k.slot(ROM_ZERO).get();
                k.slot(EPILOGUE_RESET_FLAG).set(z);
            },
            |_k| {},
        );

        let hb = k.slot(ROM_HEARTBEAT).get();
        k.slot(EPILOGUE_HEARTBEAT).set(hb);
    });

    prog
}
