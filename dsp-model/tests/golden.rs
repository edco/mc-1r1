//! Golden-vector tests: the RAW model vs the device-verified vendor
//! emulator (see lib.rs header for the law sources and generation
//! method). One row = op, 8 input register words, 8 output register
//! words (hex RAW).

use mc1r1_dsp_model::{apply, decode};

fn check(csv: &str) {
    let mut n = 0usize;
    for line in csv.lines() {
        if line.is_empty() {
            continue;
        }
        let mut it = line.split(',');
        let op = it.next().unwrap();
        let mut w = [0u32; 16];
        for x in w.iter_mut() {
            *x = u32::from_str_radix(it.next().unwrap(), 16).unwrap();
        }
        let ins: [u32; 8] = w[..8].try_into().unwrap();
        let want: [u32; 8] = w[8..].try_into().unwrap();
        let got = apply(op, &ins);
        assert_eq!(got, want, "{op} #{n} in={ins:08x?}");
        n += 1;
    }
    assert!(n > 1000, "golden rows: {n}");
}

#[test]
fn golden_ops() {
    check(include_str!("../golden/ops.csv"));
}

/// The newton7 golden, wired as its own blessed test (fit-session
/// follow-up 2026-12-10, item A): 2,000 vectors from gen_golden.py
/// (seed 20261208), and the measured law asserted directly — the
/// register-form newton r7 is inert on silicon (12-seed d7 + d6-
/// control probes, probe_campaign_report.json newton_raw), so every
/// row's output register file equals its input register file.
#[test]
fn golden_newton7() {
    let mut n = 0usize;
    for line in include_str!("../golden/ops.csv").lines() {
        if !line.starts_with("newton7,") {
            continue;
        }
        let mut it = line.split(',').skip(1);
        let mut w = [0u32; 16];
        for x in w.iter_mut() {
            *x = u32::from_str_radix(it.next().unwrap(), 16).unwrap();
        }
        let ins: [u32; 8] = w[..8].try_into().unwrap();
        let want: [u32; 8] = w[8..].try_into().unwrap();
        // inert law, value form: the golden's outputs are the canonical
        // (smallest-exponent) encodings of the inputs (gen_golden
        // re-encodes every register), so compare decoded values.
        for k in 0..8 {
            assert_eq!(apply("newton7", &ins)[k], want[k],
                       "newton7 #{n} reg {k} at {ins:08x?}");
            // inert law by VALUE: golden out = canonical scale of the
            // same rational (gen_golden re-encodes; scales differ)
            let (na, ea) = decode(ins[k]);
            let (nb, eb) = decode(want[k]);
            let (l, r) = if ea >= eb { (na, nb << (ea - eb)) }
                         else { (na << (eb - ea), nb) };
            assert_eq!(l, r, "newton7 #{n}: golden changed reg {k} by value");
        }
        n += 1;
    }
    assert_eq!(n, 2000, "newton7 golden vectors");
}

#[test]
fn golden_ph() {
    check(include_str!("../golden/ph.csv"));
}
