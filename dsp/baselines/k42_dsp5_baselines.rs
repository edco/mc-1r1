// Baseline (oracle) builders for the k42 segment — the verbatim
// hand-unrolled bodies the sugar/layout-table ports are proven bit-exact
// against (`bmc_edsl/tests/sugar_diff_k42.rs`, 17 differentials). Kept out
// of the semantic segment file per the segment convention.

use bmc_edsl::edsl::{
    build_kernel, imm16, imm24, mac, select, Cond, KernelBuilder, MacArg, Sig, SubRef,
};
use bmc_edsl::ir::{HReg, Kernel};

#[allow(dead_code)]
mod seg {
    include!("../k42_dsp5.rs");
}
use seg::{emit_inline_delay_clear, emit_meters};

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
        // Fused single-round 3-term sums (2026-12-27): stock computes these
        // on ONE 1-unit `mac_p1p2c0r` (Y nibble = 8 + reg; the Y[3] product
        // gate, live DSP5 chan 4 probe /tmp/opencode/mac_y_probe/probe_y3.py).
        let p_l = (w_l + v_l + w_l * c0f7).round();
        let p_r = (w_r + v_r + w_r * c0f7).round();
        k.slot(b0 + 6).set(p_l);
        k.slot(b1 + 8).set(p_r);

        let u_l = k.slot(b0 + 5).get();
        let u_r = k.slot(b1 + 7).get();
        let b_l = (a_l + u_l * half).round();
        let b_r = (a_r + u_r * half).round();
        let c107 = k.slot(0xc107 + i).get();
        let c_l = (b_l * c107 - p_l).round();
        let c_r = (b_r * c107 - p_r).round();
        let o_l = (c_l + w_l + c_l * c0f7).round();
        let o_r = (c_r + w_r + c_r * c0f7).round();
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
        k.slot(out_lr.0 + i).set((x2_l - x2_l * c077 + st_l).round());
        k.slot(out_lr.1 + i).set((x2_r - x2_r * c077 + st_r).round());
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
    k.slot(out.0).set((f_l - f_l * c + st_l).round());
    k.slot(out.1).set((f_r - f_r * c + st_r).round());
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

/// Oracle builder: hand-unrolled stage 1 (pre-sugar, verbatim).
pub fn build_k42_stage1_baseline() -> Kernel {
    build_kernel("k42_stage1_baseline", |k| emit_stage1_baseline(k, false))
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

/// Oracle builder: hand-unrolled stage 1 tail (pre-sugar, verbatim).
pub fn build_k42_stage1_tail_baseline() -> Kernel {
    build_kernel("k42_stage1_tail_baseline", |k| emit_stage1_tail_baseline(k, None))
}

/// Oracle builder: hand-unrolled `k42_resonator_gain` (pre-sugar, verbatim).
pub fn build_k42_resonator_gain_baseline() -> Kernel {
    build_kernel("k42_resonator_gain_baseline", |k| {
        emit_resonator_gain_baseline(k, (0x20b0, 0x20c0), (0x23c0, 0x23d0), (0x2400, 0x2410));
    })
}

/// Oracle builder: hand-unrolled `k42_synth_bank` (pre-sugar, verbatim).
pub fn build_k42_synth_bank_baseline() -> Kernel {
    build_kernel("k42_synth_bank_baseline", emit_synth_bank_baseline)
}

/// Oracle builder: hand-unrolled `k42_output_sum` (pre-sugar, verbatim).
pub fn build_k42_output_sum_baseline() -> Kernel {
    build_kernel("k42_output_sum_baseline", emit_output_sum_baseline)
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

/// Oracle builder: hand-unrolled resonator bank (pre-sugar, verbatim).
pub fn build_k42_resonator_bank_baseline() -> Kernel {
    build_kernel("k42_resonator_bank_baseline", |k| {
        emit_resonator_bank_baseline(k, 0x0009, 0x2240, (0x2200, 0x2210), (0x20b0, 0x20c0));
    })
}

/// Oracle builder: hand-unrolled resonator bank ext (pre-sugar, verbatim).
pub fn build_k42_resonator_bank_ext_baseline() -> Kernel {
    build_kernel("k42_resonator_bank_ext_baseline", |k| {
        emit_resonator_bank_baseline(k, 0x00a9, 0x2300, (0x2220, 0x2230), (0x20d0, 0x20e0));
    })
}

/// Oracle builder: hand-unrolled `k42_resonator_gain_ext` (pre-sugar, verbatim).
pub fn build_k42_resonator_gain_ext_baseline() -> Kernel {
    build_kernel("k42_resonator_gain_ext_baseline", |k| {
        emit_resonator_gain_baseline(k, (0x20d0, 0x20e0), (0x23e0, 0x23f0), (0x2420, 0x2430));
    })
}

/// Oracle builder: hand-unrolled `k42_synth_bank_ext` (pre-sugar, verbatim).
pub fn build_k42_synth_bank_ext_baseline() -> Kernel {
    build_kernel("k42_synth_bank_ext_baseline", emit_synth_bank_ext_baseline)
}

/// Oracle builder: hand-unrolled `k42_output_tail` (pre-sugar, verbatim).
pub fn build_k42_output_tail_baseline() -> Kernel {
    build_kernel("k42_output_tail_baseline", |k| emit_output_tail_baseline(k, false))
}

/// Oracle builder: hand-unrolled `k42_final_mix` (pre-sugar, verbatim).
pub fn build_k42_final_mix_baseline() -> Kernel {
    build_kernel("k42_final_mix_baseline", emit_final_mix_baseline)
}

/// Oracle builder: hand-unrolled `k42_wet_dry_mix` (pre-sugar, verbatim).
pub fn build_k42_wet_dry_mix_baseline() -> Kernel {
    build_kernel("k42_wet_dry_mix_baseline", emit_wet_dry_mix_baseline)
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
