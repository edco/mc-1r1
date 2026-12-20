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

use bmc_edsl::prelude::*;

pub fn seg1458() -> Kernel {
    build_kernel("seg1458", |k| {
        let in_a = k.slot(0x2008);
        let in_b = k.slot(0x2009);
        let out_a = k.slot(0x200a);
        let out_b = k.slot(0x200b);

        let master_scale = k.slot(0xc2d2);
        let diff_gain = k.slot(0xc2cb);
        let tank_diff_gain = k.slot(0xc2cc);
        let out_gain = k.slot(0xc2cd);
        let rot_c = k.slot(0xc25e);

        // 1. Stereo input gain + 2x2 runtime-poked cross-matrix (lines 1..4)
        let g = master_scale.get();
        let xa = (in_a.get() * g).round();
        let xb = (in_b.get() * g).round();

        let m_aa = k.poked32("in_mat_aa", 1.0);
        let m_ab = k.poked32("in_mat_ab", 0.0);
        let m_bb = k.poked32("in_mat_bb", 1.0);
        let m_ba = k.poked32("in_mat_ba", 0.0);

        let mut ya = (xa * m_aa + xb * m_ab).round();
        let mut yb = (xb * m_bb + xa * m_ba).round();

        // 2. Dual-lane 3-section runtime-poked IIR pre-filter (lines 4..16)
        k.slot(0x0352).set(ya);
        k.slot(0x0360).set(yb);

        let s_a = [
            k.slot(0x0353), k.slot(0x0354), k.slot(0x0355), k.slot(0x0356),
            k.slot(0x0357), k.slot(0x0358), k.slot(0x0359), k.slot(0x035a),
        ];
        let s_b = [
            k.slot(0x0361), k.slot(0x0362), k.slot(0x0363), k.slot(0x0364),
            k.slot(0x0365), k.slot(0x0366), k.slot(0x0367), k.slot(0x0368),
        ];

        // Section 0 (0353/0355 -> 0354)
        let p0a = k.poked32("pre0_a0", 0.0);
        let p0b = k.poked32("pre0_b0", 0.0);
        let p0c = k.poked32("pre0_a1", 1.0);
        let p0d = k.poked32("pre0_b1", 1.0);
        let p0e = k.poked32("pre0_a2", 0.0);
        let p0f = k.poked32("pre0_b2", 0.0);
        let t1a = (s_a[0].get() * p0a).round();
        let t1b = (s_b[0].get() * p0b).round();
        ya = (ya * p0c + t1a + s_a[2].get() * p0e).round();
        yb = (yb * p0d + t1b + s_b[2].get() * p0f).round();
        s_a[1].set(ya);
        s_b[1].set(yb);

        // Section 1 (0355/0357 -> 0356)
        let p1a = k.poked32("pre1_a0", 0.0);
        let p1b = k.poked32("pre1_b0", 0.0);
        let p1c = k.poked32("pre1_a1", 1.0);
        let p1d = k.poked32("pre1_b1", 1.0);
        let p1e = k.poked32("pre1_a2", 0.0);
        let p1f = k.poked32("pre1_b2", 0.0);
        let u1a = (s_a[2].get() * p1a).round();
        let u1b = (s_b[2].get() * p1b).round();
        ya = (ya * p1c + u1a + s_a[4].get() * p1e).round();
        yb = (yb * p1d + u1b + s_b[4].get() * p1f).round();
        s_a[3].set(ya);
        s_b[3].set(yb);

        // Section 2 (0357/0358/0359/035a -> 0358)
        let p2a = k.poked32("pre2_a0", 0.0);
        let p2b = k.poked32("pre2_b0", 0.0);
        let p2c = k.poked32("pre2_a1", 0.0);
        let p2d = k.poked32("pre2_b1", 0.0);
        let p2e = k.poked32("pre2_a2", 1.0);
        let p2f = k.poked32("pre2_b2", 1.0);
        let p2g = k.poked32("pre2_a3", 0.0);
        let p2h = k.poked32("pre2_b3", 0.0);
        let p2i = k.poked32("pre2_a4", 0.0);
        let p2j = k.poked32("pre2_b4", 0.0);
        let v1a = (s_a[4].get() * p2a + s_a[5].get() * p2c).round();
        let v1b = (s_b[4].get() * p2b + s_b[5].get() * p2d).round();
        ya = (ya * p2e + v1a + s_a[6].get() * p2g + s_a[7].get() * p2i).round();
        yb = (yb * p2f + v1b + s_b[6].get() * p2h + s_b[7].get() * p2j).round();
        s_a[5].set(ya);
        s_b[5].set(yb);

        // 3. Pre-delay + cross-diffuser + 4-stage Schroeder allpass (lines 16..36)
        // Law 17 (probe P6, `mc-1r1/tools/probe_l17_latency.py`): stock's
        // `mac_p1p2 r0, r0, r3, -r1, r3, r1` reads `rX*Y + W*C + Z` (the W
        // field FACTORS the C field), i.e. the textbook allpass
        // `(d0 - d1)*rc + d1` below; the scheduler binds the swapped flat
        // `(W, C, Z)` for `w_mul_c` rules (isa_bridge.toml).
        let g2 = master_scale.get();
        k.slot(0x4014).set((ya * g2).round());
        k.slot(0x4015).set((yb * g2).round());

        let rc = rot_c.get();
        let d0a = k.slot(0x4016).get();
        let d1a = k.slot(0x4017).get();
        let d0b = k.slot(0x4018).get();
        let d1b = k.slot(0x4019).get();
        let mut da = ((d0a * rc - d1a * rc + d1a) * g2).round();
        let mut db = ((d0b * rc - d1b * rc + d1b) * g2).round();

        let dg = diff_gain.get();
        for stage in 0u16..4 {
            let ka = (dg * k.poked32(&format!("ap{stage}_ka"), 0.5)).round();
            let kb = (dg * k.poked32(&format!("ap{stage}_kb"), 0.5)).round();
            let tap_a = k.slot(0x4022 + 2 * stage).get();
            let tap_b = k.slot(0x4023 + 2 * stage).get();
            // Stock: `mac_p1w2 r0, r2, r1, r0` -> r0 = da - ka * tap_a (live-verified DSP5),
            // then `mul r0, r0, r3` -> w_a, then `ymacd r0, r2, r1` -> r0 = tap_a + w_a * ka.
            let w_a = ((da - ka * tap_a) * g2).round();
            let w_b = ((db - kb * tap_b) * g2).round();
            k.slot(0x401a + 2 * stage).set(w_a);
            k.slot(0x401b + 2 * stage).set(w_b);
            da = (tap_a + ka * w_a).round();
            db = (tap_b + kb * w_b).round();
        }
        k.slot(0x036e).set(da);
        k.slot(0x036f).set(db);

        // 4. 6 parallel stereo reverb tank branches (lines 37..127)
        // Store each branch's tap to [03ac..03b7] and reload at step 5 (matching stock lines 128..133).
        for b in 0u16..6 {
            let st_a_base = 0x0370 + 0x0a * b;
            let st_b_base = st_a_base + 5;
            let mix_base = 0xc25f + 4 * b;
            let filt_base = 0xc277 + 0x0e * b;
            let dly_base = 0x402a + 0x0a * b;

            let fb_a = k.slot(dly_base + 6).get();
            let fb_b = k.slot(dly_base + 8).get();
            let mut ta = (fb_a * k.slot(mix_base + 2).get()
                + k.slot(0x036e).get() * k.slot(mix_base).get())
                .round();
            let mut tb = (fb_b * k.slot(mix_base + 3).get()
                + k.slot(0x036f).get() * k.slot(mix_base + 1).get())
                .round();

            // 2-section damping/tone filter per tank branch
            let z4a = k.slot(st_a_base + 4).get();
            let z4b = k.slot(st_b_base + 4).get();
            ta = (ta + z4a * k.slot(filt_base + 12).get()).round();
            tb = (tb + z4b * k.slot(filt_base + 13).get()).round();
            k.slot(st_a_base + 3).set(ta);
            k.slot(st_b_base + 3).set(tb);

            let f2a = (z4a * k.slot(filt_base + 10).get()).round();
            let f2b = (z4b * k.slot(filt_base + 11).get()).round();
            // Stock: `ymacd r1, r3, r2` -> r1 = r2 + r1 * r3 = f2a + ta * [filt_base + 8]
            // (live-verified DSP5: ymacd rD, rX, rY computes rD <- rY + rD * rX),
            // then `mac_p1` adds [st_a_base + 2] * [filt_base + 6].
            ta = (f2a + ta * k.slot(filt_base + 8).get()).round();
            tb = (f2b + tb * k.slot(filt_base + 9).get()).round();
            ta = (ta + k.slot(st_a_base + 2).get() * k.slot(filt_base + 6).get()).round();
            tb = (tb + k.slot(st_b_base + 2).get() * k.slot(filt_base + 7).get()).round();

            let z1a = k.slot(st_a_base + 1).get();
            let z1b = k.slot(st_b_base + 1).get();
            // Stock `A[068]`: `mul r1, r1, r3 | st r1, [0370]` stores pre-mul `r1` (same bundle as mul).
            let st0a = (ta + z1a * k.slot(filt_base + 4).get()).round();
            let st0b = (tb + z1b * k.slot(filt_base + 5).get()).round();
            k.slot(st_a_base).set(st0a);
            k.slot(st_b_base).set(st0b);
            ta = (st0a * k.slot(filt_base).get()).round();
            tb = (st0b * k.slot(filt_base + 1).get()).round();

            ta = (ta + z1a * k.slot(filt_base + 2).get()).round();
            tb = (tb + z1b * k.slot(filt_base + 3).get()).round();

            // Tank allpass + delay line write
            let tg = tank_diff_gain.get();
            let tka = (tg * k.poked32(&format!("tank{b}_ka"), 0.5)).round();
            let tkb = (tg * k.poked32(&format!("tank{b}_kb"), 0.5)).round();
            let ap_in_a = k.slot(dly_base + 2).get();
            let ap_in_b = k.slot(dly_base + 3).get();
            let gs = master_scale.get();
            // Stock: `mac_p1w2 r1, r2, r0, r1` -> r1 = ta - ap_in_a * tka (live-verified DSP5),
            // then `mul r1, r1, r3` -> ap_w_a, then `ymacd r1, r0, r2` -> ap_in_a + ap_w_a * tka.
            let ap_w_a = ((ta - tka * ap_in_a) * gs).round();
            let ap_w_b = ((tb - tkb * ap_in_b) * gs).round();
            k.slot(dly_base).set(ap_w_a);
            k.slot(dly_base + 1).set(ap_w_b);
            let ap_out_a = (ap_in_a + tka * ap_w_a).round();
            let ap_out_b = (ap_in_b + tkb * ap_w_b).round();
            k.slot(dly_base + 4).set(ap_out_a);
            k.slot(dly_base + 5).set(ap_out_b);

            let tap_out_a = (k.slot(dly_base + 7).get() * gs).round();
            let tap_out_b = (k.slot(dly_base + 9).get() * gs).round();
            k.slot(0x03ac + 2 * b).set(tap_out_a);
            k.slot(0x03ad + 2 * b).set(tap_out_b);
        }

        // 5. 6-branch stereo sum + cross-coupled output stage + post-EQ (lines 128..146)
        let s_a0 = (k.slot(0x03ac).get() + k.slot(0x03ae).get() + k.slot(0x03b0).get()).round();
        let s_a1 = (k.slot(0x03b2).get() + k.slot(0x03b4).get() + k.slot(0x03b6).get()).round();
        let sum_a = (s_a0 + s_a1).round();
        let s_b0 = (k.slot(0x03ad).get() + k.slot(0x03af).get() + k.slot(0x03b1).get()).round();
        let s_b1 = (k.slot(0x03b3).get() + k.slot(0x03b5).get() + k.slot(0x03b7).get()).round();
        let sum_b = (s_b0 + s_b1).round();

        // Stock wet gate: `addxy | addxy | bic r1, r1, #0@0:32` then
        // `mul r0, r0, r1 | mul r4, r4, r1`. Law 16 (probes P2 `0A04 AE70 9E1B
        // FFFF` / P5): `bic rD, rX, #imm` is an immediate load (`rD <- imm`,
        // rX is a don't-care shadow), issued ONCE into r1 (one relocation) and
        // multiplied twice. ROM-zero immediate => poked slot (seeded by
        // `--seed-poked-auto` with stock's live value).
        let wet_scale = sum_a.bic(k.poked32("wet_gate", 0.0));
        let wa = (sum_a * wet_scale).round();
        let wb = (sum_b * wet_scale).round();
        k.slot(0x4066).set(wa);
        k.slot(0x4067).set(wb);

        // Cross-coupled output network. Every constant is traceable to a stock
        // word: `mov r2, #-0.0964965818` (`98b3 ffff`), `bic r3, r1,
        // #-0.1176147459` (`9e1b ffff`), `bic r6, r1, #0.585968018` (`2960
        // 2000`) — nonzero ROM immediates, plain constants (law-16 loads);
        // `bic r3, r1, #0@4:32` gates ca/cb (ROM-zero => poked, one site).
        // NOTE (probe 7 / bundle word order): `mac_p1 r1, r4, r3, r1` reads r4
        // = wb and `mac_p1 r5, r0, r3, r5` reads r0 = wa — the RAW GATED wet
        // values (st [4066]/[4067] values), NOT the post-accumulate wa2/wb2.
        let fb_r = k.slot(0x4069).get();
        let fb_l = k.slot(0x4068).get();
        let c_neg = imm32(-0.096_496_581_8); // mov r2, #-0.0964965818
        let c_mid = imm32(-0.117_614_745_9); // bic r3, r1, #imm -> r3 = imm
        let c_hi = imm32(0.585_968_018); // bic r6, r1, #imm -> r6 = imm
        let c_gate = fb_r.bic(k.poked32("ca_cb_gate", 0.0)); // bic r3, r1, #0@4:32
        // Stock rounds at EVERY mac_p1 (Q6.24 pack per accumulate), sequentially:
        //   ca: r1 = round(fb_r*c_neg); r1 = round(r1 + round(wb*c_mid));
        //       r1 = round(r1 + round([03bb]*c_hi)); ca = round(r1*gate)
        //   cb: mirror lane (r5 += wa*c_mid, then [03b9]*c_hi).
        let b9 = k.slot(0x03b9).get();
        let bb = k.slot(0x03bb).get();
        let ca0 = (fb_r * c_neg).round();
        let ca1 = (ca0 + wb * c_mid).round();
        let ca2 = (ca1 + bb * c_hi).round();
        let cb0 = (fb_l * c_neg).round();
        let cb1 = (cb0 + wa * c_mid).round();
        let cb2 = (cb1 + b9 * c_hi).round();
        // Stock `A[233]`: `mul r1, r1, r3 | st r1, [03ba] | st r5, [03b8]` stores pre-mul `ca2`/`cb2`.
        k.slot(0x03ba).set(ca2);
        k.slot(0x03b8).set(cb2);
        let ca = (ca2 * c_gate).round();
        let cb = (cb2 * c_gate).round();

        // Two `mac_p1` accumulate steps, each rounding (Q6.24 pack), then the
        // 03bc/03be stores.
        let post_mix = k.slot(0xc2ce).get();
        let p_a1 = k.slot(0xc2d1).get();
        let p_a2 = k.slot(0xc2d0).get();
        let p_b1 = k.slot(0xc2cf).get();
        let z_a = k.slot(0x03bd).get();
        let z_b = k.slot(0x03bf).get();
        let wa1 = (wa + ca * post_mix).round();
        let wb1 = (wb + cb * post_mix).round();
        let wa2 = (wa1 + z_a * p_a1).round();
        let wb2 = (wb1 + z_b * p_a1).round();
        k.slot(0x03bc).set(wa2);
        k.slot(0x03be).set(wb2);

        // Tail: `mul r1, r1, r3` (q = z*[c2d0]) then `ymacd r0, r2, r1 | ymacd r4, r2, r5`
        // (r2 = [c2cf]): live-verified DSP5 proves `ymacd rD, rX, rY` computes
        // rD <- rY + rD * rX (rX, rY untouched) => r0 = q_a + wa2 * [c2cf].
        let q_a = (z_a * p_a2).round();
        let q_b = (z_b * p_a2).round();
        let og = out_gain.get();
        out_a.set((q_a + wa2 * p_b1).round() * og);
        out_b.set((q_b + wb2 * p_b1).round() * og);
    })
}
