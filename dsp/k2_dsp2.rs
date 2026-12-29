// Semantic eDSL port of stock DSP2 segment 2 (`stock:2`, `chan=2`, `adrs=0`, `190` insts / `883` hw).
//
// Source of truth: `mc-1r1/target/dsp-artifacts/disasm/seg2.s`.
// Hand-unrolled oracle builders (`build_k2_*_baseline`) live in
// `mc-1r1/dsp/baselines/k2_dsp2_baselines.rs`; the interpreter differential in
// `roland-plugout-reveng/sdk/bmc_edsl/tests/sugar_diff_k2.rs` proves the sugar
// ports and multi-block `Program` bit-exact.
//
// Structure of `stock:2` (`seg2.s`, 190 insts / 883 hw):
// - `005..012`: Bypass / direct-mix slot (`h4 = B5[h5+14]`, `B4[ldf[a44e]+0..1] += B4[h4+0..1]`)
// - `013..040`: Voice Strip 0 (3-stage stereo biquad + gain smoother + Bank-4 writeback +
//   `shr1` mono sum + 2×2 send matrix + mute gate + `r6,r7` fade output)
// - `041..056`: Conditional Fade / Mute-Notify Block 0 (`r6=r7=0`, mailbox `[a009]/[a00a]` notify)
// - `057..085`: Voice Strip 1 (same 3-stage stereo biquad + extra indirect Bank-4 send bus)
// - `086..108`: Conditional Fade / Mute-Notify Block 1 (clears send bus + same notify logic)
// - `109..126`: Voice Strip 2 (dry / no-biquad strip: scales by pan, writes send bus, mute gate)
// - `127..149`: Conditional Fade / Mute-Notify Block 2 (identical to Block 1)
// - `150..166`: Frame epilogue (`call mix_tail`, guarded `[a00c] != 0` reset via `zero_clear`,
//   heartbeat `[a008] = [e043]`)
// - `168..179`: Subroutine `zero_clear` (`h6 = h5 * 12`, `B0[h6+0..5]=0`, `B1[h6+0]=0x00040000`,
//   `B1[h6+1..8]=0`)
// - `180..189`: Subroutine `mix_tail` (`85fe..85ff += 81fe..81ff`, `85fc..85fd = 81fc`,
//   `a400..a403 <- ldreg_b0/b1[a404..a407]`)
//
// Silicon-verified DSP2 semantics used here:
// - `f5 rD, -r1` (`read_f5(9)`): reads `h5` (voice/slot index scaled by `0x00040000` per slot).
// - `f6 rD, -r7` (`add_h_mod512`): adds `h7` to `rD` (`rD <- rD + h7`).
// - `stb1idx_h6`/`ldb1idx_h6` and `stb4idx_h4`/`ldb4idx_h4`: native indexed Bank-1/Bank-4 access.

use bmc_edsl::combinators::dot2_stereo;
use bmc_edsl::edsl::{build_kernel, imm16, KernelBuilder};
use bmc_edsl::ir::{HReg, Kernel, MemBank};
use bmc_edsl::mc101_layout::{
    DPC_SHUTTLE_DST, DPC_SHUTTLE_SRC, MXM_BUS_IN, MXM_BUS_OUT, MXM_BUS_PASS_IN,
    MXM_BUS_PASS_OUT, VOICE_IN,
};
use bmc_edsl::program::Program;
use bmc_edsl::stereo::{Cells, StereoCells, StereoIndexedView, StereoSig};

// =============================================================================
// Segment layout table (cross-segment cells from `bmc_edsl::mc101_layout`)
// =============================================================================

/// Stereo bus mix tail accumulator pair + mono pass fan-out (`stock:2` 180..187).
pub const BUS_IN: StereoCells = MXM_BUS_IN;
pub const BUS_ACC: StereoCells = MXM_BUS_OUT;
pub const PASS_IN: u16 = MXM_BUS_PASS_IN;
pub const PASS_OUT: StereoCells = MXM_BUS_PASS_OUT; // 85fc + 85fd
/// Indirect register shuttle: indices `a404..a407`, destinations `a400..a403`.
pub const SHUTTLE_DST: Cells = DPC_SHUTTLE_DST;
pub const SHUTTLE_SRC: Cells = DPC_SHUTTLE_SRC;
/// Stage-2 feedback coefficient pair (state, `stock:2` 016..019).
pub const FB_STATE: StereoCells = StereoCells::pair(0x2303);
/// Inter-strip stereo handoff (`r6, r7` across `039 -> 057 -> 084 -> 109 -> 125`).
pub const STAGE_BUS: StereoCells = StereoCells::pair(0x2305);
/// 2×2 stereo send matrix cells (`stock:2` 031..038).
pub const SEND_MATRIX: Cells = Cells::at(0x8480, 4);
/// Indirect pan base written by `f6` (`stock:2` 019).
pub const PAN_BASE: u16 = 0x0301;

// Mailbox & frame-epilogue cells (`stock:2` 050..055, 156..165).
pub const MAILBOX_HEARTBEAT: u16 = 0xa008;
pub const MAILBOX_MUTE_SLOT: u16 = 0xa009;
pub const MAILBOX_MUTE_FLAG: u16 = 0xa00a;
pub const MAILBOX_RESET_SLOT: u16 = 0xa00b;
pub const MAILBOX_RESET_REQ: u16 = 0xa00c;
pub const RESET_CLEAR_SRC: u16 = 0xe000;
pub const HEARTBEAT_SRC: u16 = 0xe043;

// Fixed Q14 index/flag constants (exact 16-bit immediates in `seg2.s`).
/// `0x0004_0000` (`6.103515625e-5`): index +1, active flag `1`, mailbox busy flag.
pub const IDX_ONE: f64 = 1.0 / 16384.0;
/// `0x0008_0000` (`1.220703125e-4`): mute-notified flag written to `B1[h6+1]`.
pub const MUTE_NOTIFIED: f64 = 2.0 / 16384.0;
/// `0x0024_0000` (`0.00054931640625`, `seg2.s` `#0.00055`): pan gain offset.
pub const PAN_OFFSET: f64 = 9.0 / 16384.0;
/// `0x0028_0000` (`0.0006103515625`, `seg2.s` `#0.0006104`): send-bus pointer offset.
pub const SEND_PTR_OFFSET: f64 = 10.0 / 16384.0;
/// `0x1678_0000` (`0.0877685546875`, `seg2.s` `#0.08777`): mono writeback offset.
pub const MONO_PTR_OFFSET: f64 = 1438.0 / 16384.0;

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

// =============================================================================
// Shared building blocks (`seg2.s` 1:1 helpers)
// =============================================================================

/// Bypass / direct-mix slot (`stock:2` lines `005..012`):
/// `h4 = B5[h5+14]`; read `B4[h4+0..1]`; `h4 = ldf[a44e]`; `B4[h4+0..1] += r0,r1`.
fn emit_bypass_slot(k: &mut KernelBuilder) {
    let b4_h4 = StereoIndexedView::new(MemBank::Bank4, MemBank::Bank4, HReg::H4, 0, 1);
    let src_ptr = k.load_indexed(MemBank::Bank5, HReg::H5, 14);
    k.set_hreg(HReg::H4, src_ptr);
    let in_st = b4_h4.get(k, 0);

    let fb_ptr = k.slot(C_FB_PTR).get();
    k.set_hreg(HReg::H4, fb_ptr);
    let dst = b4_h4.get(k, 0);
    b4_h4.set(k, 0, (dst + in_st).round());
}

/// Shared mute gate + next-stage fade output (`stock:2` lines `035..039`, `080..084`, `121..125`):
/// - Loads `active = B6[h7+0]` BEFORE updating `h7 = B5[h5+14]`.
/// - Mute gate: clears `B1[h6+0] = 0` when `active == 0`.
/// - Fade output (`r6, r7`): `fade = active * (2 - active)`, `next_st = B4[h7+0..1] * fade`.
fn emit_mute_gate_and_fade(k: &mut KernelBuilder) -> StereoSig {
    let b4_h7 = StereoIndexedView::new(MemBank::Bank4, MemBank::Bank4, HReg::H7, 0, 1);
    let active = k.load_indexed(MemBank::Bank6, HReg::H7, 0);
    let next_ptr = k.load_indexed(MemBank::Bank5, HReg::H5, 14);
    k.set_hreg(HReg::H7, next_ptr);

    let zero_cond = active.eq(imm16(0.0));
    k.store_indexed_if(zero_cond, MemBank::Bank1, HReg::H6, 0, imm16(0.0));

    let fade = (active * imm16(2.0) - active * active).round();
    let next_in = b4_h7.get(k, 0);
    (next_in * fade).round()
}

/// Active path of Voice Strip 0 (`013..040`, `with_send_bus = false`) and
/// Voice Strip 1 (`057..085`, `with_send_bus = true`):
/// - 3-stage cascaded stereo biquad (`Bank-0[h6+0..5]` L, `Bank-1[h6+3..8]` R)
/// - `0x2303`/`0x2304` feedback state & `0x0301` indirect base (`f6` + `PAN_OFFSET`)
/// - Gain smoother (`Bank-1[h6+2]`), optional indirect Bank-4 send bus (`070..074`),
///   Bank-4 writeback (`a44e`), `.shr(1)` mono sum, and `0x8480..0x8483` 2×2 send matrix
/// - Mute gate + `r6, r7` fade output (`035..039` / `080..084`)
fn emit_biquad_voice_strip(
    k: &mut KernelBuilder,
    in_st: StereoSig,
    with_send_bus: bool,
) -> StereoSig {
    let b01 = StereoIndexedView::new(MemBank::Bank0, MemBank::Bank1, HReg::H6, 0, 3);
    let b6_even = StereoIndexedView::new(MemBank::Bank6, MemBank::Bank6, HReg::H7, 4, 6);
    let b4_h4 = StereoIndexedView::new(MemBank::Bank4, MemBank::Bank4, HReg::H4, 0, 1);

    // Stage 1 (lines 013..016): Bank-0 `[3..5]` (L), Bank-1 `[6..8]` (R).
    let x1 = b01.get(k, 4);
    let x2 = b01.get(k, 5);
    let c68 = k.slot(C1_B1).get();
    let c6c = k.slot(C1_B2).get();
    let c64 = k.slot(C1_A1).get();

    let y = (x2 + x1 * c68).round();
    b01.set(k, 5, y);
    let y1 = (x1 * c6c - y).round();

    let s0 = b01.get(k, 3);
    let s1 = (dot2_stereo(in_st, c64, s0, c64) + y1).round();
    b01.set(k, 3, in_st);

    // Stage 2 (lines 016..019): `a68e`/`a74e`/`a78e` + `0x2303`/`0x2304` feedback + `0x0301`.
    let b6 = b6_even.get(k, 0); // B6[h7+4] (L), B6[h7+6] (R)
    let fb = k.view_stereo(FB_STATE);
    fb.set(0, b6);
    let c74 = k.slot(C3_MID).get();
    let c78 = k.slot(C3_ROT).get();

    let s2_pre = (s1 * c68 + x1).round();
    b01.set(k, 4, s2_pre);
    let s2 = (s2_pre * c74 + in_st).round();
    let h7_base = k.add_h_mod512(c78, HReg::H7);
    k.slot(PAN_BASE).set(h7_base);

    // Stage 3 (lines 020..027): Bank-0 `[0..2]` (L), Bank-1 `[3..5]` (R).
    let c4c = k.slot(C2_A0).get();
    let c50 = k.slot(C2_A1).get();
    let c54 = k.slot(C2_A2).get();
    let c5c = k.slot(C2_B1).get();
    let c58 = k.slot(C2_B2).get();
    let c60 = k.slot(C2_G).get();
    let c48 = k.slot(C_GAIN_RATE).get();

    let z0 = b01.get(k, 0);
    b01.set(k, 0, s2);
    let mut x = (s2 * c4c).round();
    x = (z0 * c50 + x).round();
    let z1 = b01.get(k, 1);
    x = (z1 * c54 + x).round();

    let t = (z1 * c5c).round();
    b01.set(k, 1, x);

    let x = (t + x * c58).round();
    let z2 = b01.get(k, 2);
    let x = (z2 * c60 + x).round();
    b01.set(k, 2, x);

    // Gain smoother (lines 025..028): `B1[h6+2] += (B6[h7+8] - B1[h6+2]) * a48e`.
    let g_prev = k.load_indexed(MemBank::Bank1, HReg::H6, 2);
    let g_tgt = k.load_indexed(MemBank::Bank6, HReg::H7, 8);
    let g_cur = (g_tgt * c48 - g_prev * c48 + g_prev).round();
    k.store_indexed(MemBank::Bank1, HReg::H6, 2, g_cur);

    let pan_idx = (h7_base + imm16(PAN_OFFSET)).round();
    let g_pan = k.load_reg_indirect(MemBank::Bank6, pan_idx);
    let o = ((x * g_cur).round() * g_pan).round();

    // Strip 1 extra indirect Bank-4 send bus (`070..074`):
    // `r4 = B6[h7_base + SEND_PTR_OFFSET]`, `B4[r4+0..1] = o`.
    if with_send_bus {
        let send_idx = (h7_base + imm16(SEND_PTR_OFFSET)).round();
        let send_ptr_l = k.load_reg_indirect(MemBank::Bank6, send_idx);
        let send_ptr_r = (send_ptr_l + imm16(IDX_ONE)).round();
        k.store_reg_indirect(MemBank::Bank4, send_ptr_l, o.l());
        k.store_reg_indirect(MemBank::Bank4, send_ptr_r, o.r());
    }

    // Output Bank-4 writeback (`a44e`).
    let fb_ptr = k.slot(C_FB_PTR).get();
    k.set_hreg(HReg::H4, fb_ptr);
    let dst = b4_h4.get(k, 0);
    b4_h4.set(k, 0, (dst + o).round());

    // Mono sum (`031..033`: `shr1 r6, r6, 1`).
    let mono_ptr = k.add_h_mod512(imm16(MONO_PTR_OFFSET), HReg::H7);
    let mono = (o.l() + o.r()).round().shr(1);
    k.store_reg_indirect(MemBank::Bank4, mono_ptr, mono);

    // Cross-feed + `0x8480..0x8483` 2×2 stereo send matrix (`031..038`).
    // `mx_L = oa*B6[h7+5] + ob*fb_r`, `mx_R = ob*fb_l + oa*B6[h7+7]`.
    let fb_st = fb.get(0);
    let s_diag = b6_even.get(k, 1); // B6[h7+5] (L), B6[h7+7] (R)
    let mx = (o * StereoSig::new(s_diag.l(), fb_st.l())
        + o.swap() * StereoSig::new(fb_st.r(), s_diag.r()))
    .round();

    let send_a = k.load_indexed(MemBank::Bank6, HReg::H7, 2);
    let send_b = k.load_indexed(MemBank::Bank6, HReg::H7, 3);
    let m = k.view_stereo(StereoCells::interleaved(SEND_MATRIX.base, 2));
    m.set(0, (m.get(0) + mx * send_a).round());
    m.set(1, (m.get(1) + mx * send_b).round());

    emit_mute_gate_and_fade(k)
}

/// Active path of Voice Strip 2 (`stock:2` lines `109..126`, dry / no-biquad strip):
/// scales input by `B6[h7 + a78e + PAN_OFFSET]`, writes to `B4[B6[h7 + a78e + SEND_PTR_OFFSET]+0..1]`,
/// then runs the shared mute gate + `r6, r7` fade output.
fn emit_dry_voice_strip(k: &mut KernelBuilder, in_st: StereoSig) -> StereoSig {
    let c78 = k.slot(C3_ROT).get();
    let h7_base = k.add_h_mod512(c78, HReg::H7);
    let pan_idx = (h7_base + imm16(PAN_OFFSET)).round();
    let g_pan = k.load_reg_indirect(MemBank::Bank6, pan_idx);
    let o = (in_st * g_pan).round();

    let send_idx = (h7_base + imm16(SEND_PTR_OFFSET)).round();
    let send_ptr_l = k.load_reg_indirect(MemBank::Bank6, send_idx);
    let send_ptr_r = (send_ptr_l + imm16(IDX_ONE)).round();
    k.store_reg_indirect(MemBank::Bank4, send_ptr_l, o.l());
    k.store_reg_indirect(MemBank::Bank4, send_ptr_r, o.r());

    emit_mute_gate_and_fade(k)
}

/// Conditional Fade / Mute-Notify Block:
/// - Block 0 (`041..056`, `clear_send_bus = false`)
/// - Block 1 (`086..108`, `clear_send_bus = true`) and Block 2 (`127..149`, `clear_send_bus = true`)
fn emit_mute_notify_block(k: &mut KernelBuilder, clear_send_bus: bool) {
    let b4_h4 = StereoIndexedView::new(MemBank::Bank4, MemBank::Bank4, HReg::H4, 0, 1);
    let slot_ptr = k.load_indexed(MemBank::Bank5, HReg::H5, 14);
    k.set_hreg(HReg::H4, slot_ptr);
    let _ = b4_h4.get(k, 0);

    if clear_send_bus {
        let c78 = k.slot(C3_ROT).get();
        let send_off = (imm16(SEND_PTR_OFFSET) + c78).round();
        let send_idx = k.add_h_mod512(send_off, HReg::H7);
        let send_ptr = k.load_reg_indirect(MemBank::Bank6, send_idx);
        k.set_hreg(HReg::H4, send_ptr);
        b4_h4.set(k, 0, StereoSig::splat(imm16(0.0)));
    }

    // Muted stage outputs `r6 = 0, r7 = 0`.
    k.view_stereo(STAGE_BUS).set(0, StereoSig::splat(imm16(0.0)));

    // If `B1[h6+1] == 0` (not notified) and `[a00a] == 0` (mailbox free):
    // `[a009] = h5`, `[a00a] = 0x0004`, `B1[h6+1] = 0x0008`.
    let notified = k.load_indexed(MemBank::Bank1, HReg::H6, 1);
    k.branch(
        notified.eq(imm16(0.0)),
        move |k| {
            let mb_busy = k.slot(MAILBOX_MUTE_FLAG).get();
            k.branch(
                mb_busy.eq(imm16(0.0)),
                move |k| {
                    let slot_idx = k.read_f5(9);
                    k.slot(MAILBOX_MUTE_SLOT).set(slot_idx);
                    k.slot(MAILBOX_MUTE_FLAG).set(imm16(IDX_ONE));
                    k.store_indexed(MemBank::Bank1, HReg::H6, 1, imm16(MUTE_NOTIFIED));
                },
                |_| {},
            );
        },
        |_| {},
    );
}

/// Subroutine `zero_clear` (`stock:2` lines `168..179`):
/// `h6 = h5 * 12`; clears `B0[h6+0..5] = 0`, sets `B1[h6+0] = 0x00040000`
/// (active flag `1`, NOT `0`), and clears `B1[h6+1..8] = 0`.
fn emit_zero_clear(k: &mut KernelBuilder) {
    let slot_idx = k.read_f5(9);
    let base_h6 = (slot_idx * imm16(12.0)).round();
    k.set_hreg(HReg::H6, base_h6);

    let z = imm16(0.0);
    k.clear_run(MemBank::Bank0, HReg::H6, 6, z);
    k.store_indexed(MemBank::Bank1, HReg::H6, 0, imm16(IDX_ONE));
    for i in 1u8..9 {
        k.store_indexed(MemBank::Bank1, HReg::H6, i, z);
    }
}

/// Subroutine `mix_tail` (`stock:2` lines `180..189`):
/// `85fe..85ff += 81fe..81ff`, `85fc..85fd = 81fc`, `a400..a403 <- ldreg_b0/b1[a404..a407]`.
fn emit_mix_tail(k: &mut KernelBuilder) {
    let bus_in = k.view_stereo(BUS_IN);
    let bus_acc = k.view_stereo(BUS_ACC);
    let pass_out = k.view_stereo(PASS_OUT);

    let in_st = bus_in.get(0);
    let acc_st = bus_acc.get(0);
    let pass_l = k.slot(PASS_IN).get();

    bus_acc.set(0, (in_st + acc_st).round());
    pass_out.set(0, StereoSig::splat(pass_l));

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

/// Main frame body shared between `build_k2_dsp2()` (inlined subs) and
/// `build_k2_program()` (outlined `call`s to `mix_tail` and `zero_clear`).
fn emit_k2_frame_body(
    k: &mut KernelBuilder,
    invoke_mix_tail: impl FnOnce(&mut KernelBuilder),
    invoke_zero_clear: impl FnOnce(&mut KernelBuilder) + 'static,
) {
    // 005..012: Bypass / direct-mix slot.
    emit_bypass_slot(k);

    // 013..056: Voice Strip 0 (branched on `B1[h6+0] > 0` vs Mute-Notify Block 0).
    let active0 = k.load_indexed(MemBank::Bank1, HReg::H6, 0);
    k.branch(
        active0.gt(imm16(0.0)),
        move |k| {
            let in_st = k.view_stereo(VOICE_IN).get(0);
            let next_st = emit_biquad_voice_strip(k, in_st, false);
            k.view_stereo(STAGE_BUS).set(0, next_st);
        },
        move |k| {
            emit_mute_notify_block(k, false);
        },
    );

    // 057..108: Voice Strip 1 (+ indirect Bank-4 send bus, branched vs Block 1).
    let active1 = k.load_indexed(MemBank::Bank1, HReg::H6, 0);
    k.branch(
        active1.gt(imm16(0.0)),
        move |k| {
            let in_st = k.view_stereo(STAGE_BUS).get(0);
            let next_st = emit_biquad_voice_strip(k, in_st, true);
            k.view_stereo(STAGE_BUS).set(0, next_st);
        },
        move |k| {
            emit_mute_notify_block(k, true);
        },
    );

    // 109..149: Voice Strip 2 (dry / no-biquad strip, branched vs Block 2).
    let active2 = k.load_indexed(MemBank::Bank1, HReg::H6, 0);
    k.branch(
        active2.gt(imm16(0.0)),
        move |k| {
            let in_st = k.view_stereo(STAGE_BUS).get(0);
            let next_st = emit_dry_voice_strip(k, in_st);
            k.view_stereo(STAGE_BUS).set(0, next_st);
        },
        move |k| {
            emit_mute_notify_block(k, true);
        },
    );

    // 150..166: Frame epilogue (`mix_tail`, guarded reset `zero_clear`, heartbeat).
    invoke_mix_tail(k);

    let reset_req = k.slot(MAILBOX_RESET_REQ).get();
    k.branch(
        reset_req.ne(imm16(0.0)),
        move |k| {
            let reset_slot = k.slot(MAILBOX_RESET_SLOT).get();
            k.set_hreg(HReg::H5, reset_slot);
            invoke_zero_clear(k);
            let clear_val = k.slot(RESET_CLEAR_SRC).get();
            k.slot(MAILBOX_RESET_REQ).set(clear_val);
        },
        |_| {},
    );

    let hb = k.slot(HEARTBEAT_SRC).get();
    k.slot(MAILBOX_HEARTBEAT).set(hb);
}

// =============================================================================
// Public builders
// =============================================================================

/// Core stereo bus mix tail (`stock:2` lines `180..189`), kept as a standalone
/// kernel builder so it can be verified bit-for-bit on DSP2 independently.
pub fn build_k2_mix_tail() -> Kernel {
    build_kernel("k2_mix_tail", emit_mix_tail)
}

/// Faithful 1:1 port of `stock:2` Voice Strip 0 active path (`013..040`).
pub fn build_k2_voice_strip() -> Kernel {
    build_kernel("k2_voice_strip", |k: &mut KernelBuilder| {
        let in_st = k.view_stereo(VOICE_IN).get(0);
        let next_st = emit_biquad_voice_strip(k, in_st, false);
        k.view_stereo(STAGE_BUS).set(0, next_st);
    })
}

/// Single-kernel semantic port of `stock:2` (full faithful topology with
/// `mix_tail` and `zero_clear` inlined, for single-kernel `dsp-build` / tests).
pub fn build_k2_dsp2() -> Kernel {
    build_kernel("k2_dsp2", |k: &mut KernelBuilder| {
        emit_k2_frame_body(k, emit_mix_tail, emit_zero_clear);
    })
}

/// Full multi-block `Program` port of `stock:2` (DSP2, 190 insts / 883 hw)
/// with outlined `zero_clear` (`168..179`) and `mix_tail` (`180..189`) subroutines.
pub fn build_k2_program() -> Program {
    let mut prog = Program::new("k2_dsp2");
    let zero_clear = prog.define_sub("zero_clear", emit_zero_clear);
    let mix_tail = prog.define_sub("mix_tail", emit_mix_tail);

    prog.set_main(move |k: &mut KernelBuilder| {
        emit_k2_frame_body(
            k,
            |k| k.call(&mix_tail),
            move |k| k.call(&zero_clear),
        );
    });

    prog
}
