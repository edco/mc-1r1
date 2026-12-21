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

        // `L96`: `st r0, [2178] | st r4, [2179]` is in the same bundle as `mul #4`,
        // so it stores the pre-multiply input values.
        k.slot(0x2178).set(in_a_l);
        k.slot(0x2179).set(in_a_r);
        let a_l = (in_a_l * four).round();
        let a_r = (in_a_r * four).round();

        let p_a_l = (a_l * c17a).round();
        let p_a_r = (a_r * c17a).round();
        let s_a_l = (p_a_l * c178).round();
        let s_a_r = (p_a_r * c178).round();
        // `L101`: `mac_p1w2 r1, r0, r3, r0` computes `r0 - r0 * r3` (neg_p1 = true);
        // same-bundle `st r1, [213f]` observes pre-MAC `s_a_l`.
        k.slot(0x213f).set(s_a_l);
        k.slot(0x2140).set(s_a_r);
        let out_a1_l = (a_l - a_l * c17a).round();
        let out_a1_r = (a_r - a_r * c17a).round();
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
        k.slot(0x2141).set(s_b_l);
        k.slot(0x2142).set(s_b_r);
        let out_b1_l = (b_l - b_l * c17d).round();
        let out_b1_r = (b_r - b_r * c17d).round();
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

/// 16-channel stereo mixer + accumulator (`stock:42` `b1349..b1399`):
/// For `i in 0..16`:
/// - `sum_l = [0x2520+i] + [0x2540+i] -> [0x20f0+i]`
/// - `sum_r = [0x2530+i] + [0x2550+i] -> [0x2100+i]`
/// - Accumulates `sum_l * c[i%8]` into `0x2110` and `sum_r * c[i%8]` into `0x2111`,
///   where `c[k] = [0xc167 + k]`. (Stock addresses `0x2110`/`0x2111` indirectly via
///   fixed `h4`/`h6 = 0x110` and `h5 = 0x111`.)
pub fn build_k42_mix_loop() -> Kernel {
    build_kernel("k42_mix_loop", |k: &mut KernelBuilder| {
        let mut acc_l = k.slot(0x2110).get();
        let mut acc_r = k.slot(0x2111).get();

        for i in 0..16u16 {
            let sl = (k.slot(0x2520 + i).get() + k.slot(0x2540 + i).get()).round();
            let sr = (k.slot(0x2530 + i).get() + k.slot(0x2550 + i).get()).round();
            let c = k.slot(0xc167 + (i % 8)).get();
            k.slot(0x20f0 + i).set(sl);
            k.slot(0x2100 + i).set(sr);
            acc_l = (acc_l + sl * c).round();
            acc_r = (acc_r + sr * c).round();
        }

        k.slot(0x2110).set(acc_l);
        k.slot(0x2111).set(acc_r);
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
/// Shared 16-band stereo 3-pass allpass/cross-band filter bank (`stock:42`):
/// - Pass 1: 16-band stereo cascade with `f6` shadow-saved `a_l`/`a_r` -> `out_c/d/e/f` + `state`
/// - Pass 2: 8-band lo/hi gain split via `split_c + 0..8`
/// - Pass 3: 16-band 1-pole blend via `c_base + 0..16`
#[allow(clippy::too_many_arguments)]
fn emit_allpass_band_bank(
    k: &mut KernelBuilder,
    state: (u16, u16),
    feed: (u16, u16),
    in_a: (u16, u16),
    in_b: (u16, u16),
    c_base: u16,
    split_c: u16,
    out_cdef: (u16, u16, u16, u16),
) {
    let mut s_l = k.slot(state.0).get();
    let mut s_r = k.slot(state.1).get();
    let in_l = k.slot(feed.0).get();
    let in_r = k.slot(feed.1).get();

    for i in 0..16u16 {
        let a_l = k.slot(in_a.0 + i).get();
        let a_r = k.slot(in_a.1 + i).get();
        let b_l = k.slot(in_b.0 + i).get();
        let b_r = k.slot(in_b.1 + i).get();
        let c = k.slot(c_base + i).get();

        // `f6 r0, 0` / `f6 r4, 0` save PRE-BUNDLE `a_l` / `a_r` across `ymacd` (`y_l` / `y_r`).
        let sum_l = (a_l + b_l).round();
        let sum_r = (a_r + b_r).round();
        let y_l = (s_l + sum_l * c).round();
        let y_r = (s_r + sum_r * c).round();
        let e_l = (b_l - b_l * c).round();
        let e_r = (b_r - b_r * c).round();

        let bp_l = (a_l + in_l * c).round();
        let bp_r = (a_r + in_r * c).round();
        let o_c = (bp_l - a_l * c).round();
        let o_d = (bp_r - a_r * c).round();

        k.slot(out_cdef.0 + i).set(o_c);
        k.slot(out_cdef.1 + i).set(o_d);
        k.slot(out_cdef.2 + i).set(e_l);
        k.slot(out_cdef.3 + i).set(e_r);

        s_l = y_l;
        s_r = y_r;
    }
    k.slot(state.0).set(s_l);
    k.slot(state.1).set(s_r);

    // Pass 2: 8-band lo/hi gain split via `split_c + i`.
    for i in 0..8u16 {
        let c = k.slot(split_c + i).get();
        let lo_l = k.slot(out_cdef.0 + i).get();
        let hi_l = k.slot(out_cdef.0 + 8 + i).get();
        k.slot(out_cdef.0 + i).set((lo_l - lo_l * c).round());
        k.slot(out_cdef.0 + 8 + i).set((hi_l * c).round());

        let lo_r = k.slot(out_cdef.1 + i).get();
        let hi_r = k.slot(out_cdef.1 + 8 + i).get();
        k.slot(out_cdef.1 + i).set((lo_r - lo_r * c).round());
        k.slot(out_cdef.1 + 8 + i).set((hi_r * c).round());
    }

    // Pass 3: 16-band 1-pole blend using `c_base + i`.
    for i in 0..16u16 {
        let c = k.slot(c_base + i).get();
        let x0_l = k.slot(in_a.0 + i).get();
        let x0_r = k.slot(in_a.1 + i).get();
        let x1_l = k.slot(in_b.0 + i).get();
        let x1_r = k.slot(in_b.1 + i).get();
        let o_l = k.slot(out_cdef.0 + i).get();
        let o_r = k.slot(out_cdef.1 + i).get();

        let v0_l = (x0_l - x0_l * c).round();
        let v0_r = (x0_r - x0_r * c).round();
        k.slot(out_cdef.0 + i).set((v0_l + o_l * c).round());
        k.slot(out_cdef.1 + i).set((v0_r + o_r * c).round());
        k.slot(out_cdef.2 + i).set((x1_l - x1_l * c).round());
        k.slot(out_cdef.3 + i).set((x1_r - x1_r * c).round());
    }
}

pub fn build_k42_band_bank() -> Kernel {
    build_kernel("k42_band_bank", |k: &mut KernelBuilder| {
        emit_allpass_band_bank(
            k,
            (0x212a, 0x212b),
            (0x2157, 0x2158),
            (0x2066, 0x2076),
            (0x2086, 0x2096),
            0xc19d,
            0xc1a5,
            (0x21c0, 0x21d0, 0x21e0, 0x21f0),
        );
    })
}

/// Stage 1 stereo pre-filter tail (`stock:42` `L120..L187`):
/// Completes the opening stereo biquad cascade from `0x2149..0x2150`, `0x8272/73`
/// using Bank-6 coeffs `0xc185..0xc19b`, writing `0x212f..0x2134`, `0x2139..0x213c`,
/// `0x2145..0x2154`, and `0x217e..0x217f`.
pub fn build_k42_stage1_tail() -> Kernel {
    build_kernel("k42_stage1_tail", |k: &mut KernelBuilder| {
        // Section A0 (`L107..L127`): 2x2 cross-mix on 0x8266/0x8267 -> 0x2143/0x2144, 0x2149..0x214c
        let quarter = imm24(0.25);
        let a_in_l = (k.slot(0x8266).get() * quarter).round();
        let a_in_r = (k.slot(0x8267).get() * quarter).round();
        let c181 = k.slot(0xc181).get();
        let c182 = k.slot(0xc182).get();
        let c183 = k.slot(0xc183).get();
        let c184 = k.slot(0xc184).get();
        let c180 = k.slot(0xc180).get();
        let c17e = k.slot(0xc17e).get();
        let c17f = k.slot(0xc17f).get();
        let am_l = (a_in_l * c181 + a_in_r * c183).round();
        let am_r = (a_in_r * c184 + a_in_l * c182).round();
        let ao_l = ((am_l * c180).round() * c17e).round();
        let ao_r = ((am_r * c180).round() * c17e).round();
        // `L120`: `mac_p1w2` computes `m - m * c180`; pre-mul `st` writes `ao_l/ao_r` to `2143/2144`.
        let aw_l = (am_l - am_l * c180).round();
        let aw_r = (am_r - am_r * c180).round();
        k.slot(0x2143).set(ao_l);
        k.slot(0x2144).set(ao_r);
        let a_x0_l = (aw_l * c17f).round();
        let a_x0_r = (aw_r * c17f).round();
        k.slot(0x2149).set(a_x0_l);
        k.slot(0x214a).set(a_x0_r);
        k.slot(0x214b).set(a_x0_l);
        k.slot(0x214c).set(a_x0_r);

        // Section A (`L129..L136`): 2149/214a + 214b/214c with c186, c187, c188
        let c186 = k.slot(0xc186).get();
        let c187 = k.slot(0xc187).get();
        let c188 = k.slot(0xc188).get();

        let ya_l = ((a_x0_l - a_x0_l * c186).round() + a_x0_l * c186).round();
        let ya_r = ((a_x0_r - a_x0_r * c186).round() + a_x0_r * c186).round();
        k.slot(0x2139).set(ya_l);
        k.slot(0x213a).set(ya_r);
        let s1_l = (ya_l * c187).round();
        let s1_r = (ya_r * c187).round();
        let s2_l = (ya_l * c188).round();
        let s2_r = (ya_r * c188).round();
        k.slot(0x2131).set(s1_l);
        k.slot(0x2132).set(s1_r);
        k.slot(0x2133).set(s2_l);
        k.slot(0x2134).set(s2_r);

        // Section B (`L137..L156`): 2x2 cross-mix on 0x8272/0x8273 -> 0x2145/0x2146, 0x214d..0x2150
        let b_l = k.slot(0x8272).get();
        let b_r = k.slot(0x8273).get();
        k.slot(0x217e).set(b_l);
        k.slot(0x217f).set(b_r);
        let c18c = k.slot(0xc18c).get();
        let c18d = k.slot(0xc18d).get();
        let c18e = k.slot(0xc18e).get();
        let c18f = k.slot(0xc18f).get();
        let c18b = k.slot(0xc18b).get();
        let c189 = k.slot(0xc189).get();
        let c18a = k.slot(0xc18a).get();
        let m_l = (b_l * c18c + b_r * c18e).round();
        let m_r = (b_r * c18f + b_l * c18d).round();
        let o_l = ((m_l * c18b).round() * c189).round();
        let o_r = ((m_r * c18b).round() * c189).round();
        // `L149`: `mac_p1w2 r0, r1, r7, r1` computes `m - m * c18b` (`neg_p1 = true`).
        let w_l = (m_l - m_l * c18b).round();
        let w_r = (m_r - m_r * c18b).round();
        k.slot(0x2145).set(o_l);
        k.slot(0x2146).set(o_r);
        let c_x0_l = (w_l * c18a).round();
        let c_x0_r = (w_r * c18a).round();
        k.slot(0x214d).set(c_x0_l);
        k.slot(0x214e).set(c_x0_r);
        k.slot(0x214f).set(c_x0_l);
        k.slot(0x2150).set(c_x0_r);

        // Section C (`L157..L167`): 214d/214e + 214f/2150 with c191, c192, c193 -> 2131..2134
        let c191 = k.slot(0xc191).get();
        let c192 = k.slot(0xc192).get();
        let c193 = k.slot(0xc193).get();
        let yc_l = ((c_x0_l - c_x0_l * c191).round() + c_x0_l * c191).round();
        let yc_r = ((c_x0_r - c_x0_r * c191).round() + c_x0_r * c191).round();
        k.slot(0x213b).set(yc_l);
        k.slot(0x213c).set(yc_r);
        let acc1_l = (s1_l + yc_l * c192).round();
        let acc1_r = (s1_r + yc_r * c192).round();
        let acc2_l = (s2_l + yc_l * c193).round();
        let acc2_r = (s2_r + yc_r * c193).round();
        k.slot(0x2131).set(acc1_l);
        k.slot(0x2132).set(acc1_r);
        k.slot(0x2133).set(acc2_l);
        k.slot(0x2134).set(acc2_r);

        // Section D (`L168..L198`): 3rd 2x2 rotation + 1-pole filter -> 2147/2148, 2151..2156
        // plus input routing copies (2157..215a, 212a/212b, 213d/213e).
        let c197 = k.slot(0xc197).get();
        let c198 = k.slot(0xc198).get();
        let c199 = k.slot(0xc199).get();
        let c19a = k.slot(0xc19a).get();
        let c196 = k.slot(0xc196).get();
        let c194 = k.slot(0xc194).get();
        let c195 = k.slot(0xc195).get();
        let c19b = k.slot(0xc19b).get();
        let dm_l = (yc_l * c197 + yc_r * c199).round();
        let dm_r = (yc_r * c19a + yc_l * c198).round();
        let do_l = ((dm_l * c196).round() * c194).round();
        let do_r = ((dm_r * c196).round() * c194).round();
        let dw_l = (dm_l - dm_l * c196).round();
        let dw_r = (dm_r - dm_r * c196).round();
        k.slot(0x2147).set(do_l);
        k.slot(0x2148).set(do_r);
        let d_x0_l = (dw_l * c195).round();
        let d_x0_r = (dw_r * c195).round();
        k.slot(0x2151).set(d_x0_l);
        k.slot(0x2152).set(d_x0_r);
        k.slot(0x2153).set(d_x0_l);
        k.slot(0x2154).set(d_x0_r);
        let dy_l = ((d_x0_l - d_x0_l * c19b).round() + d_x0_l * c19b).round();
        let dy_r = ((d_x0_r - d_x0_r * c19b).round() + d_x0_r * c19b).round();
        k.slot(0x2155).set(dy_l);
        k.slot(0x2156).set(dy_r);

        // Input routing copies (`L191..L198`)
        let v2157 = k.slot(0x8270).get();
        let v2158 = k.slot(0x8271).get();
        let v2159 = k.slot(0x826e).get();
        let v215a = k.slot(0x826f).get();
        let c19c = k.slot(0xc19c).get();
        let v212a = (k.slot(0x8274).get() * c19c).round();
        let v212b = (k.slot(0x8275).get() * c19c).round();
        let v213d = k.slot(0x82b8).get();
        let v213e = k.slot(0x82b9).get();
        k.slot(0x2157).set(v2157);
        k.slot(0x2158).set(v2158);
        k.slot(0x2159).set(v2159);
        k.slot(0x215a).set(v215a);
        k.slot(0x212a).set(v212a);
        k.slot(0x212b).set(v212b);
        k.slot(0x213d).set(v213d);
        k.slot(0x213e).set(v213e);
    })
}

/// 16-channel resonator 2x2 rotation & gain matrix (`stock:42` `L1848..L1928`):
/// For `i in 0..16`: reads `0x20b0+i` (L) and `0x20c0+i` (R), multiplies by
/// `c017+i`/`c047+i` -> `0x2400+i`/`0x2410+i`, then applies cross-mix
/// `c037+i`/`c027+i` and post-gain `c057+i` -> `0x23c0+i`/`0x23d0+i`.
/// Shared 16-channel resonator 2x2 rotation & gain matrix (`stock:42` `b931..b1027`):
/// Writes pre-`c057` `m_l`/`m_r` to `out_pre` (`0x23c0`/`0x23d0` or `0x23e0`/`0x23f0`)
/// and post-`c057` `m_l*c057`/`m_r*c057` to `out_post` (`0x2400`/`0x2410` or `0x2420`/`0x2430`).
fn emit_resonator_gain(
    k: &mut KernelBuilder,
    in_lr: (u16, u16),
    out_pre: (u16, u16),
    out_post: (u16, u16),
) {
    for i in 0..16u16 {
        let x_l = k.slot(in_lr.0 + i).get();
        let x_r = k.slot(in_lr.1 + i).get();
        let c1 = k.slot(0xc017 + i).get();
        let c2 = k.slot(0xc027 + i).get();
        let c3 = k.slot(0xc037 + i).get();
        let c4 = k.slot(0xc047 + i).get();
        let c5 = k.slot(0xc057 + i).get();

        let p_l = (x_l * c1).round();
        let p_r = (x_r * c4).round();
        let m_l = (p_l + x_r * c3).round();
        let m_r = (p_r + x_l * c2).round();
        // `b934`/`b982` store pre-`c057` `m_l`/`m_r`; `b935`/`b983` store post-`c057`.
        k.slot(out_pre.0 + i).set(m_l);
        k.slot(out_pre.1 + i).set(m_r);
        k.slot(out_post.0 + i).set((m_l * c5).round());
        k.slot(out_post.1 + i).set((m_r * c5).round());
    }
}

pub fn build_k42_resonator_gain() -> Kernel {
    build_kernel("k42_resonator_gain", |k: &mut KernelBuilder| {
        emit_resonator_gain(k, (0x20b0, 0x20c0), (0x23c0, 0x23d0), (0x2400, 0x2410));
    })
}

/// 16-channel synthesis sum/feedback bank (`stock:42` `b1027..b1123`):
/// Combines `0x23c0+i`/`0x23d0+i` and `0x23e0+i`/`0x23f0+i` with `c1b5+i`/`c067+i`,
/// updates damped state `0x2440+i..0x249f` via `c1bd+i`, and accumulates into `0x2114`/`0x2115`.
pub fn build_k42_synth_bank() -> Kernel {
    build_kernel("k42_synth_bank", |k: &mut KernelBuilder| {
        let mut acc_l = k.slot(0x2114).get();
        let mut acc_r = k.slot(0x2115).get();
        for i in 0..16u16 {
            let a_l = k.slot(0x23c0 + i).get();
            let a_r = k.slot(0x23d0 + i).get();
            let b_l = k.slot(0x23e0 + i).get();
            let b_r = k.slot(0x23f0 + i).get();
            let cb = k.slot(0xc1b5 + i).get();
            let cg = k.slot(0xc067 + i).get();
            let cd = k.slot(0xc1bd + i).get();

            let s_l = (((a_l * cb).round() + b_l * cb).round() * cg).round();
            let s_r = (((a_r * cb).round() + b_r * cb).round() * cg).round();
            let y0_l = k.slot(0x2400 + i).get();
            let y0_r = k.slot(0x2410 + i).get();
            let y1_l = k.slot(0x2420 + i).get();
            let y1_r = k.slot(0x2430 + i).get();

            k.slot(0x2480 + i).set(s_l);
            k.slot(0x2490 + i).set(s_r);
            k.slot(0x2440 + i).set((y0_l - y0_l * cd).round());
            k.slot(0x2450 + i).set((y0_r - y0_r * cd).round());
            k.slot(0x2460 + i).set((y1_l - y1_l * cd).round());
            k.slot(0x2470 + i).set((y1_r - y1_r * cd).round());

            acc_l = (acc_l + s_l).round();
            acc_r = (acc_r + s_r).round();
        }
        k.slot(0x2114).set(acc_l);
        k.slot(0x2115).set(acc_r);
    })
}

/// 16-channel output sum/filter bank (`stock:42` `b1253..b1351`):
/// Accumulates `([0x2520+i] + [0x2540+i])` / `([0x2530+i] + [0x2550+i])` weighted by
/// `c127+i` (sum) and `c147+i` (feedback) into `0x2131`/`0x2132`/`0x2133`/`0x2134`.
pub fn build_k42_output_sum() -> Kernel {
    build_kernel("k42_output_sum", |k: &mut KernelBuilder| {
        let mut s1_l = k.slot(0x2131).get();
        let mut s1_r = k.slot(0x2132).get();
        let mut s2_l = k.slot(0x2133).get();
        let mut s2_r = k.slot(0x2134).get();
        for i in 0..16u16 {
            let x_l = (k.slot(0x2520 + i).get() + k.slot(0x2540 + i).get()).round();
            let x_r = (k.slot(0x2530 + i).get() + k.slot(0x2550 + i).get()).round();
            let c_a = k.slot(0xc127 + i).get();
            let c_b = k.slot(0xc147 + i).get();

            // `L2372..L2374`: `2133/2134` = `prev_2131/2132 + x * c_a`,
            // `2131/2132` = `prev_2133/2134 + x * c_b` (ping-pong swap).
            let next_s2_l = (s1_l + x_l * c_a).round();
            let next_s2_r = (s1_r + x_r * c_a).round();
            let next_s1_l = (s2_l + x_l * c_b).round();
            let next_s1_r = (s2_r + x_r * c_b).round();
            s1_l = next_s1_l;
            s1_r = next_s1_r;
            s2_l = next_s2_l;
            s2_r = next_s2_r;
        }
        k.slot(0x2131).set(s1_l);
        k.slot(0x2132).set(s1_r);
        k.slot(0x2133).set(s2_l);
        k.slot(0x2134).set(s2_r);
    })
}

/// Parameter/table staging preamble (`stock:42` `L12..L84`):
/// Copies Bank-5 `0xac10..0xac61` into `DT1` (`0x2066`, `0x3076`, `0x2076`,
/// `0x2086`, `0x3096`, `0x2096`, `0x20a6..0x20ad`, `0x211c..0x211d`).
pub fn build_k42_param_stage() -> Kernel {
    build_kernel("k42_param_stage", |k: &mut KernelBuilder| {
        let mut p0 = k.slot(0xac42).get();
        k.slot(0x20a8).set(k.slot(0xac43).get());
        k.slot(0x20a6).set(p0);
        p0 = k.slot(0xac44).get();
        k.slot(0x2096).set(p0);
        k.slot(0x20aa).set(k.slot(0xac45).get());
        k.slot(0x20ab).set(k.slot(0xac46).get());
        k.slot(0x20ac).set(k.slot(0xac47).get());
        k.slot(0x20ad).set(k.slot(0xac60).get());
        k.slot(0x211c).set(k.slot(0xac61).get());
        k.slot(0x211d).set(k.slot(0xac61).get());

        for addr in 0xac10u16..=0xac21u16 {
            let v = k.slot(addr).get();
            let dst = if (addr & 1) == 0 { 0x3076 } else { 0x2066 };
            k.slot(dst).set(v);
        }
        k.slot(0x2076).set(k.slot(0xac22).get());
        for addr in 0xac23u16..=0xac41u16 {
            let v = k.slot(addr).get();
            let dst = if (addr & 1) == 0 { 0x3096 } else { 0x2086 };
            k.slot(dst).set(v);
        }
    })
}

/// Second 16-band stereo 3-pass allpass bank (`stock:42` `b302..b452`):
/// Feeds `0x21c0..0x21ff` + `0x2159/215a` + state `0x212d/212e` using Bank-6
/// coeffs `0xc1ad+i` and split `0xc1a5+i`, writing `0x2200..0x223f`.
pub fn build_k42_band_bank2() -> Kernel {
    build_kernel("k42_band_bank2", |k: &mut KernelBuilder| {
        emit_allpass_band_bank(
            k,
            (0x212d, 0x212e),
            (0x2159, 0x215a),
            (0x21c0, 0x21d0),
            (0x21e0, 0x21f0),
            0xc1ad,
            0xc1a5,
            (0x2200, 0x2210, 0x2220, 0x2230),
        );
    })
}

/// Shared 16-channel stereo resonator filter bank (`stock:42` `b451..b933`):
/// Each channel `i in 0..16` runs the exact stereo biquad/allpass cascade with
/// Bank-0 L state at `b0_start + 10*i` (10 slots), Bank-1 R state at
/// `b1_start + 12*i` (12 slots), inputs `in_lr.0+i`/`in_lr.1+i`, outputs
/// `out_lr.0+i`/`out_lr.1+i`, and Bank-6 coeffs `c077+i..c117+i`.
fn emit_resonator_bank(
    k: &mut KernelBuilder,
    b0_start: u16,
    b1_start: u16,
    in_lr: (u16, u16),
    out_lr: (u16, u16),
) {
    let half = imm24(0.5);
    for i in 0..16u16 {
        let b0 = b0_start + 10 * i;
        let b1 = b1_start + 12 * i;
        let x_l = k.slot(in_lr.0 + i).get();
        let x_r = k.slot(in_lr.1 + i).get();
        let c077 = k.slot(0xc077 + i).get();
        let c087 = k.slot(0xc087 + i).get();
        let c097 = k.slot(0xc097 + i).get();
        let c0a7 = k.slot(0xc0a7 + i).get();
        let c0b7 = k.slot(0xc0b7 + i).get();
        let c0c7 = k.slot(0xc0c7 + i).get();
        let c0d7 = k.slot(0xc0d7 + i).get();
        let c0e7 = k.slot(0xc0e7 + i).get();
        let c0f7 = k.slot(0xc0f7 + i).get();
        let c107 = k.slot(0xc107 + i).get();
        let c117 = k.slot(0xc117 + i).get();

        // 3-tap feedforward section (L in Bank-0, R in Bank-1).
        // `st r0, [b0] / st r4, [b1+2]` store pre-mul `x_l` / `x_r`.
        k.slot(b0).set(x_l);
        k.slot(b1 + 2).set(x_r);
        let r0_l = (x_l * c097).round();
        let r0_r = (x_r * c097).round();

        let s1_l = k.slot(b0 + 1).get();
        let s1_r = k.slot(b1 + 3).get();
        // Store `r0_l` / `r0_r` pre-`ymacd`.
        k.slot(b0 + 1).set(r0_l);
        k.slot(b1 + 3).set(r0_r);
        let r1_l = (r0_l + s1_l * c0a7).round();
        let r1_r = (r0_r + s1_r * c0a7).round();

        let s2_l = k.slot(b0 + 2).get();
        let s2_r = k.slot(b1 + 4).get();
        let r2_l = (r1_l + s2_l * c0b7).round();
        let r2_r = (r1_r + s2_r * c0b7).round();
        let t2_l = (s2_l * c0d7).round();
        let t2_r = (s2_r * c0d7).round();

        let r3_l = (t2_l + r2_l * c0c7).round();
        let r3_r = (t2_r + r2_r * c0c7).round();
        k.slot(b0 + 2).set(r3_l);
        k.slot(b1 + 4).set(r3_r);

        let s3_l = k.slot(b0 + 3).get();
        let s3_r = k.slot(b1 + 5).get();
        let r4_l = (r3_l + s3_l * c0e7).round();
        let r4_r = (r3_r + s3_r * c0e7).round();
        k.slot(b0 + 2).set(r4_l);
        k.slot(b1 + 4).set(r4_r);
        k.slot(b0 + 4).set(r4_l);
        k.slot(b1 + 6).set(r4_r);

        // Damping/feedback section with `half = 0.5`.
        let w_l = k.slot(b0 + 9).get();
        let v_l = k.slot(b0 + 7).get();
        let w_r = k.slot(b1 + 11).get();
        let v_r = k.slot(b1 + 9).get();
        let u_l = k.slot(b0 + 5).get();
        let u_r = k.slot(b1 + 7).get();

        let a_l = (r4_l * half - w_l).round();
        let a_r = (r4_r * half - w_r).round();
        let p_l = (w_l + v_l).round();
        let p_r = (w_r + v_r).round();
        k.slot(b0 + 6).set(p_l);
        k.slot(b1 + 8).set(p_r);

        let b_l = (a_l + u_l * half).round();
        let b_r = (a_r + u_r * half).round();
        // `ymacd r0, c107, -r3` / `ymacd r4, c107, -r6` (`Y` is negated).
        let c_l = (b_l * c107 - p_l).round();
        let c_r = (b_r * c107 - p_r).round();
        // `mac_p1p2c0 r1, r0, r0, r2` -> `r0 * rY(c107) + w + r0` (DSP5-proven).
        let o_l = ((c_l * c107).round() + w_l + c_l).round();
        let o_r = ((c_r * c107).round() + w_r + c_r).round();
        k.slot(b0 + 8).set(o_l);
        k.slot(b1 + 10).set(o_r);

        let _ = c0f7;
        let out_s_l = ((r4_l + o_l * c117).round() * c087).round();
        let out_s_r = ((r4_r + o_r * c117).round() * c087).round();
        k.slot(b1).set(out_s_l);
        k.slot(b1 + 1).set(out_s_r);
        let st_l = (out_s_l * c077).round();
        let st_r = (out_s_r * c077).round();

        // `mac_p1p2wp2c0 r1,r1,r1,r0` / `r5,r5,r5,r4` -> `x - x*c087 + st`.
        let y_l = ((x_l - x_l * c087).round() + st_l).round();
        let y_r = ((x_r - x_r * c087).round() + st_r).round();
        k.slot(out_lr.0 + i).set(y_l);
        k.slot(out_lr.1 + i).set(y_r);
    }
}

pub fn build_k42_resonator_bank() -> Kernel {
    build_kernel("k42_resonator_bank", |k: &mut KernelBuilder| {
        emit_resonator_bank(k, 0x0009, 0x2240, (0x2200, 0x2210), (0x20b0, 0x20c0));
    })
}

/// Upper 16-channel stereo resonator filter bank (`stock:42` `b693..b933`).
pub fn build_k42_resonator_bank_ext() -> Kernel {
    build_kernel("k42_resonator_bank_ext", |k: &mut KernelBuilder| {
        emit_resonator_bank(k, 0x00a9, 0x2300, (0x2220, 0x2230), (0x20d0, 0x20e0));
    })
}

/// Upper 16-channel resonator 2x2 rotation & gain matrix (`stock:42` `L1928..L2008`):
/// Exact twin of `k42_resonator_gain` on `0x20d0+i`/`0x20e0+i` -> `0x2420+i`/`0x2430+i`
/// and `0x23e0+i`/`0x23f0+i` with Bank-6 coeffs `c017+i..c057+i`.
pub fn build_k42_resonator_gain_ext() -> Kernel {
    build_kernel("k42_resonator_gain_ext", |k: &mut KernelBuilder| {
        emit_resonator_gain(k, (0x20d0, 0x20e0), (0x23e0, 0x23f0), (0x2420, 0x2430));
    })
}

/// Upper 16-channel synthesis sum/feedback bank (`stock:42` `b1123..b1254`):
/// - Pass 1 (`b1123..b1188`): accumulates `(a + b + h * c1cd) * (c1c5 * 4)` into `0x212f`/`0x2130`.
/// - Pass 2 (`b1188..b1254`): `f6`-saved 16-band state update into `0x2116`/`0x2117` and `0x2520..0x255f`.
pub fn build_k42_synth_bank_ext() -> Kernel {
    build_kernel("k42_synth_bank_ext", |k: &mut KernelBuilder| {
        let four = imm24(4.0);
        let mut p_l = k.slot(0x212f).get();
        let mut p_r = k.slot(0x2130).get();
        for i in 0..16u16 {
            let a_l = k.slot(0x2440 + i).get();
            let a_r = k.slot(0x2450 + i).get();
            let b_l = k.slot(0x2460 + i).get();
            let b_r = k.slot(0x2470 + i).get();
            let h_l = k.slot(0x2480 + i).get();
            let h_r = k.slot(0x2490 + i).get();
            let c1c5 = (k.slot(0xc1c5 + i).get() * four).round();
            let c1cd = k.slot(0xc1cd + i).get();
            let t_l = ((a_l + b_l).round() + h_l * c1cd).round();
            let t_r = ((a_r + b_r).round() + h_r * c1cd).round();
            p_l = (p_l + t_l * c1c5).round();
            p_r = (p_r + t_r * c1c5).round();
        }
        k.slot(0x212f).set(p_l);
        k.slot(0x2130).set(p_r);

        let mut s_l = k.slot(0x2116).get();
        let mut s_r = k.slot(0x2117).get();
        for i in 0..16u16 {
            let a_l = k.slot(0x2440 + i).get();
            let b_l = k.slot(0x2460 + i).get();
            let a_r = k.slot(0x2450 + i).get();
            let b_r = k.slot(0x2470 + i).get();
            let c = k.slot(0xc1dd + i).get();

            // `f6 r0, 0` / `f6 r4, 0` save PRE-BUNDLE `a_l` / `a_r` across `ymacd` (`s_l` / `s_r`).
            let sum_l = (a_l + b_l).round();
            let sum_r = (a_r + b_r).round();
            s_l = (s_l + sum_l * c).round();
            s_r = (s_r + sum_r * c).round();

            k.slot(0x2520 + i).set((a_l - a_l * c).round());
            k.slot(0x2530 + i).set((a_r - a_r * c).round());
            k.slot(0x2540 + i).set((b_l - b_l * c).round());
            k.slot(0x2550 + i).set((b_r - b_r * c).round());
        }
        k.slot(0x2116).set(s_l);
        k.slot(0x2117).set(s_r);
    })
}

/// Output routing, 8-channel stereo fold-down, Bank-7 sink, and Bank-3 (`IOMD0`)
/// output stage (`stock:42` `b1508..b1553` and `b1576..b1597`).
pub fn build_k42_output_tail() -> Kernel {
    build_kernel("k42_output_tail", |k: &mut KernelBuilder| {
        let copies: &[(u16, u16)] = &[
            (0x2169, 0x6020),
            (0x216b, 0x6021),
            (0x216d, 0x60a0),
            (0x216e, 0x60a1),
            (0x216f, 0x6080),
            (0x2170, 0x6081),
            (0x2173, 0x6090),
            (0x2175, 0x6091),
        ];
        for &(src, dst) in copies {
            let v = k.slot(src).get();
            k.slot(dst).set(v);
        }

        // 8-channel stereo sum (`sum8` = 3-input sum) into 16-cell bus `0x2584..0x2593`.
        for i in 0..8u16 {
            let sl = ((k.slot(0x2400 + i).get() + k.slot(0x2420 + i).get()).round()
                + (k.slot(0x2408 + i).get() + k.slot(0x2428 + i).get()).round())
            .round();
            let sr = ((k.slot(0x2410 + i).get() + k.slot(0x2430 + i).get()).round()
                + (k.slot(0x2418 + i).get() + k.slot(0x2438 + i).get()).round())
            .round();
            k.slot(0x2584 + 2 * i).set(sl);
            k.slot(0x2585 + 2 * i).set(sr);
        }

        // `b1576..b1585`: scale `0x2584..0x258b` by `0.25` into Bank-7 sink `0xf000`.
        let qtr = imm24(0.25);
        for i in 0..8u16 {
            let v = (k.slot(0x2584 + i).get() * qtr).round();
            k.slot(0xf000).set(v);
        }

        // `b1586..b1595`: unit-scale Bank-3 (`IOMD0`) outputs in place.
        let one = imm24(1.0);
        for &addr in &[
            0x6090u16, 0x6091, 0x60a0, 0x60a1, 0x6080, 0x6081, 0x6020, 0x6021,
        ] {
            let v = (k.slot(addr).get() * one).round();
            k.slot(addr).set(v);
        }

        // `b1596..b1597`: forward `0xe043` -> `0xa01a`.
        let tag = k.slot(0xe043).get();
        k.slot(0xa01a).set(tag);
    })
}

/// Final stereo output mix and 3-stage feedback/filter bank (`stock:42` `b1426..b1464`):
/// Sums dry/resonator/synth buses into `0x215b..0x2160` (`0x215b/215c -> 0x2118/211a`)
/// and updates `0x2161/2162`, `0x2580..0x2583`, `0x8268/8269/826c/826d`, and `0x212d..0x2130`.
pub fn build_k42_final_mix() -> Kernel {
    build_kernel("k42_final_mix", |k: &mut KernelBuilder| {
        let a6_l = k.slot(0x20a6).get();
        let a6_r = k.slot(0x20a7).get();
        let a8_l = k.slot(0x20a8).get();
        let a8_r = k.slot(0x20a9).get();
        let c012 = k.slot(0xc012).get();
        let c013 = k.slot(0xc013).get();
        let c014 = k.slot(0xc014).get();
        let c015 = k.slot(0xc015).get();
        let c016 = k.slot(0xc016).get();
        let c177 = k.slot(0xc177).get();

        // `b1425..b1437` -> `0x215b`/`0x215c` (`b1425` loads `0x20a6`/`0x20a7` into `r0`/`r4`).
        let mut s_l = (a6_l + a8_l * c012).round();
        let mut s_r = (a6_r + a8_r * c012).round();
        s_l = (s_l + k.slot(0x213d).get() * c013).round();
        s_r = (s_r + k.slot(0x213e).get() * c013).round();
        for &(al, ar) in &[(0x2110u16, 0x2111u16), (0x211e, 0x211f), (0x2120, 0x2121)] {
            s_l = (s_l + k.slot(al).get()).round();
            s_r = (s_r + k.slot(ar).get()).round();
        }
        s_l = (s_l + k.slot(0x2137).get() * c014).round();
        s_r = (s_r + k.slot(0x2138).get() * c014).round();
        for &(al, ar) in &[(0x2139u16, 0x213au16), (0x213b, 0x213c)] {
            s_l = (s_l + k.slot(al).get()).round();
            s_r = (s_r + k.slot(ar).get()).round();
        }
        let d0_l = k.slot(0x0001).get();
        let d0_r = k.slot(0x0002).get();
        s_l = (s_l + (d0_l - d0_l * c177).round()).round();
        s_r = (s_r + (d0_r - d0_r * c177).round()).round();
        k.slot(0x215b).set(s_l);
        k.slot(0x215c).set(s_r);

        // `b1437..b1445` -> `0x215d`/`0x215e`.
        let mut t_l = (a6_l + k.slot(0x213d).get() * c015).round();
        let mut t_r = (a6_r + k.slot(0x213e).get() * c015).round();
        for &(al, ar) in &[
            (0x2114u16, 0x2115u16),
            (0x213f, 0x2140),
            (0x2141, 0x2142),
            (0x2143, 0x2144),
            (0x2145, 0x2146),
            (0x2147, 0x2148),
        ] {
            t_l = (t_l + k.slot(al).get()).round();
            t_r = (t_r + k.slot(ar).get()).round();
        }
        k.slot(0x215d).set(t_l);
        k.slot(0x215e).set(t_r);

        // `b1445..b1449` -> `0x215f`/`0x2160`.
        let mut u_l = (a6_l + a8_l * c016).round();
        let mut u_r = (a6_r + a8_r * c016).round();
        for &(al, ar) in &[(0x2116u16, 0x2117u16), (0x2155, 0x2156)] {
            u_l = (u_l + k.slot(al).get()).round();
            u_r = (u_r + k.slot(ar).get()).round();
        }
        k.slot(0x215f).set(u_l);
        k.slot(0x2160).set(u_r);

        // `b1449..b1464`: copy `215b/215c -> 2118/211a` + 3-stage feedback filter.
        k.slot(0x2118).set(s_l);
        k.slot(0x211a).set(s_r);

        let c1e7 = k.slot(0xc1e7).get();
        let c1e8 = k.slot(0xc1e8).get();
        let c1e9 = k.slot(0xc1e9).get();
        let c1ea = k.slot(0xc1ea).get();
        let v1c_l = k.slot(0x211c).get();
        let v1c_r = k.slot(0x211d).get();
        let v2a_l = k.slot(0x212a).get();
        let v2a_r = k.slot(0x212b).get();
        let v57_l = k.slot(0x2157).get();
        let v57_r = k.slot(0x2158).get();
        let f1_l = ((v1c_l * c1e7).round() + v2a_l).round();
        let f1_r = ((v1c_r * c1e7).round() + v2a_r).round();
        // `b1453`: same-bundle `st r1, [0x2161]` sees pre-MAC `f1_l`.
        k.slot(0x2161).set(f1_l);
        k.slot(0x2162).set(f1_r);
        let p1_l = (v1c_l + v57_l * c1e7).round();
        let p1_r = (v1c_r + v57_r * c1e7).round();
        // `b1454`: `ymsubd r0, r3, r1` -> `p1 - v1c * c1e7`.
        let g1_l = (p1_l - v1c_l * c1e7).round();
        let g1_r = (p1_r - v1c_r * c1e7).round();
        k.slot(0x2580).set(g1_l);
        k.slot(0x2581).set(g1_r);

        let v2d_l = k.slot(0x212d).get();
        let v2d_r = k.slot(0x212e).get();
        let v59_l = k.slot(0x2159).get();
        let v59_r = k.slot(0x215a).get();
        let f2_l = ((g1_l * c1e8).round() + v2d_l).round();
        let f2_r = ((g1_r * c1e8).round() + v2d_r).round();
        // `b1457`/`b1458`: same-bundle `st` sees pre-`mac_p1w2` `f2_l`/`f2_r`.
        k.slot(0x826c).set(f2_l);
        k.slot(0x826d).set(f2_r);
        k.slot(0x212d).set(f2_l);
        k.slot(0x212e).set(f2_r);

        let p2_l = (g1_l - g1_l * c1e8).round();
        let p2_r = (g1_r - g1_r * c1e8).round();
        let g2_l = (p2_l + v59_l * c1e8).round();
        let g2_r = (p2_r + v59_r * c1e8).round();
        // `b1460`: same-bundle `st r0, [0x2582]` sees pre-mul `g2_l`.
        k.slot(0x2582).set(g2_l);
        k.slot(0x2583).set(g2_r);

        let v2f_l = k.slot(0x212f).get();
        let v2f_r = k.slot(0x2130).get();
        let m_l = ((g2_l * c1e9).round() + k.slot(0x2127).get() * c1ea).round();
        let m_r = ((g2_r * c1e9).round() + k.slot(0x2129).get() * c1ea).round();
        let o3_l = (v2f_l + m_l * imm24(4.0)).round();
        let o3_r = (v2f_r + m_r * imm24(4.0)).round();
        k.slot(0x8268).set(o3_l);
        k.slot(0x8269).set(o3_r);
        k.slot(0x212f).set(o3_l);
        k.slot(0x2130).set(o3_r);
    })
}

/// Wet/dry mix and output scaling (`stock:42` `b1482..b1507`):
/// Combines `0x2126/2128`, `0x20a8/20a9`, `0x0001/0002`, `0x2135..0x2138`,
/// and `0x215d..0x2162` into `0x2163..0x2174`.
pub fn build_k42_wet_dry_mix() -> Kernel {
    build_kernel("k42_wet_dry_mix", |k: &mut KernelBuilder| {
        let scale = imm24(0.0625); // `0x10000000`
        let qtr = imm24(0.25); // `0x24000000`
        let c00b = k.slot(0xc00b).get();
        let c00c = k.slot(0xc00c).get();
        let c00d = k.slot(0xc00d).get();
        let c00e = k.slot(0xc00e).get();
        let c00f = k.slot(0xc00f).get();
        let c010 = k.slot(0xc010).get();
        let c011 = k.slot(0xc011).get();
        let c177 = k.slot(0xc177).get();
        let c1eb = k.slot(0xc1eb).get();
        let c1ec = k.slot(0xc1ec).get();
        let c1ee = k.slot(0xc1ee).get();
        let c1ef = k.slot(0xc1ef).get();
        let c1f0 = k.slot(0xc1f0).get();
        let c1f1 = k.slot(0xc1f1).get();

        let v24_l = k.slot(0x2124).get();
        let v24_r = k.slot(0x2125).get();
        let v26_l = (v24_l * c00b).round();
        let v26_r = (v24_r * c00b).round();
        k.slot(0x2126).set(v26_l);
        k.slot(0x2128).set(v26_r);

        let a8_l = k.slot(0x20a8).get();
        let a8_r = k.slot(0x20a9).get();
        let a_l = ((v26_l * c00c).round() + a8_l * c1eb).round();
        let a_r = ((v26_r * c00c).round() + a8_r * c1eb).round();
        let d0_l = k.slot(0x0001).get();
        let d0_r = k.slot(0x0002).get();
        let b_l = ((a_l + d0_l * c177).round() + a8_l * c1ec).round();
        let b_r = ((a_r + d0_r * c177).round() + a8_r * c1ec).round();
        let c_l = ((k.slot(0x2135).get() + (b_l * c1ee).round()).round()
            + k.slot(0x2137).get() * c1ef)
        .round();
        let c_r = ((k.slot(0x2136).get() + (b_r * c1ee).round()).round()
            + k.slot(0x2138).get() * c1ef)
        .round();

        let p63_l = (c_l * scale).round();
        let p63_r = (c_r * scale).round();
        k.slot(0x2163).set(p63_l);
        k.slot(0x2164).set(p63_r);
        k.slot(0x2169).set((p63_l * c00d).round());
        k.slot(0x216b).set((p63_r * c00d).round());

        // `b1493`: `cond !4, 5, 0` skips `ld r3, [c1f0]` when `c_l >= 0`, reusing `c00d`.
        let _ = c1f0;
        let p65_l = ((a_l * scale).round() * c00d).round();
        let p65_r = ((a_r * scale).round() * c00d).round();
        k.slot(0x2165).set(p65_l);
        k.slot(0x2167).set(p65_r);

        let d_l = ((k.slot(0x215d).get() * c00b).round() * scale).round();
        let d_r = ((k.slot(0x215e).get() * c00b).round() * scale).round();
        let y_l = (p63_l + d_l * c00f).round();
        let y_r = (p63_r + d_r * c00f).round();
        let w_l = (y_l - p63_l * c00f).round();
        let w_r = (y_r - p63_r * c00f).round();
        let e_l = (w_l + (a8_l * scale).round() * c1f1).round();
        let e_r = (w_r + (a8_r * scale).round() * c1f1).round();
        k.slot(0x216d).set((e_l * c00e).round());
        k.slot(0x216e).set((e_r * c00e).round());

        k.slot(0x216f)
            .set(((k.slot(0x215f).get() * scale).round() * c010).round());
        k.slot(0x2170)
            .set(((k.slot(0x2160).get() * scale).round() * c010).round());

        let o71_l = ((k.slot(0x2161).get() * qtr).round() * c011).round();
        let o71_r = ((k.slot(0x2162).get() * qtr).round() * c011).round();
        k.slot(0x2172).set(o71_l);
        k.slot(0x2174).set(o71_r);
        k.slot(0x2171).set(o71_l);
    })
}

/// Shared post-tap 1-pole blend filter (`stock:42` `b1406..1412`, `b1420..1426`).
fn emit_tap_blend(
    k: &mut KernelBuilder,
    tap: (u16, u16),
    feed: (u16, u16),
    coeffs: (u16, u16, u16),
    out: (u16, u16),
) {
    let c_in = k.slot(coeffs.0).get();
    let c_wet = k.slot(coeffs.1).get();
    let c_lp = k.slot(coeffs.2).get();
    let t_l = ((k.slot(tap.0).get() * c_in).round() * c_wet).round();
    let t_r = ((k.slot(tap.1).get() * c_in).round() * c_wet).round();
    let f_l = (k.slot(feed.0).get() * c_wet).round();
    let f_r = (k.slot(feed.1).get() * c_wet).round();
    let y_l = ((t_l - t_l * c_lp).round() + f_l * c_lp).round();
    let y_r = ((t_r - t_r * c_lp).round() + f_r * c_lp).round();
    k.slot(out.0).set(y_l);
    k.slot(out.1).set(y_r);
}

/// Shared post-tap 1-pole lerp (`stock:42` `b1470..1473`, `b1479..1482`, `mac_p1p2wp2c0`).
fn emit_tap_sum(
    k: &mut KernelBuilder,
    tap: (u16, u16),
    feed: (u16, u16),
    c_in: u16,
    out: (u16, u16),
) {
    let c = k.slot(c_in).get();
    let f_l = k.slot(feed.0).get();
    let f_r = k.slot(feed.1).get();
    let y_l = ((f_l - f_l * c).round() + (k.slot(tap.0).get() * c).round()).round();
    let y_r = ((f_r - f_r * c).round() + (k.slot(tap.1).get() * c).round()).round();
    k.slot(out.0).set(y_l);
    k.slot(out.1).set(y_r);
}

/// Post-tap filter stage for all 4 delay-ring taps (`stock:42` `b1406..1412`,
/// `b1420..1426`, `b1470..1473`, `b1479..1482`).
pub fn build_k42_tap_filters() -> Kernel {
    build_kernel("k42_tap_filters", |k: &mut KernelBuilder| {
        emit_tap_blend(
            k,
            (0x2005, 0x2006),
            (0x2157, 0x2158),
            (0xc000, 0xc009, 0xc1e5),
            (0x211e, 0x211f),
        );
        emit_tap_blend(
            k,
            (0x200a, 0x200b),
            (0x2157, 0x2158),
            (0xc001, 0xc00a, 0xc1e6),
            (0x2120, 0x2121),
        );
        emit_tap_sum(k, (0x200e, 0x200f), (0x2582, 0x2583), 0xc004, (0x2122, 0x2123));
        emit_tap_sum(k, (0x201c, 0x201d), (0x2122, 0x2123), 0xc005, (0x2124, 0x2125));
    })
}

/// Shared delay-ring tap descriptor & feedback envelope (`stock:42` `b1400..1405`,
/// `b1414..1419`). Updates `0x212a`/`0x212b`, writes tap inputs `out_pair` and
/// mono sum `0.5 * (l + r)` to `out_mono`, and sets `h7..h4` to the descriptor words.
fn emit_tap_envelope(
    k: &mut KernelBuilder,
    in_lr: (u16, u16),
    c_in: u16,
    c_lp: u16,
    out_pair: (u16, u16),
    out_mono: u16,
    h_desc: (f64, f64, f64, f64),
) {
    let half = imm24(0.5);
    let c0 = k.slot(c_in).get();
    let clp = k.slot(c_lp).get();
    let x_l = (k.slot(in_lr.0).get() * c0).round();
    let x_r = (k.slot(in_lr.1).get() * c0).round();
    k.slot(out_pair.0).set(x_l);
    k.slot(out_pair.1).set(x_r);

    let s_l = k.slot(0x212a).get();
    let s_r = k.slot(0x212b).get();
    let n_l = (s_l + x_l * clp).round();
    let n_r = (s_r + x_r * clp).round();
    k.slot(0x212a).set(n_l);
    k.slot(0x212b).set(n_r);
    k.slot(out_mono).set(((x_l + x_r).round() * half).round());

    k.set_hreg(HReg::H7, imm24(h_desc.0));
    k.set_hreg(HReg::H6, imm24(h_desc.1));
    k.set_hreg(HReg::H5, imm24(h_desc.2));
    k.set_hreg(HReg::H4, imm24(h_desc.3));
}

/// All 4 delay-ring control envelopes (`stock:42` `b1400..1405`, `b1414..1419`,
/// `b1465..1469`, `b1474..1478`). The undecoded `.slot @0 0x3d33` pair was
/// micro-probed on live DSP5 as a standalone no-op on `DT1` once `0x00A0/00A2/0812`
/// are neutralized.
pub fn build_k42_tap_envelopes() -> Kernel {
    build_kernel("k42_tap_envelopes", |k: &mut KernelBuilder| {
        // `b1400..1405`: feeds `0x2003/2004`, mono `0x2002` (from `0x211e/211f` placeholder via `0x2005/2006`)
        emit_tap_envelope(
            k,
            (0x2005, 0x2006),
            0xc000,
            0xc1e5,
            (0x2003, 0x2004),
            0x2002,
            (0.0, 0.0, 0.0, 0.0),
        );
        // `b1414..1419`: feeds `0x2008/2009`, mono `0x2007`
        emit_tap_envelope(
            k,
            (0x200a, 0x200b),
            0xc001,
            0xc1e6,
            (0x2008, 0x2009),
            0x2007,
            (0.0, 0.0, 0.0, 0.0),
        );
        // `b1465..1469`: `0x2582/2583 * c002 -> 0x200c/200d`
        let c002 = k.slot(0xc002).get();
        k.slot(0x200c).set((k.slot(0x2582).get() * c002).round());
        k.slot(0x200d).set((k.slot(0x2583).get() * c002).round());
        // `b1474..1478`: `0x2122/2123 * c003 -> 0x201a/201b`
        let c003 = k.slot(0xc003).get();
        k.slot(0x201a).set((k.slot(0x2122).get() * c003).round());
        k.slot(0x201b).set((k.slot(0x2123).get() * c003).round());
    })
}
