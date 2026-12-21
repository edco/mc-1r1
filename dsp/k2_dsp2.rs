//! Semantic eDSL port of stock DSP2 segment 2 (`stock:2`, `chan=2`, `adrs=0`, `883` hw).
//!
//! Structure of `stock:2` (`mc-1r1/docs/kernels/stock2_disasm.txt`):
//! - Lines `005..039`: voice strip 0 (dual stereo biquads + gain/pan + Bank-4 writeback + mute gate)
//! - Lines `041..056`: conditional parameter/state fade block (omits scheduler-owned `cond`/`raw`)
//! - Lines `057..084`: voice strip 1 (same dual stereo biquad topology)
//! - Lines `086..108`, `127..149`: conditional parameter/state fade blocks
//! - Lines `168..176`: indexed voice state zero-clear (`h6 = h5 * 12`, Bank-0 `0..5`, Bank-1 `0..8`)
//! - Lines `180..187`: stereo bus mix tail (`85fe += 81fe`, `85ff += 81ff`, `85fc/fd = 81fc`, `a400..a403`)
//!
//! Silicon-verified DSP2 semantics used here:
//! - `f5 rD, -r1` (`read_f5`): reads `h5` (voice/slot index scaled by `0x00040000` per slot).
//! - `f6 rD, -r7` (`add_h_mod512`): adds `h7` to `rD` (`rD <- rD + h7`).
//! - `stb1idx_h6`/`ldb1idx_h6` and `stb4idx_h4`/`ldb4idx_h4`: native indexed Bank-1/Bank-4 access.

use bmc_edsl::edsl::{build_kernel, imm16, KernelBuilder};
use bmc_edsl::ir::{HReg, Kernel, MemBank};

/// Core stereo bus mix tail (`stock:2` lines `180..187`), kept as a standalone
/// kernel builder so it can be verified bit-for-bit on DSP2 independently of
/// slot-scheduler `cond` bookends.
pub fn build_k2_mix_tail() -> Kernel {
    build_kernel("k2_mix_tail", |k: &mut KernelBuilder| {
        let in_l = k.slot(0x81fe).get();
        let acc_l = k.slot(0x85fe).get();
        let in_r = k.slot(0x81ff).get();
        let acc_r = k.slot(0x85ff).get();
        let pass_l = k.slot(0x81fc).get();

        // `stock:2` lines 182..187: `85fe += 81fe`, `85ff += 81ff`, `85fc/85fd <- 81fc`.
        k.slot(0x85fe).set((in_l + acc_l).round());
        k.slot(0x85ff).set((in_r + acc_r).round());
        k.slot(0x85fc).set(pass_l);
        k.slot(0x85fd).set(pass_l);

        // `a400..a403 <- ldreg_b0/b1` (indexed by `a404..a407`).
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

/// One stereo dual-biquad voice strip (`stock:2` lines `013..039` / `057..084`)
/// operating on the currently selected `h4` (Bank-4 MXM), `h6` (Bank-0/1 state),
/// and `h7` (Bank-6 coeff) base pointers.
fn run_biquad_strip(k: &mut KernelBuilder, with_post_gain: bool) {
    // Load stereo input pair from Bank-4 (`h4 + 0`, `h4 + 1`) and sum feedback buffer.
    let fb_ptr = k.slot(0xa44e).get();
    k.set_hreg(HReg::H4, fb_ptr);
    let in_a = k.load_indexed(MemBank::Bank4, HReg::H4, 0);
    let in_b = k.load_indexed(MemBank::Bank4, HReg::H4, 1);

    // First biquad section: state in Bank-0 `[3..5]` (A) and Bank-1 `[6..8]` (B).
    let a_x1 = k.load_indexed(MemBank::Bank0, HReg::H6, 4);
    let a_x2 = k.load_indexed(MemBank::Bank0, HReg::H6, 5);
    let b_x1 = k.load_indexed(MemBank::Bank1, HReg::H6, 7);
    let b_x2 = k.load_indexed(MemBank::Bank1, HReg::H6, 8);
    let c_b1 = k.slot(0xa68e).get();
    let c_b2 = k.slot(0xa6ce).get();
    let c_a1 = k.slot(0xa64e).get();

    let mut ya = (a_x2 + a_x1 * c_b1).round();
    let mut yb = (b_x2 + b_x1 * c_b1).round();
    let a_s0 = k.load_indexed(MemBank::Bank0, HReg::H6, 3);
    let b_s0 = k.load_indexed(MemBank::Bank1, HReg::H6, 6);
    ya = (ya - a_x1 * c_b2).round();
    yb = (yb - b_x1 * c_b2).round();
    k.store_indexed(MemBank::Bank0, HReg::H6, 5, ya);
    k.store_indexed(MemBank::Bank1, HReg::H6, 8, yb);

    let y0a = (in_a * c_a1 + a_s0 * c_a1 + ya).round();
    let y0b = (in_b * c_a1 + b_s0 * c_a1 + yb).round();
    k.store_indexed(MemBank::Bank0, HReg::H6, 3, in_a);
    k.store_indexed(MemBank::Bank1, HReg::H6, 6, in_b);
    k.store_indexed(MemBank::Bank0, HReg::H6, 4, y0a);
    k.store_indexed(MemBank::Bank1, HReg::H6, 7, y0b);

    // Second biquad section: state in Bank-0 `[0..2]` (A) and Bank-1 `[3..5]` (B).
    let c2_a0 = k.slot(0xa4ce).get();
    let c2_a1 = k.slot(0xa50e).get();
    let c2_a2 = k.slot(0xa54e).get();
    let c2_b1 = k.slot(0xa5ce).get();
    let c2_b2 = k.slot(0xa58e).get();
    let c2_g = k.slot(0xa60e).get();

    let s2a_0 = k.load_indexed(MemBank::Bank0, HReg::H6, 0);
    let s2a_1 = k.load_indexed(MemBank::Bank0, HReg::H6, 1);
    let s2a_2 = k.load_indexed(MemBank::Bank0, HReg::H6, 2);
    let s2b_0 = k.load_indexed(MemBank::Bank1, HReg::H6, 3);
    let s2b_1 = k.load_indexed(MemBank::Bank1, HReg::H6, 4);
    let s2b_2 = k.load_indexed(MemBank::Bank1, HReg::H6, 5);

    let w2a = (y0a * c2_a0 + s2a_0 * c2_a1 + s2a_1 * c2_a2).round();
    let w2b = (y0b * c2_a0 + s2b_0 * c2_a1 + s2b_1 * c2_a2).round();
    k.store_indexed(MemBank::Bank0, HReg::H6, 0, w2a);
    k.store_indexed(MemBank::Bank1, HReg::H6, 3, w2b);
    let out_a0 = (w2a * c2_b1 + s2a_1 * c2_b2 + s2a_2 * c2_g).round();
    let out_b0 = (w2b * c2_b1 + s2b_1 * c2_b2 + s2b_2 * c2_g).round();
    k.store_indexed(MemBank::Bank0, HReg::H6, 1, w2a);
    k.store_indexed(MemBank::Bank1, HReg::H6, 4, w2b);
    k.store_indexed(MemBank::Bank0, HReg::H6, 2, out_a0);
    k.store_indexed(MemBank::Bank1, HReg::H6, 5, out_b0);

    // Output gain + Bank-4 send/writeback.
    let g_idx = k.load_indexed(MemBank::Bank6, HReg::H7, 8);
    let gain = if with_post_gain {
        (out_a0 + g_idx * k.slot(0xa48e).get()).round()
    } else {
        g_idx
    };
    let oa = (out_a0 * gain).round();
    let ob = (out_b0 * gain).round();
    k.store_indexed(MemBank::Bank1, HReg::H6, 2, gain);

    let dst_l = k.load_indexed(MemBank::Bank4, HReg::H4, 0);
    let dst_r = k.load_indexed(MemBank::Bank4, HReg::H4, 1);
    k.store_indexed(MemBank::Bank4, HReg::H4, 0, (dst_l + oa).round());
    k.store_indexed(MemBank::Bank4, HReg::H4, 1, (dst_r + ob).round());

    // Mute/zero-check via `cmp` + `setflags` on `Bank1[h6 + 0]` (`stock:2` lines 037..039).
    let active = k.load_indexed(MemBank::Bank6, HReg::H7, 0);
    let zero_cond = active.eq(imm16(0.0));
    let z = imm16(0.0).round();
    k.store_indexed_if(zero_cond, MemBank::Bank1, HReg::H6, 0, z);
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
        let in_l = k.slot(0x81fe).get();
        let acc_l = k.slot(0x85fe).get();
        let in_r = k.slot(0x81ff).get();
        let acc_r = k.slot(0x85ff).get();
        let pass_l = k.slot(0x81fc).get();
        k.slot(0x85fe).set((in_l + acc_l).round());
        k.slot(0x85ff).set((in_r + acc_r).round());
        k.slot(0x85fc).set(pass_l);
        k.slot(0x85fd).set(pass_l);
    })
}

#[allow(dead_code)]
fn main() {
    let k = build_k2_dsp2();
    println!("k2_dsp2: {} blocks, {} insts", k.blocks.len(), k.blocks.iter().map(|b| b.insts.len()).sum::<usize>());
}
