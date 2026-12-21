//! Semantic eDSL port of stock DSP5 segment 42 (`stock:42`, `chan=5`, `adrs=0x0020`, `15,683` hw).
//!
//! Structure of `stock:42` (`mc-1r1/target/dsp-artifacts/disasm/seg42.s`):
//! - `L7..L87`: parameter/table staging (`B5` `0xac10..0xac61` + `ldb5h7` -> `DT1` `0x2066..0x211d`)
//! - `L88..L180`: Stage 1 — opening stereo filter/gain bank (`0x8278/79`, `0x826a/6b`, `0x8266/67`, `0xc178..0xc184`)
//! - `L181..L2516`: main straight-line unrolled stereo filter/tank body
//! - `L2517..L2600`: 16-way indexed `h4`/`h5`/`h6` stereo filter/tap loop (`0x2540..0x254f` <-> `0x20f0..0x20fe`)
//! - `L2809..L2829`: Bank-5 `absy` envelope/metering block (`0xa006..0xa018`)
//! - `.words 001f` (`L2853`): vendor subprogram barrier
//! - `L2857..L2866`: trailing 9-bundle `stb2_8c` section

use bmc_edsl::edsl::{build_kernel, imm24, KernelBuilder};
use bmc_edsl::ir::{HReg, Kernel, MemBank};

/// Stage 1 opening stereo gain/filter pair (`stock:42` `L95..L112`):
/// - Channel pair A: reads Bank-4 `0x8278`/`0x8279`, scales by `4.0` -> `0x2178`/`0x2179`,
///   multiplies by `c17a` (`0x213f`/`0x2140`) and `c178` (`0x2135`/`0x2136`).
/// - Channel pair B: reads Bank-4 `0x826a`/`0x826b`, scales by `4.0`,
///   multiplies by `c17d` (`0x2141`/`0x2142`) and `c17b` (`0x2137`/`0x2138`).
pub fn build_k42_stage1() -> Kernel {
    build_kernel("k42_stage1", |k: &mut KernelBuilder| {
        let four = imm24(4.0);

        // Pair A (`stock:42` L95..L104)
        let in_a_l = k.slot(0x8278).get();
        let in_a_r = k.slot(0x8279).get();
        let c17a = k.slot(0xc17a).get();
        let c178 = k.slot(0xc178).get();
        let c179 = k.slot(0xc179).get();

        let a_l = (in_a_l * four).round();
        let a_r = (in_a_r * four).round();
        k.slot(0x2178).set(a_l);
        k.slot(0x2179).set(a_r);

        let p_a_l = (a_l * c17a).round();
        let p_a_r = (a_r * c17a).round();
        let s_a_l = (p_a_l * c178).round();
        let s_a_r = (p_a_r * c178).round();
        let out_a1_l = (s_a_l + a_l * c17a).round();
        let out_a1_r = (s_a_r + a_r * c17a).round();
        k.slot(0x213f).set(out_a1_l);
        k.slot(0x2140).set(out_a1_r);
        k.slot(0x2135).set((out_a1_l * c179).round());
        k.slot(0x2136).set((out_a1_r * c179).round());

        // Pair B (`stock:42` L101..L110)
        let in_b_l = k.slot(0x826a).get();
        let in_b_r = k.slot(0x826b).get();
        let c17d = k.slot(0xc17d).get();
        let c17b = k.slot(0xc17b).get();
        let c17c = k.slot(0xc17c).get();

        let b_l = (in_b_l * four).round();
        let b_r = (in_b_r * four).round();
        let p_b_l = (b_l * c17d).round();
        let p_b_r = (b_r * c17d).round();
        let s_b_l = (p_b_l * c17b).round();
        let s_b_r = (p_b_r * c17b).round();
        let out_b1_l = (s_b_l + b_l * c17d).round();
        let out_b1_r = (s_b_r + b_r * c17d).round();
        k.slot(0x2141).set(out_b1_l);
        k.slot(0x2142).set(out_b1_r);
        k.slot(0x2137).set((out_b1_l * c17c).round());
        k.slot(0x2138).set((out_b1_r * c17c).round());
    })
}

/// Bank-5 peak-meter bank (`stock:42` `L2809..L2830`):
/// Tracks peak amplitude `max(|sample|, prev)` across `0x2169`, `0x216b`,
/// `0x215d`, `0x215e`, and the 16-channel bus `0x2584..0x2593`, storing into
/// `0xa006..0xa019`.
pub fn build_k42_meters() -> Kernel {
    build_kernel("k42_meters", |k: &mut KernelBuilder| {
        let pairs: &[(u16, u16)] = &[
            (0x2169, 0xa006),
            (0x216b, 0xa007),
            (0x215d, 0xa008),
            (0x215e, 0xa009),
            (0x2584, 0xa00a),
            (0x2585, 0xa00b),
            (0x2586, 0xa00c),
            (0x2587, 0xa00d),
            (0x2588, 0xa00e),
            (0x2589, 0xa00f),
            (0x258a, 0xa010),
            (0x258b, 0xa011),
            (0x258c, 0xa012),
            (0x258d, 0xa013),
            (0x258e, 0xa014),
            (0x258f, 0xa015),
            (0x2590, 0xa016),
            (0x2591, 0xa017),
            (0x2592, 0xa018),
            (0x2593, 0xa019),
        ];
        for &(src, dst) in pairs {
            let x = k.slot(src).get();
            let prev = k.slot(dst).get();
            k.slot(dst).set(x.abs().max(prev));
        }
    })
}

/// 16-channel stereo mixer + indexed Bank-1 accumulator (`stock:42` `L2517..L2596`):
/// For `i in 0..16`:
/// - `sum_l = [0x2520+i] + [0x2540+i] -> [0x20f0+i]`
/// - `sum_r = [0x2530+i] + [0x2550+i] -> [0x2100+i]`
/// - Accumulates `sum_l * c[i%8]` into `B1[0x0110]` (alternating `h4`/`h6`) and
///   `sum_r * c[i%8]` into `B1[0x0111]` (`h5`), where `c[k] = [0xc167 + k]`.
pub fn build_k42_mix_loop() -> Kernel {
    build_kernel("k42_mix_loop", |k: &mut KernelBuilder| {
        let p_l = k.slot(0x2110).get();
        let p_r = k.slot(0x2111).get();
        k.set_hreg(HReg::H4, p_l);
        k.set_hreg(HReg::H5, p_r);
        let mut acc_l = k.load_indexed(MemBank::Bank1, HReg::H4, 0);
        let mut acc_r = k.load_indexed(MemBank::Bank1, HReg::H5, 0);

        for i in 0..16u16 {
            let sl = (k.slot(0x2520 + i).get() + k.slot(0x2540 + i).get()).round();
            let sr = (k.slot(0x2530 + i).get() + k.slot(0x2550 + i).get()).round();
            let c = k.slot(0xc167 + (i % 8)).get();
            k.slot(0x20f0 + i).set(sl);
            k.slot(0x2100 + i).set(sr);
            acc_l = (acc_l + sl * c).round();
            acc_r = (acc_r + sr * c).round();
        }

        k.store_indexed(MemBank::Bank1, HReg::H4, 0, acc_l);
        k.store_indexed(MemBank::Bank1, HReg::H5, 0, acc_r);
    })
}

/// Post-`0x001F` trailing section (`stock:42` `L2857..L2865`):
/// Performs 4 consecutive post-incrementing Bank-2 stores (`stb2_8c`, `h4 += 1`)
/// using the silicon-verified `store_indexed_post_inc` op.
pub fn build_k42_tail() -> Kernel {
    build_kernel("k42_tail", |k: &mut KernelBuilder| {
        let base = k.slot(0x2110).get();
        let val = k.slot(0xe043).get();
        k.set_hreg(HReg::H4, base);
        for _ in 0..4 {
            k.store_indexed_post_inc(MemBank::Bank2, HReg::H4, 0, val);
        }
    })
}

/// 16-band stereo allpass/filter bank (`stock:42` `L199..L370`):
/// Each band `i in 0..16` combines `0x2066+i` + `0x2086+i` (L) and `0x2076+i` + `0x2096+i` (R)
/// with Bank-6 coeff `0xc19d+i` and shared inputs `0x2157`/`0x2158` + state `0x212a`/`0x212b`,
/// writing the 4 per-band outputs `0x21c0+i`, `0x21d0+i`, `0x21e0+i`, `0x21f0+i`.
pub fn build_k42_band_bank() -> Kernel {
    build_kernel("k42_band_bank", |k: &mut KernelBuilder| {
        let mut s_l = k.slot(0x212a).get();
        let mut s_r = k.slot(0x212b).get();
        let in_l = k.slot(0x2157).get();
        let in_r = k.slot(0x2158).get();

        for i in 0..16u16 {
            let a_l = k.slot(0x2066 + i).get();
            let b_l = k.slot(0x2086 + i).get();
            let a_r = k.slot(0x2076 + i).get();
            let b_r = k.slot(0x2096 + i).get();
            let c = k.slot(0xc19d + i).get();

            let sum_l = (a_l + b_l).round();
            let sum_r = (a_r + b_r).round();
            let y_l = (sum_l + s_l * c).round();
            let e_l = (b_l - c * b_l).round();
            let y_r = (sum_r + s_r * c).round();
            let e_r = (b_r - c * b_r).round();

            let o_c = (in_l + y_l * c + s_l * c).round();
            let o_d = (in_r + y_r * c + s_r * c).round();

            k.slot(0x21c0 + i).set(o_c);
            k.slot(0x21d0 + i).set(o_d);
            k.slot(0x21e0 + i).set(e_l);
            k.slot(0x21f0 + i).set(e_r);

            s_l = y_l;
            s_r = y_r;
        }

        k.slot(0x212a).set(s_l);
        k.slot(0x212b).set(s_r);
    })
}
