//! Program-level golden replay (G9.3 kernel ports): drives kernel
//! transcriptions (k111/k113/k094) with the vendor-core golden streams
//! (`golden/kNNN.csv`, tools/gen_prog_golden.py) sample by sample and
//! compares every recorded output (audio-out data words, registers, flags,
//! hidden registers) by exact bit pattern. Row t = -1 seeds the read-only
//! data inputs.

use mc1r1_dsp_model::program::{Core, Insn};

fn addr_of(col: &str) -> usize {
    usize::from_str_radix(&col[1..], 16).unwrap()
}

fn replay(csv: &str, prog: &[Insn]) {
    let mut lines = csv.lines().filter(|l| !l.is_empty());
    let cols: Vec<String> = lines.next().unwrap().split(',').map(String::from).collect();
    let mut input = Vec::new();
    let mut seed = Vec::new();
    let mut output = Vec::new();
    for (k, c) in cols.iter().enumerate() {
        if c.starts_with('i') {
            input.push((k, addr_of(c)));
        } else if c.starts_with('s') {
            seed.push((k, addr_of(c)));
        } else if c.starts_with('o') {
            output.push((k, addr_of(c)));
        }
    }
    let mut mem = vec![0.0f64; 0x10000];
    let mut core = Core::new(0);
    let mut samples = 0usize;
    for line in lines {
        let v: Vec<f64> = line.split(',').skip(1).map(|x| x.parse().unwrap()).collect();
        let t = line.split(',').next().unwrap().parse::<i32>().unwrap();
        if t < 0 {
            for (k, a) in input.iter().chain(seed.iter()) {
                mem[*a] = v[*k - 1];
            }
            core.flags = v[cols.iter().position(|c| c == "flags").unwrap() - 1] as u32;
            for h in 4..8 {
                core.hidden[h] = v[cols.iter().position(|c| *c == format!("h{h}")).unwrap() - 1];
            }
            continue;
        }
        for (k, a) in &input {
            mem[*a] = v[*k - 1];
        }
        core.t = t as f64;
        core.run(prog, &mut mem);
        for (k, a) in &output {
            assert_eq!(
                mem[*a].to_bits(),
                v[*k - 1].to_bits(),
                "sample {t} addr {a:#06x}: got {:?} want {:?} regs={:?}",
                mem[*a],
                v[*k - 1],
                core.regs
            );
        }
        for r in 0..8 {
            let k = cols.iter().position(|c| *c == format!("r{r}")).unwrap() - 1;
            assert_eq!(
                core.regs[r].to_bits(),
                v[k].to_bits(),
                "sample {t} r{r}: got {:?} want {:?}",
                core.regs[r],
                v[k]
            );
        }
        assert_eq!(core.flags, v[cols.iter().position(|c| c == "flags").unwrap() - 1] as u32, "sample {t} flags");
        samples += 1;
    }
    assert!(samples >= 16, "golden samples: {samples}");
}

// ---- slice-era fidelity vectors (2026-12-08, retired KNNN catalog) ----
// These streams were cut from sdram1 by the 301-window walk (superseded:
// the walk was buggy, see task_G9_5.md 2026-12-09). They are NOT proven to
// be whole vendor programs; they remain as bit-exact interpreter-fidelity
// vectors for the C core (the goldens were built from the same bytes the
// Rust tables execute). K111's stream is segment 675 aligned (offset 0).

#[test]
fn fidelity_k111() {
    replay(include_str!("../golden/k111.csv"), &mc1r1_dsp_model::k111::K111);
}

#[test]
fn fidelity_k113() {
    replay(include_str!("../golden/k113.csv"), &mc1r1_dsp_model::k113::K113);
}

#[test]
fn fidelity_k094() {
    replay(include_str!("../golden/k094.csv"), &mc1r1_dsp_model::k094::K094);
}

#[test]
fn fidelity_k063() {
    replay(include_str!("../golden/k063.csv"), &mc1r1_dsp_model::k063::K063);
}

#[test]
fn fidelity_k090() {
    replay(include_str!("../golden/k090.csv"), &mc1r1_dsp_model::k090::K090);
}

#[test]
fn fidelity_k114() {
    replay(include_str!("../golden/k114.csv"), &mc1r1_dsp_model::k114::K114);
}

#[test]
fn fidelity_k019() {
    replay(include_str!("../golden/k019.csv"), &mc1r1_dsp_model::k019::K019);
}

#[test]
fn fidelity_k092() {
    replay(include_str!("../golden/k092.csv"), &mc1r1_dsp_model::k092::K092);
}

// ---- aligned loader-segment ports (real ProgListPkt segments) ----

#[test]
fn golden_seg0675() {
    replay(include_str!("../golden/seg0675.csv"), &mc1r1_dsp_model::seg0675::SEG_0675);
}

#[test]
fn golden_seg0590() {
    replay(include_str!("../golden/seg0590.csv"), &mc1r1_dsp_model::seg0590::SEG_0590);
}

#[test]
fn golden_seg0559() {
    replay(include_str!("../golden/seg0559.csv"), &mc1r1_dsp_model::seg0559::SEG_0559);
}

/// Per-instruction register trace of sample 9 (set MC1R1_TRACE=1) for
/// localizing golden divergence against the C core's equivalent trace.
#[test]
fn trace_k111() {
    if std::env::var("MC1R1_TRACE").is_err() {
        return;
    }
    let sample = std::env::var("MC1R1_SAMPLE")
        .ok()
        .map(|x| x.parse().unwrap())
        .unwrap_or(9);
    let csv = include_str!("../golden/k111.csv");
    let mut lines = csv.lines().filter(|l| !l.is_empty());
    let cols: Vec<String> = lines.next().unwrap().split(',').map(String::from).collect();
    let mut mem = vec![0.0f64; 0x10000];
    let mut core = Core::new(0);
    for line in lines {
        let t = line.split(',').next().unwrap().parse::<i32>().unwrap();
        let v: Vec<f64> = line.split(',').skip(1).map(|x| x.parse().unwrap()).collect();
        for (k, c) in cols.iter().enumerate() {
            if t < 0 && (c.starts_with('i') || c.starts_with('s')) {
                mem[addr_of(c)] = v[k - 1];
            } else if t >= 0 && c.starts_with('i') {
                mem[addr_of(c)] = v[k - 1];
            }
        }
        if t < 0 {
            core.flags = v[cols.iter().position(|c| c == "flags").unwrap() - 1] as u32;
            continue;
        }
        if t == sample {
            core.run_traced(&mc1r1_dsp_model::k111::K111, &mut mem, |k, r, _m| {
                eprintln!("{k:3} {}", r.map(|x| format!("{:016x}", x.to_bits())).join(" "));
            });
            return;
        }
        core.run(&mc1r1_dsp_model::k111::K111, &mut mem);
    }
}

#[test]
fn jump_and_xtap_and_special_001f() {
    use mc1r1_dsp_model::program::{Cond, Op};

    // Program:
    // 0: Jump over insn 1 to insn 2 (flags bit 0 == 0, neg = 0 -> cond false -> skip nothing -> Jump runs)
    // 1: St r0 -> 0x0100 (skipped!)
    // 2: Tap r1 (reads linear-interpolated 0x4000 + 2.5 -> hidden[5] = 12.5)
    // 3: Special001F (halts cleanly before insn 4)
    // 4: St r0 -> 0x0101 (never reached)
    let prog = [
        Insn {
            ops: &[Op::Jump { target: 2 }],
            conds: &[Cond {
                cc: 0,
                neg: 0,
                op_t: 0,
                op_f: -1,
            }],
        },
        Insn {
            ops: &[Op::St { reg: 0, addr: 0x0100 }],
            conds: &[],
        },
        Insn {
            ops: &[Op::Tap { reg: 1 }],
            conds: &[],
        },
        Insn {
            ops: &[Op::Special001F],
            conds: &[],
        },
        Insn {
            ops: &[Op::St { reg: 0, addr: 0x0101 }],
            conds: &[],
        },
    ];

    let mut mem = vec![0.0f64; 0x10000];
    mem[0x4002] = 10.0;
    mem[0x4003] = 15.0;
    let mut core = Core::new(0);
    core.regs[0] = 99.0;
    core.regs[1] = 2.5;
    core.run(&prog, &mut mem);

    assert_eq!(mem[0x0100], 0.0);
    assert_eq!(mem[0x0101], 0.0);
    assert!((core.hidden[5] - 12.5).abs() < 1e-12);
}
