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

use bmc_edsl::edsl::{
    build_kernel, imm16, imm24, mac, select, Cond, KernelBuilder, MacArg, Sig, SubRef,
};
use bmc_edsl::ir::{HReg, Kernel, MemBank};
use bmc_edsl::program::Program;
use bmc_edsl::stereo::{StereoCells, StereoSig};

const STEP_1_16384: f64 = 1.0 / 16384.0;

// ---------------------------------------------------------------------------
// Per-sample parameter-bus cells (Bank-5 double-buffered parameter frame,
// page at `0x0400`/`0x0464` selected by `[0xe040] & (1/16384)`, depaged by
// `emit_preamble`). `PARAMS_A`/`PARAMS_B` are stereo runs (R = L + 16, i.e.
// `StereoCells::at(base, 16)`); the store loops chunk irregularly because
// the SOURCE frame is word-interleaved in stock's page layout, while the
// destination runs are contiguous. `0x2066/0x2075/0x2086/0x20a8/0x20aa/
// 0x20ad` are cert readback checkpoints (`k42_cert.py`): silicon-attested.
// ---------------------------------------------------------------------------
const PARAMS_A: u16 = 0x2066; // 16-cell stereo run (L), R = 0x2076
const PARAMS_B: u16 = 0x2086; // 16-cell stereo run (L), R = 0x2096
const PARAMS_AB_MIX: u16 = 0x20a6; // adjacent L/R pair (frame words 0/1)
const PARAMS_MONO: u16 = 0x20a8; // 6-cell mono run
const PARAMS_TAIL: u16 = 0x211c; // adjacent L/R pair (page + 0x60)
/// Tail state written back into the parameter page (chunk 5).
const TAIL_STATE_A: u16 = 0x2119;
const TAIL_STATE_B: u16 = 0x211b;
/// Accumulator/bus cells cleared every sample (see header: DMA accumulators
/// and the `0x2110..0x2117`/`0x212d..0x212e` bus staging).
const CLEAR_CELLS: &[u16] = &[
    0x60a2, 0x0000, 0x2065, 0x2110, 0x2111, 0x2114, 0x2115, 0x2116, 0x2117, 0x2112, 0x2113,
    0x212d, 0x212e,
];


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
    let params_a = k.view_stereo(StereoCells::at(PARAMS_A, 16));
    let params_b = k.view_stereo(StereoCells::at(PARAMS_B, 16));
    let ab_mix = k.view_stereo(StereoCells::pair(PARAMS_AB_MIX));
    let params_tail = k.view_stereo(StereoCells::pair(PARAMS_TAIL));

    for &addr in CLEAR_CELLS {
        k.slot(addr).set(zero);
    }

    // Select active Bank-5 double-buffer page (`0x0400` when `[e040] & 4 != 0`, `0x0464` when `== 0`,
    // matching `b0003..b0004`: `hset h7, 0x0400; hset h7, 0x0464 | cond 4, 1, 0`).
    let e040 = k.slot(0xe040).get();
    let page0 = e040.bit_and(imm16(STEP_1_16384)).ne(0.0);
    let page_base = select(
        page0,
        imm16(0x0400 as f64 * STEP_1_16384),
        imm16(0x0464 as f64 * STEP_1_16384),
    );

    // Chunk 0 (`base + 0x00..0x0f`): `0x00/0x01 -> AB_MIX pair`, `0x02..0x0f` -> `PARAMS_A[0..7]`.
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
        let g = (k.slot(0xa000).get() * k.slot(0xa001).get()).round();
        k.slot(0x60a2).set(zero);
        k.slot(0x2064).set(zero);
        k.slot(0x0001).set(zero);
        k.slot(0x0002).set(zero);
        let f2 = k.slot(0xf000).get();
        let f3 = k.slot(0xf000).get();
        let s4 = imm24(4.0);
        let o3 = ((f2 * s4).round() * g).round();
        let o4 = ((f3 * s4).round() * g).round();
        k.slot(0x0003).set(o3);
        k.slot(0x8276).set(o3);
        k.slot(0x0004).set(o4);
        k.slot(0x8277).set(o4);
    }
}

/// Stage 1 opening stereo gain/filter pair (`stock:42` `b0088..b0100`).
/// Stereo-sugar form of the opening gain/filter bank: pair A `8278/8279`
/// and pair B `826a/826b`, all-adjacent L/R output pairs.
fn emit_stage1(k: &mut KernelBuilder, include_b7_forward: bool) {
    let four = imm24(4.0);
    let in_a = k.view_stereo(StereoCells::pair(0x8278));
    let in_b = k.view_stereo(StereoCells::pair(0x826a));
    let mirror = k.view_stereo(StereoCells::pair(0x2178));
    let pa_out = k.view_stereo(StereoCells::pair(0x213f));
    let pa_w = k.view_stereo(StereoCells::pair(0x2135));
    let pb_out = k.view_stereo(StereoCells::pair(0x2141));
    let pb_w = k.view_stereo(StereoCells::pair(0x2137));

    // Pair A (`8278`/`8279`)
    let x = in_a.get(0);
    mirror.set(0, x);
    let c17a = k.slot(0xc17a).get();
    let c178 = k.slot(0xc178).get();
    let c179 = k.slot(0xc179).get();
    let a = (x * four).round();
    pa_out.set(0, ((a * c17a).round() * c178).round());
    pa_w.set(0, ((a - a * c17a).round() * c179).round());

    // Pair B (`826a`/`826b`)
    let y = in_b.get(0);
    let c17d = k.slot(0xc17d).get();
    let c17b = k.slot(0xc17b).get();
    let c17c = k.slot(0xc17c).get();
    let b = (y * four).round();
    pb_out.set(0, ((b * c17d).round() * c17b).round());
    pb_w.set(0, ((b - b * c17d).round() * c17c).round());

    if include_b7_forward {
        // `L109..L111`: forward `2166`/`2168` to Bank-7 sink `[0xf000]` and `[0xa002]`/`[0xa003]`.
        let v66 = k.slot(0x2166).get();
        let v68 = k.slot(0x2168).get();
        k.slot(0xf000).set(v66);
        k.slot(0xa002).set(v66);
        k.slot(0xf000).set(v68);
        k.slot(0xa003).set(v68);
    }
}

/// Stereo-sugar form of the pre-filter tail: every section is an adjacent
/// L/R pair view (`StereoCells::pair`); the `2149..214c` / `214d..2150` /
/// `2151..2154` quartets are INTERLEAVED pair runs (L,R,L,R); each 2×2
/// rotation is one pair-coefficient tree `x*G + x.swap()*FB` with
/// lane-symmetric cross-coupled coefficient pairs.
fn emit_stage1_tail(k: &mut KernelBuilder, ext_hooks: Option<(&SubRef, &SubRef, &SubRef)>) {
    let quarter = imm24(0.25);
    let in_a = k.view_stereo(StereoCells::pair(0x8266));
    let p_ao = k.view_stereo(StereoCells::pair(0x2143));
    let p_ax = k.view_stereo(StereoCells::interleaved(0x2149, 2));
    let acc_f = k.view_stereo(StereoCells::pair(0x212f));
    let p_ya = k.view_stereo(StereoCells::pair(0x2139));
    let acc0 = k.view_stereo(StereoCells::pair(0x2131));
    let acc1 = k.view_stereo(StereoCells::pair(0x2133));
    let in_b = k.view_stereo(StereoCells::pair(0x8272));
    let p_b2 = k.view_stereo(StereoCells::pair(0x217e));
    let p_bo = k.view_stereo(StereoCells::pair(0x2145));
    let p_cx = k.view_stereo(StereoCells::interleaved(0x214d, 2));
    let p_yc = k.view_stereo(StereoCells::pair(0x213b));
    let p_do = k.view_stereo(StereoCells::pair(0x2147));
    let p_dx = k.view_stereo(StereoCells::interleaved(0x2151, 2));
    let p_dy = k.view_stereo(StereoCells::pair(0x2155));

    // Section A0 (`L112..L128`): 2x2 cross-mix on `8266/8267` -> `2143/2144`, `2149..214c`, `212f/2130`
    let a_in = (in_a.get(0) * quarter).round();
    let c181 = k.slot(0xc181).get();
    let c182 = k.slot(0xc182).get();
    let c183 = k.slot(0xc183).get();
    let c184 = k.slot(0xc184).get();
    let c180 = k.slot(0xc180).get();
    let c17e = k.slot(0xc17e).get();
    let c17f = k.slot(0xc17f).get();
    let c185 = k.slot(0xc185).get();
    let am = (a_in * StereoSig::new(c181, c184) + a_in.swap() * StereoSig::new(c183, c182)).round();
    let ao = ((am * c180).round() * c17e).round();
    let aw = (am - am * c180).round();
    p_ao.set(0, ao);
    let a_x0 = (aw * c17f).round();
    p_ax.set(0, a_x0);
    p_ax.set(1, a_x0);
    let f2 = (((a_x0 * c185).round() + ao * c185).round() * imm24(1.0)).round();
    acc_f.set(0, f2);
    if let Some((ext_6000, _, _)) = ext_hooks {
        let bypass = imm16(0.0).ne(0.0);
        k.call_if(bypass, ext_6000);
    }

    // Section A (`L129..L136`): `2149..214c` with `c186..c188` -> `2139/213a`, `2131..2134`
    let a0 = p_ax.get(0);
    let a1 = p_ax.get(1);
    let c186 = k.slot(0xc186).get();
    let ya = ((a0 - a0 * c186).round() + a1 * c186).round();
    p_ya.set(0, ya);
    let c187 = k.slot(0xc187).get();
    let c188 = k.slot(0xc188).get();
    acc0.set(0, (ya * c187).round());
    acc1.set(0, (ya * c188).round());

    // Section B (`L137..L156`): 2x2 cross-mix on `8272/8273` -> `217e/217f`, `2145/2146`, `214d..2150`, `212f/2130`
    let b = in_b.get(0);
    p_b2.set(0, b);
    let c18c = k.slot(0xc18c).get();
    let c18d = k.slot(0xc18d).get();
    let c18e = k.slot(0xc18e).get();
    let c18f = k.slot(0xc18f).get();
    let m = (b * StereoSig::new(c18c, c18f) + b.swap() * StereoSig::new(c18e, c18d)).round();
    let c18b = k.slot(0xc18b).get();
    let c189 = k.slot(0xc189).get();
    let c18a = k.slot(0xc18a).get();
    let o = ((m * c18b).round() * c189).round();
    let w = (m - m * c18b).round();
    p_bo.set(0, o);
    let c_x0 = (w * c18a).round();
    p_cx.set(0, c_x0);
    p_cx.set(1, c_x0);
    let c190 = k.slot(0xc190).get();
    let prev2f = acc_f.get(0);
    let g2 = ((((prev2f + c_x0 * c190).round() + o * c190).round()) * imm24(4.0)).round();
    acc_f.set(0, g2);
    if let Some((_, ext_6003, _)) = ext_hooks {
        let bypass = imm16(0.0).ne(0.0);
        k.call_if(bypass, ext_6003);
    }

    // Section C (`L157..L167`): `214d..2150` with `c191..c193` -> `213b/213c`, `2131..2134` (accumulate)
    let c0 = p_cx.get(0);
    let c1 = p_cx.get(1);
    let c191 = k.slot(0xc191).get();
    let yc = ((c0 - c0 * c191).round() + c1 * c191).round();
    p_yc.set(0, yc);
    let c192 = k.slot(0xc192).get();
    let c193 = k.slot(0xc193).get();
    acc0.set(0, (acc0.get(0) + yc * c192).round());
    acc1.set(0, (acc1.get(0) + yc * c193).round());

    // Section D (`L168..L198`): 3rd 2x2 rotation + 1-pole filter -> `2147/2148`, `2151..2156`,
    // bypass-gated `call 0x6006`, plus Bank-4 input routing copies.
    let c197 = k.slot(0xc197).get();
    let c198 = k.slot(0xc198).get();
    let c199 = k.slot(0xc199).get();
    let c19a = k.slot(0xc19a).get();
    let dm = (yc * StereoSig::new(c197, c19a) + yc.swap() * StereoSig::new(c199, c198)).round();
    let c196 = k.slot(0xc196).get();
    let c194 = k.slot(0xc194).get();
    let c195 = k.slot(0xc195).get();
    let do_v = ((dm * c196).round() * c194).round();
    let dw = (dm - dm * c196).round();
    p_do.set(0, do_v);
    let d_x0 = (dw * c195).round();
    p_dx.set(0, d_x0);
    p_dx.set(1, d_x0);
    if let Some((_, _, ext_6006)) = ext_hooks {
        let bypass = imm16(0.0).ne(0.0);
        k.call_if(bypass, ext_6006);
    }
    let d0 = p_dx.get(0);
    let d1 = p_dx.get(1);
    let c19b = k.slot(0xc19b).get();
    p_dy.set(0, ((d0 - d0 * c19b).round() + d1 * c19b).round());

    // Input routing copies (`L191..L198`)
    let r_a = k.view_stereo(StereoCells::pair(0x8270));
    let r_b = k.view_stereo(StereoCells::pair(0x826e));
    let r_c = k.view_stereo(StereoCells::pair(0x8274));
    let r_d = k.view_stereo(StereoCells::pair(0x82b8));
    let w_a = k.view_stereo(StereoCells::pair(0x2157));
    let w_b = k.view_stereo(StereoCells::pair(0x2159));
    let w_c = k.view_stereo(StereoCells::pair(0x212a));
    let w_d = k.view_stereo(StereoCells::pair(0x213d));
    let c19c = k.slot(0xc19c).get();
    w_a.set(0, r_a.get(0));
    w_b.set(0, r_b.get(0));
    w_c.set(0, (r_c.get(0) * c19c).round());
    w_d.set(0, r_d.get(0));
}

fn emit_stage1_baseline(k: &mut KernelBuilder, include_b7_forward: bool) {
    let four = imm24(4.0);

    // Pair A (`8278`/`8279`)
    let in_a_l = k.slot(0x8278).get();
    let in_a_r = k.slot(0x8279).get();
    let c17a = k.slot(0xc17a).get();
    let c178 = k.slot(0xc178).get();
    let c179 = k.slot(0xc179).get();

    k.slot(0x2178).set(in_a_l);
    k.slot(0x2179).set(in_a_r);
    let a_l = (in_a_l * four).round();
    let a_r = (in_a_r * four).round();

    let p_a_l = (a_l * c17a).round();
    let p_a_r = (a_r * c17a).round();
    k.slot(0x213f).set((p_a_l * c178).round());
    k.slot(0x2140).set((p_a_r * c178).round());
    let out_a1_l = (a_l - a_l * c17a).round();
    let out_a1_r = (a_r - a_r * c17a).round();
    k.slot(0x2135).set((out_a1_l * c179).round());
    k.slot(0x2136).set((out_a1_r * c179).round());

    // Pair B (`826a`/`826b`)
    let in_b_l = k.slot(0x826a).get();
    let in_b_r = k.slot(0x826b).get();
    let c17d = k.slot(0xc17d).get();
    let c17b = k.slot(0xc17b).get();
    let c17c = k.slot(0xc17c).get();

    let b_l = (in_b_l * four).round();
    let b_r = (in_b_r * four).round();
    let p_b_l = (b_l * c17d).round();
    let p_b_r = (b_r * c17d).round();
    k.slot(0x2141).set((p_b_l * c17b).round());
    k.slot(0x2142).set((p_b_r * c17b).round());
    let out_b1_l = (b_l - b_l * c17d).round();
    let out_b1_r = (b_r - b_r * c17d).round();
    k.slot(0x2137).set((out_b1_l * c17c).round());
    k.slot(0x2138).set((out_b1_r * c17c).round());

    if include_b7_forward {
        // `L109..L111`: forward `2166`/`2168` to Bank-7 sink `[0xf000]` and `[0xa002]`/`[0xa003]`.
        let v66 = k.slot(0x2166).get();
        let v68 = k.slot(0x2168).get();
        k.slot(0xf000).set(v66);
        k.slot(0xa002).set(v66);
        k.slot(0xf000).set(v68);
        k.slot(0xa003).set(v68);
    }
}

/// Stage 1 stereo pre-filter tail (`stock:42` `b0101..b0151`):
/// 3× 2×2 cross-mix + 1-pole filters (`0x8266/67`, `0x8272/73`, `yc_l/yc_r`),
/// `[0x212f]/[0x2130]` initialization & accumulation (`c185`, `c190`), optional
/// bypass-gated extern hooks (`0x6000`/`0x6003`/`0x6006`), and Bank-4 bus copies.
fn emit_stage1_tail_baseline(
    k: &mut KernelBuilder,
    ext_hooks: Option<(&SubRef, &SubRef, &SubRef)>,
) {
    let quarter = imm24(0.25);

    // Section A0 (`L112..L128`): 2×2 cross-mix on `8266/8267` -> `2143/2144`, `2149..214c`, `212f/2130`
    let a_in_l = (k.slot(0x8266).get() * quarter).round();
    let a_in_r = (k.slot(0x8267).get() * quarter).round();
    let c181 = k.slot(0xc181).get();
    let c182 = k.slot(0xc182).get();
    let c183 = k.slot(0xc183).get();
    let c184 = k.slot(0xc184).get();
    let c180 = k.slot(0xc180).get();
    let c17e = k.slot(0xc17e).get();
    let c17f = k.slot(0xc17f).get();
    let c185 = k.slot(0xc185).get();
    let am_l = (a_in_l * c181 + a_in_r * c183).round();
    let am_r = (a_in_r * c184 + a_in_l * c182).round();
    let ao_l = ((am_l * c180).round() * c17e).round();
    let ao_r = ((am_r * c180).round() * c17e).round();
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

    // `L123..L128`: `212f`/`2130` = `((a_x0 * c185) + ao * c185) * 1.0`, bypass-gated `call 0x6000`
    let f2_l = (((a_x0_l * c185).round() + ao_l * c185).round() * imm24(1.0)).round();
    let f2_r = (((a_x0_r * c185).round() + ao_r * c185).round() * imm24(1.0)).round();
    k.slot(0x212f).set(f2_l);
    k.slot(0x2130).set(f2_r);
    if let Some((ext_6000, _, _)) = ext_hooks {
        let bypass = imm16(0.0).ne(0.0);
        k.call_if(bypass, ext_6000);
    }

    // Section A (`L129..L136`): `2149..214c` with `c186..c188` -> `2139/213a`, `2131..2134`
    let a0_l = k.slot(0x2149).get();
    let a0_r = k.slot(0x214a).get();
    let a1_l = k.slot(0x214b).get();
    let a1_r = k.slot(0x214c).get();
    let c186 = k.slot(0xc186).get();
    let ya_l = ((a0_l - a0_l * c186).round() + a1_l * c186).round();
    let ya_r = ((a0_r - a0_r * c186).round() + a1_r * c186).round();
    k.slot(0x2139).set(ya_l);
    k.slot(0x213a).set(ya_r);
    let c187 = k.slot(0xc187).get();
    let c188 = k.slot(0xc188).get();
    k.slot(0x2131).set((ya_l * c187).round());
    k.slot(0x2132).set((ya_r * c187).round());
    k.slot(0x2133).set((ya_l * c188).round());
    k.slot(0x2134).set((ya_r * c188).round());

    // Section B (`L137..L156`): 2×2 cross-mix on `8272/8273` -> `217e/217f`, `2145/2146`, `214d..2150`, `212f/2130`
    let b_l = k.slot(0x8272).get();
    let b_r = k.slot(0x8273).get();
    k.slot(0x217e).set(b_l);
    k.slot(0x217f).set(b_r);
    let c18c = k.slot(0xc18c).get();
    let c18d = k.slot(0xc18d).get();
    let c18e = k.slot(0xc18e).get();
    let c18f = k.slot(0xc18f).get();
    let m_l = (b_l * c18c + b_r * c18e).round();
    let m_r = (b_r * c18f + b_l * c18d).round();
    let c18b = k.slot(0xc18b).get();
    let c189 = k.slot(0xc189).get();
    let c18a = k.slot(0xc18a).get();
    let o_l = ((m_l * c18b).round() * c189).round();
    let o_r = ((m_r * c18b).round() * c189).round();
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

    // `L151..L156`: `212f`/`2130` = `(([212f] + c_x0 * c190) + o * c190) * 4.0`, bypass-gated `call 0x6003`
    let c190 = k.slot(0xc190).get();
    let prev2f_l = k.slot(0x212f).get();
    let prev2f_r = k.slot(0x2130).get();
    let g2_l = ((((prev2f_l + c_x0_l * c190).round() + o_l * c190).round()) * imm24(4.0)).round();
    let g2_r = ((((prev2f_r + c_x0_r * c190).round() + o_r * c190).round()) * imm24(4.0)).round();
    k.slot(0x212f).set(g2_l);
    k.slot(0x2130).set(g2_r);
    if let Some((_, ext_6003, _)) = ext_hooks {
        let bypass = imm16(0.0).ne(0.0);
        k.call_if(bypass, ext_6003);
    }

    // Section C (`L157..L167`): `214d..2150` with `c191..c193` -> `213b/213c`, `2131..2134`
    let c0_l = k.slot(0x214d).get();
    let c0_r = k.slot(0x214e).get();
    let c1_l = k.slot(0x214f).get();
    let c1_r = k.slot(0x2150).get();
    let c191 = k.slot(0xc191).get();
    let yc_l = ((c0_l - c0_l * c191).round() + c1_l * c191).round();
    let yc_r = ((c0_r - c0_r * c191).round() + c1_r * c191).round();
    k.slot(0x213b).set(yc_l);
    k.slot(0x213c).set(yc_r);
    let c192 = k.slot(0xc192).get();
    let c193 = k.slot(0xc193).get();
    k.slot(0x2131).set((k.slot(0x2131).get() + yc_l * c192).round());
    k.slot(0x2132).set((k.slot(0x2132).get() + yc_r * c192).round());
    k.slot(0x2133).set((k.slot(0x2133).get() + yc_l * c193).round());
    k.slot(0x2134).set((k.slot(0x2134).get() + yc_r * c193).round());

    // Section D (`L168..L198`): 3rd 2×2 rotation + 1-pole filter -> `2147/2148`, `2151..2156`,
    // bypass-gated `call 0x6006`, plus Bank-4 input routing copies.
    let c197 = k.slot(0xc197).get();
    let c198 = k.slot(0xc198).get();
    let c199 = k.slot(0xc199).get();
    let c19a = k.slot(0xc19a).get();
    let dm_l = (yc_l * c197 + yc_r * c199).round();
    let dm_r = (yc_r * c19a + yc_l * c198).round();
    let c196 = k.slot(0xc196).get();
    let c194 = k.slot(0xc194).get();
    let c195 = k.slot(0xc195).get();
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
    if let Some((_, _, ext_6006)) = ext_hooks {
        let bypass = imm16(0.0).ne(0.0);
        k.call_if(bypass, ext_6006);
    }
    let d0_l = k.slot(0x2151).get();
    let d0_r = k.slot(0x2152).get();
    let d1_l = k.slot(0x2153).get();
    let d1_r = k.slot(0x2154).get();
    let c19b = k.slot(0xc19b).get();
    k.slot(0x2155).set(((d0_l - d0_l * c19b).round() + d1_l * c19b).round());
    k.slot(0x2156).set(((d0_r - d0_r * c19b).round() + d1_r * c19b).round());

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
}

/// Shared 16-band stereo 3-pass allpass/cross-band filter bank (`stock:42` `b152..b452`):
/// - Pass 1: 16-band stereo cascade (`c_base + (i % 8)`) -> `out_c/d/e/f` + `state`
/// - Pass 2: 8-band lo/hi gain split via `split_c + 0..8`
/// - Pass 3: 16-band 1-pole blend via `c_base + (i % 8)`
#[allow(clippy::too_many_arguments)]
/// Stereo-sugar form of the 16-band 3-pass allpass bank. Layout table:
/// inputs/outputs are 16-element L runs with R runs at `+16`
/// (`StereoCells::with_stride(_, 16, 16)`); `state`/`feed` are single
/// adjacent L/R pairs (`StereoCells::pair`); coefficients ride the stock
/// modulo fold `c_base + i % 8` (plain slot loads, no params page needed).
/// Every per-band tree is channel-identical, so the whole section is
/// `StereoSig` pair arithmetic; L/R pair provenance rides the export
/// (`stereo_colocate` pins).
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
    debug_assert_eq!(in_a.1 - in_a.0, 16);
    debug_assert_eq!(in_b.1 - in_b.0, 16);
    debug_assert_eq!(out_cdef.1 - out_cdef.0, 16);
    debug_assert_eq!(out_cdef.3 - out_cdef.2, 16);

    let st = k.view_stereo(StereoCells::pair(state.0));
    let feed = k.view_stereo(StereoCells::pair(feed.0));
    let in_a = k.view_stereo(StereoCells::with_stride(in_a.0, 16, 16));
    let in_b = k.view_stereo(StereoCells::with_stride(in_b.0, 16, 16));
    let out_ab = k.view_stereo(StereoCells::with_stride(out_cdef.0, 16, 16));
    let out_cd = k.view_stereo(StereoCells::with_stride(out_cdef.2, 16, 16));

    // Pass 1: per-band state accumulation + allpass outputs, one pair tree.
    for i in 0..16u16 {
        let a = in_a.get(i);
        let b = in_b.get(i);
        let c = k.slot(c_base + (i % 8)).get();

        let sum = (a + b).round();
        st.set(0, (st.get(0) + sum * c).round());
        out_cd.set(i, (b - b * c).round());

        let bp = (a + feed.get(0) * c).round();
        out_ab.set(i, (bp - a * c).round());
    }

    // Pass 2: 8-band lo/hi gain split via `split_c + i`.
    let lo = k.view_stereo(StereoCells::with_stride(out_cdef.0, 8, 16));
    let hi = k.view_stereo(StereoCells::with_stride(out_cdef.0 + 8, 8, 16));
    for i in 0..8u16 {
        let c = k.slot(split_c + i).get();
        let l = lo.get(i);
        let h = hi.get(i);
        lo.set(i, (l - l * c).round());
        hi.set(i, (h * c).round());
    }

    // Pass 3: 16-band 1-pole blend using `c_base + (i % 8)`.
    for i in 0..16u16 {
        let c = k.slot(c_base + (i % 8)).get();
        let x0 = in_a.get(i);
        let x1 = in_b.get(i);
        let o = out_ab.get(i);

        let v0 = (x0 - x0 * c).round();
        out_ab.set(i, (v0 + o * c).round());
        out_cd.set(i, (x1 - x1 * c).round());
    }
}

/// Hand-unrolled oracle builder (kept verbatim; `tests/sugar_diff_k42.rs`
/// proves the sugar form bit-exact against it under the IR interpreter).
fn emit_allpass_band_bank_baseline(
    k: &mut KernelBuilder,
    state: (u16, u16),
    feed: (u16, u16),
    in_a: (u16, u16),
    in_b: (u16, u16),
    c_base: u16,
    split_c: u16,
    out_cdef: (u16, u16, u16, u16),
) {
    // Pass 1: parallel L/R per band, storing `state` per band just like stock
    // (keeps peak live <= 8 with zero spills while packing 2× compute/cycle).
    for i in 0..16u16 {
        let a_l = k.slot(in_a.0 + i).get();
        let a_r = k.slot(in_a.1 + i).get();
        let b_l = k.slot(in_b.0 + i).get();
        let b_r = k.slot(in_b.1 + i).get();
        let c = k.slot(c_base + (i % 8)).get();

        let sum_l = (a_l + b_l).round();
        let sum_r = (a_r + b_r).round();
        k.slot(state.0).set((k.slot(state.0).get() + sum_l * c).round());
        k.slot(state.1).set((k.slot(state.1).get() + sum_r * c).round());
        k.slot(out_cdef.2 + i).set((b_l - b_l * c).round());
        k.slot(out_cdef.3 + i).set((b_r - b_r * c).round());

        let bp_l = (a_l + k.slot(feed.0).get() * c).round();
        let bp_r = (a_r + k.slot(feed.1).get() * c).round();
        k.slot(out_cdef.0 + i).set((bp_l - a_l * c).round());
        k.slot(out_cdef.1 + i).set((bp_r - a_r * c).round());
    }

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

    // Pass 3: 16-band 1-pole blend using `c_base + (i % 8)`.
    for i in 0..16u16 {
        let c = k.slot(c_base + (i % 8)).get();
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
    in_lr: (u16, u16),
    out_lr: (u16, u16),
) {
    let half = imm16(0.5);
    let x_in = k.view_stereo(StereoCells::with_stride(in_lr.0, 16, in_lr.1 - in_lr.0));
    let out = k.view_stereo(StereoCells::with_stride(out_lr.0, 16, out_lr.1 - out_lr.0));
    // Split-bank state runs (R skewed +2; L pitch 10, R pitch 12).
    let s0 = k.view_stereo(StereoCells::split(b0_start + 0, b1_start + 2, 16, 10, 12));
    let s1 = k.view_stereo(StereoCells::split(b0_start + 1, b1_start + 3, 16, 10, 12));
    let s2 = k.view_stereo(StereoCells::split(b0_start + 2, b1_start + 4, 16, 10, 12));
    let s3 = k.view_stereo(StereoCells::split(b0_start + 3, b1_start + 5, 16, 10, 12));
    let s4 = k.view_stereo(StereoCells::split(b0_start + 4, b1_start + 6, 16, 10, 12));
    let s5 = k.view_stereo(StereoCells::split(b0_start + 5, b1_start + 7, 16, 10, 12));
    let s6 = k.view_stereo(StereoCells::split(b0_start + 6, b1_start + 8, 16, 10, 12));
    let s7 = k.view_stereo(StereoCells::split(b0_start + 7, b1_start + 9, 16, 10, 12));
    let s8 = k.view_stereo(StereoCells::split(b0_start + 8, b1_start + 10, 16, 10, 12));
    let s9 = k.view_stereo(StereoCells::split(b0_start + 9, b1_start + 11, 16, 10, 12));

    for i in 0..16u16 {
        // 3-tap feedforward (software-pipelined coefficient placement is
        // the scheduler's job once pair provenance is on the tree).
        let x = x_in.get(i);
        s0.set(i, x);
        let c097 = k.slot(0xc097 + i).get();
        let r0 = (x * c097).round();

        let s1v = s1.get(i);
        let c0a7 = k.slot(0xc0a7 + i).get();
        let r1 = (r0 + s1v * c0a7).round();

        let s2v = s2.get(i);
        let c0b7 = k.slot(0xc0b7 + i).get();
        let c0c7 = k.slot(0xc0c7 + i).get();
        let r2 = (r1 + s2v * c0b7).round();
        s1.set(i, r2);
        let c0d7 = k.slot(0xc0d7 + i).get();
        let t2 = (s2v * c0d7).round();

        let s3v = s3.get(i);
        let c0e7 = k.slot(0xc0e7 + i).get();
        let r3 = (t2 + r2 * c0c7).round();
        let r4 = (r3 + s3v * c0e7).round();
        s2.set(i, r4);
        s4.set(i, r4);

        // Damping/feedback section. The inner `.round()` barriers are REAL
        // truncation points (measured: pack of a carry-extending sum). The
        // `fuse3` single-round fusion to stock's 1-unit 3-term MAC was tried
        // 2026-12-23 and CERT-FAILED (the y-family product needs IMMEDIATE
        // Y; register Y = product-less adder, `probe_mac_y_law.py`; see
        // `isa_bridge.toml` law notes): barriers stay.
        let c0f7 = k.slot(0xc0f7 + i).get();
        let w = s9.get(i);
        let v = s7.get(i);
        let a = (r4 * half - w).round();
        let p = ((w + v).round() + w * c0f7).round();
        s6.set(i, p);

        let u = s5.get(i);
        let b = (a + u * half).round();
        let c107 = k.slot(0xc107 + i).get();
        let c = (b * c107 - p).round();
        let o = ((c + w).round() + c * c0f7).round();
        s8.set(i, o);

        // Output shaping; the results also land in the two R-bank-only
        // cells `Bank1[b1_start + 12i]` (L value) and `+1` (R value),
        // which live outside every pair run, so they are explicit slots.
        let c117 = k.slot(0xc117 + i).get();
        let c087 = k.slot(0xc087 + i).get();
        // NOTE: reading `s4` back (2 pair loads/tap) is INTENTIONAL:
        // register-reusing `r4` at `out_s` extends its live range across
        // the damping tail and regressed cpsat 582 -> 615 (peak-8 machine,
        // spills in the tail). Measured 2026-12-23.
        let out_s = ((s4.get(i) + o * c117).round() * c087).round();
        k.slot(b1_start + 12 * i).set(out_s.l());
        k.slot(b1_start + 12 * i + 1).set(out_s.r());

        let c077 = k.slot(0xc077 + i).get();
        let st = (out_s * c077).round();
        let x2 = x_in.get(i); // INTENTIONAL re-load (NOT `x`): reusing the
        // tap-head `x` extends its live range across the whole tap; the
        // cpsat census measured the dedup regressive (292->310, 2026-12-23).
        // Barrier kept: the `mac_p1p2wp2c0y` fusion (stock's dry-blend shape)
        // needs an IMMEDIATE Y coefficient; our c077 is a RAM cell, and
        // register Y executes a product-less adder (cert FAIL 2026-12-23,
        // `probe_mac_y_law.py`; see `isa_bridge.toml` law notes).
        out.set(i, ((x2 - x2 * c077).round() + st).round());
    }
}

/// Shared 16-channel stereo resonator filter bank (`stock:42` `b452..b932`):
/// Each channel `i in 0..16` runs the exact stereo biquad/allpass cascade with
/// Bank-0 L state at `b0_start + 10*i` (10 slots), Bank-1 R state at
/// `b1_start + 12*i` (12 slots), inputs `in_lr.0+i`/`in_lr.1+i`, outputs
/// `out_lr.0+i`/`out_lr.1+i`, and Bank-6 coeffs `c077+i..c117+i`.
fn emit_resonator_bank_baseline(
    k: &mut KernelBuilder,
    b0_start: u16,
    b1_start: u16,
    in_lr: (u16, u16),
    out_lr: (u16, u16),
) {
    let half = imm16(0.5);
    for i in 0..16u16 {
        let b0 = b0_start + 10 * i;
        let b1 = b1_start + 12 * i;

        // 3-tap feedforward section, SOFTWARE-PIPELINED: each Bank-6
        // coefficient load (R-unit) is hoisted one mul ahead (stock's own
        // code shape: `mul r1, r0, #1 | st | st | ldb5h7 r0, 1` bundles
        // the NEXT coefficient's load with the CURRENT mul; an intra-bundle
        // read of a same-bundle load is illegal (pre-bundle reads), so
        // local load placement forces a one-bundle stall per tap).
        let x_l = k.slot(in_lr.0 + i).get();
        let x_r = k.slot(in_lr.1 + i).get();
        k.slot(b0).set(x_l);
        k.slot(b1 + 2).set(x_r);
        let c097 = k.slot(0xc097 + i).get();
        let c0a7 = k.slot(0xc0a7 + i).get();
        let r0_l = (x_l * c097).round();
        let r0_r = (x_r * c097).round();

        let s1_l = k.slot(b0 + 1).get();
        let s1_r = k.slot(b1 + 3).get();
        let c0b7 = k.slot(0xc0b7 + i).get();
        let r1_l = (r0_l + s1_l * c0a7).round();
        let r1_r = (r0_r + s1_r * c0a7).round();

        let s2_l = k.slot(b0 + 2).get();
        let s2_r = k.slot(b1 + 4).get();
        let c0c7 = k.slot(0xc0c7 + i).get();
        let r2_l = (r1_l + s2_l * c0b7).round();
        let r2_r = (r1_r + s2_r * c0b7).round();
        k.slot(b0 + 1).set(r2_l);
        k.slot(b1 + 3).set(r2_r);
        let c0d7 = k.slot(0xc0d7 + i).get();
        let t2_l = (s2_l * c0d7).round();
        let t2_r = (s2_r * c0d7).round();

        let s3_l = k.slot(b0 + 3).get();
        let s3_r = k.slot(b1 + 5).get();
        let c0e7 = k.slot(0xc0e7 + i).get();
        let r3_l = (t2_l + r2_l * c0c7).round();
        let r3_r = (t2_r + r2_r * c0c7).round();

        let r4_l = (r3_l + s3_l * c0e7).round();
        let r4_r = (r3_r + s3_r * c0e7).round();
        k.slot(b0 + 2).set(r4_l);
        k.slot(b1 + 4).set(r4_r);
        k.slot(b0 + 4).set(r4_l);
        k.slot(b1 + 6).set(r4_r);

        // Damping/feedback section (parallel L/R, live-verified on DSP5):
        let c0f7 = k.slot(0xc0f7 + i).get();
        let w_l = k.slot(b0 + 9).get();
        let w_r = k.slot(b1 + 11).get();
        let v_l = k.slot(b0 + 7).get();
        let v_r = k.slot(b1 + 9).get();
        let a_l = (r4_l * half - w_l).round();
        let a_r = (r4_r * half - w_r).round();
        let p_l = ((w_l + v_l).round() + w_l * c0f7).round();
        let p_r = ((w_r + v_r).round() + w_r * c0f7).round();
        k.slot(b0 + 6).set(p_l);
        k.slot(b1 + 8).set(p_r);

        let u_l = k.slot(b0 + 5).get();
        let u_r = k.slot(b1 + 7).get();
        let b_l = (a_l + u_l * half).round();
        let b_r = (a_r + u_r * half).round();
        let c107 = k.slot(0xc107 + i).get();
        let c_l = (b_l * c107 - p_l).round();
        let c_r = (b_r * c107 - p_r).round();
        let o_l = ((c_l + w_l).round() + c_l * c0f7).round();
        let o_r = ((c_r + w_r).round() + c_r * c0f7).round();
        k.slot(b0 + 8).set(o_l);
        k.slot(b1 + 10).set(o_r);

        let c117 = k.slot(0xc117 + i).get();
        let c087 = k.slot(0xc087 + i).get();
        let out_s_l = ((k.slot(b0 + 4).get() + o_l * c117).round() * c087).round();
        let out_s_r = ((k.slot(b1 + 6).get() + o_r * c117).round() * c087).round();
        k.slot(b1).set(out_s_l);
        k.slot(b1 + 1).set(out_s_r);

        let c077 = k.slot(0xc077 + i).get();
        let st_l = (out_s_l * c077).round();
        let st_r = (out_s_r * c077).round();
        let x2_l = k.slot(in_lr.0 + i).get();
        let x2_r = k.slot(in_lr.1 + i).get();
        k.slot(out_lr.0 + i).set(((x2_l - x2_l * c077).round() + st_l).round());
        k.slot(out_lr.1 + i).set(((x2_r - x2_r * c077).round() + st_r).round());
    }
}

/// Shared 16-channel resonator 2×2 rotation & gain matrix (`stock:42` `b933..b1028`).
/// Stereo-sugar form of the 16-channel resonator gain stage: input and
/// output are 16-run block pairs (`StereoCells::with_stride`), all five
/// coefficients are per-channel runs, and the cross-mix is the standard
/// pair-coefficient tree `x*G(c1,c4) + x.swap()*FB(c3,c2)`.
fn emit_resonator_gain(
    k: &mut KernelBuilder,
    in_lr: (u16, u16),
    out_pre: (u16, u16),
    out_post: (u16, u16),
) {
    let x_in = k.view_stereo(StereoCells::with_stride(in_lr.0, 16, in_lr.1 - in_lr.0));
    let pre = k.view_stereo(StereoCells::with_stride(out_pre.0, 16, out_pre.1 - out_pre.0));
    let post = k.view_stereo(StereoCells::with_stride(out_post.0, 16, out_post.1 - out_post.0));
    for i in 0..16u16 {
        let x = x_in.get(i);
        let c1 = k.slot(0xc017 + i).get();
        let c2 = k.slot(0xc027 + i).get();
        let c3 = k.slot(0xc037 + i).get();
        let c4 = k.slot(0xc047 + i).get();
        let c5 = k.slot(0xc057 + i).get();

        let m = ((x * StereoSig::new(c1, c4)).round() + x.swap() * StereoSig::new(c3, c2)).round();
        pre.set(i, m);
        post.set(i, (m * c5).round());
    }
}

fn emit_resonator_gain_baseline(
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
        k.slot(out_pre.0 + i).set(m_l);
        k.slot(out_pre.1 + i).set(m_r);
        k.slot(out_post.0 + i).set((m_l * c5).round());
        k.slot(out_post.1 + i).set((m_r * c5).round());
    }
}

/// 16-channel synthesis sum/feedback bank (`stock:42` `b1028..b1124`).
/// Stereo-sugar form of the synth bank: stride-16 pair runs, modulo-fold
/// coefficients (`c1b5 + i%8`, `c1bd + i%8`), and the `2114/2115`
/// accumulator as a single `StereoCells::pair` view.
fn emit_synth_bank(k: &mut KernelBuilder) {
    let a = k.view_stereo(StereoCells::with_stride(0x23c0, 16, 16));
    let b = k.view_stereo(StereoCells::with_stride(0x23e0, 16, 16));
    let out_s = k.view_stereo(StereoCells::with_stride(0x2480, 16, 16));
    let acc = k.view_stereo(StereoCells::pair(0x2114));
    let y0 = k.view_stereo(StereoCells::with_stride(0x2400, 16, 16));
    let y1 = k.view_stereo(StereoCells::with_stride(0x2420, 16, 16));
    let o44 = k.view_stereo(StereoCells::with_stride(0x2440, 16, 16));
    let o46 = k.view_stereo(StereoCells::with_stride(0x2460, 16, 16));
    for i in 0..16u16 {
        let av = a.get(i);
        let bv = b.get(i);
        let cb = k.slot(0xc1b5 + (i % 8)).get();
        let cg = k.slot(0xc067 + i).get();

        let s = (((av * cb).round() + bv * cb).round() * cg).round();
        out_s.set(i, s);
        acc.set(0, (acc.get(0) + s).round());

        let cd = k.slot(0xc1bd + (i % 8)).get();
        let y0v = y0.get(i);
        o44.set(i, (y0v - y0v * cd).round());
        let y1v = y1.get(i);
        o46.set(i, (y1v - y1v * cd).round());
    }
}

/// Stereo-sugar form of the synth bank extension: two stride-16 pair-run
/// loops over `2440..2490`, folding coefficients at `i % 8`, with the
/// `212f/2130` and `2116/2117` pair accumulators as `StereoCells::pair`.
fn emit_synth_bank_ext(k: &mut KernelBuilder) {
    let four = imm24(4.0);
    let a = k.view_stereo(StereoCells::with_stride(0x2440, 16, 16));
    let b = k.view_stereo(StereoCells::with_stride(0x2460, 16, 16));
    let h = k.view_stereo(StereoCells::with_stride(0x2480, 16, 16));
    let acc_f = k.view_stereo(StereoCells::pair(0x212f));
    for i in 0..16u16 {
        let av = a.get(i);
        let bv = b.get(i);
        let hv = h.get(i);
        let c1cd = k.slot(0xc1cd + (i % 8)).get();
        let t = ((av + bv).round() + hv * c1cd).round();
        let c1c5 = (k.slot(0xc1c5 + (i % 8)).get() * four).round();
        acc_f.set(0, (acc_f.get(0) + t * c1c5).round());
    }

    let o52 = k.view_stereo(StereoCells::with_stride(0x2520, 16, 16));
    let o54 = k.view_stereo(StereoCells::with_stride(0x2540, 16, 16));
    let acc_16 = k.view_stereo(StereoCells::pair(0x2116));
    for i in 0..16u16 {
        let c = k.slot(0xc1dd + (i % 8)).get();
        let av = a.get(i);
        let bv = b.get(i);
        let sum = (av + bv).round();
        acc_16.set(0, (acc_16.get(0) + sum * c).round());
        o52.set(i, (av - av * c).round());
        o54.set(i, (bv - bv * c).round());
    }
}

fn emit_synth_bank_baseline(k: &mut KernelBuilder) {
    for i in 0..16u16 {
        let a_l = k.slot(0x23c0 + i).get();
        let a_r = k.slot(0x23d0 + i).get();
        let b_l = k.slot(0x23e0 + i).get();
        let b_r = k.slot(0x23f0 + i).get();
        let cb = k.slot(0xc1b5 + (i % 8)).get();
        let cg = k.slot(0xc067 + i).get();

        let s_l = (((a_l * cb).round() + b_l * cb).round() * cg).round();
        let s_r = (((a_r * cb).round() + b_r * cb).round() * cg).round();
        k.slot(0x2480 + i).set(s_l);
        k.slot(0x2490 + i).set(s_r);
        k.slot(0x2114).set((k.slot(0x2114).get() + s_l).round());
        k.slot(0x2115).set((k.slot(0x2115).get() + s_r).round());

        let cd = k.slot(0xc1bd + (i % 8)).get();
        let y0_l = k.slot(0x2400 + i).get();
        let y0_r = k.slot(0x2410 + i).get();
        k.slot(0x2440 + i).set((y0_l - y0_l * cd).round());
        k.slot(0x2450 + i).set((y0_r - y0_r * cd).round());
        let y1_l = k.slot(0x2420 + i).get();
        let y1_r = k.slot(0x2430 + i).get();
        k.slot(0x2460 + i).set((y1_l - y1_l * cd).round());
        k.slot(0x2470 + i).set((y1_r - y1_r * cd).round());
    }
}

/// Upper 16-channel synthesis sum/feedback bank (`stock:42` `b1124..b1254`).
fn emit_synth_bank_ext_baseline(k: &mut KernelBuilder) {
    let four = imm24(4.0);
    for i in 0..16u16 {
        let a_l = k.slot(0x2440 + i).get();
        let a_r = k.slot(0x2450 + i).get();
        let b_l = k.slot(0x2460 + i).get();
        let b_r = k.slot(0x2470 + i).get();
        let h_l = k.slot(0x2480 + i).get();
        let h_r = k.slot(0x2490 + i).get();
        let c1cd = k.slot(0xc1cd + (i % 8)).get();
        let t_l = ((a_l + b_l).round() + h_l * c1cd).round();
        let t_r = ((a_r + b_r).round() + h_r * c1cd).round();
        let c1c5 = (k.slot(0xc1c5 + (i % 8)).get() * four).round();
        k.slot(0x212f).set((k.slot(0x212f).get() + t_l * c1c5).round());
        k.slot(0x2130).set((k.slot(0x2130).get() + t_r * c1c5).round());
    }

    for i in 0..16u16 {
        let c = k.slot(0xc1dd + (i % 8)).get();
        let a_l = k.slot(0x2440 + i).get();
        let a_r = k.slot(0x2450 + i).get();
        let b_l = k.slot(0x2460 + i).get();
        let b_r = k.slot(0x2470 + i).get();
        let sum_l = (a_l + b_l).round();
        let sum_r = (a_r + b_r).round();
        k.slot(0x2116).set((k.slot(0x2116).get() + sum_l * c).round());
        k.slot(0x2117).set((k.slot(0x2117).get() + sum_r * c).round());
        k.slot(0x2520 + i).set((a_l - a_l * c).round());
        k.slot(0x2530 + i).set((a_r - a_r * c).round());
        k.slot(0x2540 + i).set((b_l - b_l * c).round());
        k.slot(0x2550 + i).set((b_r - b_r * c).round());
    }
}

/// 32-tap stereo output sum bank (`stock:42` `b1254..b1350`):
/// Accumulates `[2520..252f]/[2530..253f]` weighted by `c127+i` / `c147+i` and
/// `[2540..254f]/[2550..255f]` weighted by `c137+i` / `c157+i` into `2131..2134`.
/// Stereo-sugar form of the output sum: two stride-16 pair-run inputs,
/// coefficient runs, and the `2131/2132` + `2133/2134` accumulators as
/// `StereoCells::pair` views (exact per-accumulator rounding preserved).
fn emit_output_sum(k: &mut KernelBuilder) {
    let acc0 = k.view_stereo(StereoCells::pair(0x2131));
    let acc1 = k.view_stereo(StereoCells::pair(0x2133));
    for &(in_l, in_r, c1_base, c2_base) in &[
        (0x2520u16, 0x2530u16, 0xc127u16, 0xc147u16),
        (0x2540u16, 0x2550u16, 0xc137u16, 0xc157u16),
    ] {
        let x = k.view_stereo(StereoCells::with_stride(in_l, 16, in_r - in_l));
        for i in 0..16u16 {
            let xv = x.get(i);
            let c1 = k.slot(c1_base + i).get();
            acc0.set(0, (acc0.get(0) + (xv * c1).round()).round());
            let c2 = k.slot(c2_base + i).get();
            acc1.set(0, (acc1.get(0) + xv * c2).round());
        }
    }
}

/// Stereo-sugar form of the output tail: the 8-channel fold-down is four
/// stride-16 pair runs summed into an INTERLEAVED pair run
/// (`StereoCells::interleaved(0x2584, 8)`); the copy/unit/tag sections
/// stay explicit slots (single-cell I/O, no L/R pairing).
fn emit_output_tail(k: &mut KernelBuilder, include_meters: bool) {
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

    // 8-channel stereo fold-down (`sum8`) into `0x2584..0x2593`, plus `827a/827b -> 2594/2595`.
    let q0 = k.view_stereo(StereoCells::with_stride(0x2400, 8, 16));
    let q1 = k.view_stereo(StereoCells::with_stride(0x2420, 8, 16));
    let q2 = k.view_stereo(StereoCells::with_stride(0x2408, 8, 16));
    let q3 = k.view_stereo(StereoCells::with_stride(0x2428, 8, 16));
    let fold = k.view_stereo(StereoCells::interleaved(0x2584, 8));
    for i in 0..8u16 {
        let s = ((q0.get(i) + q1.get(i)).round() + (q2.get(i) + q3.get(i)).round()).round();
        fold.set(i, s);
    }
    let src7a = k.view_stereo(StereoCells::pair(0x827a));
    let dst94 = k.view_stereo(StereoCells::pair(0x2594));
    dst94.set(0, src7a.get(0));

    if include_meters {
        emit_meters(k, true);
    }

    // `b1576..b1585`: scale `0x2584..0x258b` by `0.25` into Bank-7 sink `0xf000`.
    let qtr = imm24(0.25);
    for i in 0..8u16 {
        let v = (k.slot(0x2584 + i).get() * qtr).round();
        k.slot(0xf000).set(v);
    }

    // `b1586..b1595`: unit-scale Bank-3 (`IOMD0`) outputs in place.
    let one = imm16(1.0);
    for &addr in &[
        0x6090u16, 0x6091, 0x60a0, 0x60a1, 0x6080, 0x6081, 0x6020, 0x6021,
    ] {
        let v = (k.slot(addr).get() * one).round();
        k.slot(addr).set(v);
    }

    // `b1596..b1597`: forward `0xe043` -> `0xa01a`.
    let tag = k.slot(0xe043).get();
    k.slot(0xa01a).set(tag);
}

/// Stereo-sugar form of the final mix: every read/write cell pair is
/// adjacent (`StereoCells::pair`) except `2118/211a` and `2127/2129`
/// (stride-2 pair views); each accumulation chain is one `StereoSig`
/// tree, so L/R lanes stay paired through the whole section.
fn emit_final_mix(k: &mut KernelBuilder) {
    let p_a6 = k.view_stereo(StereoCells::pair(0x20a6));
    let p_a8 = k.view_stereo(StereoCells::pair(0x20a8));
    let p_3d = k.view_stereo(StereoCells::pair(0x213d));
    let p_10 = k.view_stereo(StereoCells::pair(0x2110));
    let p_1e = k.view_stereo(StereoCells::pair(0x211e));
    let p_20 = k.view_stereo(StereoCells::pair(0x2120));
    let p_37 = k.view_stereo(StereoCells::pair(0x2137));
    let p_39 = k.view_stereo(StereoCells::pair(0x2139));
    let p_3b = k.view_stereo(StereoCells::pair(0x213b));
    let p_d0 = k.view_stereo(StereoCells::pair(0x0001));

    // `b1425..b1437` -> `0x215b`/`0x215c`.
    let c012 = k.slot(0xc012).get();
    let mut s = (p_a6.get(0) + p_a8.get(0) * c012).round();
    let c013 = k.slot(0xc013).get();
    s = (s + p_3d.get(0) * c013).round();
    for p in [&p_10, &p_1e, &p_20] {
        s = (s + p.get(0)).round();
    }
    let c014 = k.slot(0xc014).get();
    s = (s + p_37.get(0) * c014).round();
    for p in [&p_39, &p_3b] {
        s = (s + p.get(0)).round();
    }
    let c177 = k.slot(0xc177).get();
    let d0 = p_d0.get(0);
    s = (s + (d0 - d0 * c177).round()).round();
    let p_5b = k.view_stereo(StereoCells::pair(0x215b));
    p_5b.set(0, s);

    // `b1437..b1445` -> `0x215d`/`0x215e`.
    let p_14 = k.view_stereo(StereoCells::pair(0x2114));
    let p_3f = k.view_stereo(StereoCells::pair(0x213f));
    let p_41 = k.view_stereo(StereoCells::pair(0x2141));
    let p_43 = k.view_stereo(StereoCells::pair(0x2143));
    let p_45 = k.view_stereo(StereoCells::pair(0x2145));
    let p_47 = k.view_stereo(StereoCells::pair(0x2147));
    let c015 = k.slot(0xc015).get();
    let mut t = (p_a6.get(0) + p_3d.get(0) * c015).round();
    for p in [&p_14, &p_3f, &p_41, &p_43, &p_45, &p_47] {
        t = (t + p.get(0)).round();
    }
    let p_5d = k.view_stereo(StereoCells::pair(0x215d));
    p_5d.set(0, t);

    // `b1445..b1449` -> `0x215f`/`0x2160`.
    let p_16 = k.view_stereo(StereoCells::pair(0x2116));
    let p_55 = k.view_stereo(StereoCells::pair(0x2155));
    let c016 = k.slot(0xc016).get();
    let mut u = (p_a6.get(0) + p_a8.get(0) * c016).round();
    for p in [&p_16, &p_55] {
        u = (u + p.get(0)).round();
    }
    let p_5f = k.view_stereo(StereoCells::pair(0x215f));
    p_5f.set(0, u);

    // `b1449..b1464`: copy `215b/215c -> 2118/211a` + 3-stage feedback filter.
    let c5b = p_5b.get(0);
    let p_18 = k.view_stereo(StereoCells::with_stride(0x2118, 1, 2));
    p_18.set(0, c5b);

    let p_1c = k.view_stereo(StereoCells::pair(0x211c));
    let p_2a = k.view_stereo(StereoCells::pair(0x212a));
    let p_61 = k.view_stereo(StereoCells::pair(0x2161));
    let c1e7 = k.slot(0xc1e7).get();
    let v1c = p_1c.get(0);
    let f1 = ((v1c * c1e7).round() + p_2a.get(0)).round();
    p_61.set(0, f1);
    let p_57 = k.view_stereo(StereoCells::pair(0x2157));
    let p1 = (v1c + p_57.get(0) * c1e7).round();
    let g1 = (p1 - v1c * c1e7).round();
    let p_80 = k.view_stereo(StereoCells::pair(0x2580));
    p_80.set(0, g1);

    let p_2d = k.view_stereo(StereoCells::pair(0x212d));
    let p_26c = k.view_stereo(StereoCells::pair(0x826c));
    let c1e8 = k.slot(0xc1e8).get();
    let p_2d_v = p_2d.get(0);
    let f2 = ((g1 * c1e8).round() + p_2d_v).round();
    p_26c.set(0, f2);
    p_2d.set(0, f2);

    let p_59 = k.view_stereo(StereoCells::pair(0x2159));
    let p_82 = k.view_stereo(StereoCells::pair(0x2582));
    let p2 = (g1 - g1 * c1e8).round();
    let g2 = (p2 + p_59.get(0) * c1e8).round();
    p_82.set(0, g2);

    let p_27 = k.view_stereo(StereoCells::with_stride(0x2127, 1, 2));
    let p_2f = k.view_stereo(StereoCells::pair(0x212f));
    let p_268 = k.view_stereo(StereoCells::pair(0x8268));
    let c1e9 = k.slot(0xc1e9).get();
    let c1ea = k.slot(0xc1ea).get();
    let m = ((g2 * c1e9).round() + p_27.get(0) * c1ea).round();
    let o3 = (p_2f.get(0) + m * imm24(4.0)).round();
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

    let p_24 = k.view_stereo(StereoCells::pair(0x2124));
    let p_26 = k.view_stereo(StereoCells::with_stride(0x2126, 1, 2));
    let c00b = k.slot(0xc00b).get();
    let v26 = (p_24.get(0) * c00b).round();
    p_26.set(0, v26);

    let c00c = k.slot(0xc00c).get();
    let c1eb = k.slot(0xc1eb).get();
    let p_a8 = k.view_stereo(StereoCells::pair(0x20a8));
    let a = ((v26 * c00c).round() + p_a8.get(0) * c1eb).round();
    let c177 = k.slot(0xc177).get();
    let c1ec = k.slot(0xc1ec).get();
    let p_d0 = k.view_stereo(StereoCells::pair(0x0001));
    let b = ((a + p_d0.get(0) * c177).round() + p_a8.get(0) * c1ec).round();
    let c1ee = k.slot(0xc1ee).get();
    let c1ef = k.slot(0xc1ef).get();
    let p_35 = k.view_stereo(StereoCells::pair(0x2135));
    let p_37 = k.view_stereo(StereoCells::pair(0x2137));
    let c = ((p_35.get(0) + (b * c1ee).round()).round() + p_37.get(0) * c1ef).round();

    let p_63 = k.view_stereo(StereoCells::pair(0x2163));
    let p63 = (c * scale).round();
    p_63.set(0, p63);
    let p_69 = k.view_stereo(StereoCells::with_stride(0x2169, 1, 2));
    let c00d = k.slot(0xc00d).get();
    p_69.set(0, (p63 * c00d).round());
    let p_65 = k.view_stereo(StereoCells::with_stride(0x2165, 1, 2));
    p_65.set(0, ((a * scale).round() * c00d).round());

    let p_5d = k.view_stereo(StereoCells::pair(0x215d));
    let c00b2 = k.slot(0xc00b).get();
    let c00f = k.slot(0xc00f).get();
    let p63b = p_63.get(0);
    let d = ((p_5d.get(0) * c00b2).round() * scale).round();
    let y = (p63b + d * c00f).round();
    let w = (y - p63b * c00f).round();
    let c1f1 = k.slot(0xc1f1).get();
    let e = (w + (p_a8.get(0) * scale).round() * c1f1).round();
    let p_6d = k.view_stereo(StereoCells::pair(0x216d));
    let c00e = k.slot(0xc00e).get();
    p_6d.set(0, (e * c00e).round());

    let p_5f = k.view_stereo(StereoCells::pair(0x215f));
    let p_6f = k.view_stereo(StereoCells::pair(0x216f));
    let c010 = k.slot(0xc010).get();
    p_6f.set(0, ((p_5f.get(0) * scale).round() * c010).round());

    let p_61 = k.view_stereo(StereoCells::pair(0x2161));
    let c011 = k.slot(0xc011).get();
    let o71 = ((p_61.get(0) * qtr).round() * c011).round();
    let p_72 = k.view_stereo(StereoCells::with_stride(0x2172, 1, 2));
    p_72.set(0, o71);
    let mono71 = mac(
        MacArg::Prod(o71.l(), half),
        false,
        None,
        MacArg::Prod(o71.r(), half),
    )
    .round();
    k.slot(0x2171).set(mono71);
}

fn emit_output_sum_baseline(k: &mut KernelBuilder) {
    for &(in_l, in_r, c1_base, c2_base) in &[
        (0x2520u16, 0x2530u16, 0xc127u16, 0xc147u16),
        (0x2540u16, 0x2550u16, 0xc137u16, 0xc157u16),
    ] {
        for i in 0..16u16 {
            let x_l = k.slot(in_l + i).get();
            let x_r = k.slot(in_r + i).get();
            let c1 = k.slot(c1_base + i).get();
            k.slot(0x2131)
                .set((k.slot(0x2131).get() + (x_l * c1).round()).round());
            k.slot(0x2132)
                .set((k.slot(0x2132).get() + (x_r * c1).round()).round());
            let c2 = k.slot(c2_base + i).get();
            k.slot(0x2133).set((k.slot(0x2133).get() + x_l * c2).round());
            k.slot(0x2134).set((k.slot(0x2134).get() + x_r * c2).round());
        }
    }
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
    let a = k.view_stereo(StereoCells::with_stride(0x2520, 16, 16));
    let b = k.view_stereo(StereoCells::with_stride(0x2540, 16, 16));
    let o = k.view_stereo(StereoCells::with_stride(0x20f0, 16, 16));
    let accp = k.view_stereo(StereoCells::pair(0x2110));
    let mut acc = accp.get(0);
    for i in 0..16u16 {
        let v = (a.get(i) + b.get(i)).round();
        o.set(i, v);
        let c = k.slot(0xc167 + (i % 8)).get();
        acc = (acc + v * c).round();
    }
    accp.set(0, acc);
}

fn emit_mix_loop_baseline(k: &mut KernelBuilder) {
    let mut acc_l = k.slot(0x2110).get();
    let mut acc_r = k.slot(0x2111).get();
    for i in 0..16u16 {
        let sl = (k.slot(0x2520 + i).get() + k.slot(0x2540 + i).get()).round();
        let sr = (k.slot(0x2530 + i).get() + k.slot(0x2550 + i).get()).round();
        k.slot(0x20f0 + i).set(sl);
        k.slot(0x2100 + i).set(sr);
        let c = k.slot(0xc167 + (i % 8)).get();
        acc_l = (acc_l + sl * c).round();
        acc_r = (acc_r + sr * c).round();
    }
    k.slot(0x2110).set(acc_l);
    k.slot(0x2111).set(acc_r);
}

/// Shared post-tap 1-pole blend filter (`stock:42` `b1406..1412`, `b1420..1426`).
fn emit_tap_blend(
    k: &mut KernelBuilder,
    tap: (u16, u16),
    feed: (u16, u16),
    coeffs: (u16, u16, u16),
    out: (u16, u16),
) {
    debug_assert_eq!(tap.1 - tap.0, 1);
    debug_assert_eq!(feed.1 - feed.0, 1);
    debug_assert_eq!(out.1 - out.0, 1);
    let tapv = k.view_stereo(StereoCells::pair(tap.0));
    let feedv = k.view_stereo(StereoCells::pair(feed.0));
    let outv = k.view_stereo(StereoCells::pair(out.0));
    let c_in = k.slot(coeffs.0).get();
    let c_wet = k.slot(coeffs.1).get();
    let c_lp = k.slot(coeffs.2).get();
    let t = ((tapv.get(0) * c_in).round() * c_wet).round();
    let f = (feedv.get(0) * c_wet).round();
    outv.set(0, ((t - t * c_lp).round() + f * c_lp).round());
}

/// Shared post-tap 1-pole lerp (`stock:42` `b1470..1473`, `b1479..1482`, `mac_p1p2wp2c0`).
fn emit_tap_sum(
    k: &mut KernelBuilder,
    tap: (u16, u16),
    feed: (u16, u16),
    c_in: u16,
    out: (u16, u16),
) {
    debug_assert_eq!(tap.1 - tap.0, 1);
    debug_assert_eq!(feed.1 - feed.0, 1);
    debug_assert_eq!(out.1 - out.0, 1);
    let tapv = k.view_stereo(StereoCells::pair(tap.0));
    let feedv = k.view_stereo(StereoCells::pair(feed.0));
    let outv = k.view_stereo(StereoCells::pair(out.0));
    let c = k.slot(c_in).get();
    let f = feedv.get(0);
    let st = (tapv.get(0) * c).round();
    outv.set(0, ((f - f * c).round() + st).round());
}

/// Delay-ring tap 0/1 envelope + `call_if_else` (`stock:42` `b1399..1405`, `b1412..1419`).
#[allow(clippy::too_many_arguments)]
fn emit_tap_env_fb(
    k: &mut KernelBuilder,
    sum_lr: (Sig, Sig),
    c_in: u16,
    c_lp: u16,
    out_pair: (u16, u16),
    zero_pair: (u16, u16),
    out_mono: u16,
    h_desc: (f64, f64, f64, f64),
    call_pair: Option<(&SubRef, &SubRef)>,
    clear_at_site: bool,
) {
    debug_assert_eq!(zero_pair.1 - zero_pair.0, 1);
    debug_assert_eq!(out_pair.1 - out_pair.0, 1);
    let c0 = k.slot(c_in).get();
    let clp = k.slot(c_lp).get();
    let x = (StereoSig::new(sum_lr.0, sum_lr.1) * c0).round();
    // `b1400`/`b1414` clear `r6 = 0` via `cond 0, 13, 6`, then zero the tap read slots
    // (`2005/2006`, `200a/200b`) prior to the delay-ring call.
    let zero = imm16(0.0);
    let zp = k.view_stereo(StereoCells::pair(zero_pair.0));
    zp.set(0, StereoSig::splat(zero));
    let op = k.view_stereo(StereoCells::pair(out_pair.0));
    op.set(0, x);

    let acc = k.view_stereo(StereoCells::pair(0x212a));
    acc.set(0, (acc.get(0) + x * clp).round());

    // `mac_p1wc1`: `0.5 * x_l + 0.5 * x_r`
    let half = imm16(0.5);
    let mono = mac(
        MacArg::Prod(x.l(), half),
        false,
        None,
        MacArg::Prod(x.r(), half),
    )
    .round();
    k.slot(out_mono).set(mono);

    k.set_hreg(HReg::H7, imm24(h_desc.0));
    k.set_hreg(HReg::H6, imm24(h_desc.1));
    k.set_hreg(HReg::H5, imm24(h_desc.2));
    k.set_hreg(HReg::H4, imm24(h_desc.3));
    if clear_at_site {
        emit_inline_delay_clear(k, h_desc);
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
/// (`h_desc.1`): the sites set it right before the batch, so the batch ends
/// with a restore `hset`.
fn emit_inline_delay_clear(k: &mut KernelBuilder, h_desc: (f64, f64, f64, f64)) {
    let rem_words = (h_desc.2 / STEP_1_16384).round() as u32;
    let mut done = 0u32;
    while done < rem_words {
        let n = (rem_words - done).min(16);
        // Group base: word index h_desc.3*16384 + done (exact in Q14).
        k.set_hreg(HReg::H6, imm24(h_desc.3 + f64::from(done) * STEP_1_16384));
        for y in 0..n {
            k.store_indexed(MemBank::Bank2, HReg::H6, u8::try_from(y).unwrap(), imm16(0.0));
        }
        done += n;
    }
    // Restore the tap-DMA h6 descriptor for the following sample's traffic.
    k.set_hreg(HReg::H6, imm24(h_desc.1));
}
fn emit_tap_env_simple(
    k: &mut KernelBuilder,
    in_lr: (u16, u16),
    c_in: u16,
    out_pair: (u16, u16),
    h_desc: (f64, f64, f64, f64),
    call_pair: Option<(&SubRef, &SubRef)>,
    clear_at_site: bool,
) {
    debug_assert_eq!(in_lr.1 - in_lr.0, 1);
    debug_assert_eq!(out_pair.1 - out_pair.0, 1);
    let inp = k.view_stereo(StereoCells::pair(in_lr.0));
    let op = k.view_stereo(StereoCells::pair(out_pair.0));
    let c = k.slot(c_in).get();
    op.set(0, (inp.get(0) * c).round());
    k.set_hreg(HReg::H7, imm24(h_desc.0));
    k.set_hreg(HReg::H6, imm24(h_desc.1));
    k.set_hreg(HReg::H5, imm24(h_desc.2));
    k.set_hreg(HReg::H4, imm24(h_desc.3));
    if clear_at_site {
        emit_inline_delay_clear(k, h_desc);
    }
    if let Some((ext_sub, sec1_sub)) = call_pair {
        let cc4: Cond = imm16(0.0).ne(0.0);
        k.call_if_else(cc4, ext_sub, sec1_sub);
    }
}

/// Final stereo output mix and 3-stage feedback/filter bank (`stock:42` `b1425..b1464`).
fn emit_final_mix_baseline(k: &mut KernelBuilder) {
    // `b1425..b1437` -> `0x215b`/`0x215c`.
    let a6_l = k.slot(0x20a6).get();
    let a6_r = k.slot(0x20a7).get();
    let a8_l = k.slot(0x20a8).get();
    let a8_r = k.slot(0x20a9).get();
    let c012 = k.slot(0xc012).get();
    let mut s_l = (a6_l + a8_l * c012).round();
    let mut s_r = (a6_r + a8_r * c012).round();
    let c013 = k.slot(0xc013).get();
    s_l = (s_l + k.slot(0x213d).get() * c013).round();
    s_r = (s_r + k.slot(0x213e).get() * c013).round();
    for &(al, ar) in &[(0x2110u16, 0x2111u16), (0x211e, 0x211f), (0x2120, 0x2121)] {
        s_l = (s_l + k.slot(al).get()).round();
        s_r = (s_r + k.slot(ar).get()).round();
    }
    let c014 = k.slot(0xc014).get();
    s_l = (s_l + k.slot(0x2137).get() * c014).round();
    s_r = (s_r + k.slot(0x2138).get() * c014).round();
    for &(al, ar) in &[(0x2139u16, 0x213au16), (0x213b, 0x213c)] {
        s_l = (s_l + k.slot(al).get()).round();
        s_r = (s_r + k.slot(ar).get()).round();
    }
    let c177 = k.slot(0xc177).get();
    let d0_l = k.slot(0x0001).get();
    let d0_r = k.slot(0x0002).get();
    s_l = (s_l + (d0_l - d0_l * c177).round()).round();
    s_r = (s_r + (d0_r - d0_r * c177).round()).round();
    k.slot(0x215b).set(s_l);
    k.slot(0x215c).set(s_r);

    // `b1437..b1445` -> `0x215d`/`0x215e`.
    let c015 = k.slot(0xc015).get();
    let mut t_l = (k.slot(0x20a6).get() + k.slot(0x213d).get() * c015).round();
    let mut t_r = (k.slot(0x20a7).get() + k.slot(0x213e).get() * c015).round();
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
    let c016 = k.slot(0xc016).get();
    let mut u_l = (k.slot(0x20a6).get() + k.slot(0x20a8).get() * c016).round();
    let mut u_r = (k.slot(0x20a7).get() + k.slot(0x20a9).get() * c016).round();
    for &(al, ar) in &[(0x2116u16, 0x2117u16), (0x2155, 0x2156)] {
        u_l = (u_l + k.slot(al).get()).round();
        u_r = (u_r + k.slot(ar).get()).round();
    }
    k.slot(0x215f).set(u_l);
    k.slot(0x2160).set(u_r);

    // `b1449..b1464`: copy `215b/215c -> 2118/211a` + 3-stage feedback filter.
    let c5b_l = k.slot(0x215b).get();
    let c5b_r = k.slot(0x215c).get();
    k.slot(0x2118).set(c5b_l);
    k.slot(0x211a).set(c5b_r);

    let c1e7 = k.slot(0xc1e7).get();
    let v1c_l = k.slot(0x211c).get();
    let v1c_r = k.slot(0x211d).get();
    let f1_l = ((v1c_l * c1e7).round() + k.slot(0x212a).get()).round();
    let f1_r = ((v1c_r * c1e7).round() + k.slot(0x212b).get()).round();
    k.slot(0x2161).set(f1_l);
    k.slot(0x2162).set(f1_r);
    let p1_l = (v1c_l + k.slot(0x2157).get() * c1e7).round();
    let p1_r = (v1c_r + k.slot(0x2158).get() * c1e7).round();
    let g1_l = (p1_l - v1c_l * c1e7).round();
    let g1_r = (p1_r - v1c_r * c1e7).round();
    k.slot(0x2580).set(g1_l);
    k.slot(0x2581).set(g1_r);

    let c1e8 = k.slot(0xc1e8).get();
    let f2_l = ((g1_l * c1e8).round() + k.slot(0x212d).get()).round();
    let f2_r = ((g1_r * c1e8).round() + k.slot(0x212e).get()).round();
    k.slot(0x826c).set(f2_l);
    k.slot(0x826d).set(f2_r);
    k.slot(0x212d).set(f2_l);
    k.slot(0x212e).set(f2_r);

    let p2_l = (g1_l - g1_l * c1e8).round();
    let p2_r = (g1_r - g1_r * c1e8).round();
    let g2_l = (p2_l + k.slot(0x2159).get() * c1e8).round();
    let g2_r = (p2_r + k.slot(0x215a).get() * c1e8).round();
    k.slot(0x2582).set(g2_l);
    k.slot(0x2583).set(g2_r);

    let c1e9 = k.slot(0xc1e9).get();
    let c1ea = k.slot(0xc1ea).get();
    let m_l = ((g2_l * c1e9).round() + k.slot(0x2127).get() * c1ea).round();
    let m_r = ((g2_r * c1e9).round() + k.slot(0x2129).get() * c1ea).round();
    let o3_l = (k.slot(0x212f).get() + m_l * imm24(4.0)).round();
    let o3_r = (k.slot(0x2130).get() + m_r * imm24(4.0)).round();
    k.slot(0x8268).set(o3_l);
    k.slot(0x8269).set(o3_r);
    k.slot(0x212f).set(o3_l);
    k.slot(0x2130).set(o3_r);
}

/// Wet/dry mix and output scaling (`stock:42` `b1482..b1507`).
fn emit_wet_dry_mix_baseline(k: &mut KernelBuilder) {
    let scale = imm24(0.0625);
    let qtr = imm24(0.25);
    let half = imm16(0.5);

    let c00b = k.slot(0xc00b).get();
    let v26_l = (k.slot(0x2124).get() * c00b).round();
    let v26_r = (k.slot(0x2125).get() * c00b).round();
    k.slot(0x2126).set(v26_l);
    k.slot(0x2128).set(v26_r);

    let c00c = k.slot(0xc00c).get();
    let c1eb = k.slot(0xc1eb).get();
    let a8_l = k.slot(0x20a8).get();
    let a8_r = k.slot(0x20a9).get();
    let a_l = ((v26_l * c00c).round() + a8_l * c1eb).round();
    let a_r = ((v26_r * c00c).round() + a8_r * c1eb).round();
    let c177 = k.slot(0xc177).get();
    let c1ec = k.slot(0xc1ec).get();
    let b_l = ((a_l + k.slot(0x0001).get() * c177).round() + a8_l * c1ec).round();
    let b_r = ((a_r + k.slot(0x0002).get() * c177).round() + a8_r * c1ec).round();
    let c1ee = k.slot(0xc1ee).get();
    let c1ef = k.slot(0xc1ef).get();
    let c_l = ((k.slot(0x2135).get() + (b_l * c1ee).round()).round()
        + k.slot(0x2137).get() * c1ef)
    .round();
    let c_r = ((k.slot(0x2136).get() + (b_r * c1ee).round()).round()
        + k.slot(0x2138).get() * c1ef)
    .round();

    let c00d = k.slot(0xc00d).get();
    let p63_l = (c_l * scale).round();
    let p63_r = (c_r * scale).round();
    k.slot(0x2163).set(p63_l);
    k.slot(0x2164).set(p63_r);
    k.slot(0x2169).set((p63_l * c00d).round());
    k.slot(0x216b).set((p63_r * c00d).round());
    k.slot(0x2165).set(((a_l * scale).round() * c00d).round());
    k.slot(0x2167).set(((a_r * scale).round() * c00d).round());

    let c00b2 = k.slot(0xc00b).get();
    let c00f = k.slot(0xc00f).get();
    let p63_l2 = k.slot(0x2163).get();
    let p63_r2 = k.slot(0x2164).get();
    let d_l = ((k.slot(0x215d).get() * c00b2).round() * scale).round();
    let d_r = ((k.slot(0x215e).get() * c00b2).round() * scale).round();
    let y_l = (p63_l2 + d_l * c00f).round();
    let y_r = (p63_r2 + d_r * c00f).round();
    let w_l = (y_l - p63_l2 * c00f).round();
    let w_r = (y_r - p63_r2 * c00f).round();
    let c1f1 = k.slot(0xc1f1).get();
    let e_l = (w_l + (k.slot(0x20a8).get() * scale).round() * c1f1).round();
    let e_r = (w_r + (k.slot(0x20a9).get() * scale).round() * c1f1).round();
    let c00e = k.slot(0xc00e).get();
    k.slot(0x216d).set((e_l * c00e).round());
    k.slot(0x216e).set((e_r * c00e).round());

    let c010 = k.slot(0xc010).get();
    k.slot(0x216f)
        .set(((k.slot(0x215f).get() * scale).round() * c010).round());
    k.slot(0x2170)
        .set(((k.slot(0x2160).get() * scale).round() * c010).round());

    let c011 = k.slot(0xc011).get();
    let o71_l = ((k.slot(0x2161).get() * qtr).round() * c011).round();
    let o71_r = ((k.slot(0x2162).get() * qtr).round() * c011).round();
    k.slot(0x2172).set(o71_l);
    k.slot(0x2174).set(o71_r);
    let mono71 = mac(
        MacArg::Prod(o71_l, half),
        false,
        None,
        MacArg::Prod(o71_r, half),
    )
    .round();
    k.slot(0x2171).set(mono71);
}

/// Bank-5 peak-meter bank (`stock:42` `b1552..b1575`).
fn emit_meters(k: &mut KernelBuilder, with_reset_flag: bool) {
    let reset = if with_reset_flag {
        let flag = k.slot(0xa005).get();
        let prev_flag = k.slot(0x2177).get();
        k.slot(0x2176).set(flag);
        Some(flag.bit_xor(prev_flag).ne(0.0))
    } else {
        None
    };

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
        let raw_prev = k.slot(dst).get();
        let prev = match reset {
            Some(r) => select(r, imm16(0.0), raw_prev),
            None => raw_prev,
        };
        k.slot(dst).set(x.abs().max(prev));
    }
}

/// Output routing, 8-channel stereo fold-down, meters, Bank-7 sink, and Bank-3 (`IOMD0`)
/// output stage (`stock:42` `b1508..b1597`).
fn emit_output_tail_baseline(k: &mut KernelBuilder, include_meters: bool) {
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

    // 8-channel stereo fold-down (`sum8`) into `0x2584..0x2593`, plus `827a/827b -> 2594/2595`.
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
    let v7a = k.slot(0x827a).get();
    let v7b = k.slot(0x827b).get();
    k.slot(0x2594).set(v7a);
    k.slot(0x2595).set(v7b);

    if include_meters {
        emit_meters(k, true);
    }

    // `b1576..b1585`: scale `0x2584..0x258b` by `0.25` into Bank-7 sink `0xf000`.
    let qtr = imm24(0.25);
    for i in 0..8u16 {
        let v = (k.slot(0x2584 + i).get() * qtr).round();
        k.slot(0xf000).set(v);
    }

    // `b1586..b1595`: unit-scale Bank-3 (`IOMD0`) outputs in place.
    let one = imm16(1.0);
    for &addr in &[
        0x6090u16, 0x6091, 0x60a0, 0x60a1, 0x6080, 0x6081, 0x6020, 0x6021,
    ] {
        let v = (k.slot(addr).get() * one).round();
        k.slot(addr).set(v);
    }

    // `b1596..b1597`: forward `0xe043` -> `0xa01a`.
    let tag = k.slot(0xe043).get();
    k.slot(0xa01a).set(tag);
}

/// Register the `stock:42` `sec1` delay-ring zero-clear subroutine (`b1599..b1607`) on `prog`:
/// - `sec1_delay_clear`: writes `0.0` to `Bank0[floor(h7 * 16384)]` and tail-calls `sec1_clear_loop16`.
/// - `sec1_clear_loop16` / `sec1_clear_loop4` / `sec1_clear_loop1`: clears `Bank2[h4 .. h4 + count]`
///   where `count = floor(h5 * 16384)` using 16-, 4-, and 1-word unrolled loops, then returns.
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

/// Emit Tap 0 + Tap 0 filter + Tap 1 + Tap 1 filter (`stock:42` `b1399..b1426`).
fn emit_taps_0_1_baseline(
    k: &mut KernelBuilder,
    ext_5800: Option<&SubRef>,
    ext_5000: Option<&SubRef>,
    sec1: Option<&SubRef>,
    clear_at_site: bool,
) {
    // Tap 0 envelope (`b1399..b1405`)
    let t0_l = (k.slot(0x20aa).get() + k.slot(0x2131).get()).round();
    let t0_r = (k.slot(0x20ab).get() + k.slot(0x2132).get()).round();
    emit_tap_env_fb_baseline(
        k,
        (t0_l, t0_r),
        0xc000,
        0xc1e5,
        (0x2003, 0x2004),
        (0x2005, 0x2006),
        0x2002,
        (0.048828125, 120.21875, 0.001220703125, 0.0),
        ext_5800.zip(sec1),
        clear_at_site,
    );
    // Tap 0 filter (`b1406..b1412`)
    emit_tap_blend_baseline(
        k,
        (0x2005, 0x2006),
        (0x2157, 0x2158),
        (0xc000, 0xc009, 0xc1e5),
        (0x211e, 0x211f),
    );

    // Tap 1 envelope (`b1412..b1419`)
    let c008 = k.slot(0xc008).get();
    let t1_l = ((k.slot(0x20ac).get() + k.slot(0x2133).get()).round()
        + k.slot(0x211e).get() * c008)
        .round();
    let t1_r = ((k.slot(0x20ad).get() + k.slot(0x2134).get()).round()
        + k.slot(0x211f).get() * c008)
        .round();
    emit_tap_env_fb_baseline(
        k,
        (t1_l, t1_r),
        0xc001,
        0xc1e6,
        (0x2008, 0x2009),
        (0x200a, 0x200b),
        0x2007,
        (0.0518798828125, 0.75, 0.0059814453125, 0.001220703125),
        ext_5000.zip(sec1),
        clear_at_site,
    );
    // Tap 1 filter (`b1420..b1426`)
    emit_tap_blend_baseline(
        k,
        (0x200a, 0x200b),
        (0x2157, 0x2158),
        (0xc001, 0xc00a, 0xc1e6),
        (0x2120, 0x2121),
    );
}

/// Emit Tap 2 + Tap 2 filter + Tap 3 + Tap 3 filter (`stock:42` `b1465..b1482`).
fn emit_taps_2_3_baseline(
    k: &mut KernelBuilder,
    ext_5a00: Option<&SubRef>,
    ext_5e00: Option<&SubRef>,
    sec1: Option<&SubRef>,
    clear_at_site: bool,
) {
    // Tap 2 envelope (`b1465..b1469`) + filter (`b1470..b1473`)
    emit_tap_env_simple_baseline(
        k,
        (0x2582, 0x2583),
        0xc002,
        (0x200c, 0x200d),
        (0.05859375, 6.546875, 0.000732421875, 0.0072021484375),
        ext_5a00.zip(sec1),
        clear_at_site,
    );
    emit_tap_sum_baseline(k, (0x200e, 0x200f), (0x2582, 0x2583), 0xc004, (0x2122, 0x2123));

    // Tap 3 envelope (`b1474..b1478`) + filter (`b1479..b1482`)
    emit_tap_env_simple_baseline(
        k,
        (0x2122, 0x2123),
        0xc003,
        (0x201a, 0x201b),
        (0.06103515625, 6.7578125, 0.0, 0.0079345703125),
        ext_5e00.zip(sec1),
        clear_at_site,
    );
    emit_tap_sum_baseline(k, (0x201c, 0x201d), (0x2122, 0x2123), 0xc005, (0x2124, 0x2125));
}


// --- Pre-sugar oracle helpers (verbatim) for the tap sections -------------
fn emit_tap_blend_baseline(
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

fn emit_tap_sum_baseline(
    k: &mut KernelBuilder,
    tap: (u16, u16),
    feed: (u16, u16),
    c_in: u16,
    out: (u16, u16),
) {
    let c = k.slot(c_in).get();
    let f_l = k.slot(feed.0).get();
    let f_r = k.slot(feed.1).get();
    let st_l = (k.slot(tap.0).get() * c).round();
    let st_r = (k.slot(tap.1).get() * c).round();
    k.slot(out.0).set(((f_l - f_l * c).round() + st_l).round());
    k.slot(out.1).set(((f_r - f_r * c).round() + st_r).round());
}

#[allow(clippy::too_many_arguments)]
fn emit_tap_env_fb_baseline(
    k: &mut KernelBuilder,
    sum_lr: (Sig, Sig),
    c_in: u16,
    c_lp: u16,
    out_pair: (u16, u16),
    zero_pair: (u16, u16),
    out_mono: u16,
    h_desc: (f64, f64, f64, f64),
    call_pair: Option<(&SubRef, &SubRef)>,
    clear_at_site: bool,
) {
    let c0 = k.slot(c_in).get();
    let clp = k.slot(c_lp).get();
    let x_l = (sum_lr.0 * c0).round();
    let x_r = (sum_lr.1 * c0).round();
    let zero = imm16(0.0);
    k.slot(zero_pair.0).set(zero);
    k.slot(zero_pair.1).set(zero);
    k.slot(out_pair.0).set(x_l);
    k.slot(out_pair.1).set(x_r);

    let s_l = k.slot(0x212a).get();
    let s_r = k.slot(0x212b).get();
    k.slot(0x212a).set((s_l + x_l * clp).round());
    k.slot(0x212b).set((s_r + x_r * clp).round());

    let half = imm16(0.5);
    let mono = mac(
        MacArg::Prod(x_l, half),
        false,
        None,
        MacArg::Prod(x_r, half),
    )
    .round();
    k.slot(out_mono).set(mono);

    k.set_hreg(HReg::H7, imm24(h_desc.0));
    k.set_hreg(HReg::H6, imm24(h_desc.1));
    k.set_hreg(HReg::H5, imm24(h_desc.2));
    k.set_hreg(HReg::H4, imm24(h_desc.3));
    if clear_at_site {
        emit_inline_delay_clear(k, h_desc);
    }
    if let Some((ext_sub, sec1_sub)) = call_pair {
        let cc4: Cond = imm16(0.0).ne(0.0);
        k.call_if_else(cc4, ext_sub, sec1_sub);
    }
}

fn emit_tap_env_simple_baseline(
    k: &mut KernelBuilder,
    in_lr: (u16, u16),
    c_in: u16,
    out_pair: (u16, u16),
    h_desc: (f64, f64, f64, f64),
    call_pair: Option<(&SubRef, &SubRef)>,
    clear_at_site: bool,
) {
    let c = k.slot(c_in).get();
    k.slot(out_pair.0).set((k.slot(in_lr.0).get() * c).round());
    k.slot(out_pair.1).set((k.slot(in_lr.1).get() * c).round());
    k.set_hreg(HReg::H7, imm24(h_desc.0));
    k.set_hreg(HReg::H6, imm24(h_desc.1));
    k.set_hreg(HReg::H5, imm24(h_desc.2));
    k.set_hreg(HReg::H4, imm24(h_desc.3));
    if clear_at_site {
        emit_inline_delay_clear(k, h_desc);
    }
    if let Some((ext_sub, sec1_sub)) = call_pair {
        let cc4: Cond = imm16(0.0).ne(0.0);
        k.call_if_else(cc4, ext_sub, sec1_sub);
    }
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
    let p_aa = k.view_stereo(StereoCells::pair(0x20aa));
    let p_31 = k.view_stereo(StereoCells::pair(0x2131));
    let t0 = (p_aa.get(0) + p_31.get(0)).round();
    emit_tap_env_fb(
        k,
        (t0.l(), t0.r()),
        0xc000,
        0xc1e5,
        (0x2003, 0x2004),
        (0x2005, 0x2006),
        0x2002,
        (0.048828125, 120.21875, 0.001220703125, 0.0),
        ext_5800.zip(sec1),
        clear_at_site,
    );
    // Tap 0 filter (`b1406..b1412`)
    emit_tap_blend(
        k,
        (0x2005, 0x2006),
        (0x2157, 0x2158),
        (0xc000, 0xc009, 0xc1e5),
        (0x211e, 0x211f),
    );

    // Tap 1 envelope (`b1412..b1419`)
    let c008 = k.slot(0xc008).get();
    let t1 = ((k.view_stereo(StereoCells::pair(0x20ac)).get(0)
        + k.view_stereo(StereoCells::pair(0x2133)).get(0))
        .round()
        + k.view_stereo(StereoCells::pair(0x211e)).get(0) * c008)
        .round();
    emit_tap_env_fb(
        k,
        (t1.l(), t1.r()),
        0xc001,
        0xc1e6,
        (0x2008, 0x2009),
        (0x200a, 0x200b),
        0x2007,
        (0.0518798828125, 0.75, 0.0059814453125, 0.001220703125),
        ext_5000.zip(sec1),
        clear_at_site,
    );
    // Tap 1 filter (`b1420..b1426`)
    emit_tap_blend(
        k,
        (0x200a, 0x200b),
        (0x2157, 0x2158),
        (0xc001, 0xc00a, 0xc1e6),
        (0x2120, 0x2121),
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
        (0x2582, 0x2583),
        0xc002,
        (0x200c, 0x200d),
        (0.05859375, 6.546875, 0.000732421875, 0.0072021484375),
        ext_5a00.zip(sec1),
        clear_at_site,
    );
    emit_tap_sum(k, (0x200e, 0x200f), (0x2582, 0x2583), 0xc004, (0x2122, 0x2123));

    // Tap 3 envelope (`b1474..b1478`) + filter (`b1479..b1482`)
    emit_tap_env_simple(
        k,
        (0x2122, 0x2123),
        0xc003,
        (0x201a, 0x201b),
        (0.06103515625, 6.7578125, 0.0, 0.0079345703125),
        ext_5e00.zip(sec1),
        clear_at_site,
    );
    emit_tap_sum(k, (0x201c, 0x201d), (0x2122, 0x2123), 0xc005, (0x2124, 0x2125));
}

// =============================================================================
// Full Multi-Section Programs (`sec0 + f7 r7,r0 + 0x001F, 0x0001 + sec1`)
// =============================================================================

/// Focused multi-section slice (`b1399..b1426` + `sec1`) for fast live DSP5
/// certification of Tap 0/1 envelopes, `call_if_else`, `sec1` Bank-0/Bank-2
/// zero-clearing, and Tap 0/1 blend filters.
pub fn build_k42_taps_prog() -> Program {
    let mut prog = Program::new("k42_taps_prog");
    let ext_5800 = prog.declare_extern_sub("ext_5800", 0x5800);
    let ext_5000 = prog.declare_extern_sub("ext_5000", 0x5000);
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
    let ext_6000 = prog.declare_extern_sub("ext_6000", 0x6000);
    let ext_6003 = prog.declare_extern_sub("ext_6003", 0x6003);
    let ext_6006 = prog.declare_extern_sub("ext_6006", 0x6006);
    let ext_5800 = prog.declare_extern_sub("ext_5800", 0x5800);
    let ext_5000 = prog.declare_extern_sub("ext_5000", 0x5000);
    let ext_5a00 = prog.declare_extern_sub("ext_5a00", 0x5a00);
    let ext_5e00 = prog.declare_extern_sub("ext_5e00", 0x5e00);
    let sec1 = define_sec1_delay_clear(&mut prog);

    prog.set_main(move |k| {
        // Phase 1 (raw-bundle plan, CERTIFIED 2026-12-22): the 130-word
        // IDM delay-window clear runs as inline `stb2_8c` store batches at
        // the stock tap-ring sites (`clear_at_site = true` on taps 0-3
        // below). SITE ANCHORING IS SEMANTIC (cert 2026-12-22): the tap
        // engine writes ring-head words (20/21/22, 117/118/119...)
        // mid-sample, and the stock sites run at the frame tail AFTER that
        // traffic, so the clears win; frame-head float placement lost 6
        // words (b2 = harness fill sentinel). `idm_cross_barrier` lets each
        // site batch pack forward into the frame-tail windows' spare T
        // slots (the h4 chain orders the sites).
        emit_preamble(k, true);
        emit_stage1(k, true);
        emit_stage1_tail(k, Some((&ext_6000, &ext_6003, &ext_6006)));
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
        emit_resonator_bank(k, 0x0009, 0x2240, (0x2200, 0x2210), (0x20b0, 0x20c0));
        emit_resonator_bank(k, 0x00a9, 0x2300, (0x2220, 0x2230), (0x20d0, 0x20e0));
        emit_resonator_gain(k, (0x20b0, 0x20c0), (0x23c0, 0x23d0), (0x2400, 0x2410));
        emit_resonator_gain(k, (0x20d0, 0x20e0), (0x23e0, 0x23f0), (0x2420, 0x2430));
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

/// Oracle builder: hand-unrolled stage 1 (pre-sugar, verbatim).
pub fn build_k42_stage1_baseline() -> Kernel {
    build_kernel("k42_stage1_baseline", |k| emit_stage1_baseline(k, false))
}

pub fn build_k42_meters() -> Kernel {
    build_kernel("k42_meters", |k| emit_meters(k, false))
}

pub fn build_k42_mix_loop() -> Kernel {
    build_kernel("k42_mix_loop", emit_mix_loop)
}

pub fn build_k42_tail() -> Kernel {
    build_kernel("k42_tail", |k| {
        let base = k.slot(0x2110).get();
        let val = k.slot(0xe043).get();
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

/// Oracle builder: hand-unrolled band bank (pre-sugar, verbatim).
pub fn build_k42_band_bank_baseline() -> Kernel {
    build_kernel("k42_band_bank_baseline", |k| {
        emit_allpass_band_bank_baseline(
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

pub fn build_k42_stage1_tail() -> Kernel {
    build_kernel("k42_stage1_tail", |k| emit_stage1_tail(k, None))
}

/// Oracle builder: hand-unrolled stage 1 tail (pre-sugar, verbatim).
pub fn build_k42_stage1_tail_baseline() -> Kernel {
    build_kernel("k42_stage1_tail_baseline", |k| emit_stage1_tail_baseline(k, None))
}

pub fn build_k42_resonator_gain() -> Kernel {
    build_kernel("k42_resonator_gain", |k| {
        emit_resonator_gain(k, (0x20b0, 0x20c0), (0x23c0, 0x23d0), (0x2400, 0x2410));
    })
}

/// Oracle builder: hand-unrolled `k42_resonator_gain` (pre-sugar, verbatim).
pub fn build_k42_resonator_gain_baseline() -> Kernel {
    build_kernel("k42_resonator_gain_baseline", |k| {
        emit_resonator_gain_baseline(k, (0x20b0, 0x20c0), (0x23c0, 0x23d0), (0x2400, 0x2410));
    })
}

pub fn build_k42_synth_bank() -> Kernel {
    build_kernel("k42_synth_bank", emit_synth_bank)
}

/// Oracle builder: hand-unrolled `k42_synth_bank` (pre-sugar, verbatim).
pub fn build_k42_synth_bank_baseline() -> Kernel {
    build_kernel("k42_synth_bank_baseline", emit_synth_bank_baseline)
}

pub fn build_k42_output_sum() -> Kernel {
    build_kernel("k42_output_sum", emit_output_sum)
}

/// Oracle builder: hand-unrolled `k42_output_sum` (pre-sugar, verbatim).
pub fn build_k42_output_sum_baseline() -> Kernel {
    build_kernel("k42_output_sum_baseline", emit_output_sum_baseline)
}

pub fn build_k42_param_stage() -> Kernel {
    build_kernel("k42_param_stage", |k| emit_preamble(k, false))
}

pub fn build_k42_band_bank2() -> Kernel {
    build_kernel("k42_band_bank2", |k| {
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

/// Oracle builder: hand-unrolled band bank 2 (pre-sugar, verbatim).
pub fn build_k42_band_bank2_baseline() -> Kernel {
    build_kernel("k42_band_bank2_baseline", |k| {
        emit_allpass_band_bank_baseline(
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

pub fn build_k42_resonator_bank() -> Kernel {
    build_kernel("k42_resonator_bank", |k| {
        emit_resonator_bank(k, 0x0009, 0x2240, (0x2200, 0x2210), (0x20b0, 0x20c0));
    })
}

/// Oracle builder: hand-unrolled resonator bank (pre-sugar, verbatim).
pub fn build_k42_resonator_bank_baseline() -> Kernel {
    build_kernel("k42_resonator_bank_baseline", |k| {
        emit_resonator_bank_baseline(k, 0x0009, 0x2240, (0x2200, 0x2210), (0x20b0, 0x20c0));
    })
}

pub fn build_k42_resonator_bank_ext() -> Kernel {
    build_kernel("k42_resonator_bank_ext", |k| {
        emit_resonator_bank(k, 0x00a9, 0x2300, (0x2220, 0x2230), (0x20d0, 0x20e0));
    })
}

/// Oracle builder: hand-unrolled resonator bank ext (pre-sugar, verbatim).
pub fn build_k42_resonator_bank_ext_baseline() -> Kernel {
    build_kernel("k42_resonator_bank_ext_baseline", |k| {
        emit_resonator_bank_baseline(k, 0x00a9, 0x2300, (0x2220, 0x2230), (0x20d0, 0x20e0));
    })
}

pub fn build_k42_resonator_gain_ext() -> Kernel {
    build_kernel("k42_resonator_gain_ext", |k| {
        emit_resonator_gain(k, (0x20d0, 0x20e0), (0x23e0, 0x23f0), (0x2420, 0x2430));
    })
}

/// Oracle builder: hand-unrolled `k42_resonator_gain_ext` (pre-sugar, verbatim).
pub fn build_k42_resonator_gain_ext_baseline() -> Kernel {
    build_kernel("k42_resonator_gain_ext_baseline", |k| {
        emit_resonator_gain_baseline(k, (0x20d0, 0x20e0), (0x23e0, 0x23f0), (0x2420, 0x2430));
    })
}

pub fn build_k42_synth_bank_ext() -> Kernel {
    build_kernel("k42_synth_bank_ext", emit_synth_bank_ext)
}

/// Oracle builder: hand-unrolled `k42_synth_bank_ext` (pre-sugar, verbatim).
pub fn build_k42_synth_bank_ext_baseline() -> Kernel {
    build_kernel("k42_synth_bank_ext_baseline", emit_synth_bank_ext_baseline)
}

pub fn build_k42_output_tail() -> Kernel {
    build_kernel("k42_output_tail", |k| emit_output_tail(k, false))
}

/// Oracle builder: hand-unrolled `k42_output_tail` (pre-sugar, verbatim).
pub fn build_k42_output_tail_baseline() -> Kernel {
    build_kernel("k42_output_tail_baseline", |k| emit_output_tail_baseline(k, false))
}

pub fn build_k42_final_mix() -> Kernel {
    build_kernel("k42_final_mix", emit_final_mix)
}

/// Oracle builder: hand-unrolled `k42_final_mix` (pre-sugar, verbatim).
pub fn build_k42_final_mix_baseline() -> Kernel {
    build_kernel("k42_final_mix_baseline", emit_final_mix_baseline)
}

pub fn build_k42_wet_dry_mix() -> Kernel {
    build_kernel("k42_wet_dry_mix", emit_wet_dry_mix)
}

/// Oracle builder: hand-unrolled `k42_wet_dry_mix` (pre-sugar, verbatim).
pub fn build_k42_wet_dry_mix_baseline() -> Kernel {
    build_kernel("k42_wet_dry_mix_baseline", emit_wet_dry_mix_baseline)
}

pub fn build_k42_tap_filters() -> Kernel {
    build_kernel("k42_tap_filters", |k| {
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

pub fn build_k42_tap_envelopes() -> Kernel {
    build_kernel("k42_tap_envelopes", |k| {
        emit_taps_0_1(k, None, None, None, false);
        emit_taps_2_3(k, None, None, None, false);
    })
}

/// Oracle builder: hand-unrolled `k42_mix_loop` (pre-sugar, verbatim).
pub fn build_k42_mix_loop_baseline() -> Kernel {
    build_kernel("k42_mix_loop_baseline", emit_mix_loop_baseline)
}

/// Oracle builder: hand-unrolled `k42_tap_filters` (pre-sugar, verbatim).
pub fn build_k42_tap_filters_baseline() -> Kernel {
    build_kernel("k42_tap_filters_baseline", |k| {
        emit_tap_blend_baseline(
            k,
            (0x2005, 0x2006),
            (0x2157, 0x2158),
            (0xc000, 0xc009, 0xc1e5),
            (0x211e, 0x211f),
        );
        emit_tap_blend_baseline(
            k,
            (0x200a, 0x200b),
            (0x2157, 0x2158),
            (0xc001, 0xc00a, 0xc1e6),
            (0x2120, 0x2121),
        );
        emit_tap_sum_baseline(k, (0x200e, 0x200f), (0x2582, 0x2583), 0xc004, (0x2122, 0x2123));
        emit_tap_sum_baseline(k, (0x201c, 0x201d), (0x2122, 0x2123), 0xc005, (0x2124, 0x2125));
    })
}

/// Oracle builder: hand-unrolled `k42_tap_envelopes` (pre-sugar, verbatim).
pub fn build_k42_tap_envelopes_baseline() -> Kernel {
    build_kernel("k42_tap_envelopes_baseline", |k| {
        emit_taps_0_1_baseline(k, None, None, None, false);
        emit_taps_2_3_baseline(k, None, None, None, false);
    })
}
