//! Golden-vector tests: the RAW model vs the device-verified vendor
//! emulator (see lib.rs header for the law sources and generation
//! method). One row = op, 8 input register words, 8 output register
//! words (hex RAW).

use mc1r1_dsp_model::apply;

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

#[test]
fn golden_ph() {
    check(include_str!("../golden/ph.csv"));
}
