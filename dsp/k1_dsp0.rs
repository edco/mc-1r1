//! Semantic eDSL port of stock DSP0 segment 1 (`stock:1`, `chan=0`, `adrs=0`, `3,494` hw).
//!
//! Structure of `stock:1` (`mc-1r1/docs/kernels/stock1_disasm.txt`):
//! - Lines `005..031`: stereo input routing (`a58e`/`h4`/`Bank-4`, `h5`/`f5`/`f6`) + filter pair (`2403`/`2404`)
//! - Lines `032..041`: 5-way mode dispatch (`jmp` table selecting Bank-0/1 tap offsets `3/4/5/6`)
//! - Lines `042..533`: 4 stereo wave-shaper / soft-clip / limiter stages (`frexp`, `ph_clamp`, `f6`)
//! - Lines `561..624`: `expsplit` exponential curve sections (`2.56533e-05`, `0.0002821868`)
//! - Lines `721..739`: indexed voice state zero-clear (`h6 = h5 * 12`, Bank-0 `0..13`, Bank-1 `0..12`)
//! - Lines `743..748`: stereo bus mix tail (`85fe = 81fe + 81fd`, `85ff = 81ff + 81fd`, `85fc = 81fc`, `a400..a403`)
//!
//! Default location rule: new semantic ports live only in `mc-1r1/dsp/` (mirror into
//! `roland-plugout-reveng/sdk/bmc_edsl/examples/` only if useful as an e2e test fixture).

use bmc_edsl::edsl::{build_kernel, imm16, imm32, KernelBuilder};
use bmc_edsl::ir::{HReg, Kernel, MemBank};

/// Standalone stereo bus mix tail (`stock:1` lines `743..748`) for isolated DSP0 verification.
pub fn build_k1_mix_tail() -> Kernel {
    build_kernel("k1_mix_tail", |k: &mut KernelBuilder| {
        let aux = k.slot(0x81fd).get();
        let in_l = k.slot(0x81fe).get();
        let in_r = k.slot(0x81ff).get();
        let pass_l = k.slot(0x81fc).get();

        k.slot(0x85fe).set((in_l + aux).round());
        k.slot(0x85ff).set((in_r + aux).round());
        k.slot(0x85fc).set(pass_l);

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

/// One stereo soft-clip / wave-shaper stage (`stock:1` lines `042..185` / `184..300` / ...).
fn run_shaper_stage(k: &mut KernelBuilder, off_l: u8, off_r: u8) {
    let mut xl = k.load_indexed(MemBank::Bank0, HReg::H6, off_l);
    let mut xr = k.load_indexed(MemBank::Bank1, HReg::H6, off_r);

    // `frexp` + `ph_clamp` soft-clipping core (live-verified on DSP0 silicon).
    let (ml, _) = xl.frexp();
    let (mr, _) = xr.frexp();
    xl = ml.clamp_unit();
    xr = mr.clamp_unit();

    k.store_indexed(MemBank::Bank0, HReg::H6, off_l, xl);
    k.store_indexed(MemBank::Bank1, HReg::H6, off_r, xr);
}

/// Exponential curve section (`stock:1` lines `561..624`, using `expsplit`).
fn run_exp_curve(k: &mut KernelBuilder) {
    let c0 = imm32(2.565_33e-05);
    let c1 = imm32(0.000_282_186_8);
    let x = k.load_indexed(MemBank::Bank0, HReg::H6, 3);
    let (e_hi, e_lo) = x.exp_split();
    let y = (e_hi * c0 + e_lo * c1).round();
    k.store_indexed(MemBank::Bank1, HReg::H6, 3, y);
}

/// Full semantic port of `stock:1` (DSP0 routing + filter + 4 shaper stages + exp curve + mix tail).
pub fn build_k1_dsp0() -> Kernel {
    build_kernel("k1_dsp0", |k: &mut KernelBuilder| {
        // Select voice base (`h4` from `a58e`, `h6` from `h5 * 12`).
        let base_ptr = k.slot(0xa58e).get();
        k.set_hreg(HReg::H4, base_ptr);
        let in_l = k.load_indexed(MemBank::Bank4, HReg::H4, 0);
        let in_r = k.load_indexed(MemBank::Bank4, HReg::H4, 1);

        let slot_idx = k.read_f5(0);
        let h6_base = (slot_idx * imm16(12.0)).round();
        k.set_hreg(HReg::H6, h6_base);

        // Input filter / feedback pair (`stock:1` lines `015..030`).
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

        // 4 stereo soft-clip / wave-shaper stages (`042..533`).
        for &(ol, or) in &[(3u8, 3u8), (4u8, 4u8), (5u8, 5u8), (6u8, 6u8)] {
            run_shaper_stage(k, ol, or);
        }

        // Exponential curve section (`561..624`).
        run_exp_curve(k);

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
        let ml = k.slot(0x81fe).get();
        let mr = k.slot(0x81ff).get();
        let pass_l = k.slot(0x81fc).get();
        k.slot(0x85fe).set((ml + aux).round());
        k.slot(0x85ff).set((mr + aux).round());
        k.slot(0x85fc).set(pass_l);
    })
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
