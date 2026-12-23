// Semantic eDSL port of stock DSP2 segment 2 (`stock:2`, `chan=2`, `adrs=0`, `883` hw).
//
// 2026-12-23: source of truth (the `bmc_edsl/examples/` mirror policy is
// retired; the old copy header is gone). The oracle builders
// (`build_k2_*_baseline`) live in `mc-1r1/dsp/baselines/k2_dsp2_baselines.rs`;
// the interpreter differential in `tests/sugar_diff_k2.rs` proves the sugar
// ports bit-exact against them.
//
// Structure of `stock:2` (`mc-1r1/docs/kernels/stock2_disasm.txt`):
// - Lines `005..039`: voice strip 0 (dual stereo biquads + gain/pan + Bank-4 writeback + mute gate)
// - Lines `041..056`: conditional parameter/state fade block (omits scheduler-owned `cond`/`raw`)
// - Lines `057..084`: voice strip 1 (same dual stereo biquad topology)
// - Lines `086..108`, `127..149`: conditional parameter/state fade blocks
// - Lines `168..176`: indexed voice state zero-clear (`h6 = h5 * 12`, Bank-0 `0..5`, Bank-1 `0..8`)
// - Lines `180..187`: stereo bus mix tail (`85fe += 81fe`, `85ff += 81ff`, `85fc/fd = 81fc`, `a400..a403`)
//
// Silicon-verified DSP2 semantics used here:
// - `f5 rD, -r1` (`read_f5`): reads `h5` (voice/slot index scaled by `0x00040000` per slot).
// - `f6 rD, -r7` (`add_h_mod512`): adds `h7` to `rD` (`rD <- rD + h7`).
// - `stb1idx_h6`/`ldb1idx_h6` and `stb4idx_h4`/`ldb4idx_h4`: native indexed Bank-1/Bank-4 access.
//
// 2026-12-23: stereo-pair + layout-table sugar port (`bmc_edsl::stereo`).
// The hand-unrolled bodies are kept as `*_baseline` builders, proven
// bit-exact by the interpreter differential in `tests/sugar_diff_k2.rs`.
// Where stock itself runs asymmetric trees per lane (e.g. bundle 019's
// `mac_p1` on L vs `ymacd` on R) the lanes stay explicit: sugar only
// unifies trees that are genuinely identical per channel.

use bmc_edsl::edsl::{build_kernel, imm16, KernelBuilder};
use bmc_edsl::ir::{HReg, Kernel, MemBank};
use bmc_edsl::mc101_layout::VOICE_IN;
use bmc_edsl::stereo::{Cells, StereoCells, StereoSig};

// =============================================================================
// Segment layout table (cross-segment cells from `bmc_edsl::mc101_layout`)
// =============================================================================

/// Stereo bus mix tail accumulator pair + mono pass fan-out (`stock:2` 180..187).
pub const BUS_IN: StereoCells = StereoCells::pair(0x81fe);
pub const BUS_ACC: StereoCells = StereoCells::pair(0x85fe);
pub const PASS_IN: u16 = 0x81fc;
pub const PASS_OUT: StereoCells = StereoCells::pair(0x85fc); // 85fc + 85fd
/// Indirect register shuttle: indices `a404..a407`, destinations `a400..a403`.
pub const SHUTTLE_DST: Cells = Cells::at(0xa400, 4);
pub const SHUTTLE_SRC: Cells = Cells::at(0xa404, 4);
/// Stage-2 feedback coefficient pair (state, `stock:2` 016..019).
pub const FB_STATE: StereoCells = StereoCells::pair(0x2303);
/// 2×2 stereo send matrix cells (`stock:2` 031..038).
pub const SEND_MATRIX: Cells = Cells::at(0x8480, 4);
/// Indirect pan base written by `f6` (`stock:2` 019).
pub const PAN_BASE: u16 = 0x0301;

// Coefficient page (bank 5), names from the stock disassembly roles.
pub const C_FB_PTR: u16 = 0xa44e; // Bank-4 MXM feedback writeback base
pub const C_GAIN_RATE: u16 = 0xa48e; // gain smoother rate
pub const C2_A0: u16 = 0xa4ce;
pub const C2_A1: u16 = 0xa50e;
pub const C2_A2: u16 = 0xa54e;
pub const C2_B1: u16 = 0xa5ce; // w2 tap (strip) / `z1` cross tap
pub const C2_B2: u16 = 0xa58e; // s2_1 tap (strip) / running-`x` tap
pub const C2_G: u16 = 0xa60e;
pub const C1_A1: u16 = 0xa64e;
pub const C1_B1: u16 = 0xa68e;
pub const C1_B2: u16 = 0xa6ce;
pub const C3_MID: u16 = 0xa74e;
pub const C3_ROT: u16 = 0xa78e;

/// Core stereo bus mix tail (`stock:2` lines `180..187`), kept as a standalone
/// kernel builder so it can be verified bit-for-bit on DSP2 independently of
/// slot-scheduler `cond` bookends.
pub fn build_k2_mix_tail() -> Kernel {
    build_kernel("k2_mix_tail", |k: &mut KernelBuilder| {
        let bus_in = k.view_stereo(BUS_IN);
        let bus_acc = k.view_stereo(BUS_ACC);
        let pass_out = k.view_stereo(PASS_OUT);

        let in_st = bus_in.get(0);
        let acc_st = bus_acc.get(0);
        let pass_l = k.slot(PASS_IN).get();

        // `stock:2` lines 182..187: `85fe += 81fe`, `85ff += 81ff`, `85fc/85fd <- 81fc`.
        bus_acc.set(0, (in_st + acc_st).round());
        pass_out.set(0, StereoSig::splat(pass_l));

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

/// One stereo dual-biquad voice strip (`stock:2` lines `013..039` / `057..084`)
/// operating on the currently selected `h4` (Bank-4 MXM), `h6` (Bank-0/1 state),
/// and `h7` (Bank-6 coeff) base pointers. State lives in the A/B bank pair
/// (`Bank0[h6+o]` = L lane, `Bank1[h6+o]` = R lane); every tree here is
/// channel-identical, so one `StereoSig` tree writes the whole stage.
fn run_biquad_strip(k: &mut KernelBuilder, with_post_gain: bool) {
    // Load stereo input pair from Bank-4 (`h4 + 0`, `h4 + 1`) and sum feedback buffer.
    let fb_ptr = k.slot(C_FB_PTR).get();
    k.set_hreg(HReg::H4, fb_ptr);
    let x_in = StereoSig::new(
        k.load_indexed(MemBank::Bank4, HReg::H4, 0),
        k.load_indexed(MemBank::Bank4, HReg::H4, 1),
    );

    // First biquad section: state in Bank-0 `[3..5]` (A) and Bank-1 `[6..8]` (B).
    let x1 = StereoSig::new(
        k.load_indexed(MemBank::Bank0, HReg::H6, 4),
        k.load_indexed(MemBank::Bank1, HReg::H6, 7),
    );
    let x2 = StereoSig::new(
        k.load_indexed(MemBank::Bank0, HReg::H6, 5),
        k.load_indexed(MemBank::Bank1, HReg::H6, 8),
    );
    let c_b1 = k.slot(C1_B1).get();
    let c_b2 = k.slot(C1_B2).get();
    let c_a1 = k.slot(C1_A1).get();

    let y = (x2 + x1 * c_b1).round();
    let s0 = StereoSig::new(
        k.load_indexed(MemBank::Bank0, HReg::H6, 3),
        k.load_indexed(MemBank::Bank1, HReg::H6, 6),
    );
    let y = (y - x1 * c_b2).round();
    k.store_indexed(MemBank::Bank0, HReg::H6, 5, y.l());
    k.store_indexed(MemBank::Bank1, HReg::H6, 8, y.r());

    let y0 = (x_in * c_a1 + s0 * c_a1 + y).round();
    k.store_indexed(MemBank::Bank0, HReg::H6, 3, x_in.l());
    k.store_indexed(MemBank::Bank1, HReg::H6, 6, x_in.r());
    k.store_indexed(MemBank::Bank0, HReg::H6, 4, y0.l());
    k.store_indexed(MemBank::Bank1, HReg::H6, 7, y0.r());

    // Second biquad section: state in Bank-0 `[0..2]` (A) and Bank-1 `[3..5]` (B).
    let c2_a0 = k.slot(C2_A0).get();
    let c2_a1 = k.slot(C2_A1).get();
    let c2_a2 = k.slot(C2_A2).get();
    let c2_b1 = k.slot(C2_B1).get();
    let c2_b2 = k.slot(C2_B2).get();
    let c2_g = k.slot(C2_G).get();

    let s2_0 = StereoSig::new(
        k.load_indexed(MemBank::Bank0, HReg::H6, 0),
        k.load_indexed(MemBank::Bank1, HReg::H6, 3),
    );
    let s2_1 = StereoSig::new(
        k.load_indexed(MemBank::Bank0, HReg::H6, 1),
        k.load_indexed(MemBank::Bank1, HReg::H6, 4),
    );
    let s2_2 = StereoSig::new(
        k.load_indexed(MemBank::Bank0, HReg::H6, 2),
        k.load_indexed(MemBank::Bank1, HReg::H6, 5),
    );

    let w2 = (y0 * c2_a0 + s2_0 * c2_a1 + s2_1 * c2_a2).round();
    k.store_indexed(MemBank::Bank0, HReg::H6, 0, w2.l());
    k.store_indexed(MemBank::Bank1, HReg::H6, 3, w2.r());
    let out = (w2 * c2_b1 + s2_1 * c2_b2 + s2_2 * c2_g).round();
    k.store_indexed(MemBank::Bank0, HReg::H6, 1, w2.l());
    k.store_indexed(MemBank::Bank1, HReg::H6, 4, w2.r());
    k.store_indexed(MemBank::Bank0, HReg::H6, 2, out.l());
    k.store_indexed(MemBank::Bank1, HReg::H6, 5, out.r());

    // Output gain + Bank-4 send/writeback. Stock derives the ONE gain scalar
    // from the A lane (`Bank1[h6+2]` state is a mono smoother), applied to
    // both lanes, so the gain stays a scalar signal here.
    let g_idx = k.load_indexed(MemBank::Bank6, HReg::H7, 8);
    let gain = if with_post_gain {
        (out.l() + g_idx * k.slot(C_GAIN_RATE).get()).round()
    } else {
        g_idx
    };
    let o = (out * gain).round();
    k.store_indexed(MemBank::Bank1, HReg::H6, 2, gain);

    let dst = StereoSig::new(
        k.load_indexed(MemBank::Bank4, HReg::H4, 0),
        k.load_indexed(MemBank::Bank4, HReg::H4, 1),
    );
    let sent = (dst + o).round();
    k.store_indexed(MemBank::Bank4, HReg::H4, 0, sent.l());
    k.store_indexed(MemBank::Bank4, HReg::H4, 1, sent.r());

    // Mute/zero-check via `cmp` + `setflags` on `Bank1[h6 + 0]` (`stock:2` lines 037..039).
    let active = k.load_indexed(MemBank::Bank6, HReg::H7, 0);
    let zero_cond = active.eq(imm16(0.0));
    let z = imm16(0.0).round();
    k.store_indexed_if(zero_cond, MemBank::Bank1, HReg::H6, 0, z);
}

/// Faithful 1:1 port of `stock:2` voice strip 0 (lines `013..039`):
/// - 3-stage cascaded stereo biquad (`Bank-0[0..5]`, `Bank-1[3..8]`)
/// - `a64e`/`a68e`/`a6ce`/`a74e`/`a78e`/`a4ce`/`a50e`/`a54e`/`a58e`/`a5ce`/`a60e`/`a48e`/`a44e`
/// - `0x2303`/`0x2304` feedback state & `0x0301` indirect base (`f6` + `bic #0.00055`)
/// - `shr1` mono sum + `Bank-4[0x8480..0x8483]` 2×2 stereo send matrix
/// - `cmp`/`setflags` mute gate clearing `Bank-1[h6 + 0]`
pub fn build_k2_voice_strip() -> Kernel {
    build_kernel("k2_voice_strip", |k: &mut KernelBuilder| {
        let in_st = k.view_stereo(VOICE_IN).get(0);

        // Stage 1 (lines 013..016): Bank-0 `[3..5]` (A), Bank-1 `[6..8]` (B).
        let x1 = StereoSig::new(
            k.load_indexed(MemBank::Bank0, HReg::H6, 4),
            k.load_indexed(MemBank::Bank1, HReg::H6, 7),
        );
        let x2 = StereoSig::new(
            k.load_indexed(MemBank::Bank0, HReg::H6, 5),
            k.load_indexed(MemBank::Bank1, HReg::H6, 8),
        );
        let c68 = k.slot(C1_B1).get();
        let c6c = k.slot(C1_B2).get();
        let c64 = k.slot(C1_A1).get();

        let y = (x2 + x1 * c68).round();
        // `stock:2` bundle 015: `stidx r3, 5 | stb1idx_h6 r5, 8` execute pre-bundle (`y`).
        k.store_indexed(MemBank::Bank0, HReg::H6, 5, y.l());
        k.store_indexed(MemBank::Bank1, HReg::H6, 8, y.r());
        let y1 = (x1 * c6c - y).round();

        let s0 = StereoSig::new(
            k.load_indexed(MemBank::Bank0, HReg::H6, 3),
            k.load_indexed(MemBank::Bank1, HReg::H6, 6),
        );
        let s1 = (in_st * c64 + s0 * c64 + y1).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 3, in_st.l());
        k.store_indexed(MemBank::Bank1, HReg::H6, 6, in_st.r());

        // Stage 2 (lines 016..019): `a68e`/`a74e`/`a78e` + `0x2303`/`0x2304` feedback + `0x0301`.
        let b6 = StereoSig::new(
            k.load_indexed(MemBank::Bank6, HReg::H7, 4),
            k.load_indexed(MemBank::Bank6, HReg::H7, 6),
        );
        let fb = k.view_stereo(FB_STATE);
        fb.set(0, b6);
        let c74 = k.slot(C3_MID).get();
        let c78 = k.slot(C3_ROT).get();

        let s2_pre = (s1 * c68 + x1).round();
        // `stock:2` bundle 019: `stidx r2, 4 | stb1idx_h6 r4, 7` execute pre-bundle.
        k.store_indexed(MemBank::Bank0, HReg::H6, 4, s2_pre.l());
        k.store_indexed(MemBank::Bank1, HReg::H6, 7, s2_pre.r());
        // Bundle 019 is lane-ASYMMETRIC by design: `mac_p1 r0, r2, r7, r0`
        // (L: `s2_pre*c74 + in_a`) vs `ymacd r4, r7, r1` (R: `in_b + s2_pre*c74`).
        // Trees differ per lane, so this step stays explicit per channel.
        let s2 = StereoSig::new(
            (s2_pre.l() * c74 + in_st.l()).round(),
            (in_st.r() + s2_pre.r() * c74).round(),
        );
        let h7_base = k.add_h_mod512(c78, HReg::H7);
        k.slot(PAN_BASE).set(h7_base);

        // Stage 3 (lines 020..027): Bank-0 `[0..2]` (A), Bank-1 `[3..5]` (B).
        let c4c = k.slot(C2_A0).get();
        let c50 = k.slot(C2_A1).get();
        let c54 = k.slot(C2_A2).get();
        let c5c = k.slot(C2_B1).get(); // 0xa5ce: `t = z1 * c5c`
        let c58 = k.slot(C2_B2).get(); // 0xa58e: `x = t + x * c58`
        let c60 = k.slot(C2_G).get();
        let c48 = k.slot(C_GAIN_RATE).get();

        // `stock:2` bundle 020: `stidx r0, 0 | stb1idx_h6 r4, 3` execute pre-bundle (`s2`).
        let z0 = StereoSig::new(
            k.load_indexed(MemBank::Bank0, HReg::H6, 0),
            k.load_indexed(MemBank::Bank1, HReg::H6, 3),
        );
        k.store_indexed(MemBank::Bank0, HReg::H6, 0, s2.l());
        k.store_indexed(MemBank::Bank1, HReg::H6, 3, s2.r());
        let mut x = (s2 * c4c).round();
        x = (z0 * c50 + x).round();
        let z1 = StereoSig::new(
            k.load_indexed(MemBank::Bank0, HReg::H6, 1),
            k.load_indexed(MemBank::Bank1, HReg::H6, 4),
        );
        x = (z1 * c54 + x).round();

        let t = (z1 * c5c).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 1, x.l());
        k.store_indexed(MemBank::Bank1, HReg::H6, 4, x.r());

        let x = (t + x * c58).round();
        let z2 = StereoSig::new(
            k.load_indexed(MemBank::Bank0, HReg::H6, 2),
            k.load_indexed(MemBank::Bank1, HReg::H6, 5),
        );
        let x = (z2 * c60 + x).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 2, x.l());
        k.store_indexed(MemBank::Bank1, HReg::H6, 5, x.r());

        // Gain smoother (lines 025..028): `Bank-1[h6+2] += (B6[h7+8] - Bank-1[h6+2]) * a48e`.
        let g_prev = k.load_indexed(MemBank::Bank1, HReg::H6, 2);
        let g_tgt = k.load_indexed(MemBank::Bank6, HReg::H7, 8);
        let g_cur = (g_tgt * c48 - g_prev * c48 + g_prev).round();
        k.store_indexed(MemBank::Bank1, HReg::H6, 2, g_cur);

        let pan_idx = (h7_base + imm16(0.00055)).round();
        let g_pan = k.load_reg_indirect(MemBank::Bank6, pan_idx);
        let o = ((x * g_cur).round() * g_pan).round();

        // Output Bank-4 writeback (`a44e`), mono sum (`shr1` -> `0.5 * (oa + ob)`).
        let fb_ptr = k.slot(C_FB_PTR).get();
        k.set_hreg(HReg::H4, fb_ptr);
        let dst = StereoSig::new(
            k.load_indexed(MemBank::Bank4, HReg::H4, 0),
            k.load_indexed(MemBank::Bank4, HReg::H4, 1),
        );
        let sent = (dst + o).round();
        k.store_indexed(MemBank::Bank4, HReg::H4, 0, sent.l());
        k.store_indexed(MemBank::Bank4, HReg::H4, 1, sent.r());

        // Cross-feed + `0x8480..0x8483` 2×2 stereo send matrix (lines 031..038).
        let mono_ptr = k.add_h_mod512(imm16(0.08777), HReg::H7);
        let mono = ((o.l() + o.r()).round() * imm16(0.5)).round();
        k.store_reg_indirect(MemBank::Bank4, mono_ptr, mono);

        let fb_st = fb.get(0);
        let s_l = k.load_indexed(MemBank::Bank6, HReg::H7, 5);
        let s_r = k.load_indexed(MemBank::Bank6, HReg::H7, 7);
        // `mx_L = oa*s_l + ob*fb_r`, `mx_R = ob*fb_l + oa*s_r` (2×2 cross matrix).
        let mx = (o * StereoSig::new(s_l, fb_st.r())
            + o.swap() * StereoSig::new(fb_st.l(), s_r))
        .round();

        let send_a = k.load_indexed(MemBank::Bank6, HReg::H7, 2);
        let send_b = k.load_indexed(MemBank::Bank6, HReg::H7, 3);
        let m = k.view(SEND_MATRIX);
        m.set(0, (m.get(0) + mx.l() * send_a).round());
        m.set(1, (m.get(1) + mx.r() * send_a).round());
        m.set(2, (m.get(2) + mx.l() * send_b).round());
        m.set(3, (m.get(3) + mx.r() * send_b).round());

        // Mute gate (lines 037..039): clear `Bank-1[h6 + 0]` when `B6[h7 + 0] == 0`.
        let active = k.load_indexed(MemBank::Bank6, HReg::H7, 0);
        let zero_cond = active.eq(imm16(0.0));
        let z = imm16(0.0).round();
        k.store_indexed_if(zero_cond, MemBank::Bank1, HReg::H6, 0, z);
    })
}

/// Full semantic port of `stock:2` (DSP2 BASE voice strip + state zero + stereo mix tail).
pub fn build_k2_dsp2() -> Kernel {
    build_kernel("k2_dsp2", |k: &mut KernelBuilder| {
        // Select voice index from `h5` (`stock:2` lines 168..170: `h6 = h5 * 12`).
        let slot_idx = k.read_f5(0);
        let base_h6 = (slot_idx * imm16(12.0)).round();
        k.set_hreg(HReg::H6, base_h6);

        // Two stereo biquad strips (`013..039` and `057..084`).
        run_biquad_strip(k, true);
        run_biquad_strip(k, false);

        // Offset index using `f6` (`add_h_mod512`, live-verified DSP2 `rD + h7`).
        let off = k.add_h_mod512(imm16(0.0), HReg::H7);
        k.set_hreg(HReg::H7, off);

        // Zero-clear indexed Bank-0 (`0..5`) and Bank-1 (`0..8`) state (`171..176`).
        let z = imm16(0.0).round();
        for i in 0u8..6 {
            k.store_indexed(MemBank::Bank0, HReg::H6, i, z);
        }
        for i in 0u8..9 {
            k.store_indexed(MemBank::Bank1, HReg::H6, i, z);
        }

        // Stereo bus mix tail (`180..187`).
        let in_st = k.view_stereo(BUS_IN).get(0);
        let bus_acc = k.view_stereo(BUS_ACC);
        let acc_st = bus_acc.get(0);
        let pass_l = k.slot(PASS_IN).get();
        bus_acc.set(0, (in_st + acc_st).round());
        k.view_stereo(PASS_OUT).set(0, StereoSig::splat(pass_l));
    })
}
