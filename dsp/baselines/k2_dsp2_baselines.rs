// Baseline (oracle) builders for the k2 segment — the verbatim hand-unrolled
// bodies the sugar ports are proven bit-exact against
// (`bmc_edsl/tests/sugar_diff_k2.rs`, `stereo_shape_census.rs`). Kept out of
// the semantic segment file per the segment convention.

use bmc_edsl::prelude::*;

// =============================================================================
// Original hand-unrolled bodies (differential-test oracles)
// =============================================================================

pub fn build_k2_mix_tail_baseline() -> Kernel {
    build_kernel("k2_mix_tail_baseline", |k: &mut KernelBuilder| {
        let in_l = k.slot(0x81fe).get();
        let acc_l = k.slot(0x85fe).get();
        let in_r = k.slot(0x81ff).get();
        let acc_r = k.slot(0x85ff).get();
        let pass_l = k.slot(0x81fc).get();

        k.slot(0x85fe).set((in_l + acc_l).round());
        k.slot(0x85ff).set((in_r + acc_r).round());
        k.slot(0x85fc).set(pass_l);
        k.slot(0x85fd).set(pass_l);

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

fn run_biquad_strip_baseline(k: &mut KernelBuilder, with_post_gain: bool) {
    let fb_ptr = k.slot(0xa44e).get();
    k.set_hreg(HReg::H4, fb_ptr);
    let in_a = k.load_indexed(MemBank::Bank4, HReg::H4, 0);
    let in_b = k.load_indexed(MemBank::Bank4, HReg::H4, 1);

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

    let active = k.load_indexed(MemBank::Bank6, HReg::H7, 0);
    let zero_cond = active.eq(imm16(0.0));
    let z = imm16(0.0).round();
    k.store_indexed_if(zero_cond, MemBank::Bank1, HReg::H6, 0, z);
}

pub fn build_k2_voice_strip_baseline() -> Kernel {
    build_kernel("k2_voice_strip_baseline", |k: &mut KernelBuilder| {
        let in_a = k.slot(0x2030).get();
        let in_b = k.slot(0x2031).get();

        let a_x1 = k.load_indexed(MemBank::Bank0, HReg::H6, 4);
        let a_x2 = k.load_indexed(MemBank::Bank0, HReg::H6, 5);
        let b_x1 = k.load_indexed(MemBank::Bank1, HReg::H6, 7);
        let b_x2 = k.load_indexed(MemBank::Bank1, HReg::H6, 8);
        let c68 = k.slot(0xa68e).get();
        let c6c = k.slot(0xa6ce).get();
        let c64 = k.slot(0xa64e).get();

        let ya0 = (a_x2 + a_x1 * c68).round();
        let yb0 = (b_x2 + b_x1 * c68).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 5, ya0);
        k.store_indexed(MemBank::Bank1, HReg::H6, 8, yb0);
        let ya1 = (a_x1 * c6c - ya0).round();
        let yb1 = (b_x1 * c6c - yb0).round();

        let a_s0 = k.load_indexed(MemBank::Bank0, HReg::H6, 3);
        let b_s0 = k.load_indexed(MemBank::Bank1, HReg::H6, 6);
        let s1_a = (in_a * c64 + a_s0 * c64 + ya1).round();
        let s1_b = (in_b * c64 + b_s0 * c64 + yb1).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 3, in_a);
        k.store_indexed(MemBank::Bank1, HReg::H6, 6, in_b);

        let b6_4 = k.load_indexed(MemBank::Bank6, HReg::H7, 4);
        let b6_6 = k.load_indexed(MemBank::Bank6, HReg::H7, 6);
        let c74 = k.slot(0xa74e).get();
        let c78 = k.slot(0xa78e).get();
        k.slot(0x2303).set(b6_4);
        k.slot(0x2304).set(b6_6);

        let s2_a_pre = (s1_a * c68 + a_x1).round();
        let s2_b_pre = (s1_b * c68 + b_x1).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 4, s2_a_pre);
        k.store_indexed(MemBank::Bank1, HReg::H6, 7, s2_b_pre);
        let s2_a = (s2_a_pre * c74 + in_a).round();
        let s2_b = (in_b + s2_b_pre * c74).round();
        let h7_base = k.add_h_mod512(c78, HReg::H7);
        k.slot(0x0301).set(h7_base);

        let c4c = k.slot(0xa4ce).get();
        let c50 = k.slot(0xa50e).get();
        let c54 = k.slot(0xa54e).get();
        let c5c = k.slot(0xa5ce).get();
        let c58 = k.slot(0xa58e).get();
        let c60 = k.slot(0xa60e).get();
        let c48 = k.slot(0xa48e).get();

        let z0_a = k.load_indexed(MemBank::Bank0, HReg::H6, 0);
        let z0_b = k.load_indexed(MemBank::Bank1, HReg::H6, 3);
        k.store_indexed(MemBank::Bank0, HReg::H6, 0, s2_a);
        k.store_indexed(MemBank::Bank1, HReg::H6, 3, s2_b);
        let mut x_a = (s2_a * c4c).round();
        let mut x_b = (s2_b * c4c).round();

        x_a = (z0_a * c50 + x_a).round();
        x_b = (z0_b * c50 + x_b).round();
        let z1_a = k.load_indexed(MemBank::Bank0, HReg::H6, 1);
        let z1_b = k.load_indexed(MemBank::Bank1, HReg::H6, 4);
        x_a = (z1_a * c54 + x_a).round();
        x_b = (z1_b * c54 + x_b).round();

        let t_a = (z1_a * c5c).round();
        let t_b = (z1_b * c5c).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 1, x_a);
        k.store_indexed(MemBank::Bank1, HReg::H6, 4, x_b);

        x_a = (t_a + x_a * c58).round();
        x_b = (t_b + x_b * c58).round();
        let z2_a = k.load_indexed(MemBank::Bank0, HReg::H6, 2);
        let z2_b = k.load_indexed(MemBank::Bank1, HReg::H6, 5);
        x_a = (z2_a * c60 + x_a).round();
        x_b = (z2_b * c60 + x_b).round();
        k.store_indexed(MemBank::Bank0, HReg::H6, 2, x_a);
        k.store_indexed(MemBank::Bank1, HReg::H6, 5, x_b);

        let g_prev = k.load_indexed(MemBank::Bank1, HReg::H6, 2);
        let g_tgt = k.load_indexed(MemBank::Bank6, HReg::H7, 8);
        let g_cur = (g_tgt * c48 - g_prev * c48 + g_prev).round();
        k.store_indexed(MemBank::Bank1, HReg::H6, 2, g_cur);

        let pan_idx = (h7_base + imm16(0.00055)).round();
        let g_pan = k.load_reg_indirect(MemBank::Bank6, pan_idx);
        let oa = ((x_a * g_cur).round() * g_pan).round();
        let ob = ((x_b * g_cur).round() * g_pan).round();

        let fb_ptr = k.slot(0xa44e).get();
        k.set_hreg(HReg::H4, fb_ptr);
        let dst_l = k.load_indexed(MemBank::Bank4, HReg::H4, 0);
        let dst_r = k.load_indexed(MemBank::Bank4, HReg::H4, 1);
        k.store_indexed(MemBank::Bank4, HReg::H4, 0, (dst_l + oa).round());
        k.store_indexed(MemBank::Bank4, HReg::H4, 1, (dst_r + ob).round());

        let mono_ptr = k.add_h_mod512(imm16(0.08777), HReg::H7);
        let mono = ((oa + ob).round() * imm16(0.5)).round();
        k.store_reg_indirect(MemBank::Bank4, mono_ptr, mono);

        let fb_l = k.slot(0x2303).get();
        let fb_r = k.slot(0x2304).get();
        let s_l = k.load_indexed(MemBank::Bank6, HReg::H7, 5);
        let s_r = k.load_indexed(MemBank::Bank6, HReg::H7, 7);
        let mx_l = (oa * s_l + ob * fb_r).round();
        let mx_r = (ob * fb_l + oa * s_r).round();

        let send_a = k.load_indexed(MemBank::Bank6, HReg::H7, 2);
        let send_b = k.load_indexed(MemBank::Bank6, HReg::H7, 3);
        let a0 = k.slot(0x8480).get();
        let a1 = k.slot(0x8481).get();
        let a2 = k.slot(0x8482).get();
        let a3 = k.slot(0x8483).get();
        k.slot(0x8480).set((a0 + mx_l * send_a).round());
        k.slot(0x8481).set((a1 + mx_r * send_a).round());
        k.slot(0x8482).set((a2 + mx_l * send_b).round());
        k.slot(0x8483).set((a3 + mx_r * send_b).round());

        let active = k.load_indexed(MemBank::Bank6, HReg::H7, 0);
        let zero_cond = active.eq(imm16(0.0));
        let z = imm16(0.0).round();
        k.store_indexed_if(zero_cond, MemBank::Bank1, HReg::H6, 0, z);
    })
}

pub fn build_k2_dsp2_baseline() -> Kernel {
    build_kernel("k2_dsp2_baseline", |k: &mut KernelBuilder| {
        let slot_idx = k.read_f5(0);
        let base_h6 = (slot_idx * imm16(12.0)).round();
        k.set_hreg(HReg::H6, base_h6);

        run_biquad_strip_baseline(k, true);
        run_biquad_strip_baseline(k, false);

        let off = k.add_h_mod512(imm16(0.0), HReg::H7);
        k.set_hreg(HReg::H7, off);

        let z = imm16(0.0).round();
        for i in 0u8..6 {
            k.store_indexed(MemBank::Bank0, HReg::H6, i, z);
        }
        for i in 0u8..9 {
            k.store_indexed(MemBank::Bank1, HReg::H6, i, z);
        }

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

