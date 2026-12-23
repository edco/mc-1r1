// SEG_1458 — Largest 100%-certified audio DSP segment in the MC-101 firmware
// (chan 5 = DSP5; 1,316 halfwords / 148 VLIW instructions / 612 unit ops;
// 123 exact + 25 measured, 0 inferred, 0 raw; sig {delay: 86, param: 130}).
//
// Topology (faithful to `disasm.program(seg1458)`):
//   1. Stereo input gain (`[2008]/[2009] * [c2d2]`) + 2x2 poked cross-matrix
//   2. Dual-lane 3-section IIR pre-filter (`0352..035a`, `0360..0368`)
//   3. Stereo pre-delay (`4014..4019`) + 4-stage Schroeder allpass diffuser
//      (`401a..4029` -> `036e/036f`)
//   4. 6 parallel stereo reverb tank branches (`b in 0..6`):
//      feedback mix + dual-section damping filter (`0370..03ab`, `c277..c2ca`)
//      + allpass diffuser (`402a..4065`) -> branch taps `03ac..03b7`
//   5. 6-branch stereo sum + cross-coupled output stage (`4066..4069`,
//      `03b8..03bf`) + final output gain `[c2cd]` -> `[200a]/[200b]`.
//
// 2026-12-23: stereo-pair + layout-table sugar port (`bmc_edsl::stereo`).
// The hand-unrolled body is kept as `seg1458_baseline` and proven bit-exact
// by the interpreter differential in `tests/sugar_diff_k1458.rs`. Every
// layout descriptor below is checked against the baseline's exact addresses;
// the stock idiom here is the INTERLEAVED pair run (L,R,L,R: taps, delay
// pairs, coefficient gain pairs), plus block pairs at stride 14/2.

// 2026-12-23: source of truth (the `bmc_edsl/examples/` mirror policy is
// retired). The oracle builder `seg1458_baseline` lives in
// `mc-1r1/dsp/baselines/k1458_fx_baselines.rs`; the interpreter differential
// in `tests/sugar_diff_k1458.rs` proves the sugar port bit-exact against it.

use bmc_edsl::prelude::*;

// =============================================================================
// Segment layout table (auditable against `disasm.program(seg1458)`)
// =============================================================================

/// FX block I/O pair.
pub const FX_IN: StereoCells = StereoCells::pair(0x2008);
pub const FX_OUT: StereoCells = StereoCells::pair(0x200a);

/// Pre-filter input pair (lane A at `0352`, lane B at `0360`).
pub const PRE_IN: StereoCells = StereoCells::with_stride(0x0352, 1, 14);
/// Pre-filter state pairs: section taps A `0353..035a` / B `0361..0368`.
pub const PRE_STATE: StereoCells = StereoCells::with_stride(0x0353, 8, 14);

/// Pre-delay line: L/R pairs `(4014,4015) (4016,4017) (4018,4019)`.
pub const PREDLY: StereoCells = StereoCells::interleaved(0x4014, 3);
/// Cross-lane delay taps: `(4016,4018)` (d0 pair), `(4017,4019)` (d1 pair).
pub const DLY_AB: StereoCells = StereoCells::with_stride(0x4016, 2, 2);

/// Schroeder diffuser: allpass state taps `(4022,4023)..(4028,4029)` and
/// writeback pairs `(401a,401b)..(4024,4025)`.
pub const AP_TAP: StereoCells = StereoCells::interleaved(0x4022, 4);
pub const AP_W: StereoCells = StereoCells::interleaved(0x401a, 4);
/// Diffuser output pair consumed by all tank branches.
pub const IN_SUM: StereoCells = StereoCells::pair(0x036e);

/// Tank branch geometry: state A `0370+10b..+4` / B `+5..+9` (block pair),
/// delay line pairs `(0,1) (2,3) (4,5)` and cross taps `(6,8) (7,9)`,
/// mix-row pair table (2 pairs), damping filter pair table (7 pairs).
pub const TANK_STATE0: u16 = 0x0370;
pub const TANK_STATE_STRIDE: u16 = 10;
pub const TANK_DLY0: u16 = 0x402a;
pub const TANK_DLY_STRIDE: u16 = 10;
pub const TANK_MIX0: u16 = 0xc25f;
pub const TANK_MIX_STRIDE: u16 = 4;
pub const TANK_FILT0: u16 = 0xc277;
pub const TANK_FILT_STRIDE: u16 = 14;

/// Branch tap outputs, interleaved `(03ac,03ad)..(03b6,03b7)`.
pub const TANK_TAPS: StereoCells = StereoCells::interleaved(0x03ac, 6);
/// Wet gate store pair `(4066,4067)`; cross-feed pair `(4068,4069)`.
pub const WET_STORE: StereoCells = StereoCells::pair(0x4066);
pub const FB_CROSS: StereoCells = StereoCells::pair(0x4068);
/// Post-EQ state: store pairs `(03b8,03ba)`, `(03bc,03be)`; tap pairs
/// `(03b9,03bb)`, `(03bd,03bf)`.
pub const POST_EQ_AB: StereoCells = StereoCells::with_stride(0x03b8, 2, 2);
pub const POST_EQ_W: StereoCells = StereoCells::with_stride(0x03bc, 1, 2);
pub const POST_EQ_Z: StereoCells = StereoCells::with_stride(0x03bd, 1, 2);

/// Master scales (bank-6 param page).
pub const C_MASTER: u16 = 0xc2d2;
pub const C_DIFF_GAIN: u16 = 0xc2cb;
pub const C_TANK_GAIN: u16 = 0xc2cc;
pub const C_OUT_GAIN: u16 = 0xc2cd;
pub const C_ROT_C: u16 = 0xc25e;
pub const C_POST_MIX: u16 = 0xc2ce;
pub const C_P_A1: u16 = 0xc2d1;
pub const C_P_A2: u16 = 0xc2d0;
pub const C_P_B1: u16 = 0xc2cf;

pub fn seg1458() -> Kernel {
    build_kernel("seg1458", |k| {
        let fx_in = k.view_stereo(FX_IN);
        let fx_out = k.view_stereo(FX_OUT);

        let master_scale = k.slot(C_MASTER);
        let diff_gain = k.slot(C_DIFF_GAIN);
        let tank_diff_gain = k.slot(C_TANK_GAIN);
        let out_gain = k.slot(C_OUT_GAIN);
        let rot_c = k.slot(C_ROT_C);

        // 1. Stereo input gain + 2x2 runtime-poked cross-matrix (lines 1..4)
        let g = master_scale.get();
        let x = (fx_in.get(0) * g).round();

        let m_aa = k.poked32("in_mat_aa", 1.0).into_sig();
        let m_ab = k.poked32("in_mat_ab", 0.0).into_sig();
        let m_bb = k.poked32("in_mat_bb", 1.0).into_sig();
        let m_ba = k.poked32("in_mat_ba", 0.0).into_sig();

        // `yA = xa*aa + xb*ab`, `yB = xb*bb + xa*ba` = one 2x2 matrix on the pair.
        let mut y = (x * StereoSig::new(m_aa, m_bb) + x.swap() * StereoSig::new(m_ab, m_ba)).round();

        // 2. Dual-lane 3-section runtime-poked IIR pre-filter (lines 4..16)
        let pre_in = k.view_stereo(PRE_IN);
        let st = k.view_stereo(PRE_STATE);
        pre_in.set(0, y);

        // Section 0 (0353/0355 -> 0354)
        let p0a = k.poked32("pre0_a0", 0.0).into_sig();
        let p0b = k.poked32("pre0_b0", 0.0).into_sig();
        let p0c = k.poked32("pre0_a1", 1.0).into_sig();
        let p0d = k.poked32("pre0_b1", 1.0).into_sig();
        let p0e = k.poked32("pre0_a2", 0.0).into_sig();
        let p0f = k.poked32("pre0_b2", 0.0).into_sig();
        let t1 = (st.get(0) * StereoSig::new(p0a, p0b)).round();
        y = (y * StereoSig::new(p0c, p0d) + t1 + st.get(2) * StereoSig::new(p0e, p0f)).round();
        st.set(1, y);

        // Section 1 (0355/0357 -> 0356)
        let p1a = k.poked32("pre1_a0", 0.0).into_sig();
        let p1b = k.poked32("pre1_b0", 0.0).into_sig();
        let p1c = k.poked32("pre1_a1", 1.0).into_sig();
        let p1d = k.poked32("pre1_b1", 1.0).into_sig();
        let p1e = k.poked32("pre1_a2", 0.0).into_sig();
        let p1f = k.poked32("pre1_b2", 0.0).into_sig();
        let u1 = (st.get(2) * StereoSig::new(p1a, p1b)).round();
        y = (y * StereoSig::new(p1c, p1d) + u1 + st.get(4) * StereoSig::new(p1e, p1f)).round();
        st.set(3, y);

        // Section 2 (0357/0358/0359/035a -> 0358)
        let p2a = k.poked32("pre2_a0", 0.0).into_sig();
        let p2b = k.poked32("pre2_b0", 0.0).into_sig();
        let p2c = k.poked32("pre2_a1", 0.0).into_sig();
        let p2d = k.poked32("pre2_b1", 0.0).into_sig();
        let p2e = k.poked32("pre2_a2", 1.0).into_sig();
        let p2f = k.poked32("pre2_b2", 1.0).into_sig();
        let p2g = k.poked32("pre2_a3", 0.0).into_sig();
        let p2h = k.poked32("pre2_b3", 0.0).into_sig();
        let p2i = k.poked32("pre2_a4", 0.0).into_sig();
        let p2j = k.poked32("pre2_b4", 0.0).into_sig();
        let v1 = (st.get(4) * StereoSig::new(p2a, p2b) + st.get(5) * StereoSig::new(p2c, p2d)).round();
        y = (y * StereoSig::new(p2e, p2f)
            + v1
            + st.get(6) * StereoSig::new(p2g, p2h)
            + st.get(7) * StereoSig::new(p2i, p2j))
        .round();
        st.set(5, y);

        // 3. Pre-delay + cross-diffuser + 4-stage Schroeder allpass (lines 16..36)
        // Law 17 (probe P6, `mc-1r1/tools/probe_l17_latency.py`): stock's
        // `mac_p1p2 r0, r0, r3, -r1, r3, r1` reads `rX*Y + W*C + Z` (the W
        // field FACTORS the C field), i.e. the textbook allpass
        // `(d0 - d1)*rc + d1` below; the scheduler binds the swapped flat
        // `(W, C, Z)` for `w_mul_c` rules (isa_bridge.toml).
        let g2 = master_scale.get();
        let predly = k.view_stereo(PREDLY);
        predly.set(0, (y * g2).round());

        let dly_ab = k.view_stereo(DLY_AB);
        let rc = rot_c.get();
        let d0 = dly_ab.get(0);
        let d1 = dly_ab.get(1);
        let mut d = ((d0 * rc - d1 * rc + d1) * g2).round();

        let dg = diff_gain.get();
        let ap_tap = k.view_stereo(AP_TAP);
        let ap_w = k.view_stereo(AP_W);
        for stage in 0u16..4 {
            let ka = (StereoSig::new(
                dg * k.poked32(&format!("ap{stage}_ka"), 0.5),
                dg * k.poked32(&format!("ap{stage}_kb"), 0.5),
            ))
            .round();
            let tap = ap_tap.get(stage);
            // Stock: `mac_p1w2 r0, r2, r1, r0` -> r0 = d - ka * tap (live-verified DSP5),
            // then `mul r0, r0, r3` -> w, then `ymacd r0, r2, r1` -> r0 = tap + w * ka.
            let w = ((d - ka * tap) * g2).round();
            ap_w.set(stage, w);
            d = (tap + ka * w).round();
        }
        k.view_stereo(IN_SUM).set(0, d);

        // 4. 6 parallel stereo reverb tank branches (lines 37..127)
        // Store each branch's tap to [03ac..03b7] and reload at step 5 (matching stock lines 128..133).
        let in_sum = k.view_stereo(IN_SUM);
        let taps = k.view_stereo(TANK_TAPS);
        for b in 0u16..6 {
            let st = k.view_stereo(StereoCells::with_stride(
                TANK_STATE0 + TANK_STATE_STRIDE * b,
                5,
                5,
            ));
            let dly = k.view_stereo(StereoCells::interleaved(
                TANK_DLY0 + TANK_DLY_STRIDE * b,
                3,
            ));
            let dly_x = k.view_stereo(StereoCells::with_stride(
                TANK_DLY0 + TANK_DLY_STRIDE * b + 6,
                2,
                2,
            ));
            let mix = k.view_stereo(StereoCells::interleaved(TANK_MIX0 + TANK_MIX_STRIDE * b, 2));
            let filt = k.view_stereo(StereoCells::interleaved(
                TANK_FILT0 + TANK_FILT_STRIDE * b,
                7,
            ));

            let fb = dly_x.get(0);
            let mut t = (fb * mix.get(1) + in_sum.get(0) * mix.get(0)).round();

            // 2-section damping/tone filter per tank branch
            let z4 = st.get(4);
            t = (t + z4 * filt.get(6)).round();
            st.set(3, t);

            let f2 = (z4 * filt.get(5)).round();
            // Stock: `ymacd r1, r3, r2` -> r1 = r2 + r1 * r3 = f2 + t * filt(+8)
            // (live-verified DSP5: ymacd rD, rX, rY computes rD <- rY + rD * rX),
            // then `mac_p1` adds st(+2) * filt(+6).
            t = (f2 + t * filt.get(4)).round();
            t = (t + st.get(2) * filt.get(3)).round();

            let z1 = st.get(1);
            // Stock `A[068]`: `mul r1, r1, r3 | st r1, [0370]` stores pre-mul `r1` (same bundle as mul).
            let st0 = (t + z1 * filt.get(2)).round();
            st.set(0, st0);
            t = (st0 * filt.get(0)).round();
            t = (t + z1 * filt.get(1)).round();

            // Tank allpass + delay line write
            let tg = tank_diff_gain.get();
            let tk = (StereoSig::new(
                tg * k.poked32(&format!("tank{b}_ka"), 0.5),
                tg * k.poked32(&format!("tank{b}_kb"), 0.5),
            ))
            .round();
            let ap_in = dly.get(1);
            let gs = master_scale.get();
            // Stock: `mac_p1w2 r1, r2, r0, r1` -> r1 = t - ap_in * tk (live-verified DSP5),
            // then `mul r1, r1, r3` -> ap_w, then `ymacd r1, r0, r2` -> ap_in + ap_w * tk.
            let ap_wv = ((t - tk * ap_in) * gs).round();
            dly.set(0, ap_wv);
            let ap_out = (ap_in + tk * ap_wv).round();
            dly.set(2, ap_out);

            let tap_out = (dly_x.get(1) * gs).round();
            taps.set(b, tap_out);
        }

        // 5. 6-branch stereo sum + cross-coupled output stage + post-EQ (lines 128..146)
        // Stock sums branches 0..2, then 3..5, rounding at each partial
        // (lines 128..133): `03ac+03ae+03b0`, `03b2+03b4+03b6`, then total.
        let s0 = (taps.get(0) + taps.get(1) + taps.get(2)).round();
        let s1 = (taps.get(3) + taps.get(4) + taps.get(5)).round();
        let sum = (s0 + s1).round();

        // Stock wet gate: `addxy | addxy | bic r1, r1, #0@0:32` then
        // `mul r0, r0, r1 | mul r4, r4, r1`. Law 16 (probes P2 `0A04 AE70 9E1B
        // FFFF` / P5): `bic rD, rX, #imm` is an immediate load (`rD <- imm`,
        // rX is a don't-care shadow), issued ONCE into r1 (one relocation) and
        // multiplied twice. ROM-zero immediate => poked slot (seeded by
        // `--seed-poked-auto` with stock's live value).
        let wet_scale = sum.l().bic(k.poked32("wet_gate", 0.0).into_sig());
        let w = (sum * wet_scale).round();
        k.view_stereo(WET_STORE).set(0, w);

        // Cross-coupled output network. Every constant is traceable to a stock
        // word: `mov r2, #-0.0964965818` (`98b3 ffff`), `bic r3, r1,
        // #-0.1176147459` (`9e1b ffff`), `bic r6, r1, #0.585968018` (`2960
        // 2000`) — nonzero ROM immediates, plain constants (law-16 loads);
        // `bic r3, r1, #0@4:32` gates ca/cb (ROM-zero => poked, one site).
        // NOTE (probe 7 / bundle word order): `mac_p1 r1, r4, r3, r1` reads r4
        // = wb and `mac_p1 r5, r0, r3, r5` reads r0 = wa — the RAW GATED wet
        // values (st [4066]/[4067] values), NOT the post-accumulate wa2/wb2.
        let fb = k.view_stereo(FB_CROSS).get(0); // (4068 = fb_l, 4069 = fb_r)
        let c_neg = imm32(-0.096_496_581_8); // mov r2, #-0.0964965818
        let c_mid = imm32(-0.117_614_745_9); // bic r3, r1, #imm -> r3 = imm
        let c_hi = imm32(0.585_968_018); // bic r6, r1, #imm -> r6 = imm
        let c_gate = fb.r().bic(k.poked32("ca_cb_gate", 0.0).into_sig()); // bic r3, r1, #0@4:32
        // Stock rounds at EVERY mac_p1 (Q6.24 pack per accumulate), sequentially:
        //   ca: r1 = round(fb_r*c_neg); r1 = round(r1 + round(wb*c_mid));
        //       r1 = round(r1 + round([03bb]*c_hi)); ca = round(r1*gate)
        //   cb: mirror lane (r5 += wa*c_mid, then [03b9]*c_hi).
        let b9bb = k.view_stereo(POST_EQ_AB).get(1); // (03b9 = b9, 03bb = bb)
        let mut c = (fb.swap() * c_neg).round(); // ca: fb_r first
        c = (c + w.swap() * c_mid).round(); //     ca: += wb*c_mid
        c = (c + b9bb.swap() * c_hi).round(); //   ca: += bb*c_hi
        // Stock `A[233]`: `mul r1, r1, r3 | st r1, [03ba] | st r5, [03b8]` stores pre-mul `ca2`/`cb2`.
        // View emits the pair in (03b8 = cb2, 03ba = ca2) cell order.
        k.view_stereo(POST_EQ_AB).set(0, StereoSig::new(c.r(), c.l()));
        // The L lane carries the `ca` chain (starts from `fb_r`), R the `cb` chain.
        let ca = (c.l() * c_gate).round();
        let cb = (c.r() * c_gate).round();

        // Two `mac_p1` accumulate steps, each rounding (Q6.24 pack), then the
        // 03bc/03be stores.
        let post_mix = k.slot(C_POST_MIX).get();
        let p_a1 = k.slot(C_P_A1).get();
        let p_a2 = k.slot(C_P_A2).get();
        let p_b1 = k.slot(C_P_B1).get();
        let z = k.view_stereo(POST_EQ_Z).get(0); // (03bd = z_a, 03bf = z_b)
        let w1 = (w + StereoSig::new(ca, cb) * post_mix).round();
        let w2 = (w1 + z * p_a1).round();
        k.view_stereo(POST_EQ_W).set(0, w2);

        // Tail: `mul r1, r1, r3` (q = z*[c2d0]) then `ymacd r0, r2, r1 | ymacd r4, r2, r5`
        // (r2 = [c2cf]): live-verified DSP5 proves `ymacd rD, rX, rY` computes
        // rD <- rY + rD * rX (rX, rY untouched) => r0 = q_a + wa2 * [c2cf].
        let q = (z * p_a2).round();
        let og = out_gain.get();
        fx_out.set(0, (q + w2 * p_b1).round() * og);
    })
}

// =============================================================================
// Original hand-unrolled body (differential-test oracle)
//
