// Baseline (oracle) builders for the k1 segment — the verbatim
// hand-unrolled bodies the sugar port is proven bit-exact against
// (`bmc_edsl/tests/sugar_diff_k1.rs`, `stereo_shape_census.rs`). Kept out
// of the semantic segment file per the segment convention: no legacy
// content ships in `mc-1r1/dsp/*.rs`.

use bmc_edsl::edsl::{build_kernel, imm16, KernelBuilder};
use bmc_edsl::ir::{HReg, Kernel, MemBank};

mod seg {
    include!("../k1_dsp0.rs");
}
use seg::{eval_exp_channel, select_mode_pair, CURVE_GAIN, VOICE_BASE};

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
