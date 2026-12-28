// Semantic eDSL port of stock DSP5 segment 42 (`stock:42`, `chan=5`, `adrs=0x0020`, `15,683` hw).
//
// Full single-image multi-section structure (`build_k42_dsp5_program` -> `Program`):
// - Section 0 (`k42_dsp5`, `b0000..b1597`):
//   1. `emit_preamble` (`b0000..b0087`): state clear, double-buffered Bank-5 frame staging
//      (`0x0400`/`0x0464` selected by `[0xe040] & 4`), and Bank-7 (`[0xf000]`) input bus scaling.
//   2. `emit_stage1` + `emit_stage1_tail` (`b0088..b0151`): opening stereo gain/filter bank,
//      3× 2×2 rotation + 1-pole pre-filters, `[0x212f]/[0x2130]` staging, bypass-gated extern
//      hooks (`0x6000`/`0x6003`/`0x6006`), and Bank-4 input bus routing.
//   3. `emit_allpass_band_bank` × 2 (`b0152..b0452`): two cascaded 16-band stereo 3-pass
//      allpass/cross-band filter banks (`c19d+i%8`, `c1ad+i%8`, split `c1a5+i`).
//   4. `emit_resonator_bank` × 2 (`b0452..b0932`): two 16-channel stereo resonator filter banks
//      (`Bank0[0x0009..]` / `Bank1[0x2240..]`, `Bank0[0x00a9..]` / `Bank1[0x2300..]`).
//   5. `emit_resonator_gain` × 2 (`b0933..b1028`): two 16-channel 2×2 rotation & gain matrices.
//   6. `emit_synth_bank` + `emit_synth_bank_ext` (`b1028..b1254`): 16-channel synthesis sum,
//      damping, `[0x212f]/[0x2130]` weighted accumulation, and `[0x2520..0x255f]` state update.
//   7. `emit_output_sum` (`b1254..b1350`): 32-tap stereo accumulation into `0x2131..0x2134`.
//   8. `emit_mix_loop` (`b1350..b1399`): 16-channel stereo mixer + `[0x2110]/[0x2111]` accum.
//   9. Interleaved delay-ring taps + `emit_final_mix` + `emit_wet_dry_mix` (`b1399..b1507`):
//      Tap 0 envelope (`call_if_else` -> `0x5800`/`sec1`) -> Tap 0 filter ->
//      Tap 1 envelope (`call_if_else` -> `0x5000`/`sec1`) -> Tap 1 filter ->
//      `emit_final_mix` ->
//      Tap 2 envelope (`call_if_else` -> `0x5a00`/`sec1`) -> Tap 2 filter ->
//      Tap 3 envelope (`call_if_else` -> `0x5e00`/`sec1`) -> Tap 3 filter ->
//      `emit_wet_dry_mix`.
//  10. `emit_output_tail_and_meters` (`b1508..b1597`): `IOMD0` (`0x6020..0x60a1`) routing,
//      8-channel stereo fold-down (`0x2584..0x2595`), Bank-5 peak meters (`0xa006..0xa019`)
//      with `[0xa005] != [0x2177]` reset flag, Bank-7 sink, and `[0xe043] -> [0xa01a]`.
// - Section barrier (`f7 r7, r0` + `.words 001f, 0001`), auto-inserted by `link_program.py`.
// - Section 1 (`sec1_delay_clear` + `sec1_clear_loop`, `b1599..b1607`):
//   Clears `Bank0[floor(h7 * 16384)] = 0.0` and `Bank2[h4 .. h4 + floor(h5 * 16384)] = 0.0`.

mod k42_layout {
    include!("k42_layout.rs");
}
pub use k42_layout::DelayTapDesc;
use k42_layout::*;

use bmc_edsl::edsl::{
    build_kernel, imm16, imm24, select, Cond, KernelBuilder, Sig, SubRef,
};
use bmc_edsl::ir::{HReg, Kernel, MemBank};
use bmc_edsl::program::Program;
use bmc_edsl::stereo::{Cells, FoldCells, StereoCells, StereoSig};

const STEP_1_16384: f64 = 1.0 / 16384.0;



// =============================================================================
// Shared DRY Section Emitters (composed by both standalone kernels & full Program)
// =============================================================================

/// Preamble (`stock:42` `b0000..b0087`):
/// - Clears per-sample accumulator/bus slots (`0x60a2`, `0x0000`, `0x2065`,
///   `0x2110..0x2117`, `0x212d..0x212e`).
/// - De-interleaves the double-buffered Bank-5 parameter frame at `base = 0x0400`
///   or `0x0464` (selected by `[0xe040] & (1/16384)`) into `0x2066..0x20ad` and
///   `0x211c..0x211d`, and writes `[0x2119]`/`[0x211b]` back to `base + 0x5e/0x5f`.
/// - Scales 4 Bank-7 (`[0xf000]`) input bus words by `[0xa000] * [0xa001]` into
///   `0x0001..0x0004` and `0x8276..0x8277`.
fn emit_preamble(k: &mut KernelBuilder, include_b7_inputs: bool) {
    let zero = imm16(0.0);
    // Stereo destination views: every (L, R) store below is a pair cell
    // (R = L + 16), so each `view.set` records a scheduler co-location pin
    // matching stock's `st | st` pair bundles.
    let params_a = k.view_stereo(PARAMS_A);
    let params_b = k.view_stereo(PARAMS_B);
    let ab_mix = k.view_stereo(PARAMS_AB_MIX);
    let params_tail = k.view_stereo(PARAMS_TAIL);

    for &addr in CLEAR_CELLS {
        k.slot(addr).set(zero);
    }

    // Select active Bank-5 double-buffer page (`0x0400` when `[e040] & 4 != 0`, `0x0464` when `== 0`,
    // matching `b0003..b0004`: `hset h7, 0x0400; hset h7, 0x0464 | cond 4, 1, 0`).
    let e040 = k.view(DMA_PAGE_FLAG).get(0);
    let page0 = e040.bit_and(imm16(STEP_1_16384)).ne(0.0);
    let page_base = select(
        page0,
        imm16(DMA_PAGE_LOW as f64 * STEP_1_16384),
        imm16(DMA_PAGE_HIGH as f64 * STEP_1_16384),
    );

    // Chunk 0 (`base + 0x00..0x0f`): `0x00/0x01 -> AB_MIX pair`, `0x02..0x0f` -> `PARAMS_A[0..7]`.
    // NOTE (benchmarked 2026-12-29): 10-bit `ldf`/`stf` (`IndexedView`) saved -9 bundles
    // (1672 -> 1663) but failed live DSP5 `k42_cert.py` (`TEST B nz=0/115`) because
    // `DMA_PAGE_LOW`/`HIGH` (`0x0400`/`0x0464`) have bit 10 set; keep the 7-chunk `ldb5h7` loop.
    k.set_hreg(HReg::H7, page_base);
    let p0 = k.load_indexed(MemBank::Bank5, HReg::H7, 0);
    let p1 = k.load_indexed(MemBank::Bank5, HReg::H7, 1);
    ab_mix.set(0, StereoSig::new((p0 * imm16(1.0)).round(), (p1 * imm16(1.0)).round()));
    for i in 0..7u8 {
        let l = k.load_indexed(MemBank::Bank5, HReg::H7, 2 + 2 * i);
        let r = k.load_indexed(MemBank::Bank5, HReg::H7, 3 + 2 * i);
        params_a.set(i as u16, StereoSig::new(l, r));
    }

    // Chunk 1 (`base + 0x10..0x1f`): `PARAMS_A[7..15]`.
    k.set_hreg(HReg::H7, (page_base + imm16(16.0 * STEP_1_16384)).round());
    for i in 0..8u8 {
        let l = k.load_indexed(MemBank::Bank5, HReg::H7, 2 * i);
        let r = k.load_indexed(MemBank::Bank5, HReg::H7, 2 * i + 1);
        params_a.set(7 + i as u16, StereoSig::new(l, r));
    }

    // Chunk 2 (`base + 0x20..0x2f`): `PARAMS_A[15]`, then `PARAMS_B[0..7]`.
    k.set_hreg(HReg::H7, (page_base + imm16(32.0 * STEP_1_16384)).round());
    let l15 = k.load_indexed(MemBank::Bank5, HReg::H7, 0);
    let r15 = k.load_indexed(MemBank::Bank5, HReg::H7, 1);
    params_a.set(15, StereoSig::new(l15, r15));
    for i in 0..7u8 {
        let l = k.load_indexed(MemBank::Bank5, HReg::H7, 2 + 2 * i);
        let r = k.load_indexed(MemBank::Bank5, HReg::H7, 3 + 2 * i);
        params_b.set(i as u16, StereoSig::new(l, r));
    }

    // Chunk 3 (`base + 0x30..0x3f`): `PARAMS_B[7..15]`.
    k.set_hreg(HReg::H7, (page_base + imm16(48.0 * STEP_1_16384)).round());
    for i in 0..8u8 {
        let l = k.load_indexed(MemBank::Bank5, HReg::H7, 2 * i);
        let r = k.load_indexed(MemBank::Bank5, HReg::H7, 2 * i + 1);
        params_b.set(7 + i as u16, StereoSig::new(l, r));
    }

    // Chunk 4 (`base + 0x40..0x47`): `PARAMS_B[15]` and the `PARAMS_MONO` run.
    k.set_hreg(HReg::H7, (page_base + imm16(64.0 * STEP_1_16384)).round());
    let b15_l = k.load_indexed(MemBank::Bank5, HReg::H7, 0);
    let b15_r = k.load_indexed(MemBank::Bank5, HReg::H7, 1);
    params_b.set(15, StereoSig::new(b15_l, b15_r));
    for i in 0..6u8 {
        let v = k.load_indexed(MemBank::Bank5, HReg::H7, 2 + i);
        k.slot(PARAMS_MONO + i as u16).set(v);
    }

    // Chunk 5 (`base + 0x50..0x5f`): write the tail state cells back to
    // the parameter page slots `0x5e/0x5f`.
    k.set_hreg(HReg::H7, (page_base + imm16(80.0 * STEP_1_16384)).round());
    let v19 = k.slot(TAIL_STATE_A).get();
    let v1b = k.slot(TAIL_STATE_B).get();
    k.store_indexed(MemBank::Bank5, HReg::H7, 0x0e, v19);
    k.store_indexed(MemBank::Bank5, HReg::H7, 0x0f, v1b);

    // Chunk 6 (`base + 0x60..0x61`): `PARAMS_TAIL` pair.
    k.set_hreg(HReg::H7, (page_base + imm16(96.0 * STEP_1_16384)).round());
    let v60 = k.load_indexed(MemBank::Bank5, HReg::H7, 0);
    let v61 = k.load_indexed(MemBank::Bank5, HReg::H7, 1);
    params_tail.set(0, StereoSig::new(v60, v61));

    if include_b7_inputs {
        // `b0072..b0087`: Bank-7 input bus (`[0xf000]`) scaled by `[0xa000] * [0xa001]`.
        // `b0072..b0076` (`mov r7, #1; cmp r7, #0; cond !4`) skips the first two `[0xf000]`
        // loads (`f0`/`f1`), leaving `[0001] = [0002] = 0.0`, while channels 2/3 (`f2`/`f3`)
        // read `[0xf000]` unconditionally into `[0003]/[8276]` and `[0004]/[8277]`.
        // NOTE: the two `slot(0xf000).get()` reads model the input-DMA FIFO port:
        // on silicon consecutive reads pop successive bus samples; the linked
        // feed presents one sample per run, so both reads see the same word.
        let g = k.view(IN_GAIN_A).get(0) * k.view(IN_GAIN_B).get(0);
        k.view(COLD_CLEAR_BANK3).set(0, zero);
        k.view(COLD_CLEAR_BANK1).set(0, zero);
        k.view_stereo(STATE_PAIR_0001).set(0, StereoSig::splat(zero));
        let f2 = k.slot(DMA_FIFO).get();
        let f3 = k.slot(DMA_FIFO).get();
        let o = StereoSig::new(f2, f3) * imm24(4.0) * g;
        k.view_stereo(FIFO_HEAD).set(0, o);
        k.view_stereo(FIFO_BANK7).set(0, o);
    }
}

/// Stereo wet/dry split: `out = (v * c_split) * c_hi`, `w = (v - v * c_split) * c_lo`.
fn stereo_split(v: StereoSig, c_split: Sig, c_hi: Sig, c_lo: Sig) -> (StereoSig, StereoSig) {
    let out = v * c_split * c_hi;
    let w = (v - v * c_split) * c_lo;
    (out, w)
}

/// 1-pole stereo lerp with explicit inner rounding barrier matching stock's
/// 2-MAC expansion: `round(a - a * c) + b * c`.
fn one_pole_lerp(a: StereoSig, b: StereoSig, c: Sig) -> StereoSig {
    (a - a * c).round() + b * c
}

/// 2×2 stereo rotation followed by split-gain staging (`o` -> `p_o[0]`,
/// `w` -> `p_x[0]` & `p_x[1]`), using a 7-coeff block `[c_hi, c_lo, c_split, m00, m10, m01, m11]`.
fn rot2x2_split(
    k: &mut KernelBuilder,
    x: StereoSig,
    coeffs: Cells,
    base: u16,
    p_o: StereoCells,
    p_x: StereoCells,
) -> (StereoSig, StereoSig) {
    let cv = k.view(coeffs);
    let m00 = cv.get(base + 3);
    let m10 = cv.get(base + 4);
    let m01 = cv.get(base + 5);
    let m11 = cv.get(base + 6);
    let m = (x * StereoSig::new(m00, m11) + x.swap() * StereoSig::new(m01, m10)).round();
    let c_split = cv.get(base + 2);
    let c_hi = cv.get(base);
    let c_lo = cv.get(base + 1);
    let (o, x0) = stereo_split(m, c_split, c_hi, c_lo);
    k.view_stereo(p_o).set(0, o);
    let px = k.view_stereo(p_x);
    px.set(0, x0);
    px.set(1, x0);
    (o, x0)
}

/// Stage-1 gain/split pair: scales `x` by `4.0` and splits into `out` and `w`
/// using a 3-coeff block `[c_hi, c_lo, c_split]` in `STAGE1_COEFFS`.
fn emit_stage1_pair(
    k: &mut KernelBuilder,
    x: StereoSig,
    base: u16,
    out: StereoCells,
    w: StereoCells,
) {
    let cv = k.view(STAGE1_COEFFS);
    let c_split = cv.get(base + 2);
    let c_hi = cv.get(base);
    let c_lo = cv.get(base + 1);
    let scaled = x * imm24(4.0);
    let (o, wv) = stereo_split(scaled, c_split, c_hi, c_lo);
    k.view_stereo(out).set(0, o);
    k.view_stereo(w).set(0, wv);
}

/// Stage 1 opening stereo gain/filter pair (`stock:42` `b0088..b0100`).
/// Stereo-sugar form of the opening gain/filter bank: pair A `8278/8279`
/// and pair B `826a/826b`, all-adjacent L/R output pairs.
fn emit_stage1(k: &mut KernelBuilder, include_b7_forward: bool) {
    // Pair A (`8278`/`8279`)
    let x = k.view_stereo(STAGE1_TOP_IN).get(0);
    k.view_stereo(STAGE1_MIRROR).set(0, x);
    emit_stage1_pair(k, x, 0, PA_OUT, PA_W);

    // Pair B (`826a`/`826b`)
    let y = k.view_stereo(STAGE1_IN_A).get(0);
    emit_stage1_pair(k, y, 3, PB_OUT, PB_W);

    if include_b7_forward {
        // `L109..L111`: forward `2166`/`2168` to Bank-7 sink `[0xf000]` and `[0xa002]`/`[0xa003]`.
        let v66 = k.view(STAGE1_FWD_A).get(0);
        let v68 = k.view(STAGE1_FWD_B).get(0);
        k.slot(DMA_FIFO).set(v66);
        k.view(IO_FWD_A).set(0, v66);
        k.slot(DMA_FIFO).set(v68);
        k.view(IO_FWD_B).set(0, v68);
    }
}

/// Stereo-sugar form of the pre-filter tail: every section is an adjacent
/// L/R pair view (`StereoCells::pair`); the `2149..214c` / `214d..2150` /
/// `2151..2154` quartets are INTERLEAVED pair runs (L,R,L,R); each 2×2
/// rotation is one pair-coefficient tree `x*G + x.swap()*FB` with
/// lane-symmetric cross-coupled coefficient pairs.
fn emit_stage1_tail(k: &mut KernelBuilder, ext_hooks: Option<(&SubRef, &SubRef, &SubRef)>) {
    let p_ax = k.view_stereo(P_AX);
    let acc_f = k.view_stereo(ACC_F);
    let acc0 = k.view_stereo(ACC0);
    let acc1 = k.view_stereo(ACC1);
    let p_cx = k.view_stereo(P_CX);
    let p_dx = k.view_stereo(P_DX);

    // Section A0 (`L112..L128`): 2x2 cross-mix on `8266/8267` -> `2143/2144`, `2149..214c`, `212f/2130`
    let a_in = k.view_stereo(STAGE1_TAIL_IN_A).get(0) * imm24(0.25);
    let (ao, a_x0) = rot2x2_split(k, a_in, STAGE1_BQ_COEFFS, 0, P_AO, P_AX);
    let c185 = k.view(STAGE1_BQ_COEFFS).get(7);
    acc_f.set(0, ((a_x0 * c185).round() + ao * c185) * imm24(1.0));
    if let Some((ext_6000, _, _)) = ext_hooks {
        let bypass = imm16(0.0).ne(0.0);
        k.call_if(bypass, ext_6000);
    }

    // Section A (`L129..L136`): `2149..214c` with `c186..c188` -> `2139/213a`, `2131..2134`
    let ya = one_pole_lerp(p_ax.get(0), p_ax.get(1), k.view(STAGE1_BQ_COEFFS).get(8));
    k.view_stereo(P_YA).set(0, ya);
    acc0.set(0, ya * k.view(STAGE1_BQ_COEFFS).get(9));
    acc1.set(0, ya * k.view(STAGE1_BQ_COEFFS).get(10));

    // Section B (`L137..L156`): 2x2 cross-mix on `8272/8273` -> `217e/217f`, `2145/2146`, `214d..2150`, `212f/2130`
    let b = k.view_stereo(STAGE1_TAIL_IN_B).get(0);
    k.view_stereo(P_YB2).set(0, b);
    let (o, c_x0) = rot2x2_split(k, b, STAGE1_BQ_COEFFS, 11, P_BO, P_CX);
    let c190 = k.view(STAGE1_ROUTE_COEFFS).get(0);
    let prev2f = acc_f.get(0);
    acc_f.set(0, ((prev2f + c_x0 * c190).round() + o * c190) * imm24(4.0));
    if let Some((_, ext_6003, _)) = ext_hooks {
        let bypass = imm16(0.0).ne(0.0);
        k.call_if(bypass, ext_6003);
    }

    // Section C (`L157..L167`): `214d..2150` with `c191..c193` -> `213b/213c`, `2131..2134` (accumulate)
    let yc = one_pole_lerp(p_cx.get(0), p_cx.get(1), k.view(STAGE1_ROUTE_COEFFS).get(1));
    k.view_stereo(P_YC).set(0, yc);
    acc0.set(0, acc0.get(0) + yc * k.view(STAGE1_ROUTE_COEFFS).get(2));
    acc1.set(0, acc1.get(0) + yc * k.view(STAGE1_ROUTE_COEFFS).get(3));

    // Section D (`L168..L198`): 3rd 2x2 rotation + 1-pole filter -> `2147/2148`, `2151..2156`,
    // bypass-gated `call 0x6006`, plus Bank-4 input routing copies.
    let _ = rot2x2_split(k, yc, STAGE1_ROUTE_COEFFS, 4, P_DO, P_DX);
    if let Some((_, _, ext_6006)) = ext_hooks {
        let bypass = imm16(0.0).ne(0.0);
        k.call_if(bypass, ext_6006);
    }
    let yd = one_pole_lerp(p_dx.get(0), p_dx.get(1), k.view(STAGE1_ROUTE_COEFFS).get(11));
    k.view_stereo(P_DY).set(0, yd);

    // Input routing copies (`L191..L198`)
    let c19c = k.view(STAGE1_ROUTE_COEFFS).get(12);
    k.view_stereo(W_A).set(0, k.view_stereo(STAGE1_RES_A).get(0));
    k.view_stereo(W_B).set(0, k.view_stereo(STAGE1_RES_B).get(0));
    k.view_stereo(W_C).set(0, k.view_stereo(STAGE1_RES_C).get(0) * c19c);
    k.view_stereo(W_D).set(0, k.view_stereo(STAGE1_RES_D).get(0));
}

/// Stereo-sugar form of the 16-band 3-pass allpass bank. Layout table:
/// inputs/outputs are 16-element L runs with R runs at `+16`
/// (`StereoCells::with_stride(_, 16, 16)`); `state`/`feed` are single
/// adjacent L/R pairs (`StereoCells::pair`); coefficients ride the stock
/// modulo fold `base + i % 8` (`FoldCells`, plain slot loads, no params
/// page needed).
/// Every per-band tree is channel-identical, so the whole section is
/// `StereoSig` pair arithmetic; L/R pair provenance rides the export
/// (`stereo_colocate` pins).
#[allow(clippy::too_many_arguments)]
fn emit_allpass_band_bank(
    k: &mut KernelBuilder,
    state: StereoCells,
    feed: StereoCells,
    in_a: StereoCells,
    in_b: StereoCells,
    c_tab: FoldCells,
    split_tab: FoldCells,
    out_ab: StereoCells,
    out_cd: StereoCells,
) {
    let st = k.view_stereo(state);
    let feed = k.view_stereo(feed);
    let in_a = k.view_stereo(in_a);
    let in_b = k.view_stereo(in_b);
    let out_ab_v = k.view_stereo(out_ab);
    let out_cd_v = k.view_stereo(out_cd);

    // Pass 1: per-band state accumulation + allpass outputs, one pair tree.
    for i in 0..16u16 {
        let a = in_a.get(i);
        let b = in_b.get(i);
        let c = k.slot_folded(c_tab, i).get();

        let sum = a + b;
        st.set(0, st.get(0) + sum * c);
        out_cd_v.set(i, b - b * c);

        let bp = (a + feed.get(0) * c).round();
        out_ab_v.set(i, bp - a * c);
    }

    // Pass 2: 8-band lo/hi gain split via the `split_tab` fold.
    let lo = k.view_stereo(StereoCells::with_stride(out_ab.base, 8, out_ab.stride));
    let hi = k.view_stereo(StereoCells::with_stride(out_ab.base + 8, 8, out_ab.stride));
    for i in 0..8u16 {
        let c = k.slot_folded(split_tab, i).get();
        let l = lo.get(i);
        let h = hi.get(i);
        lo.set(i, l - l * c);
        hi.set(i, h * c);
    }

    // Pass 3: 16-band 1-pole blend via the `c_tab` fold.
    for i in 0..16u16 {
        let c = k.slot_folded(c_tab, i).get();
        let x0 = in_a.get(i);
        let x1 = in_b.get(i);
        let o = out_ab_v.get(i);

        out_ab_v.set(i, one_pole_lerp(x0, o, c));
        out_cd_v.set(i, x1 - x1 * c);
    }
}

/// Stereo-sugar form of the 16-channel resonator filter bank. Layout: the
/// per-channel delay slots form TEN split-bank pair runs — L at
/// `Bank0[b0_start + d + 10i]`, R at `Bank1[b1_start + d + 2 + 12i]`
/// (`StereoCells::split`, d = 0..9; the +2 is the R-side slot skew).
/// Inputs/outputs are 16-run block pairs; coefficients are plain per-tap
/// `0xc0xx + i` runs. Every section (feedforward cascade, damping,
/// feedback, output shaping) is channel-identical, so the whole bank is
/// `StereoSig` pair arithmetic with pair provenance on every node.
fn emit_resonator_bank(
    k: &mut KernelBuilder,
    b0_start: u16,
    b1_start: u16,
    in_lr: StereoCells,
    out_lr: StereoCells,
) {
    let half = imm16(0.5);
    let x_in = k.view_stereo(in_lr);
    let out = k.view_stereo(out_lr);
    // Split-bank state runs (R skewed +2; L pitch 10, R pitch 12).
    let s0 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_X));
    let s1 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_S1));
    let s2 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_S2));
    let s3 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_S3));
    let s4 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_R4));
    let s5 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_U));
    let s6 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_P));
    let s7 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_V));
    let s8 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_O));
    let s9 = k.view_stereo(res_state(b0_start, b1_start, RES_RES_W));

    for i in 0..16u16 {
        // 3-tap feedforward (software-pipelined coefficient placement is
        // the scheduler's job once pair provenance is on the tree).
        let x = x_in.get(i);
        s0.set(i, x);
        let c097 = k.view(RES_IN_GAIN).get(i);
        let r0 = (x * c097).round();

        let s1v = s1.get(i);
        let c0a7 = k.view(RES_FF1).get(i);
        let r1 = (r0 + s1v * c0a7).round();

        let s2v = s2.get(i);
        let c0b7 = k.view(RES_FF2).get(i);
        let c0c7 = k.view(RES_CROSS).get(i);
        let r2 = r1 + s2v * c0b7;
        s1.set(i, r2);
        let c0d7 = k.view(RES_FF_T2).get(i);
        let t2 = (s2v * c0d7).round();

        let s3v = s3.get(i);
        let c0e7 = k.view(RES_FF3).get(i);
        let r3 = (t2 + r2 * c0c7).round();
        let r4 = r3 + s3v * c0e7;
        s2.set(i, r4);
        s4.set(i, r4);

        // Damping/feedback section. The inner `.round()` barriers were
        // removed 2026-12-27: stock computes these 3-term sums on ONE
        // 1-unit Mac (`mac_p1p2c0r`, Y nibble = 8 + reg), one truncation at
        // the Mac output. The 2026-12-23 fusion attempt CERT-FAILED because
        // the assembled register-Y words carried Y nibble bit 3 CLEAR
        // (product-less adder, digest 3a0a1697...); the live DSP5 chan 4
        // Y[3] probe (`/tmp/opencode/mac_y_probe/probe_y3.py`: 0x7c42 ->
        // 26.0 vs 0x7c4a -> 32.0, C inert, 0x478 pair clean) shows bit 3
        // GATES the register-Y product, and the scheduler now binds these
        // trees to `mac_p1p2c0r` (see `isa_bridge.toml` law notes).
        let c0f7 = k.view(RES_DAMP_FB).get(i);
        let w = s9.get(i);
        let v = s7.get(i);
        let a = (r4 * half - w).round();
        let p = (w + v + w * c0f7).round();
        s6.set(i, p);

        let u = s5.get(i);
        let b = a + u * half;
        let c107 = k.view(RES_DAMP_GAIN).get(i);
        let c = (b * c107 - p).round();
        let o = c + w + c * c0f7;
        s8.set(i, o);

        // Output shaping; the results also land in the two R-bank-only
        // cells `Bank1[b1_start + 12i]` (L value) and `+1` (R value),
        // which live outside every pair run, so they are explicit slots.
        let c117 = k.view(RES_OUT_CPL).get(i);
        let c087 = k.view(RES_OUT_GAIN).get(i);
        // NOTE: reading `s4` back (2 pair loads/tap) is INTENTIONAL:
        // register-reusing `r4` at `out_s` extends its live range across
        // the damping tail and regressed cpsat 582 -> 615 (peak-8 machine,
        // spills in the tail). Measured 2026-12-23.
        let out_s = (s4.get(i) + o * c117) * c087;
        k.view_stereo(StereoCells::pair(b1_start + 12 * i)).set(0, out_s);

        let c077 = k.view(RES_DRY_BLEND).get(i);
        let st = (out_s * c077).round();
        let x2 = x_in.get(i); // INTENTIONAL re-load (NOT `x`): reusing the
        // tap-head `x` extends its live range across the whole tap; the
        // cpsat census measured the dedup regressive (292->310, 2026-12-23).
        // Barrier removed 2026-12-27: stock's dry-blend shape is the 1-unit
        // `mac_p1p2wp2c0r` (Y nibble = 8 + c077, product gated by Y[3], live
        // DSP5 chan 4 probe `/tmp/opencode/mac_y_probe/probe_y3.py`; the
        // 2026-12-23 cert FAIL was the Y[3]=CLEAR product-less adder, digest
        // 3a0a1697..., see `isa_bridge.toml` law notes).
        out.set(i, x2 - x2 * c077 + st);
    }
}

/// Shared 16-channel resonator 2×2 rotation & gain matrix (`stock:42` `b933..b1028`).
/// Stereo-sugar form of the 16-channel resonator gain stage: input and
/// output are 16-run block pairs (`StereoCells::with_stride`), all five
/// coefficients are per-channel runs, and the cross-mix is the standard
/// pair-coefficient tree `x*G(c1,c4) + x.swap()*FB(c3,c2)`.
fn emit_resonator_gain(
    k: &mut KernelBuilder,
    in_lr: StereoCells,
    out_pre: StereoCells,
    out_post: StereoCells,
) {
    let x_in = k.view_stereo(in_lr);
    let pre = k.view_stereo(out_pre);
    let post = k.view_stereo(out_post);
    for i in 0..16u16 {
        let x = x_in.get(i);
        let c1 = k.view(RG_M11).get(i);
        let c2 = k.view(RG_M12).get(i);
        let c3 = k.view(RG_M21).get(i);
        let c4 = k.view(RG_M22).get(i);
        let c5 = k.view(RG_GAIN).get(i);

        let m = (x * StereoSig::new(c1, c4)).round() + x.swap() * StereoSig::new(c3, c2);
        pre.set(i, m);
        post.set(i, m * c5);
    }
}

/// 16-channel synthesis sum/feedback bank (`stock:42` `b1028..b1124`).
/// Stereo-sugar form of the synth bank: stride-16 pair runs, modulo-fold
/// coefficients (`c1b5 + i%8`, `c1bd + i%8`), and the `2114/2115`
/// accumulator as a single `StereoCells::pair` view.
fn emit_synth_bank(k: &mut KernelBuilder) {
    let a = k.view_stereo(GAIN_OUT_A);
    let b = k.view_stereo(GAIN_OUT_B);
    let out_s = k.view_stereo(SYNTH_H);
    let acc = k.view_stereo(SYNTH_ACC);
    let y0 = k.view_stereo(SYNTH_Y0);
    let y1 = k.view_stereo(SYNTH_Y1);
    let o44 = k.view_stereo(SYNTH_O44);
    let o46 = k.view_stereo(SYNTH_O46);
    for i in 0..16u16 {
        let av = a.get(i);
        let bv = b.get(i);
        let cb = k.slot_folded(SYNTH_B_COEFFS, i).get();
        let cg = k.view(SYNTH_GAIN).get(i);

        let s = (((av * cb).round() + bv * cb) * cg).round();
        out_s.set(i, s);
        acc.set(0, acc.get(0) + s);

        let cd = k.slot_folded(SYNTH_D_COEFFS, i).get();
        let y0v = y0.get(i);
        o44.set(i, y0v - y0v * cd);
        let y1v = y1.get(i);
        o46.set(i, y1v - y1v * cd);
    }
}

/// Stereo-sugar form of the synth bank extension: two stride-16 pair-run
/// loops over `2440..2490`, folding coefficients at `i % 8`, with the
/// `212f/2130` and `2116/2117` pair accumulators as `StereoCells::pair`.
fn emit_synth_bank_ext(k: &mut KernelBuilder) {
    let four = imm24(4.0);
    let a = k.view_stereo(SYNTH_O44);
    let b = k.view_stereo(SYNTH_O46);
    let h = k.view_stereo(SYNTH_H);
    let acc_f = k.view_stereo(ACC_F);
    for i in 0..16u16 {
        let av = a.get(i);
        let bv = b.get(i);
        let hv = h.get(i);
        let c1cd = k.slot_folded(SYNTH_EXT_C_COEFFS, i).get();
        let t = (av + bv).round() + hv * c1cd;
        let c1c5 = k.slot_folded(SYNTH_EXT_D_COEFFS, i).get() * four;
        acc_f.set(0, acc_f.get(0) + t * c1c5);
    }

    let o52 = k.view_stereo(OUT_BUS_520);
    let o54 = k.view_stereo(OUT_BUS_540);
    let acc_16 = k.view_stereo(SYNTH_ACC2);
    for i in 0..16u16 {
        let c = k.slot_folded(SYNTH_EXT_MIX_COEFFS, i).get();
        let av = a.get(i);
        let bv = b.get(i);
        let sum = av + bv;
        acc_16.set(0, acc_16.get(0) + sum * c);
        o52.set(i, av - av * c);
        o54.set(i, bv - bv * c);
    }
}

/// 32-tap stereo output sum bank (`stock:42` `b1254..b1350`):
/// Accumulates `[2520..252f]/[2530..253f]` weighted by `c127+i` / `c147+i` and
/// `[2540..254f]/[2550..255f]` weighted by `c137+i` / `c157+i` into `2131..2134`.
/// Stereo-sugar form of the output sum: two stride-16 pair-run inputs,
/// coefficient runs, and the `2131/2132` + `2133/2134` accumulators as
/// `StereoCells::pair` views (exact per-accumulator rounding preserved).
fn emit_output_sum(k: &mut KernelBuilder) {
    let acc0 = k.view_stereo(ACC0);
    let acc1 = k.view_stereo(ACC1);
    for &(ring, c1_run, c2_run) in &[
        (OUT_BUS_520, OUTSUM_COEF_A, OUTSUM_COEF_B),
        (OUT_BUS_540, OUTSUM_COEF_C, OUTSUM_COEF_D),
    ] {
        let x = k.view_stereo(ring);
        let c1v = k.view(c1_run);
        let c2v = k.view(c2_run);
        for i in 0..16u16 {
            let xv = x.get(i);
            let c1 = c1v.get(i);
            acc0.set(0, acc0.get(0) + (xv * c1).round());
            let c2 = c2v.get(i);
            acc1.set(0, acc1.get(0) + xv * c2);
        }
    }
}

/// Stereo-sugar form of the output tail: the 8-channel fold-down is four
/// stride-16 pair runs summed into an INTERLEAVED pair run
/// (`FOLD_DEST`); the copy/unit/tag sections
/// stay explicit slots (single-cell I/O, no L/R pairing).
fn emit_output_tail(k: &mut KernelBuilder, include_meters: bool) {
    let copies: &[(u16, u16)] = &TAIL_LINKS;
    for &(src, dst) in copies {
        let v = k.slot(src).get();
        k.slot(dst).set(v);
    }

    // 8-channel stereo fold-down (`sum8`) into `0x2584..0x2593`, plus `827a/827b -> 2594/2595`.
    let q0 = k.view_stereo(TAIL_Q0);
    let q1 = k.view_stereo(TAIL_Q1);
    let q2 = k.view_stereo(TAIL_Q2);
    let q3 = k.view_stereo(TAIL_Q3);
    let fold = k.view_stereo(FOLD_DEST);
    for i in 0..8u16 {
        let s = (q0.get(i) + q1.get(i)).round() + q2.get(i) + q3.get(i);
        fold.set(i, s);
    }
    let src7a = k.view_stereo(TAIL_SRC_827A);
    let dst94 = k.view_stereo(TAIL_DST_94);
    dst94.set(0, src7a.get(0));

    if include_meters {
        emit_meters(k, true);
    }

    // `b1576..b1585`: scale `0x2584..0x258b` by `0.25` into Bank-7 sink `0xf000`.
    let qtr = imm24(0.25);
    for i in 0..8u16 {
        let v = k.view(SINK_SRC_BASE).get(i) * qtr;
        k.slot(DMA_FIFO).set(v);
    }

    // `b1586..b1595`: unit-scale Bank-3 (`IOMD0`) outputs in place.
    let one = imm16(1.0);
    for &addr in &BANK7_OUT_CELLS {
        let v = k.slot(addr).get() * one;
        k.slot(addr).set(v);
    }

    // `b1596..b1597`: forward `0xe043` -> `0xa01a`.
    let tag = k.view(DMA_TAG).get(0);
    k.view(DMA_TAG_FWD).set(0, tag);
}

/// Stereo-sugar form of the final mix: every read/write cell pair is
/// adjacent (`StereoCells::pair`) except `2118/211a` and `2127/2129`
/// (stride-2 pair views); each accumulation chain is one `StereoSig`
/// tree, so L/R lanes stay paired through the whole section.
fn emit_final_mix(k: &mut KernelBuilder) {
    let p_a6 = k.view_stereo(MIX_A6);
    let p_a8 = k.view_stereo(MIX_A8);
    let p_3d = k.view_stereo(W_D);
    let p_10 = k.view_stereo(MIX_ACC);
    let p_1e = k.view_stereo(ENV_TAP0);
    let p_20 = k.view_stereo(ENV_TAP1);
    let p_37 = k.view_stereo(PB_W);
    let p_39 = k.view_stereo(P_YA);
    let p_3b = k.view_stereo(P_YC);
    let p_d0 = k.view_stereo(STATE_PAIR_0001);

    // `b1425..b1437` -> `0x215b`/`0x215c`.
    let c012 = k.view(MIX_COEFFS_C012).get(0);
    let mut s = (p_a6.get(0) + p_a8.get(0) * c012).round();
    let c013 = k.view(MIX_COEFFS_C012).get(1);
    s = (s + p_3d.get(0) * c013).round();
    for p in [&p_10, &p_1e, &p_20] {
        s = (s + p.get(0)).round();
    }
    let c014 = k.view(MIX_COEFFS_C012).get(2);
    s = (s + p_37.get(0) * c014).round();
    for p in [&p_39, &p_3b] {
        s = (s + p.get(0)).round();
    }
    let c177 = k.view(MIX_GAIN_177).get(0);
    let d0 = p_d0.get(0);
    s = s + (d0 - d0 * c177).round();
    let p_5b = k.view_stereo(OUT_BUS_5B);
    p_5b.set(0, s);

    // `b1437..b1445` -> `0x215d`/`0x215e`.
    let p_14 = k.view_stereo(SYNTH_ACC);
    let p_3f = k.view_stereo(PA_OUT);
    let p_41 = k.view_stereo(PB_OUT);
    let p_43 = k.view_stereo(P_AO);
    let p_45 = k.view_stereo(P_BO);
    let p_47 = k.view_stereo(P_DO);
    let c015 = k.view(MIX_COEFFS_C012).get(3);
    let mut t = (p_a6.get(0) + p_3d.get(0) * c015).round();
    for p in [&p_14, &p_3f, &p_41, &p_43, &p_45] {
        t = (t + p.get(0)).round();
    }
    t = t + p_47.get(0);
    let p_5d = k.view_stereo(OUT_BUS_5D);
    p_5d.set(0, t);

    // `b1445..b1449` -> `0x215f`/`0x2160`.
    let p_16 = k.view_stereo(SYNTH_ACC2);
    let p_55 = k.view_stereo(P_DY);
    let c016 = k.view(MIX_COEFFS_C012).get(4);
    let u = ((p_a6.get(0) + p_a8.get(0) * c016).round() + p_16.get(0)).round() + p_55.get(0);
    let p_5f = k.view_stereo(OUT_BUS_5F);
    p_5f.set(0, u);

    // `b1449..b1464`: copy `215b/215c -> 2118/211a` + 3-stage feedback filter.
    let c5b = p_5b.get(0);
    let p_18 = k.view_stereo(SYNTH_ACC3);
    p_18.set(0, c5b);

    let p_1c = k.view_stereo(BUS_211C);
    let p_2a = k.view_stereo(W_C);
    let p_61 = k.view_stereo(OUT_BUS_61);
    let c1e7 = k.view(MIX_COEFFS_C1E7).get(0);
    let v1c = p_1c.get(0);
    let f1 = (v1c * c1e7).round() + p_2a.get(0);
    p_61.set(0, f1);
    let p_57 = k.view_stereo(W_A);
    let p1 = (v1c + p_57.get(0) * c1e7).round();
    let g1 = p1 - v1c * c1e7;
    let p_80 = k.view_stereo(FINAL_2580);
    p_80.set(0, g1);

    let p_2d = k.view_stereo(BUS_2D);
    let p_26c = k.view_stereo(MIX_RES_C);
    let c1e8 = k.view(MIX_COEFFS_C1E7).get(1);
    let p_2d_v = p_2d.get(0);
    let f2 = (g1 * c1e8).round() + p_2d_v;
    p_26c.set(0, f2);
    p_2d.set(0, f2);

    let p_59 = k.view_stereo(W_B);
    let p_82 = k.view_stereo(FINAL_2582);
    let g2 = one_pole_lerp(g1, p_59.get(0), c1e8);
    p_82.set(0, g2);

    let p_27 = k.view_stereo(ENV_BLEND_27);
    let p_2f = k.view_stereo(ACC_F);
    let p_268 = k.view_stereo(MIX_RES_A);
    let c1e9 = k.view(MIX_COEFFS_C1E7).get(2);
    let c1ea = k.view(MIX_COEFFS_C1E7).get(3);
    let m = (g2 * c1e9).round() + p_27.get(0) * c1ea;
    let o3 = p_2f.get(0) + m * imm24(4.0);
    p_268.set(0, o3);
    p_2f.set(0, o3);
}

/// Stereo-sugar form of the wet/dry mix: all L/R cells are adjacent
/// pairs except the outputs `2126/2128`, `2165/2167`, `2169/216b`,
/// `2172/2174` (stride-2 pair views); the mono fold `2171` is the
/// explicit cross-lane `mac` from the pair's lanes.
fn emit_wet_dry_mix(k: &mut KernelBuilder) {
    let scale = imm24(0.0625);
    let qtr = imm24(0.25);
    let half = imm16(0.5);

    let p_24 = k.view_stereo(ENV_TAP3);
    let p_26 = k.view_stereo(ENV_BLEND_26);
    let c00b = k.view(WETDRY_COEFFS_C00B).get(0);
    let v26 = p_24.get(0) * c00b;
    p_26.set(0, v26);

    let c00c = k.view(WETDRY_COEFFS_C00B).get(1);
    let c1eb = k.view(WETDRY_COEFFS_C1EB).get(0);
    let p_a8 = k.view_stereo(MIX_A8);
    let a = ((v26 * c00c).round() + p_a8.get(0) * c1eb).round();
    let c177 = k.view(MIX_GAIN_177).get(0);
    let c1ec = k.view(WETDRY_COEFFS_C1EB).get(1);
    let p_d0 = k.view_stereo(STATE_PAIR_0001);
    let b = (a + p_d0.get(0) * c177).round() + p_a8.get(0) * c1ec;
    let c1ee = k.view(WETDRY_COEFFS_C1EB).get(3);
    let c1ef = k.view(WETDRY_COEFFS_C1EB).get(4);
    let p_35 = k.view_stereo(PA_W);
    let p_37 = k.view_stereo(PB_W);
    let c = (p_35.get(0) + (b * c1ee).round()).round() + p_37.get(0) * c1ef;

    let p_63 = k.view_stereo(WETDRY_63);
    let p63 = c * scale;
    p_63.set(0, p63);
    let p_69 = k.view_stereo(WETDRY_69);
    let c00d = k.view(WETDRY_COEFFS_C00B).get(2);
    p_69.set(0, p63 * c00d);
    let p_65 = k.view_stereo(WETDRY_65);
    p_65.set(0, a * scale * c00d);

    let p_5d = k.view_stereo(OUT_BUS_5D);
    let c00b2 = k.view(WETDRY_COEFFS_C00B).get(0);
    let c00f = k.view(WETDRY_COEFFS_C00B).get(4);
    let p63b = p_63.get(0);
    let d = p_5d.get(0) * c00b2 * scale;
    let y = (p63b + d * c00f).round();
    let w = (y - p63b * c00f).round();
    let c1f1 = k.view(WETDRY_COEFFS_C1EB).get(6);
    let e = w + p_a8.get(0) * scale * c1f1;
    let p_6d = k.view_stereo(WETDRY_6D);
    let c00e = k.view(WETDRY_COEFFS_C00B).get(3);
    p_6d.set(0, e * c00e);

    let p_5f = k.view_stereo(OUT_BUS_5F);
    let p_6f = k.view_stereo(WETDRY_6F);
    let c010 = k.view(WETDRY_COEFFS_C00B).get(5);
    p_6f.set(0, p_5f.get(0) * scale * c010);

    let p_61 = k.view_stereo(OUT_BUS_61);
    let c011 = k.view(WETDRY_COEFFS_C00B).get(6);
    let o71 = p_61.get(0) * qtr * c011;
    let p_72 = k.view_stereo(WETDRY_72);
    p_72.set(0, o71);
    let mono71 = o71.l() * half + o71.r() * half;
    k.view(WETDRY_71).set(0, mono71);
}

/// 16-channel stereo mixer + accumulator (`stock:42` `b1350..b1399`).
/// The stock bundle stream accumulates the two mix sums IN REGISTERS across
/// the 16 channels (its `b18b` bundles chain `addxy`/`ymsubd` into `r0`/`r4`
/// and store `[2110]`/`[2111]` exactly ONCE; sec0 census: stock st x1 vs the
/// naive memory-RMW port's x17 each). Registerizing the accumulator keeps
/// the `.round()` chain bit-exact (same order) and removes 30 `st` + 30 `ld`
/// T-slot ops -- T slots are the binding capacity (3/bundle).
/// Stereo-sugar form of the 16-iteration mix accumulation loop: stride-16
/// pair-run inputs, stride-16 pair-run outputs, modulo-fold coefficient
/// run, and the `2110/2111` accumulator as one `StereoCells::pair` view.
fn emit_mix_loop(k: &mut KernelBuilder) {
    let a = k.view_stereo(OUT_BUS_520);
    let b = k.view_stereo(OUT_BUS_540);
    let o = k.view_stereo(MIX_OUT_RUN);
    let accp = k.view_stereo(MIX_ACC);
    let mut acc = accp.get(0);
    for i in 0..16u16 {
        let v = a.get(i) + b.get(i);
        o.set(i, v);
        let c = k.slot_folded(MIX_COEFFS, i).get();
        acc = (acc + v * c).round();
    }
    accp.set(0, acc);
}

/// Shared post-tap 1-pole blend filter (`stock:42` `b1406..1412`, `b1420..1426`).
fn emit_tap_blend(
    k: &mut KernelBuilder,
    tap: StereoCells,
    feed: StereoCells,
    coeffs: (Cells, Cells, Cells),
    out: StereoCells,
) {
    let tapv = k.view_stereo(tap);
    let feedv = k.view_stereo(feed);
    let outv = k.view_stereo(out);
    let c_in = k.view(coeffs.0).get(0);
    let c_wet = k.view(coeffs.1).get(0);
    let c_lp = k.view(coeffs.2).get(0);
    let t = tapv.get(0) * c_in * c_wet;
    let f = feedv.get(0) * c_wet;
    outv.set(0, one_pole_lerp(t, f, c_lp));
}

/// Shared post-tap 1-pole lerp (`stock:42` `b1470..1473`, `b1479..1482`,
/// `mac_p1p2wp2c0` at Y = 8 + reg: the 1-unit with-product `mac_p1p2wp2c0r`
/// form, Y[3] product gate measured 2026-12-27, DSP5 chan 4).
fn emit_tap_sum(
    k: &mut KernelBuilder,
    tap: StereoCells,
    feed: StereoCells,
    c_in: Cells,
    out: StereoCells,
) {
    let tapv = k.view_stereo(tap);
    let feedv = k.view_stereo(feed);
    let outv = k.view_stereo(out);
    let c = k.view(c_in).get(0);
    let f = feedv.get(0);
    let st = (tapv.get(0) * c).round();
    // Barrier removed 2026-12-27: stock b1472/b1481 compute `f - f*c + st`
    // on ONE with-product `wp2c0` Mac (single truncation).
    outv.set(0, f - f * c + st);
}

/// Delay-ring tap 0/1 envelope + `call_if_else` (`stock:42` `b1399..1405`, `b1412..1419`).
#[allow(clippy::too_many_arguments)]
fn emit_tap_env_fb(
    k: &mut KernelBuilder,
    sum: StereoSig,
    c_in: Cells,
    c_lp: Cells,
    out_pair: StereoCells,
    zero_pair: StereoCells,
    out_mono: Cells,
    desc: DelayTapDesc,
    call_pair: Option<(&SubRef, &SubRef)>,
    clear_at_site: bool,
) {
    let c0 = k.view(c_in).get(0);
    let clp = k.view(c_lp).get(0);
    let x = sum * c0;
    // `b1400`/`b1414` clear `r6 = 0` via `cond 0, 13, 6`, then zero the tap read slots
    // (`2005/2006`, `200a/200b`) prior to the delay-ring call.
    let zero = imm16(0.0);
    k.view_stereo(zero_pair).set(0, StereoSig::splat(zero));
    k.view_stereo(out_pair).set(0, x);

    let acc = k.view_stereo(W_C);
    acc.set(0, acc.get(0) + x * clp);

    // `mac_p1wc1`: `0.5 * x_l + 0.5 * x_r`
    let half = imm16(0.5);
    let mono = x.l() * half + x.r() * half;
    k.view(out_mono).set(0, mono);

    k.set_hreg(HReg::H7, imm24(desc.b0_slot_q14));
    k.set_hreg(HReg::H6, imm24(desc.dma_desc));
    k.set_hreg(HReg::H5, imm24(desc.clear_len_q14));
    k.set_hreg(HReg::H4, imm24(desc.clear_base_q14));
    if clear_at_site {
        emit_inline_delay_clear(k, desc);
    }
    if let Some((ext_sub, sec1_sub)) = call_pair {
        let cc4: Cond = imm16(0.0).ne(0.0);
        k.call_if_else(cc4, ext_sub, sec1_sub);
    }
}

/// Phase 1b (raw-bundle plan): inline the bank-2 delay-window clear at the
/// tap-envelope call sites as NON-CHAINED `stb2_8a` stores
/// (`bank2[h6 + Y]`, Y 0..15, NO post-inc — probe_stb2_8a 2026-12-23: each
/// writes EXACTLY ONE word; pairs write both words; 8a|8c mixes drop the 8a).
/// The `stb2_8c` post-inc chain serialized all 130 clear stores (each store
/// depended on the prior h4 write: ~+101 raw sec0 bundles). Here the h6 base
/// is a static immediate per 16-cell group (`SetHReg` imm), so the export
/// tracks EXACT cell addresses (base + Y) and stores to disjoint cells are
/// independent: cpsat absorbs them into sec0's slack T-slot bundles (2/bundle).
/// SITE ANCHORING is preserved by the dep edges (each store after every
/// prior bank-2 indexed read / wild write). `h6` is the tap-DMA descriptor
/// (`desc.dma_desc`): the sites set it right before the batch, so the batch ends
/// with a restore `hset`.
pub fn emit_inline_delay_clear(k: &mut KernelBuilder, h_desc: impl Into<DelayTapDesc>) {
    let desc = h_desc.into();
    let rem_words = desc.clear_words();
    if rem_words == 0 {
        return;
    }
    let mut done = 0u32;
    while done < rem_words {
        let n = (rem_words - done).min(16);
        // Group base: word index clear_base_q14*16384 + done (exact in Q14).
        k.set_hreg(HReg::H6, imm24(desc.clear_base_q14 + f64::from(done) * STEP_1_16384));
        for y in 0..n {
            k.store_indexed(MemBank::Bank2, HReg::H6, u8::try_from(y).unwrap(), imm16(0.0));
        }
        done += n;
    }
    // Restore the tap-DMA h6 descriptor for the following sample's traffic.
    k.set_hreg(HReg::H6, imm24(desc.dma_desc));
}

fn emit_tap_env_simple(
    k: &mut KernelBuilder,
    in_lr: StereoCells,
    c_in: Cells,
    out_pair: StereoCells,
    desc: DelayTapDesc,
    call_pair: Option<(&SubRef, &SubRef)>,
    clear_at_site: bool,
) {
    let inp = k.view_stereo(in_lr);
    let op = k.view_stereo(out_pair);
    let c = k.view(c_in).get(0);
    op.set(0, inp.get(0) * c);
    k.set_hreg(HReg::H7, imm24(desc.b0_slot_q14));
    k.set_hreg(HReg::H6, imm24(desc.dma_desc));
    k.set_hreg(HReg::H5, imm24(desc.clear_len_q14));
    k.set_hreg(HReg::H4, imm24(desc.clear_base_q14));
    if clear_at_site {
        emit_inline_delay_clear(k, desc);
    }
    if let Some((ext_sub, sec1_sub)) = call_pair {
        let cc4: Cond = imm16(0.0).ne(0.0);
        k.call_if_else(cc4, ext_sub, sec1_sub);
    }
}

/// Bank-5 peak-meter bank (`stock:42` `b1552..b1575`).
pub fn emit_meters(k: &mut KernelBuilder, with_reset_flag: bool) {
    let reset = if with_reset_flag {
        let flag = k.view(METER_RESET_FLAG).get(0);
        let prev_flag = k.view(METER_FLAG_RAW).get(0);
        k.view(METER_FLAG_PREV).set(0, flag);
        Some(flag.bit_xor(prev_flag).ne(0.0))
    } else {
        None
    };

    let pairs: &[(u16, u16)] = &METER_LINKS;
    for &(src, dst) in pairs {
        let x = k.slot(src).get();
        let raw_prev = k.slot(dst).get();
        let prev = match reset {
            Some(r) => select(r, imm16(0.0), raw_prev),
            None => raw_prev,
        };
        k.slot(dst).set(x.abs().max(prev));
    }
}

/// Register the `stock:42` `sec1` delay-ring bookkeeping subroutine on `prog`:
/// writes `0.0` to `Bank0[floor(h7 * 16384)]` and returns. (The 130 Bank-2
/// delay-window clear stores are inlined at the four tap-envelope sites via
/// `emit_inline_delay_clear`.)
fn define_sec1_delay_clear(prog: &mut Program) -> SubRef {
    // Phase 1 (raw-bundle plan, CERTIFIED 2026-12-22): the 130 bank-2 clear
    // stores run INLINE in sec0 at the four tap-envelope call sites
    // (`emit_inline_delay_clear`), spread by the scheduler into sec0's spare
    // T slots. This sub keeps only the per-call Bank-0 bookkeeping write, so
    // the static `sec1_*` census collapses from the 92-bundle loop cascade
    // to this handful of bundles.
    //
    // A 9-bundle self-tail-calling loop with jmp-delay-slot store FILL was
    // tried (2026-12-23, sec1 static 9) and REJECTED: the corpus shows NO
    // taken-jmp loops anywhere (sec0 is straight-line; iteration happens by
    // re-entry at the site cascade + cond gating -- the strict per-sample
    // budget determinism philosophy), and the full-program cert died with
    // the edsl side silent (edsl_nz=0/115, deterministic 6/6). The
    // delay-fill law is unproven on silicon (standalone probes confounded
    // by the F-word-9 counter seeding). The certified inline design ships.
    prog.define_sub("sec1_delay_clear", move |k| {
        k.store_indexed(MemBank::Bank0, HReg::H7, 0, imm16(0.0));
    })
}

/// Stereo-sugar tap 0/1 orchestration: each tap sum is one pair tree
/// (adjacent pair reads `20aa/20ab`... + lane-coefficient `c008`).
fn emit_taps_0_1(
    k: &mut KernelBuilder,
    ext_5800: Option<&SubRef>,
    ext_5000: Option<&SubRef>,
    sec1: Option<&SubRef>,
    clear_at_site: bool,
) {
    // Tap 0 envelope (`b1399..b1405`)
    let p_aa = k.view_stereo(TAP_IN_AA);
    let p_31 = k.view_stereo(ACC0);
    let t0 = p_aa.get(0) + p_31.get(0);
    emit_tap_env_fb(
        k,
        t0,
        TAP_COEF_0,
        TAP_BLEND_0,
        TAP0_IN,
        TAP0_RING,
        TAP0_ENV,
        TAP0_DESC,
        ext_5800.zip(sec1),
        clear_at_site,
    );
    // Tap 0 filter (`b1406..b1412`)
    emit_tap_blend(
        k,
        TAP0_RING,
        W_A,
        (TAP_COEF_0, TAP_SUM_GAIN_0, TAP_BLEND_0),
        ENV_TAP0,
    );

    // Tap 1 envelope (`b1412..b1419`)
    let c008 = k.view(TAP_SUM_GAIN_C008).get(0);
    let t1 = (k.view_stereo(TAP_IN_AC).get(0) + k.view_stereo(ACC1).get(0)).round()
        + k.view_stereo(ENV_TAP0).get(0) * c008;
    emit_tap_env_fb(
        k,
        t1,
        TAP_COEF_1,
        TAP_BLEND_1,
        TAP1_IN,
        TAP1_RING,
        TAP1_ENV,
        TAP1_DESC,
        ext_5000.zip(sec1),
        clear_at_site,
    );
    // Tap 1 filter (`b1420..b1426`)
    emit_tap_blend(
        k,
        TAP1_RING,
        W_A,
        (TAP_COEF_1, TAP_SUM_GAIN_1, TAP_BLEND_1),
        ENV_TAP1,
    );
}

/// Stereo-sugar tap 2/3 orchestration (pair-structured helpers).
fn emit_taps_2_3(
    k: &mut KernelBuilder,
    ext_5a00: Option<&SubRef>,
    ext_5e00: Option<&SubRef>,
    sec1: Option<&SubRef>,
    clear_at_site: bool,
) {
    // Tap 2 envelope (`b1465..b1469`) + filter (`b1470..b1473`)
    emit_tap_env_simple(
        k,
        FINAL_2582,
        TAP_COEF_2,
        TAP2_RING,
        TAP2_DESC,
        ext_5a00.zip(sec1),
        clear_at_site,
    );
    emit_tap_sum(k, TAP2_SUM_IN, FINAL_2582, TAP_COEF_4, ENV_TAP2);

    // Tap 3 envelope (`b1474..b1478`) + filter (`b1479..b1482`)
    emit_tap_env_simple(
        k,
        ENV_TAP2,
        TAP_COEF_3,
        TAP3_RING,
        TAP3_DESC,
        ext_5e00.zip(sec1),
        clear_at_site,
    );
    emit_tap_sum(k, TAP3_SUM_IN, ENV_TAP2, TAP_COEF_5, ENV_TAP3);
}

// =============================================================================
// Full Multi-Section Programs (`sec0 + f7 r7,r0 + 0x001F, 0x0001 + sec1`)
// =============================================================================

/// Focused multi-section slice (`b1399..b1426` + `sec1`) for fast live DSP5
/// certification of Tap 0/1 envelopes, `call_if_else`, `sec1` Bank-0/Bank-2
/// zero-clearing, and Tap 0/1 blend filters.
pub fn build_k42_taps_prog() -> Program {
    let mut prog = Program::new("k42_taps_prog");
    let ext_5800 = prog.declare_extern_sub("ext_5800", SUB_5800);
    let ext_5000 = prog.declare_extern_sub("ext_5000", SUB_5000);
    let sec1 = define_sec1_delay_clear(&mut prog);

    prog.set_main(move |k| {
        emit_taps_0_1(k, Some(&ext_5800), Some(&ext_5000), Some(&sec1), false);
    });
    prog
}

/// Complete single-image multi-section port of Segment 42 (`stock:42`, DSP5):
/// composes the entire `sec0` signal chain in exact stock execution order
/// (`b0000..b1597`) with live `call_if_else` dispatches into `sec1_delay_clear`.
pub fn build_k42_dsp5_program() -> Program {
    let mut prog = Program::new("k42_dsp5");
    let ext_6000 = prog.declare_extern_sub("ext_6000", SUB_6000);
    let ext_6003 = prog.declare_extern_sub("ext_6003", SUB_6003);
    let ext_6006 = prog.declare_extern_sub("ext_6006", SUB_BYPASS);
    let ext_5800 = prog.declare_extern_sub("ext_5800", SUB_5800);
    let ext_5000 = prog.declare_extern_sub("ext_5000", SUB_5000);
    let ext_5a00 = prog.declare_extern_sub("ext_5a00", SUB_5A00);
    let ext_5e00 = prog.declare_extern_sub("ext_5e00", SUB_5E00);
    let sec1 = define_sec1_delay_clear(&mut prog);

    prog.set_main(move |k| {
        // The 130-word IDM delay-window clear runs inline at the four tap-ring
        // sites (`emit_inline_delay_clear`, non-chained `stb2_8a` H6 batches,
        // `clear_at_site = true` on taps 0-3 below). Site anchoring ensures the
        // clears run after the tap engine's ring-head traffic.
        emit_preamble(k, true);
        emit_stage1(k, true);
        emit_stage1_tail(k, Some((&ext_6000, &ext_6003, &ext_6006)));
        emit_allpass_band_bank(
            k,
            BAND1_STATE,
            W_A,
            PARAMS_A,
            PARAMS_B,
            BAND1_COEFFS_A,
            BAND1_COEFFS_B,
            BAND_STATE_CD,
            BAND_STATE_EF,
        );
        emit_allpass_band_bank(
            k,
            BAND2_STATE,
            W_B,
            BAND_STATE_CD,
            BAND_STATE_EF,
            BAND2_COEFFS,
            BAND1_COEFFS_B,
            RES1_IN,
            RES2_IN,
        );
        emit_resonator_bank(k, RES1_STATE_L_BASE, RES1_STATE_R_BASE, RES1_IN, RES1_OUT);
        emit_resonator_bank(k, RES2_STATE_L_BASE, RES2_STATE_R_BASE, RES2_IN, RES2_OUT);
        emit_resonator_gain(k, RES1_OUT, GAIN_OUT_A, SYNTH_Y0);
        emit_resonator_gain(k, RES2_OUT, GAIN_OUT_B, SYNTH_Y1);
        emit_synth_bank(k);
        emit_synth_bank_ext(k);
        emit_output_sum(k);
        emit_mix_loop(k);
        emit_taps_0_1(k, Some(&ext_5800), Some(&ext_5000), Some(&sec1), true);
        emit_final_mix(k);
        emit_taps_2_3(k, Some(&ext_5a00), Some(&ext_5e00), Some(&sec1), true);

        emit_wet_dry_mix(k);
        emit_output_tail(k, true);
    });
    prog
}

// =============================================================================
// Standalone Per-Section Kernel Builders (preserved for unit/slice debugging)
// =============================================================================

pub fn build_k42_stage1() -> Kernel {
    build_kernel("k42_stage1", |k| emit_stage1(k, false))
}

pub fn build_k42_meters() -> Kernel {
    build_kernel("k42_meters", |k| emit_meters(k, false))
}

pub fn build_k42_mix_loop() -> Kernel {
    build_kernel("k42_mix_loop", emit_mix_loop)
}

pub fn build_k42_tail() -> Kernel {
    build_kernel("k42_tail", |k| {
        let base = k.view(MIX_ACC_CELL).get(0);
        let val = k.view(DMA_TAG).get(0);
        k.set_hreg(HReg::H4, base);
        for _ in 0..4 {
            k.store_indexed_post_inc(MemBank::Bank2, HReg::H4, 0, val);
        }
    })
}

pub fn build_k42_band_bank() -> Kernel {
    build_kernel("k42_band_bank", |k| {
        emit_allpass_band_bank(
            k,
            BAND1_STATE,
            W_A,
            PARAMS_A,
            PARAMS_B,
            BAND1_COEFFS_A,
            BAND1_COEFFS_B,
            BAND_STATE_CD,
            BAND_STATE_EF,
        );
    })
}

pub fn build_k42_stage1_tail() -> Kernel {
    build_kernel("k42_stage1_tail", |k| emit_stage1_tail(k, None))
}

pub fn build_k42_resonator_gain() -> Kernel {
    build_kernel("k42_resonator_gain", |k| {
        emit_resonator_gain(k, RES1_OUT, GAIN_OUT_A, SYNTH_Y0);
    })
}

pub fn build_k42_synth_bank() -> Kernel {
    build_kernel("k42_synth_bank", emit_synth_bank)
}

pub fn build_k42_output_sum() -> Kernel {
    build_kernel("k42_output_sum", emit_output_sum)
}

pub fn build_k42_param_stage() -> Kernel {
    build_kernel("k42_param_stage", |k| emit_preamble(k, false))
}

pub fn build_k42_band_bank2() -> Kernel {
    build_kernel("k42_band_bank2", |k| {
        emit_allpass_band_bank(
            k,
            BAND2_STATE,
            W_B,
            BAND_STATE_CD,
            BAND_STATE_EF,
            BAND2_COEFFS,
            BAND1_COEFFS_B,
            RES1_IN,
            RES2_IN,
        );
    })
}

pub fn build_k42_resonator_bank() -> Kernel {
    build_kernel("k42_resonator_bank", |k| {
        emit_resonator_bank(k, RES1_STATE_L_BASE, RES1_STATE_R_BASE, RES1_IN, RES1_OUT);
    })
}

pub fn build_k42_resonator_bank_ext() -> Kernel {
    build_kernel("k42_resonator_bank_ext", |k| {
        emit_resonator_bank(k, RES2_STATE_L_BASE, RES2_STATE_R_BASE, RES2_IN, RES2_OUT);
    })
}

pub fn build_k42_resonator_gain_ext() -> Kernel {
    build_kernel("k42_resonator_gain_ext", |k| {
        emit_resonator_gain(k, RES2_OUT, GAIN_OUT_B, SYNTH_Y1);
    })
}

pub fn build_k42_synth_bank_ext() -> Kernel {
    build_kernel("k42_synth_bank_ext", emit_synth_bank_ext)
}

pub fn build_k42_output_tail() -> Kernel {
    build_kernel("k42_output_tail", |k| emit_output_tail(k, false))
}

pub fn build_k42_final_mix() -> Kernel {
    build_kernel("k42_final_mix", emit_final_mix)
}

pub fn build_k42_wet_dry_mix() -> Kernel {
    build_kernel("k42_wet_dry_mix", emit_wet_dry_mix)
}

pub fn build_k42_tap_filters() -> Kernel {
    build_kernel("k42_tap_filters", |k| {
        emit_tap_blend(
            k,
            TAP0_RING,
            W_A,
            (TAP_COEF_0, TAP_SUM_GAIN_0, TAP_BLEND_0),
            ENV_TAP0,
        );
        emit_tap_blend(
            k,
            TAP1_RING,
            W_A,
            (TAP_COEF_1, TAP_SUM_GAIN_1, TAP_BLEND_1),
            ENV_TAP1,
        );
        emit_tap_sum(k, TAP2_SUM_IN, FINAL_2582, TAP_COEF_4, ENV_TAP2);
        emit_tap_sum(k, TAP3_SUM_IN, ENV_TAP2, TAP_COEF_5, ENV_TAP3);
    })
}

pub fn build_k42_tap_envelopes() -> Kernel {
    build_kernel("k42_tap_envelopes", |k| {
        emit_taps_0_1(k, None, None, None, false);
        emit_taps_2_3(k, None, None, None, false);
    })
}
