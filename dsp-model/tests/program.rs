//! Program-level golden replay (G9.3 kernel ports): drives kernel
//! transcriptions (k111/k113/k094) with the vendor-core golden streams
//! (`golden/kNNN.csv`, tools/gen_prog_golden.py) sample by sample and
//! compares every recorded output (audio-out data words, registers, flags,
//! hidden registers) by exact bit pattern. Row t = -1 seeds the read-only
//! data inputs.
//!
//! Two acceptance modes (G9.3 rung 3a, 2026-12-09), chosen per test:
//!
//! - [`replay`] — PINNED, the default and the law for op-table ports: every column the
//!   golden carries (audio-out words + `r0..r7` + flags + hidden) by exact bit pattern at
//!   every sample. A port is a transcription of the vendor program, so it has the vendor's
//!   register allocation and pinning it is the strongest available check.
//! - [`replay_outputs`] — OUTPUTS-ONLY, column-driven: asserts the recorded audio-out
//!   words (`o` columns) exactly and reads no register / flag / hidden column. This is the
//!   acceptance mode for a *compiled* lift (s1cc -> dspsched -> asm): rung 1 (2026-12-09)
//!   proved the scheduling laws preserve program *behavior*, not the vendor's allocation,
//!   so pinning `r0..r7` would demand a compiler that reproduces the vendor's allocation
//!   register-for-register (wall 3 of the rung-3 wall measurement, task_G9_3.md).

use mc1r1_dsp_model::program::{Core, Insn, Op};

fn addr_of(col: &str) -> usize {
    usize::from_str_radix(&col[1..], 16).unwrap()
}

/// What a replay asserts (see the module note).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    /// Every recorded column: audio-out words, `r0..r7`, flags, hidden registers.
    Pinned,
    /// The recorded audio-out words only (`o` columns).
    Outputs,
}

/// Pinned replay: outputs + `r0..r7` + flags (+ the seeded hidden registers), exact bits.
fn replay(csv: &str, prog: &[Insn]) {
    replay_mode(csv, prog, Mode::Pinned)
}

/// Outputs-only replay: the recorded audio-out words, exact bits; the register, flag and
/// hidden columns of the golden are not asserted. The acceptance mode of lift-wired tests
/// (`tools/lift_verify.py`), where the compiler owns the register allocation.
fn replay_outputs(csv: &str, prog: &[Insn]) {
    replay_mode(csv, prog, Mode::Outputs)
}

fn replay_mode(csv: &str, prog: &[Insn], mode: Mode) {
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
            // the state the golden pins: present columns only (an outputs-only golden may
            // carry no register / flag / hidden columns at all)
            if let Some(c) = cols.iter().position(|c| c == "flags") {
                core.flags = v[c - 1] as u32;
            }
            for h in 4..8 {
                if let Some(c) = cols.iter().position(|c| *c == format!("h{h}")) {
                    core.hidden[h] = v[c - 1];
                }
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
        if mode == Mode::Pinned {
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
        }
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
    let prog = std::env::var("MC1R1_PROG").unwrap_or_else(|_| "k111".into());
    let table: &[mc1r1_dsp_model::program::Insn] = match prog.as_str() {
        "k111" => mc1r1_dsp_model::k111::K111,
        "seg0788" => mc1r1_dsp_model::seg0788::SEG_0788,
        "seg0789" => mc1r1_dsp_model::seg0789::SEG_0789,
        "seg0790" => mc1r1_dsp_model::seg0790::SEG_0790,
        "seg0791" => mc1r1_dsp_model::seg0791::SEG_0791,
        "seg0792" => mc1r1_dsp_model::seg0792::SEG_0792,
        _ => panic!("no program wired for {prog}"),
    };
    let csv: &str = match prog.as_str() {
        "k111" => include_str!("../golden/k111.csv"),
        "seg0788" => include_str!("../golden/seg0788.csv"),
        "seg0789" => include_str!("../golden/seg0789.csv"),
        "seg0790" => include_str!("../golden/seg0790.csv"),
        "seg0791" => include_str!("../golden/seg0791.csv"),
        "seg0792" => include_str!("../golden/seg0792.csv"),
        _ => panic!("no golden wired for {prog}"),
    };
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
            core.run_traced(table, &mut mem, |k, r, _m| {
                eprintln!("{k:3} {}", r.map(|x| format!("{:016x}", x.to_bits())).join(" "));
            });
            return;
        }
        core.run(table, &mut mem);
    }
}

#[test]
fn jump_and_xtap_and_special_001f() {
    use mc1r1_dsp_model::program::{Cond, Op};

    // Program:
    // 0: Jump over insn 1 to insn 2 (flags bit 0 == 0, neg = 0 -> cond false -> skip nothing -> Jump runs)
    // 1: St r0 -> 0x0100 (skipped!)
    // 2: Tap r1 (dspcore.h tap(), edm null on the flat rig: writes 0.0 x3 at
    //    0x4000 + dest, dest = (int64)(hidden[5]*16384) & 0x1FFF; hidden[5]
    //    NOT updated. The slice-era interpolated-ring reading is superseded.)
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
    core.hidden[5] = 2.0 / 16384.0; // -> dest = 2
    core.run(&prog, &mut mem);

    assert_eq!(mem[0x0100], 0.0);
    assert_eq!(mem[0x0101], 0.0);
    assert_eq!(mem[0x4002], 0.0); // tap zeros the three write-pointer cells
    assert_eq!(mem[0x4003], 0.0);
    assert_eq!(mem[0x4004], 0.0);
    assert_eq!(core.hidden[5], 2.0 / 16384.0); // not updated by tap()
}

#[test]
// trusted
fn golden_seg0750() {
    replay(include_str!("../golden/seg0750.csv"), &mc1r1_dsp_model::seg0750::SEG_0750);
}

#[test]
// probe_pending
fn golden_seg0560() {
    replay(include_str!("../golden/seg0560.csv"), &mc1r1_dsp_model::seg0560::SEG_0560);
}

#[test]
// probe_pending
fn golden_seg0561() {
    replay(include_str!("../golden/seg0561.csv"), &mc1r1_dsp_model::seg0561::SEG_0561);
}

#[test]
// probe_pending
fn golden_seg0562() {
    replay(include_str!("../golden/seg0562.csv"), &mc1r1_dsp_model::seg0562::SEG_0562);
}

#[test]
// trusted
fn golden_seg1301() {
    replay(include_str!("../golden/seg1301.csv"), &mc1r1_dsp_model::seg1301::SEG_1301);
}

#[test]
// trusted
fn golden_seg0674() {
    replay(include_str!("../golden/seg0674.csv"), &mc1r1_dsp_model::seg0674::SEG_0674);
}

#[test]
// probe_pending
fn golden_seg1130() {
    replay(include_str!("../golden/seg1130.csv"), &mc1r1_dsp_model::seg1130::SEG_1130);
}

#[test]
// trusted
fn golden_seg0997() {
    replay(include_str!("../golden/seg0997.csv"), &mc1r1_dsp_model::seg0997::SEG_0997);
}

#[test]
// trusted
fn golden_seg0676() {
    replay(include_str!("../golden/seg0676.csv"), &mc1r1_dsp_model::seg0676::SEG_0676);
}

#[test]
// trusted
fn golden_seg0998() {
    replay(include_str!("../golden/seg0998.csv"), &mc1r1_dsp_model::seg0998::SEG_0998);
}

#[test]
// probe_pending
fn golden_seg0617() {
    replay(include_str!("../golden/seg0617.csv"), &mc1r1_dsp_model::seg0617::SEG_0617);
}

#[test]
// probe_pending
fn golden_seg0618() {
    replay(include_str!("../golden/seg0618.csv"), &mc1r1_dsp_model::seg0618::SEG_0618);
}

#[test]
// probe_pending
fn golden_seg0294() {
    replay(include_str!("../golden/seg0294.csv"), &mc1r1_dsp_model::seg0294::SEG_0294);
}

#[test]
// probe_pending
fn golden_seg0503() {
    replay(include_str!("../golden/seg0503.csv"), &mc1r1_dsp_model::seg0503::SEG_0503);
}

#[test]
// trusted
fn golden_seg1567() {
    replay(include_str!("../golden/seg1567.csv"), &mc1r1_dsp_model::seg1567::SEG_1567);
}

#[test]
// probe_pending
fn golden_seg0788() {
    replay(include_str!("../golden/seg0788.csv"), &mc1r1_dsp_model::seg0788::SEG_0788);
}

#[test]
// trusted
fn golden_seg0275() {
    replay(include_str!("../golden/seg0275.csv"), &mc1r1_dsp_model::seg0275::SEG_0275);
}

#[test]
// trusted
fn golden_seg0276() {
    replay(include_str!("../golden/seg0276.csv"), &mc1r1_dsp_model::seg0276::SEG_0276);
}

#[test]
// probe_pending
fn golden_seg0465() {
    replay(include_str!("../golden/seg0465.csv"), &mc1r1_dsp_model::seg0465::SEG_0465);
}

#[test]
// probe_pending
fn golden_seg0313() {
    replay(include_str!("../golden/seg0313.csv"), &mc1r1_dsp_model::seg0313::SEG_0313);
}

#[test]
// trusted
fn golden_seg0484() {
    replay(include_str!("../golden/seg0484.csv"), &mc1r1_dsp_model::seg0484::SEG_0484);
}

#[test]
// probe_pending
fn golden_seg0295() {
    replay(include_str!("../golden/seg0295.csv"), &mc1r1_dsp_model::seg0295::SEG_0295);
}

#[test]
// probe_pending
fn golden_seg0504() {
    replay(include_str!("../golden/seg0504.csv"), &mc1r1_dsp_model::seg0504::SEG_0504);
}

#[test]
// trusted
fn golden_seg0485() {
    replay(include_str!("../golden/seg0485.csv"), &mc1r1_dsp_model::seg0485::SEG_0485);
}

#[test]
// probe_pending
fn golden_seg0505() {
    replay(include_str!("../golden/seg0505.csv"), &mc1r1_dsp_model::seg0505::SEG_0505);
}

#[test]
// probe_clean
fn golden_seg0598() {
    replay(include_str!("../golden/seg0598.csv"), &mc1r1_dsp_model::seg0598::SEG_0598);
}

#[test]
// probe_clean
fn golden_seg0599() {
    replay(include_str!("../golden/seg0599.csv"), &mc1r1_dsp_model::seg0599::SEG_0599);
}

#[test]
// probe_clean
fn golden_seg1035() {
    replay(include_str!("../golden/seg1035.csv"), &mc1r1_dsp_model::seg1035::SEG_1035);
}

#[test]
// probe_pending
fn golden_seg1054() {
    replay(include_str!("../golden/seg1054.csv"), &mc1r1_dsp_model::seg1054::SEG_1054);
}

#[test]
// probe_pending
fn golden_seg0789() {
    replay(include_str!("../golden/seg0789.csv"), &mc1r1_dsp_model::seg0789::SEG_0789);
}

#[test]
// probe_pending
fn golden_seg0790() {
    replay(include_str!("../golden/seg0790.csv"), &mc1r1_dsp_model::seg0790::SEG_0790);
}

#[test]
// probe_pending
fn golden_seg0791() {
    replay(include_str!("../golden/seg0791.csv"), &mc1r1_dsp_model::seg0791::SEG_0791);
}

#[test]
// probe_pending
fn golden_seg0792() {
    replay(include_str!("../golden/seg0792.csv"), &mc1r1_dsp_model::seg0792::SEG_0792);
}

#[test]
// probe_pending
fn golden_seg0296() {
    replay(include_str!("../golden/seg0296.csv"), &mc1r1_dsp_model::seg0296::SEG_0296);
}

#[test]
// probe_pending
fn golden_seg0297() {
    replay(include_str!("../golden/seg0297.csv"), &mc1r1_dsp_model::seg0297::SEG_0297);
}

#[test]
// probe_pending
fn golden_seg0298() {
    replay(include_str!("../golden/seg0298.csv"), &mc1r1_dsp_model::seg0298::SEG_0298);
}

#[test]
// probe_pending
fn golden_seg0506() {
    replay(include_str!("../golden/seg0506.csv"), &mc1r1_dsp_model::seg0506::SEG_0506);
}

#[test]
// probe_clean
fn golden_seg0600() {
    replay(include_str!("../golden/seg0600.csv"), &mc1r1_dsp_model::seg0600::SEG_0600);
}

#[test]
// trusted
fn golden_seg1302() {
    replay(include_str!("../golden/seg1302.csv"), &mc1r1_dsp_model::seg1302::SEG_1302);
}

#[test]
// probe_pending
fn golden_seg0507() {
    replay(include_str!("../golden/seg0507.csv"), &mc1r1_dsp_model::seg0507::SEG_0507);
}

#[test]
// probe_pending
fn golden_seg0314() {
    replay(include_str!("../golden/seg0314.csv"), &mc1r1_dsp_model::seg0314::SEG_0314);
}

#[test]
// probe_clean
fn golden_seg1456() {
    replay(include_str!("../golden/seg1456.csv"), &mc1r1_dsp_model::seg1456::SEG_1456);
}

#[test]
// probe_pending
fn golden_seg0563() {
    replay(include_str!("../golden/seg0563.csv"), &mc1r1_dsp_model::seg0563::SEG_0563);
}

#[test]
// probe_clean
fn golden_seg1457() {
    replay(include_str!("../golden/seg1457.csv"), &mc1r1_dsp_model::seg1457::SEG_1457);
}

#[test]
// trusted
fn golden_seg0999() {
    replay(include_str!("../golden/seg0999.csv"), &mc1r1_dsp_model::seg0999::SEG_0999);
}

#[test]
// trusted
fn golden_seg0677() {
    replay(include_str!("../golden/seg0677.csv"), &mc1r1_dsp_model::seg0677::SEG_0677);
}

#[test]
// probe_clean
fn golden_seg1036() {
    replay(include_str!("../golden/seg1036.csv"), &mc1r1_dsp_model::seg1036::SEG_1036);
}

#[test]
// trusted
fn golden_seg0678() {
    replay(include_str!("../golden/seg0678.csv"), &mc1r1_dsp_model::seg0678::SEG_0678);
}

#[test]
// probe_pending
fn golden_seg0064() {
    replay(include_str!("../golden/seg0064.csv"), &mc1r1_dsp_model::seg0064::SEG_0064);
}

#[test]
// trusted
fn golden_seg0277() {
    replay(include_str!("../golden/seg0277.csv"), &mc1r1_dsp_model::seg0277::SEG_0277);
}

#[test]
// probe_pending
fn golden_seg1055() {
    replay(include_str!("../golden/seg1055.csv"), &mc1r1_dsp_model::seg1055::SEG_1055);
}

#[test]
// probe_pending
fn golden_seg1131() {
    replay(include_str!("../golden/seg1131.csv"), &mc1r1_dsp_model::seg1131::SEG_1131);
}

#[test]
// probe_clean
fn golden_seg1037() {
    replay(include_str!("../golden/seg1037.csv"), &mc1r1_dsp_model::seg1037::SEG_1037);
}

#[test]
// trusted
fn golden_seg1320() {
    replay(include_str!("../golden/seg1320.csv"), &mc1r1_dsp_model::seg1320::SEG_1320);
}

#[test]
// trusted
fn golden_seg1303() {
    replay(include_str!("../golden/seg1303.csv"), &mc1r1_dsp_model::seg1303::SEG_1303);
}

#[test]
// probe_clean
fn golden_seg1038() {
    replay(include_str!("../golden/seg1038.csv"), &mc1r1_dsp_model::seg1038::SEG_1038);
}

#[test]
// probe_pending
fn golden_seg0466() {
    replay(include_str!("../golden/seg0466.csv"), &mc1r1_dsp_model::seg0466::SEG_0466);
}

#[test]
// probe_pending
fn golden_seg0351() {
    replay(include_str!("../golden/seg0351.csv"), &mc1r1_dsp_model::seg0351::SEG_0351);
}

#[test]
// probe_pending
fn golden_seg0807() {
    replay(include_str!("../golden/seg0807.csv"), &mc1r1_dsp_model::seg0807::SEG_0807);
}

#[test]
// probe_pending
fn golden_seg0352() {
    replay(include_str!("../golden/seg0352.csv"), &mc1r1_dsp_model::seg0352::SEG_0352);
}

#[test]
// probe_pending
fn golden_seg0808() {
    replay(include_str!("../golden/seg0808.csv"), &mc1r1_dsp_model::seg0808::SEG_0808);
}

#[test]
// probe_pending
fn golden_seg0809() {
    replay(include_str!("../golden/seg0809.csv"), &mc1r1_dsp_model::seg0809::SEG_0809);
}

#[test]
// probe_pending
fn golden_seg0810() {
    replay(include_str!("../golden/seg0810.csv"), &mc1r1_dsp_model::seg0810::SEG_0810);
}

#[test]
// probe_pending
fn golden_seg0353() {
    replay(include_str!("../golden/seg0353.csv"), &mc1r1_dsp_model::seg0353::SEG_0353);
}

#[test]
// probe_pending
fn golden_seg0332() {
    replay(include_str!("../golden/seg0332.csv"), &mc1r1_dsp_model::seg0332::SEG_0332);
}

#[test]
// probe_pending
fn golden_seg0333() {
    replay(include_str!("../golden/seg0333.csv"), &mc1r1_dsp_model::seg0333::SEG_0333);
}

#[test]
// probe_pending
fn golden_seg0334() {
    replay(include_str!("../golden/seg0334.csv"), &mc1r1_dsp_model::seg0334::SEG_0334);
}

#[test]
// probe_pending
fn golden_seg0335() {
    replay(include_str!("../golden/seg0335.csv"), &mc1r1_dsp_model::seg0335::SEG_0335);
}

#[test]
// probe_pending
fn golden_seg0354() {
    replay(include_str!("../golden/seg0354.csv"), &mc1r1_dsp_model::seg0354::SEG_0354);
}

#[test]
// probe_pending
fn golden_seg0336() {
    replay(include_str!("../golden/seg0336.csv"), &mc1r1_dsp_model::seg0336::SEG_0336);
}

#[test]
// probe_pending
fn golden_seg0355() {
    replay(include_str!("../golden/seg0355.csv"), &mc1r1_dsp_model::seg0355::SEG_0355);
}

#[test]
// probe_clean
fn golden_seg0389() {
    replay(include_str!("../golden/seg0389.csv"), &mc1r1_dsp_model::seg0389::SEG_0389);
}

#[test]
// probe_pending
fn golden_seg0811() {
    replay(include_str!("../golden/seg0811.csv"), &mc1r1_dsp_model::seg0811::SEG_0811);
}



#[test]
// probe_pending
fn golden_seg0024() {
    replay(include_str!("../golden/seg0024.csv"), &mc1r1_dsp_model::seg0024::SEG_0024);
}

#[test]
// probe_pending
fn golden_seg0027() {
    replay(include_str!("../golden/seg0027.csv"), &mc1r1_dsp_model::seg0027::SEG_0027);
}

#[test]
// trusted
fn golden_seg0038() {
    replay(include_str!("../golden/seg0038.csv"), &mc1r1_dsp_model::seg0038::SEG_0038);
}

#[test]
// trusted
fn golden_seg0040() {
    replay(include_str!("../golden/seg0040.csv"), &mc1r1_dsp_model::seg0040::SEG_0040);
}

#[test]
// probe_pending
fn golden_seg0041() {
    replay(include_str!("../golden/seg0041.csv"), &mc1r1_dsp_model::seg0041::SEG_0041);
}

#[test]
// probe_pending
fn golden_seg0048() {
    replay(include_str!("../golden/seg0048.csv"), &mc1r1_dsp_model::seg0048::SEG_0048);
}

#[test]
// probe_pending
fn golden_seg0059() {
    replay(include_str!("../golden/seg0059.csv"), &mc1r1_dsp_model::seg0059::SEG_0059);
}

#[test]
// probe_pending
fn golden_seg0060() {
    replay(include_str!("../golden/seg0060.csv"), &mc1r1_dsp_model::seg0060::SEG_0060);
}

#[test]
// probe_pending
fn golden_seg0061() {
    replay(include_str!("../golden/seg0061.csv"), &mc1r1_dsp_model::seg0061::SEG_0061);
}

#[test]
// trusted
fn golden_seg0062() {
    replay(include_str!("../golden/seg0062.csv"), &mc1r1_dsp_model::seg0062::SEG_0062);
}

#[test]
// trusted
fn golden_seg0063() {
    replay(include_str!("../golden/seg0063.csv"), &mc1r1_dsp_model::seg0063::SEG_0063);
}

#[test]
// probe_pending
fn golden_seg0065() {
    replay(include_str!("../golden/seg0065.csv"), &mc1r1_dsp_model::seg0065::SEG_0065);
}

#[test]
// probe_pending
fn golden_seg0066() {
    replay(include_str!("../golden/seg0066.csv"), &mc1r1_dsp_model::seg0066::SEG_0066);
}

#[test]
// probe_pending
fn golden_seg0067() {
    replay(include_str!("../golden/seg0067.csv"), &mc1r1_dsp_model::seg0067::SEG_0067);
}

#[test]
// probe_pending
fn golden_seg0068() {
    replay(include_str!("../golden/seg0068.csv"), &mc1r1_dsp_model::seg0068::SEG_0068);
}

#[test]
// probe_pending
fn golden_seg0069() {
    replay(include_str!("../golden/seg0069.csv"), &mc1r1_dsp_model::seg0069::SEG_0069);
}

#[test]
// probe_pending
fn golden_seg0070() {
    replay(include_str!("../golden/seg0070.csv"), &mc1r1_dsp_model::seg0070::SEG_0070);
}

#[test]
// probe_pending
fn golden_seg0071() {
    replay(include_str!("../golden/seg0071.csv"), &mc1r1_dsp_model::seg0071::SEG_0071);
}

#[test]
// probe_pending
fn golden_seg0072() {
    replay(include_str!("../golden/seg0072.csv"), &mc1r1_dsp_model::seg0072::SEG_0072);
}

#[test]
// probe_pending
fn golden_seg0073() {
    replay(include_str!("../golden/seg0073.csv"), &mc1r1_dsp_model::seg0073::SEG_0073);
}

#[test]
// probe_pending
fn golden_seg0074() {
    replay(include_str!("../golden/seg0074.csv"), &mc1r1_dsp_model::seg0074::SEG_0074);
}

#[test]
// probe_pending
fn golden_seg0075() {
    replay(include_str!("../golden/seg0075.csv"), &mc1r1_dsp_model::seg0075::SEG_0075);
}

#[test]
// probe_pending
fn golden_seg0076() {
    replay(include_str!("../golden/seg0076.csv"), &mc1r1_dsp_model::seg0076::SEG_0076);
}

#[test]
// probe_pending
fn golden_seg0077() {
    replay(include_str!("../golden/seg0077.csv"), &mc1r1_dsp_model::seg0077::SEG_0077);
}

#[test]
// probe_pending
fn golden_seg0078() {
    replay(include_str!("../golden/seg0078.csv"), &mc1r1_dsp_model::seg0078::SEG_0078);
}

#[test]
// probe_pending
fn golden_seg0079() {
    replay(include_str!("../golden/seg0079.csv"), &mc1r1_dsp_model::seg0079::SEG_0079);
}

#[test]
// probe_pending
fn golden_seg0080() {
    replay(include_str!("../golden/seg0080.csv"), &mc1r1_dsp_model::seg0080::SEG_0080);
}

#[test]
// probe_pending
fn golden_seg0081() {
    replay(include_str!("../golden/seg0081.csv"), &mc1r1_dsp_model::seg0081::SEG_0081);
}

#[test]
// probe_pending
fn golden_seg0082() {
    replay(include_str!("../golden/seg0082.csv"), &mc1r1_dsp_model::seg0082::SEG_0082);
}

#[test]
// probe_pending
fn golden_seg0083() {
    replay(include_str!("../golden/seg0083.csv"), &mc1r1_dsp_model::seg0083::SEG_0083);
}

#[test]
// probe_pending
fn golden_seg0084() {
    replay(include_str!("../golden/seg0084.csv"), &mc1r1_dsp_model::seg0084::SEG_0084);
}

#[test]
// trusted
fn golden_seg0085() {
    replay(include_str!("../golden/seg0085.csv"), &mc1r1_dsp_model::seg0085::SEG_0085);
}

#[test]
// trusted
fn golden_seg0086() {
    replay(include_str!("../golden/seg0086.csv"), &mc1r1_dsp_model::seg0086::SEG_0086);
}

#[test]
// trusted
fn golden_seg0087() {
    replay(include_str!("../golden/seg0087.csv"), &mc1r1_dsp_model::seg0087::SEG_0087);
}

#[test]
// trusted
fn golden_seg0088() {
    replay(include_str!("../golden/seg0088.csv"), &mc1r1_dsp_model::seg0088::SEG_0088);
}

#[test]
// trusted
fn golden_seg0089() {
    replay(include_str!("../golden/seg0089.csv"), &mc1r1_dsp_model::seg0089::SEG_0089);
}

#[test]
// trusted
fn golden_seg0090() {
    replay(include_str!("../golden/seg0090.csv"), &mc1r1_dsp_model::seg0090::SEG_0090);
}

#[test]
// trusted
fn golden_seg0091() {
    replay(include_str!("../golden/seg0091.csv"), &mc1r1_dsp_model::seg0091::SEG_0091);
}

#[test]
// trusted
fn golden_seg0092() {
    replay(include_str!("../golden/seg0092.csv"), &mc1r1_dsp_model::seg0092::SEG_0092);
}

#[test]
// trusted
fn golden_seg0093() {
    replay(include_str!("../golden/seg0093.csv"), &mc1r1_dsp_model::seg0093::SEG_0093);
}

#[test]
// trusted
fn golden_seg0094() {
    replay(include_str!("../golden/seg0094.csv"), &mc1r1_dsp_model::seg0094::SEG_0094);
}

#[test]
// trusted
fn golden_seg0095() {
    replay(include_str!("../golden/seg0095.csv"), &mc1r1_dsp_model::seg0095::SEG_0095);
}

#[test]
// trusted
fn golden_seg0096() {
    replay(include_str!("../golden/seg0096.csv"), &mc1r1_dsp_model::seg0096::SEG_0096);
}

#[test]
// trusted
fn golden_seg0097() {
    replay(include_str!("../golden/seg0097.csv"), &mc1r1_dsp_model::seg0097::SEG_0097);
}

#[test]
// trusted
fn golden_seg0098() {
    replay(include_str!("../golden/seg0098.csv"), &mc1r1_dsp_model::seg0098::SEG_0098);
}

#[test]
// trusted
fn golden_seg0099() {
    replay(include_str!("../golden/seg0099.csv"), &mc1r1_dsp_model::seg0099::SEG_0099);
}

#[test]
// trusted
fn golden_seg0100() {
    replay(include_str!("../golden/seg0100.csv"), &mc1r1_dsp_model::seg0100::SEG_0100);
}

#[test]
// trusted
fn golden_seg0101() {
    replay(include_str!("../golden/seg0101.csv"), &mc1r1_dsp_model::seg0101::SEG_0101);
}

#[test]
// trusted
fn golden_seg0102() {
    replay(include_str!("../golden/seg0102.csv"), &mc1r1_dsp_model::seg0102::SEG_0102);
}

#[test]
// trusted
fn golden_seg0103() {
    replay(include_str!("../golden/seg0103.csv"), &mc1r1_dsp_model::seg0103::SEG_0103);
}

#[test]
// trusted
fn golden_seg0104() {
    replay(include_str!("../golden/seg0104.csv"), &mc1r1_dsp_model::seg0104::SEG_0104);
}

#[test]
// trusted
fn golden_seg0105() {
    replay(include_str!("../golden/seg0105.csv"), &mc1r1_dsp_model::seg0105::SEG_0105);
}

#[test]
// trusted
fn golden_seg0106() {
    replay(include_str!("../golden/seg0106.csv"), &mc1r1_dsp_model::seg0106::SEG_0106);
}

#[test]
// trusted
fn golden_seg0107() {
    replay(include_str!("../golden/seg0107.csv"), &mc1r1_dsp_model::seg0107::SEG_0107);
}

#[test]
// trusted
fn golden_seg0108() {
    replay(include_str!("../golden/seg0108.csv"), &mc1r1_dsp_model::seg0108::SEG_0108);
}

#[test]
// trusted
fn golden_seg0109() {
    replay(include_str!("../golden/seg0109.csv"), &mc1r1_dsp_model::seg0109::SEG_0109);
}

#[test]
// trusted
fn golden_seg0110() {
    replay(include_str!("../golden/seg0110.csv"), &mc1r1_dsp_model::seg0110::SEG_0110);
}

#[test]
// trusted
fn golden_seg0111() {
    replay(include_str!("../golden/seg0111.csv"), &mc1r1_dsp_model::seg0111::SEG_0111);
}

#[test]
// trusted
fn golden_seg0112() {
    replay(include_str!("../golden/seg0112.csv"), &mc1r1_dsp_model::seg0112::SEG_0112);
}

#[test]
// trusted
fn golden_seg0113() {
    replay(include_str!("../golden/seg0113.csv"), &mc1r1_dsp_model::seg0113::SEG_0113);
}

#[test]
// trusted
fn golden_seg0114() {
    replay(include_str!("../golden/seg0114.csv"), &mc1r1_dsp_model::seg0114::SEG_0114);
}

#[test]
// trusted
fn golden_seg0115() {
    replay(include_str!("../golden/seg0115.csv"), &mc1r1_dsp_model::seg0115::SEG_0115);
}

#[test]
// trusted
fn golden_seg0116() {
    replay(include_str!("../golden/seg0116.csv"), &mc1r1_dsp_model::seg0116::SEG_0116);
}

#[test]
// trusted
fn golden_seg0117() {
    replay(include_str!("../golden/seg0117.csv"), &mc1r1_dsp_model::seg0117::SEG_0117);
}

#[test]
// trusted
fn golden_seg0118() {
    replay(include_str!("../golden/seg0118.csv"), &mc1r1_dsp_model::seg0118::SEG_0118);
}

#[test]
// trusted
fn golden_seg0119() {
    replay(include_str!("../golden/seg0119.csv"), &mc1r1_dsp_model::seg0119::SEG_0119);
}

#[test]
// trusted
fn golden_seg0120() {
    replay(include_str!("../golden/seg0120.csv"), &mc1r1_dsp_model::seg0120::SEG_0120);
}

#[test]
// trusted
fn golden_seg0121() {
    replay(include_str!("../golden/seg0121.csv"), &mc1r1_dsp_model::seg0121::SEG_0121);
}

#[test]
// trusted
fn golden_seg0122() {
    replay(include_str!("../golden/seg0122.csv"), &mc1r1_dsp_model::seg0122::SEG_0122);
}

#[test]
// probe_pending
fn golden_seg0123() {
    replay(include_str!("../golden/seg0123.csv"), &mc1r1_dsp_model::seg0123::SEG_0123);
}

#[test]
// probe_pending
fn golden_seg0124() {
    replay(include_str!("../golden/seg0124.csv"), &mc1r1_dsp_model::seg0124::SEG_0124);
}

#[test]
// probe_pending
fn golden_seg0125() {
    replay(include_str!("../golden/seg0125.csv"), &mc1r1_dsp_model::seg0125::SEG_0125);
}

#[test]
// probe_pending
fn golden_seg0126() {
    replay(include_str!("../golden/seg0126.csv"), &mc1r1_dsp_model::seg0126::SEG_0126);
}

#[test]
// probe_pending
fn golden_seg0127() {
    replay(include_str!("../golden/seg0127.csv"), &mc1r1_dsp_model::seg0127::SEG_0127);
}

#[test]
// probe_pending
fn golden_seg0128() {
    replay(include_str!("../golden/seg0128.csv"), &mc1r1_dsp_model::seg0128::SEG_0128);
}

#[test]
// probe_pending
fn golden_seg0129() {
    replay(include_str!("../golden/seg0129.csv"), &mc1r1_dsp_model::seg0129::SEG_0129);
}

#[test]
// probe_pending
fn golden_seg0130() {
    replay(include_str!("../golden/seg0130.csv"), &mc1r1_dsp_model::seg0130::SEG_0130);
}

#[test]
// probe_pending
fn golden_seg0131() {
    replay(include_str!("../golden/seg0131.csv"), &mc1r1_dsp_model::seg0131::SEG_0131);
}

#[test]
// probe_pending
fn golden_seg0132() {
    replay(include_str!("../golden/seg0132.csv"), &mc1r1_dsp_model::seg0132::SEG_0132);
}

#[test]
// probe_pending
fn golden_seg0133() {
    replay(include_str!("../golden/seg0133.csv"), &mc1r1_dsp_model::seg0133::SEG_0133);
}

#[test]
// probe_pending
fn golden_seg0134() {
    replay(include_str!("../golden/seg0134.csv"), &mc1r1_dsp_model::seg0134::SEG_0134);
}

#[test]
// probe_pending
fn golden_seg0135() {
    replay(include_str!("../golden/seg0135.csv"), &mc1r1_dsp_model::seg0135::SEG_0135);
}

#[test]
// probe_pending
fn golden_seg0136() {
    replay(include_str!("../golden/seg0136.csv"), &mc1r1_dsp_model::seg0136::SEG_0136);
}

#[test]
// probe_pending
fn golden_seg0137() {
    replay(include_str!("../golden/seg0137.csv"), &mc1r1_dsp_model::seg0137::SEG_0137);
}

#[test]
// probe_pending
fn golden_seg0138() {
    replay(include_str!("../golden/seg0138.csv"), &mc1r1_dsp_model::seg0138::SEG_0138);
}

#[test]
// probe_pending
fn golden_seg0139() {
    replay(include_str!("../golden/seg0139.csv"), &mc1r1_dsp_model::seg0139::SEG_0139);
}

#[test]
// probe_pending
fn golden_seg0140() {
    replay(include_str!("../golden/seg0140.csv"), &mc1r1_dsp_model::seg0140::SEG_0140);
}

#[test]
// probe_pending
fn golden_seg0141() {
    replay(include_str!("../golden/seg0141.csv"), &mc1r1_dsp_model::seg0141::SEG_0141);
}

#[test]
// trusted
fn golden_seg0142() {
    replay(include_str!("../golden/seg0142.csv"), &mc1r1_dsp_model::seg0142::SEG_0142);
}

#[test]
// trusted
fn golden_seg0143() {
    replay(include_str!("../golden/seg0143.csv"), &mc1r1_dsp_model::seg0143::SEG_0143);
}

#[test]
// trusted
fn golden_seg0144() {
    replay(include_str!("../golden/seg0144.csv"), &mc1r1_dsp_model::seg0144::SEG_0144);
}

#[test]
// trusted
fn golden_seg0145() {
    replay(include_str!("../golden/seg0145.csv"), &mc1r1_dsp_model::seg0145::SEG_0145);
}

#[test]
// trusted
fn golden_seg0146() {
    replay(include_str!("../golden/seg0146.csv"), &mc1r1_dsp_model::seg0146::SEG_0146);
}

#[test]
// trusted
fn golden_seg0147() {
    replay(include_str!("../golden/seg0147.csv"), &mc1r1_dsp_model::seg0147::SEG_0147);
}

#[test]
// trusted
fn golden_seg0148() {
    replay(include_str!("../golden/seg0148.csv"), &mc1r1_dsp_model::seg0148::SEG_0148);
}

#[test]
// trusted
fn golden_seg0149() {
    replay(include_str!("../golden/seg0149.csv"), &mc1r1_dsp_model::seg0149::SEG_0149);
}

#[test]
// trusted
fn golden_seg0150() {
    replay(include_str!("../golden/seg0150.csv"), &mc1r1_dsp_model::seg0150::SEG_0150);
}

#[test]
// trusted
fn golden_seg0151() {
    replay(include_str!("../golden/seg0151.csv"), &mc1r1_dsp_model::seg0151::SEG_0151);
}

#[test]
// trusted
fn golden_seg0152() {
    replay(include_str!("../golden/seg0152.csv"), &mc1r1_dsp_model::seg0152::SEG_0152);
}

#[test]
// trusted
fn golden_seg0153() {
    replay(include_str!("../golden/seg0153.csv"), &mc1r1_dsp_model::seg0153::SEG_0153);
}

#[test]
// trusted
fn golden_seg0154() {
    replay(include_str!("../golden/seg0154.csv"), &mc1r1_dsp_model::seg0154::SEG_0154);
}

#[test]
// trusted
fn golden_seg0155() {
    replay(include_str!("../golden/seg0155.csv"), &mc1r1_dsp_model::seg0155::SEG_0155);
}

#[test]
// trusted
fn golden_seg0156() {
    replay(include_str!("../golden/seg0156.csv"), &mc1r1_dsp_model::seg0156::SEG_0156);
}

#[test]
// trusted
fn golden_seg0157() {
    replay(include_str!("../golden/seg0157.csv"), &mc1r1_dsp_model::seg0157::SEG_0157);
}

#[test]
// trusted
fn golden_seg0158() {
    replay(include_str!("../golden/seg0158.csv"), &mc1r1_dsp_model::seg0158::SEG_0158);
}

#[test]
// trusted
fn golden_seg0159() {
    replay(include_str!("../golden/seg0159.csv"), &mc1r1_dsp_model::seg0159::SEG_0159);
}

#[test]
// trusted
fn golden_seg0160() {
    replay(include_str!("../golden/seg0160.csv"), &mc1r1_dsp_model::seg0160::SEG_0160);
}

#[test]
// probe_pending
fn golden_seg0161() {
    replay(include_str!("../golden/seg0161.csv"), &mc1r1_dsp_model::seg0161::SEG_0161);
}

#[test]
// probe_pending
fn golden_seg0162() {
    replay(include_str!("../golden/seg0162.csv"), &mc1r1_dsp_model::seg0162::SEG_0162);
}

#[test]
// probe_pending
fn golden_seg0163() {
    replay(include_str!("../golden/seg0163.csv"), &mc1r1_dsp_model::seg0163::SEG_0163);
}

#[test]
// probe_pending
fn golden_seg0164() {
    replay(include_str!("../golden/seg0164.csv"), &mc1r1_dsp_model::seg0164::SEG_0164);
}

#[test]
// probe_pending
fn golden_seg0165() {
    replay(include_str!("../golden/seg0165.csv"), &mc1r1_dsp_model::seg0165::SEG_0165);
}

#[test]
// probe_pending
fn golden_seg0166() {
    replay(include_str!("../golden/seg0166.csv"), &mc1r1_dsp_model::seg0166::SEG_0166);
}

#[test]
// probe_pending
fn golden_seg0167() {
    replay(include_str!("../golden/seg0167.csv"), &mc1r1_dsp_model::seg0167::SEG_0167);
}

#[test]
// probe_pending
fn golden_seg0168() {
    replay(include_str!("../golden/seg0168.csv"), &mc1r1_dsp_model::seg0168::SEG_0168);
}

#[test]
// probe_pending
fn golden_seg0169() {
    replay(include_str!("../golden/seg0169.csv"), &mc1r1_dsp_model::seg0169::SEG_0169);
}

#[test]
// probe_pending
fn golden_seg0170() {
    replay(include_str!("../golden/seg0170.csv"), &mc1r1_dsp_model::seg0170::SEG_0170);
}

#[test]
// probe_pending
fn golden_seg0171() {
    replay(include_str!("../golden/seg0171.csv"), &mc1r1_dsp_model::seg0171::SEG_0171);
}

#[test]
// probe_pending
fn golden_seg0172() {
    replay(include_str!("../golden/seg0172.csv"), &mc1r1_dsp_model::seg0172::SEG_0172);
}

#[test]
// probe_pending
fn golden_seg0173() {
    replay(include_str!("../golden/seg0173.csv"), &mc1r1_dsp_model::seg0173::SEG_0173);
}

#[test]
// probe_pending
fn golden_seg0174() {
    replay(include_str!("../golden/seg0174.csv"), &mc1r1_dsp_model::seg0174::SEG_0174);
}

#[test]
// probe_pending
fn golden_seg0175() {
    replay(include_str!("../golden/seg0175.csv"), &mc1r1_dsp_model::seg0175::SEG_0175);
}

#[test]
// probe_pending
fn golden_seg0176() {
    replay(include_str!("../golden/seg0176.csv"), &mc1r1_dsp_model::seg0176::SEG_0176);
}

#[test]
// probe_pending
fn golden_seg0177() {
    replay(include_str!("../golden/seg0177.csv"), &mc1r1_dsp_model::seg0177::SEG_0177);
}

#[test]
// probe_pending
fn golden_seg0178() {
    replay(include_str!("../golden/seg0178.csv"), &mc1r1_dsp_model::seg0178::SEG_0178);
}

#[test]
// probe_pending
fn golden_seg0179() {
    replay(include_str!("../golden/seg0179.csv"), &mc1r1_dsp_model::seg0179::SEG_0179);
}

#[test]
// probe_pending
fn golden_seg0180() {
    replay(include_str!("../golden/seg0180.csv"), &mc1r1_dsp_model::seg0180::SEG_0180);
}

#[test]
// probe_pending
fn golden_seg0181() {
    replay(include_str!("../golden/seg0181.csv"), &mc1r1_dsp_model::seg0181::SEG_0181);
}

#[test]
// probe_pending
fn golden_seg0182() {
    replay(include_str!("../golden/seg0182.csv"), &mc1r1_dsp_model::seg0182::SEG_0182);
}

#[test]
// probe_pending
fn golden_seg0183() {
    replay(include_str!("../golden/seg0183.csv"), &mc1r1_dsp_model::seg0183::SEG_0183);
}

#[test]
// probe_pending
fn golden_seg0184() {
    replay(include_str!("../golden/seg0184.csv"), &mc1r1_dsp_model::seg0184::SEG_0184);
}

#[test]
// probe_pending
fn golden_seg0185() {
    replay(include_str!("../golden/seg0185.csv"), &mc1r1_dsp_model::seg0185::SEG_0185);
}

#[test]
// probe_pending
fn golden_seg0186() {
    replay(include_str!("../golden/seg0186.csv"), &mc1r1_dsp_model::seg0186::SEG_0186);
}

#[test]
// probe_pending
fn golden_seg0187() {
    replay(include_str!("../golden/seg0187.csv"), &mc1r1_dsp_model::seg0187::SEG_0187);
}

#[test]
// probe_pending
fn golden_seg0188() {
    replay(include_str!("../golden/seg0188.csv"), &mc1r1_dsp_model::seg0188::SEG_0188);
}

#[test]
// probe_pending
fn golden_seg0189() {
    replay(include_str!("../golden/seg0189.csv"), &mc1r1_dsp_model::seg0189::SEG_0189);
}

#[test]
// probe_pending
fn golden_seg0190() {
    replay(include_str!("../golden/seg0190.csv"), &mc1r1_dsp_model::seg0190::SEG_0190);
}

#[test]
// probe_pending
fn golden_seg0191() {
    replay(include_str!("../golden/seg0191.csv"), &mc1r1_dsp_model::seg0191::SEG_0191);
}

#[test]
// probe_pending
fn golden_seg0192() {
    replay(include_str!("../golden/seg0192.csv"), &mc1r1_dsp_model::seg0192::SEG_0192);
}

#[test]
// probe_pending
fn golden_seg0193() {
    replay(include_str!("../golden/seg0193.csv"), &mc1r1_dsp_model::seg0193::SEG_0193);
}

#[test]
// probe_pending
fn golden_seg0194() {
    replay(include_str!("../golden/seg0194.csv"), &mc1r1_dsp_model::seg0194::SEG_0194);
}

#[test]
// probe_pending
fn golden_seg0195() {
    replay(include_str!("../golden/seg0195.csv"), &mc1r1_dsp_model::seg0195::SEG_0195);
}

#[test]
// probe_pending
fn golden_seg0196() {
    replay(include_str!("../golden/seg0196.csv"), &mc1r1_dsp_model::seg0196::SEG_0196);
}

#[test]
// probe_pending
fn golden_seg0197() {
    replay(include_str!("../golden/seg0197.csv"), &mc1r1_dsp_model::seg0197::SEG_0197);
}

#[test]
// probe_pending
fn golden_seg0198() {
    replay(include_str!("../golden/seg0198.csv"), &mc1r1_dsp_model::seg0198::SEG_0198);
}

#[test]
// probe_pending
fn golden_seg0199() {
    replay(include_str!("../golden/seg0199.csv"), &mc1r1_dsp_model::seg0199::SEG_0199);
}

#[test]
// probe_pending
fn golden_seg0200() {
    replay(include_str!("../golden/seg0200.csv"), &mc1r1_dsp_model::seg0200::SEG_0200);
}

#[test]
// probe_pending
fn golden_seg0201() {
    replay(include_str!("../golden/seg0201.csv"), &mc1r1_dsp_model::seg0201::SEG_0201);
}

#[test]
// probe_pending
fn golden_seg0202() {
    replay(include_str!("../golden/seg0202.csv"), &mc1r1_dsp_model::seg0202::SEG_0202);
}

#[test]
// probe_pending
fn golden_seg0203() {
    replay(include_str!("../golden/seg0203.csv"), &mc1r1_dsp_model::seg0203::SEG_0203);
}

#[test]
// probe_pending
fn golden_seg0204() {
    replay(include_str!("../golden/seg0204.csv"), &mc1r1_dsp_model::seg0204::SEG_0204);
}

#[test]
// probe_pending
fn golden_seg0205() {
    replay(include_str!("../golden/seg0205.csv"), &mc1r1_dsp_model::seg0205::SEG_0205);
}

#[test]
// probe_pending
fn golden_seg0206() {
    replay(include_str!("../golden/seg0206.csv"), &mc1r1_dsp_model::seg0206::SEG_0206);
}

#[test]
// probe_pending
fn golden_seg0207() {
    replay(include_str!("../golden/seg0207.csv"), &mc1r1_dsp_model::seg0207::SEG_0207);
}

#[test]
// probe_pending
fn golden_seg0208() {
    replay(include_str!("../golden/seg0208.csv"), &mc1r1_dsp_model::seg0208::SEG_0208);
}

#[test]
// probe_pending
fn golden_seg0209() {
    replay(include_str!("../golden/seg0209.csv"), &mc1r1_dsp_model::seg0209::SEG_0209);
}

#[test]
// probe_pending
fn golden_seg0210() {
    replay(include_str!("../golden/seg0210.csv"), &mc1r1_dsp_model::seg0210::SEG_0210);
}

#[test]
// probe_pending
fn golden_seg0211() {
    replay(include_str!("../golden/seg0211.csv"), &mc1r1_dsp_model::seg0211::SEG_0211);
}

#[test]
// probe_pending
fn golden_seg0212() {
    replay(include_str!("../golden/seg0212.csv"), &mc1r1_dsp_model::seg0212::SEG_0212);
}

#[test]
// probe_pending
fn golden_seg0213() {
    replay(include_str!("../golden/seg0213.csv"), &mc1r1_dsp_model::seg0213::SEG_0213);
}

#[test]
// probe_pending
fn golden_seg0214() {
    replay(include_str!("../golden/seg0214.csv"), &mc1r1_dsp_model::seg0214::SEG_0214);
}

#[test]
// probe_pending
fn golden_seg0215() {
    replay(include_str!("../golden/seg0215.csv"), &mc1r1_dsp_model::seg0215::SEG_0215);
}

#[test]
// probe_pending
fn golden_seg0216() {
    replay(include_str!("../golden/seg0216.csv"), &mc1r1_dsp_model::seg0216::SEG_0216);
}

#[test]
// probe_pending
fn golden_seg0217() {
    replay(include_str!("../golden/seg0217.csv"), &mc1r1_dsp_model::seg0217::SEG_0217);
}

#[test]
// probe_clean
fn golden_seg0218() {
    replay(include_str!("../golden/seg0218.csv"), &mc1r1_dsp_model::seg0218::SEG_0218);
}

#[test]
// probe_clean
fn golden_seg0219() {
    replay(include_str!("../golden/seg0219.csv"), &mc1r1_dsp_model::seg0219::SEG_0219);
}

#[test]
// probe_clean
fn golden_seg0220() {
    replay(include_str!("../golden/seg0220.csv"), &mc1r1_dsp_model::seg0220::SEG_0220);
}

#[test]
// probe_clean
fn golden_seg0221() {
    replay(include_str!("../golden/seg0221.csv"), &mc1r1_dsp_model::seg0221::SEG_0221);
}

#[test]
// probe_clean
fn golden_seg0222() {
    replay(include_str!("../golden/seg0222.csv"), &mc1r1_dsp_model::seg0222::SEG_0222);
}

#[test]
// probe_clean
fn golden_seg0223() {
    replay(include_str!("../golden/seg0223.csv"), &mc1r1_dsp_model::seg0223::SEG_0223);
}

#[test]
// probe_clean
fn golden_seg0224() {
    replay(include_str!("../golden/seg0224.csv"), &mc1r1_dsp_model::seg0224::SEG_0224);
}

#[test]
// probe_clean
fn golden_seg0225() {
    replay(include_str!("../golden/seg0225.csv"), &mc1r1_dsp_model::seg0225::SEG_0225);
}

#[test]
// probe_clean
fn golden_seg0226() {
    replay(include_str!("../golden/seg0226.csv"), &mc1r1_dsp_model::seg0226::SEG_0226);
}

#[test]
// probe_clean
fn golden_seg0227() {
    replay(include_str!("../golden/seg0227.csv"), &mc1r1_dsp_model::seg0227::SEG_0227);
}

#[test]
// probe_clean
fn golden_seg0228() {
    replay(include_str!("../golden/seg0228.csv"), &mc1r1_dsp_model::seg0228::SEG_0228);
}

#[test]
// probe_clean
fn golden_seg0229() {
    replay(include_str!("../golden/seg0229.csv"), &mc1r1_dsp_model::seg0229::SEG_0229);
}

#[test]
// probe_clean
fn golden_seg0230() {
    replay(include_str!("../golden/seg0230.csv"), &mc1r1_dsp_model::seg0230::SEG_0230);
}

#[test]
// probe_clean
fn golden_seg0231() {
    replay(include_str!("../golden/seg0231.csv"), &mc1r1_dsp_model::seg0231::SEG_0231);
}

#[test]
// probe_clean
fn golden_seg0232() {
    replay(include_str!("../golden/seg0232.csv"), &mc1r1_dsp_model::seg0232::SEG_0232);
}

#[test]
// probe_clean
fn golden_seg0233() {
    replay(include_str!("../golden/seg0233.csv"), &mc1r1_dsp_model::seg0233::SEG_0233);
}

#[test]
// probe_clean
fn golden_seg0234() {
    replay(include_str!("../golden/seg0234.csv"), &mc1r1_dsp_model::seg0234::SEG_0234);
}

#[test]
// probe_clean
fn golden_seg0235() {
    replay(include_str!("../golden/seg0235.csv"), &mc1r1_dsp_model::seg0235::SEG_0235);
}

#[test]
// probe_clean
fn golden_seg0236() {
    replay(include_str!("../golden/seg0236.csv"), &mc1r1_dsp_model::seg0236::SEG_0236);
}

#[test]
// trusted
fn golden_seg0256() {
    replay(include_str!("../golden/seg0256.csv"), &mc1r1_dsp_model::seg0256::SEG_0256);
}

#[test]
// trusted
fn golden_seg0257() {
    replay(include_str!("../golden/seg0257.csv"), &mc1r1_dsp_model::seg0257::SEG_0257);
}

#[test]
// trusted
fn golden_seg0258() {
    replay(include_str!("../golden/seg0258.csv"), &mc1r1_dsp_model::seg0258::SEG_0258);
}

#[test]
// trusted
fn golden_seg0259() {
    replay(include_str!("../golden/seg0259.csv"), &mc1r1_dsp_model::seg0259::SEG_0259);
}

#[test]
// trusted
fn golden_seg0260() {
    replay(include_str!("../golden/seg0260.csv"), &mc1r1_dsp_model::seg0260::SEG_0260);
}

#[test]
// trusted
fn golden_seg0261() {
    replay(include_str!("../golden/seg0261.csv"), &mc1r1_dsp_model::seg0261::SEG_0261);
}

#[test]
// trusted
fn golden_seg0262() {
    replay(include_str!("../golden/seg0262.csv"), &mc1r1_dsp_model::seg0262::SEG_0262);
}

#[test]
// trusted
fn golden_seg0263() {
    replay(include_str!("../golden/seg0263.csv"), &mc1r1_dsp_model::seg0263::SEG_0263);
}

#[test]
// trusted
fn golden_seg0264() {
    replay(include_str!("../golden/seg0264.csv"), &mc1r1_dsp_model::seg0264::SEG_0264);
}

#[test]
// trusted
fn golden_seg0265() {
    replay(include_str!("../golden/seg0265.csv"), &mc1r1_dsp_model::seg0265::SEG_0265);
}

#[test]
// trusted
fn golden_seg0266() {
    replay(include_str!("../golden/seg0266.csv"), &mc1r1_dsp_model::seg0266::SEG_0266);
}

#[test]
// trusted
fn golden_seg0267() {
    replay(include_str!("../golden/seg0267.csv"), &mc1r1_dsp_model::seg0267::SEG_0267);
}

#[test]
// trusted
fn golden_seg0268() {
    replay(include_str!("../golden/seg0268.csv"), &mc1r1_dsp_model::seg0268::SEG_0268);
}

#[test]
// trusted
fn golden_seg0269() {
    replay(include_str!("../golden/seg0269.csv"), &mc1r1_dsp_model::seg0269::SEG_0269);
}

#[test]
// trusted
fn golden_seg0270() {
    replay(include_str!("../golden/seg0270.csv"), &mc1r1_dsp_model::seg0270::SEG_0270);
}

#[test]
// trusted
fn golden_seg0271() {
    replay(include_str!("../golden/seg0271.csv"), &mc1r1_dsp_model::seg0271::SEG_0271);
}

#[test]
// trusted
fn golden_seg0272() {
    replay(include_str!("../golden/seg0272.csv"), &mc1r1_dsp_model::seg0272::SEG_0272);
}

#[test]
// trusted
fn golden_seg0273() {
    replay(include_str!("../golden/seg0273.csv"), &mc1r1_dsp_model::seg0273::SEG_0273);
}

#[test]
// trusted
fn golden_seg0274() {
    replay(include_str!("../golden/seg0274.csv"), &mc1r1_dsp_model::seg0274::SEG_0274);
}

#[test]
// trusted
fn golden_seg0278() {
    replay(include_str!("../golden/seg0278.csv"), &mc1r1_dsp_model::seg0278::SEG_0278);
}

#[test]
// trusted
fn golden_seg0279() {
    replay(include_str!("../golden/seg0279.csv"), &mc1r1_dsp_model::seg0279::SEG_0279);
}

#[test]
// trusted
fn golden_seg0280() {
    replay(include_str!("../golden/seg0280.csv"), &mc1r1_dsp_model::seg0280::SEG_0280);
}

#[test]
// trusted
fn golden_seg0281() {
    replay(include_str!("../golden/seg0281.csv"), &mc1r1_dsp_model::seg0281::SEG_0281);
}

#[test]
// trusted
fn golden_seg0282() {
    replay(include_str!("../golden/seg0282.csv"), &mc1r1_dsp_model::seg0282::SEG_0282);
}

#[test]
// trusted
fn golden_seg0283() {
    replay(include_str!("../golden/seg0283.csv"), &mc1r1_dsp_model::seg0283::SEG_0283);
}

#[test]
// trusted
fn golden_seg0284() {
    replay(include_str!("../golden/seg0284.csv"), &mc1r1_dsp_model::seg0284::SEG_0284);
}

#[test]
// trusted
fn golden_seg0285() {
    replay(include_str!("../golden/seg0285.csv"), &mc1r1_dsp_model::seg0285::SEG_0285);
}

#[test]
// trusted
fn golden_seg0286() {
    replay(include_str!("../golden/seg0286.csv"), &mc1r1_dsp_model::seg0286::SEG_0286);
}

#[test]
// trusted
fn golden_seg0287() {
    replay(include_str!("../golden/seg0287.csv"), &mc1r1_dsp_model::seg0287::SEG_0287);
}

#[test]
// trusted
fn golden_seg0288() {
    replay(include_str!("../golden/seg0288.csv"), &mc1r1_dsp_model::seg0288::SEG_0288);
}

#[test]
// trusted
fn golden_seg0289() {
    replay(include_str!("../golden/seg0289.csv"), &mc1r1_dsp_model::seg0289::SEG_0289);
}

#[test]
// trusted
fn golden_seg0290() {
    replay(include_str!("../golden/seg0290.csv"), &mc1r1_dsp_model::seg0290::SEG_0290);
}

#[test]
// trusted
fn golden_seg0291() {
    replay(include_str!("../golden/seg0291.csv"), &mc1r1_dsp_model::seg0291::SEG_0291);
}

#[test]
// trusted
fn golden_seg0292() {
    replay(include_str!("../golden/seg0292.csv"), &mc1r1_dsp_model::seg0292::SEG_0292);
}

#[test]
// trusted
fn golden_seg0293() {
    replay(include_str!("../golden/seg0293.csv"), &mc1r1_dsp_model::seg0293::SEG_0293);
}

#[test]
// probe_pending
fn golden_seg0299() {
    replay(include_str!("../golden/seg0299.csv"), &mc1r1_dsp_model::seg0299::SEG_0299);
}

#[test]
// probe_pending
fn golden_seg0300() {
    replay(include_str!("../golden/seg0300.csv"), &mc1r1_dsp_model::seg0300::SEG_0300);
}

#[test]
// probe_pending
fn golden_seg0301() {
    replay(include_str!("../golden/seg0301.csv"), &mc1r1_dsp_model::seg0301::SEG_0301);
}

#[test]
// probe_pending
fn golden_seg0302() {
    replay(include_str!("../golden/seg0302.csv"), &mc1r1_dsp_model::seg0302::SEG_0302);
}

#[test]
// probe_pending
fn golden_seg0303() {
    replay(include_str!("../golden/seg0303.csv"), &mc1r1_dsp_model::seg0303::SEG_0303);
}

#[test]
// probe_pending
fn golden_seg0304() {
    replay(include_str!("../golden/seg0304.csv"), &mc1r1_dsp_model::seg0304::SEG_0304);
}

#[test]
// probe_pending
fn golden_seg0305() {
    replay(include_str!("../golden/seg0305.csv"), &mc1r1_dsp_model::seg0305::SEG_0305);
}

#[test]
// probe_pending
fn golden_seg0306() {
    replay(include_str!("../golden/seg0306.csv"), &mc1r1_dsp_model::seg0306::SEG_0306);
}

#[test]
// probe_pending
fn golden_seg0307() {
    replay(include_str!("../golden/seg0307.csv"), &mc1r1_dsp_model::seg0307::SEG_0307);
}

#[test]
// probe_pending
fn golden_seg0308() {
    replay(include_str!("../golden/seg0308.csv"), &mc1r1_dsp_model::seg0308::SEG_0308);
}

#[test]
// probe_pending
fn golden_seg0309() {
    replay(include_str!("../golden/seg0309.csv"), &mc1r1_dsp_model::seg0309::SEG_0309);
}

#[test]
// probe_pending
fn golden_seg0310() {
    replay(include_str!("../golden/seg0310.csv"), &mc1r1_dsp_model::seg0310::SEG_0310);
}

#[test]
// probe_pending
fn golden_seg0311() {
    replay(include_str!("../golden/seg0311.csv"), &mc1r1_dsp_model::seg0311::SEG_0311);
}

#[test]
// probe_pending
fn golden_seg0312() {
    replay(include_str!("../golden/seg0312.csv"), &mc1r1_dsp_model::seg0312::SEG_0312);
}

#[test]
// probe_pending
fn golden_seg0315() {
    replay(include_str!("../golden/seg0315.csv"), &mc1r1_dsp_model::seg0315::SEG_0315);
}

#[test]
// probe_pending
fn golden_seg0316() {
    replay(include_str!("../golden/seg0316.csv"), &mc1r1_dsp_model::seg0316::SEG_0316);
}

#[test]
// probe_pending
fn golden_seg0317() {
    replay(include_str!("../golden/seg0317.csv"), &mc1r1_dsp_model::seg0317::SEG_0317);
}

#[test]
// probe_pending
fn golden_seg0318() {
    replay(include_str!("../golden/seg0318.csv"), &mc1r1_dsp_model::seg0318::SEG_0318);
}

#[test]
// probe_pending
fn golden_seg0319() {
    replay(include_str!("../golden/seg0319.csv"), &mc1r1_dsp_model::seg0319::SEG_0319);
}

#[test]
// probe_pending
fn golden_seg0320() {
    replay(include_str!("../golden/seg0320.csv"), &mc1r1_dsp_model::seg0320::SEG_0320);
}

#[test]
// probe_pending
fn golden_seg0321() {
    replay(include_str!("../golden/seg0321.csv"), &mc1r1_dsp_model::seg0321::SEG_0321);
}

#[test]
// probe_pending
fn golden_seg0322() {
    replay(include_str!("../golden/seg0322.csv"), &mc1r1_dsp_model::seg0322::SEG_0322);
}

#[test]
// probe_pending
fn golden_seg0323() {
    replay(include_str!("../golden/seg0323.csv"), &mc1r1_dsp_model::seg0323::SEG_0323);
}

#[test]
// probe_pending
fn golden_seg0324() {
    replay(include_str!("../golden/seg0324.csv"), &mc1r1_dsp_model::seg0324::SEG_0324);
}

#[test]
// probe_pending
fn golden_seg0325() {
    replay(include_str!("../golden/seg0325.csv"), &mc1r1_dsp_model::seg0325::SEG_0325);
}

#[test]
// probe_pending
fn golden_seg0326() {
    replay(include_str!("../golden/seg0326.csv"), &mc1r1_dsp_model::seg0326::SEG_0326);
}

#[test]
// probe_pending
fn golden_seg0327() {
    replay(include_str!("../golden/seg0327.csv"), &mc1r1_dsp_model::seg0327::SEG_0327);
}

#[test]
// probe_pending
fn golden_seg0328() {
    replay(include_str!("../golden/seg0328.csv"), &mc1r1_dsp_model::seg0328::SEG_0328);
}

#[test]
// probe_pending
fn golden_seg0329() {
    replay(include_str!("../golden/seg0329.csv"), &mc1r1_dsp_model::seg0329::SEG_0329);
}

#[test]
// probe_pending
fn golden_seg0330() {
    replay(include_str!("../golden/seg0330.csv"), &mc1r1_dsp_model::seg0330::SEG_0330);
}

#[test]
// probe_pending
fn golden_seg0331() {
    replay(include_str!("../golden/seg0331.csv"), &mc1r1_dsp_model::seg0331::SEG_0331);
}

#[test]
// probe_pending
fn golden_seg0337() {
    replay(include_str!("../golden/seg0337.csv"), &mc1r1_dsp_model::seg0337::SEG_0337);
}

#[test]
// probe_pending
fn golden_seg0338() {
    replay(include_str!("../golden/seg0338.csv"), &mc1r1_dsp_model::seg0338::SEG_0338);
}

#[test]
// probe_pending
fn golden_seg0339() {
    replay(include_str!("../golden/seg0339.csv"), &mc1r1_dsp_model::seg0339::SEG_0339);
}

#[test]
// probe_pending
fn golden_seg0340() {
    replay(include_str!("../golden/seg0340.csv"), &mc1r1_dsp_model::seg0340::SEG_0340);
}

#[test]
// probe_pending
fn golden_seg0341() {
    replay(include_str!("../golden/seg0341.csv"), &mc1r1_dsp_model::seg0341::SEG_0341);
}

#[test]
// probe_pending
fn golden_seg0342() {
    replay(include_str!("../golden/seg0342.csv"), &mc1r1_dsp_model::seg0342::SEG_0342);
}

#[test]
// probe_pending
fn golden_seg0343() {
    replay(include_str!("../golden/seg0343.csv"), &mc1r1_dsp_model::seg0343::SEG_0343);
}

#[test]
// probe_pending
fn golden_seg0344() {
    replay(include_str!("../golden/seg0344.csv"), &mc1r1_dsp_model::seg0344::SEG_0344);
}

#[test]
// probe_pending
fn golden_seg0345() {
    replay(include_str!("../golden/seg0345.csv"), &mc1r1_dsp_model::seg0345::SEG_0345);
}

#[test]
// probe_pending
fn golden_seg0346() {
    replay(include_str!("../golden/seg0346.csv"), &mc1r1_dsp_model::seg0346::SEG_0346);
}

#[test]
// probe_pending
fn golden_seg0347() {
    replay(include_str!("../golden/seg0347.csv"), &mc1r1_dsp_model::seg0347::SEG_0347);
}

#[test]
// probe_pending
fn golden_seg0348() {
    replay(include_str!("../golden/seg0348.csv"), &mc1r1_dsp_model::seg0348::SEG_0348);
}

#[test]
// probe_pending
fn golden_seg0349() {
    replay(include_str!("../golden/seg0349.csv"), &mc1r1_dsp_model::seg0349::SEG_0349);
}

#[test]
// probe_pending
fn golden_seg0350() {
    replay(include_str!("../golden/seg0350.csv"), &mc1r1_dsp_model::seg0350::SEG_0350);
}

#[test]
// probe_pending
fn golden_seg0356() {
    replay(include_str!("../golden/seg0356.csv"), &mc1r1_dsp_model::seg0356::SEG_0356);
}

#[test]
// probe_pending
fn golden_seg0357() {
    replay(include_str!("../golden/seg0357.csv"), &mc1r1_dsp_model::seg0357::SEG_0357);
}

#[test]
// probe_pending
fn golden_seg0358() {
    replay(include_str!("../golden/seg0358.csv"), &mc1r1_dsp_model::seg0358::SEG_0358);
}

#[test]
// probe_pending
fn golden_seg0359() {
    replay(include_str!("../golden/seg0359.csv"), &mc1r1_dsp_model::seg0359::SEG_0359);
}

#[test]
// probe_pending
fn golden_seg0360() {
    replay(include_str!("../golden/seg0360.csv"), &mc1r1_dsp_model::seg0360::SEG_0360);
}

#[test]
// probe_pending
fn golden_seg0361() {
    replay(include_str!("../golden/seg0361.csv"), &mc1r1_dsp_model::seg0361::SEG_0361);
}

#[test]
// probe_pending
fn golden_seg0362() {
    replay(include_str!("../golden/seg0362.csv"), &mc1r1_dsp_model::seg0362::SEG_0362);
}

#[test]
// probe_pending
fn golden_seg0363() {
    replay(include_str!("../golden/seg0363.csv"), &mc1r1_dsp_model::seg0363::SEG_0363);
}

#[test]
// probe_pending
fn golden_seg0364() {
    replay(include_str!("../golden/seg0364.csv"), &mc1r1_dsp_model::seg0364::SEG_0364);
}

#[test]
// probe_pending
fn golden_seg0365() {
    replay(include_str!("../golden/seg0365.csv"), &mc1r1_dsp_model::seg0365::SEG_0365);
}

#[test]
// probe_pending
fn golden_seg0366() {
    replay(include_str!("../golden/seg0366.csv"), &mc1r1_dsp_model::seg0366::SEG_0366);
}

#[test]
// probe_pending
fn golden_seg0367() {
    replay(include_str!("../golden/seg0367.csv"), &mc1r1_dsp_model::seg0367::SEG_0367);
}

#[test]
// probe_pending
fn golden_seg0368() {
    replay(include_str!("../golden/seg0368.csv"), &mc1r1_dsp_model::seg0368::SEG_0368);
}

#[test]
// probe_pending
fn golden_seg0369() {
    replay(include_str!("../golden/seg0369.csv"), &mc1r1_dsp_model::seg0369::SEG_0369);
}

#[test]
// probe_clean
fn golden_seg0370() {
    replay(include_str!("../golden/seg0370.csv"), &mc1r1_dsp_model::seg0370::SEG_0370);
}

#[test]
// probe_clean
fn golden_seg0371() {
    replay(include_str!("../golden/seg0371.csv"), &mc1r1_dsp_model::seg0371::SEG_0371);
}

#[test]
// probe_clean
fn golden_seg0372() {
    replay(include_str!("../golden/seg0372.csv"), &mc1r1_dsp_model::seg0372::SEG_0372);
}

#[test]
// probe_clean
fn golden_seg0373() {
    replay(include_str!("../golden/seg0373.csv"), &mc1r1_dsp_model::seg0373::SEG_0373);
}

#[test]
// probe_clean
fn golden_seg0374() {
    replay(include_str!("../golden/seg0374.csv"), &mc1r1_dsp_model::seg0374::SEG_0374);
}

#[test]
// probe_clean
fn golden_seg0375() {
    replay(include_str!("../golden/seg0375.csv"), &mc1r1_dsp_model::seg0375::SEG_0375);
}

#[test]
// probe_clean
fn golden_seg0376() {
    replay(include_str!("../golden/seg0376.csv"), &mc1r1_dsp_model::seg0376::SEG_0376);
}

#[test]
// probe_clean
fn golden_seg0377() {
    replay(include_str!("../golden/seg0377.csv"), &mc1r1_dsp_model::seg0377::SEG_0377);
}

#[test]
// probe_clean
fn golden_seg0378() {
    replay(include_str!("../golden/seg0378.csv"), &mc1r1_dsp_model::seg0378::SEG_0378);
}

#[test]
// probe_clean
fn golden_seg0379() {
    replay(include_str!("../golden/seg0379.csv"), &mc1r1_dsp_model::seg0379::SEG_0379);
}

#[test]
// probe_clean
fn golden_seg0380() {
    replay(include_str!("../golden/seg0380.csv"), &mc1r1_dsp_model::seg0380::SEG_0380);
}

#[test]
// probe_clean
fn golden_seg0381() {
    replay(include_str!("../golden/seg0381.csv"), &mc1r1_dsp_model::seg0381::SEG_0381);
}

#[test]
// probe_clean
fn golden_seg0382() {
    replay(include_str!("../golden/seg0382.csv"), &mc1r1_dsp_model::seg0382::SEG_0382);
}

#[test]
// probe_clean
fn golden_seg0383() {
    replay(include_str!("../golden/seg0383.csv"), &mc1r1_dsp_model::seg0383::SEG_0383);
}

#[test]
// probe_clean
fn golden_seg0384() {
    replay(include_str!("../golden/seg0384.csv"), &mc1r1_dsp_model::seg0384::SEG_0384);
}

#[test]
// probe_clean
fn golden_seg0385() {
    replay(include_str!("../golden/seg0385.csv"), &mc1r1_dsp_model::seg0385::SEG_0385);
}

#[test]
// probe_clean
fn golden_seg0386() {
    replay(include_str!("../golden/seg0386.csv"), &mc1r1_dsp_model::seg0386::SEG_0386);
}

#[test]
// probe_clean
fn golden_seg0387() {
    replay(include_str!("../golden/seg0387.csv"), &mc1r1_dsp_model::seg0387::SEG_0387);
}

#[test]
// probe_clean
fn golden_seg0388() {
    replay(include_str!("../golden/seg0388.csv"), &mc1r1_dsp_model::seg0388::SEG_0388);
}

#[test]
// probe_clean
fn golden_seg0390() {
    replay(include_str!("../golden/seg0390.csv"), &mc1r1_dsp_model::seg0390::SEG_0390);
}

#[test]
// probe_clean
fn golden_seg0391() {
    replay(include_str!("../golden/seg0391.csv"), &mc1r1_dsp_model::seg0391::SEG_0391);
}

#[test]
// probe_clean
fn golden_seg0392() {
    replay(include_str!("../golden/seg0392.csv"), &mc1r1_dsp_model::seg0392::SEG_0392);
}

#[test]
// probe_clean
fn golden_seg0393() {
    replay(include_str!("../golden/seg0393.csv"), &mc1r1_dsp_model::seg0393::SEG_0393);
}

#[test]
// probe_clean
fn golden_seg0394() {
    replay(include_str!("../golden/seg0394.csv"), &mc1r1_dsp_model::seg0394::SEG_0394);
}

#[test]
// probe_clean
fn golden_seg0395() {
    replay(include_str!("../golden/seg0395.csv"), &mc1r1_dsp_model::seg0395::SEG_0395);
}

#[test]
// probe_clean
fn golden_seg0396() {
    replay(include_str!("../golden/seg0396.csv"), &mc1r1_dsp_model::seg0396::SEG_0396);
}

#[test]
// probe_clean
fn golden_seg0397() {
    replay(include_str!("../golden/seg0397.csv"), &mc1r1_dsp_model::seg0397::SEG_0397);
}

#[test]
// probe_clean
fn golden_seg0398() {
    replay(include_str!("../golden/seg0398.csv"), &mc1r1_dsp_model::seg0398::SEG_0398);
}

#[test]
// probe_clean
fn golden_seg0399() {
    replay(include_str!("../golden/seg0399.csv"), &mc1r1_dsp_model::seg0399::SEG_0399);
}

#[test]
// probe_clean
fn golden_seg0400() {
    replay(include_str!("../golden/seg0400.csv"), &mc1r1_dsp_model::seg0400::SEG_0400);
}

#[test]
// probe_clean
fn golden_seg0401() {
    replay(include_str!("../golden/seg0401.csv"), &mc1r1_dsp_model::seg0401::SEG_0401);
}

#[test]
// probe_clean
fn golden_seg0402() {
    replay(include_str!("../golden/seg0402.csv"), &mc1r1_dsp_model::seg0402::SEG_0402);
}

#[test]
// probe_clean
fn golden_seg0403() {
    replay(include_str!("../golden/seg0403.csv"), &mc1r1_dsp_model::seg0403::SEG_0403);
}

#[test]
// probe_clean
fn golden_seg0404() {
    replay(include_str!("../golden/seg0404.csv"), &mc1r1_dsp_model::seg0404::SEG_0404);
}

#[test]
// probe_clean
fn golden_seg0405() {
    replay(include_str!("../golden/seg0405.csv"), &mc1r1_dsp_model::seg0405::SEG_0405);
}

#[test]
// probe_clean
fn golden_seg0406() {
    replay(include_str!("../golden/seg0406.csv"), &mc1r1_dsp_model::seg0406::SEG_0406);
}

#[test]
// probe_clean
fn golden_seg0407() {
    replay(include_str!("../golden/seg0407.csv"), &mc1r1_dsp_model::seg0407::SEG_0407);
}

#[test]
// trusted
fn golden_seg0408() {
    replay(include_str!("../golden/seg0408.csv"), &mc1r1_dsp_model::seg0408::SEG_0408);
}

#[test]
// trusted
fn golden_seg0409() {
    replay(include_str!("../golden/seg0409.csv"), &mc1r1_dsp_model::seg0409::SEG_0409);
}

#[test]
// trusted
fn golden_seg0410() {
    replay(include_str!("../golden/seg0410.csv"), &mc1r1_dsp_model::seg0410::SEG_0410);
}

#[test]
// trusted
fn golden_seg0411() {
    replay(include_str!("../golden/seg0411.csv"), &mc1r1_dsp_model::seg0411::SEG_0411);
}

#[test]
// trusted
fn golden_seg0412() {
    replay(include_str!("../golden/seg0412.csv"), &mc1r1_dsp_model::seg0412::SEG_0412);
}

#[test]
// trusted
fn golden_seg0413() {
    replay(include_str!("../golden/seg0413.csv"), &mc1r1_dsp_model::seg0413::SEG_0413);
}

#[test]
// trusted
fn golden_seg0414() {
    replay(include_str!("../golden/seg0414.csv"), &mc1r1_dsp_model::seg0414::SEG_0414);
}

#[test]
// trusted
fn golden_seg0415() {
    replay(include_str!("../golden/seg0415.csv"), &mc1r1_dsp_model::seg0415::SEG_0415);
}

#[test]
// trusted
fn golden_seg0416() {
    replay(include_str!("../golden/seg0416.csv"), &mc1r1_dsp_model::seg0416::SEG_0416);
}

#[test]
// trusted
fn golden_seg0417() {
    replay(include_str!("../golden/seg0417.csv"), &mc1r1_dsp_model::seg0417::SEG_0417);
}

#[test]
// trusted
fn golden_seg0418() {
    replay(include_str!("../golden/seg0418.csv"), &mc1r1_dsp_model::seg0418::SEG_0418);
}

#[test]
// trusted
fn golden_seg0419() {
    replay(include_str!("../golden/seg0419.csv"), &mc1r1_dsp_model::seg0419::SEG_0419);
}

#[test]
// trusted
fn golden_seg0420() {
    replay(include_str!("../golden/seg0420.csv"), &mc1r1_dsp_model::seg0420::SEG_0420);
}

#[test]
// trusted
fn golden_seg0421() {
    replay(include_str!("../golden/seg0421.csv"), &mc1r1_dsp_model::seg0421::SEG_0421);
}

#[test]
// trusted
fn golden_seg0422() {
    replay(include_str!("../golden/seg0422.csv"), &mc1r1_dsp_model::seg0422::SEG_0422);
}

#[test]
// trusted
fn golden_seg0423() {
    replay(include_str!("../golden/seg0423.csv"), &mc1r1_dsp_model::seg0423::SEG_0423);
}

#[test]
// trusted
fn golden_seg0424() {
    replay(include_str!("../golden/seg0424.csv"), &mc1r1_dsp_model::seg0424::SEG_0424);
}

#[test]
// trusted
fn golden_seg0425() {
    replay(include_str!("../golden/seg0425.csv"), &mc1r1_dsp_model::seg0425::SEG_0425);
}

#[test]
// trusted
fn golden_seg0426() {
    replay(include_str!("../golden/seg0426.csv"), &mc1r1_dsp_model::seg0426::SEG_0426);
}

#[test]
// trusted
fn golden_seg0427() {
    replay(include_str!("../golden/seg0427.csv"), &mc1r1_dsp_model::seg0427::SEG_0427);
}

#[test]
// trusted
fn golden_seg0428() {
    replay(include_str!("../golden/seg0428.csv"), &mc1r1_dsp_model::seg0428::SEG_0428);
}

#[test]
// trusted
fn golden_seg0429() {
    replay(include_str!("../golden/seg0429.csv"), &mc1r1_dsp_model::seg0429::SEG_0429);
}

#[test]
// trusted
fn golden_seg0430() {
    replay(include_str!("../golden/seg0430.csv"), &mc1r1_dsp_model::seg0430::SEG_0430);
}

#[test]
// trusted
fn golden_seg0431() {
    replay(include_str!("../golden/seg0431.csv"), &mc1r1_dsp_model::seg0431::SEG_0431);
}

#[test]
// trusted
fn golden_seg0432() {
    replay(include_str!("../golden/seg0432.csv"), &mc1r1_dsp_model::seg0432::SEG_0432);
}

#[test]
// trusted
fn golden_seg0433() {
    replay(include_str!("../golden/seg0433.csv"), &mc1r1_dsp_model::seg0433::SEG_0433);
}

#[test]
// trusted
fn golden_seg0434() {
    replay(include_str!("../golden/seg0434.csv"), &mc1r1_dsp_model::seg0434::SEG_0434);
}

#[test]
// trusted
fn golden_seg0435() {
    replay(include_str!("../golden/seg0435.csv"), &mc1r1_dsp_model::seg0435::SEG_0435);
}

#[test]
// trusted
fn golden_seg0436() {
    replay(include_str!("../golden/seg0436.csv"), &mc1r1_dsp_model::seg0436::SEG_0436);
}

#[test]
// trusted
fn golden_seg0437() {
    replay(include_str!("../golden/seg0437.csv"), &mc1r1_dsp_model::seg0437::SEG_0437);
}

#[test]
// trusted
fn golden_seg0438() {
    replay(include_str!("../golden/seg0438.csv"), &mc1r1_dsp_model::seg0438::SEG_0438);
}

#[test]
// trusted
fn golden_seg0439() {
    replay(include_str!("../golden/seg0439.csv"), &mc1r1_dsp_model::seg0439::SEG_0439);
}

#[test]
// trusted
fn golden_seg0440() {
    replay(include_str!("../golden/seg0440.csv"), &mc1r1_dsp_model::seg0440::SEG_0440);
}

#[test]
// trusted
fn golden_seg0441() {
    replay(include_str!("../golden/seg0441.csv"), &mc1r1_dsp_model::seg0441::SEG_0441);
}

#[test]
// trusted
fn golden_seg0442() {
    replay(include_str!("../golden/seg0442.csv"), &mc1r1_dsp_model::seg0442::SEG_0442);
}

#[test]
// trusted
fn golden_seg0443() {
    replay(include_str!("../golden/seg0443.csv"), &mc1r1_dsp_model::seg0443::SEG_0443);
}

#[test]
// trusted
fn golden_seg0444() {
    replay(include_str!("../golden/seg0444.csv"), &mc1r1_dsp_model::seg0444::SEG_0444);
}

#[test]
// trusted
fn golden_seg0445() {
    replay(include_str!("../golden/seg0445.csv"), &mc1r1_dsp_model::seg0445::SEG_0445);
}

#[test]
// trusted
fn golden_seg0446() {
    replay(include_str!("../golden/seg0446.csv"), &mc1r1_dsp_model::seg0446::SEG_0446);
}

#[test]
// trusted
fn golden_seg0447() {
    replay(include_str!("../golden/seg0447.csv"), &mc1r1_dsp_model::seg0447::SEG_0447);
}

#[test]
// trusted
fn golden_seg0448() {
    replay(include_str!("../golden/seg0448.csv"), &mc1r1_dsp_model::seg0448::SEG_0448);
}

#[test]
// trusted
fn golden_seg0449() {
    replay(include_str!("../golden/seg0449.csv"), &mc1r1_dsp_model::seg0449::SEG_0449);
}

#[test]
// trusted
fn golden_seg0450() {
    replay(include_str!("../golden/seg0450.csv"), &mc1r1_dsp_model::seg0450::SEG_0450);
}

#[test]
// trusted
fn golden_seg0451() {
    replay(include_str!("../golden/seg0451.csv"), &mc1r1_dsp_model::seg0451::SEG_0451);
}

#[test]
// trusted
fn golden_seg0452() {
    replay(include_str!("../golden/seg0452.csv"), &mc1r1_dsp_model::seg0452::SEG_0452);
}

#[test]
// trusted
fn golden_seg0453() {
    replay(include_str!("../golden/seg0453.csv"), &mc1r1_dsp_model::seg0453::SEG_0453);
}

#[test]
// trusted
fn golden_seg0454() {
    replay(include_str!("../golden/seg0454.csv"), &mc1r1_dsp_model::seg0454::SEG_0454);
}

#[test]
// trusted
fn golden_seg0455() {
    replay(include_str!("../golden/seg0455.csv"), &mc1r1_dsp_model::seg0455::SEG_0455);
}

#[test]
// trusted
fn golden_seg0456() {
    replay(include_str!("../golden/seg0456.csv"), &mc1r1_dsp_model::seg0456::SEG_0456);
}

#[test]
// trusted
fn golden_seg0457() {
    replay(include_str!("../golden/seg0457.csv"), &mc1r1_dsp_model::seg0457::SEG_0457);
}

#[test]
// trusted
fn golden_seg0458() {
    replay(include_str!("../golden/seg0458.csv"), &mc1r1_dsp_model::seg0458::SEG_0458);
}

#[test]
// trusted
fn golden_seg0459() {
    replay(include_str!("../golden/seg0459.csv"), &mc1r1_dsp_model::seg0459::SEG_0459);
}

#[test]
// trusted
fn golden_seg0460() {
    replay(include_str!("../golden/seg0460.csv"), &mc1r1_dsp_model::seg0460::SEG_0460);
}

#[test]
// trusted
fn golden_seg0461() {
    replay(include_str!("../golden/seg0461.csv"), &mc1r1_dsp_model::seg0461::SEG_0461);
}

#[test]
// trusted
fn golden_seg0462() {
    replay(include_str!("../golden/seg0462.csv"), &mc1r1_dsp_model::seg0462::SEG_0462);
}

#[test]
// trusted
fn golden_seg0463() {
    replay(include_str!("../golden/seg0463.csv"), &mc1r1_dsp_model::seg0463::SEG_0463);
}

#[test]
// trusted
fn golden_seg0464() {
    replay(include_str!("../golden/seg0464.csv"), &mc1r1_dsp_model::seg0464::SEG_0464);
}

#[test]
// probe_pending
fn golden_seg0467() {
    replay(include_str!("../golden/seg0467.csv"), &mc1r1_dsp_model::seg0467::SEG_0467);
}

#[test]
// probe_pending
fn golden_seg0468() {
    replay(include_str!("../golden/seg0468.csv"), &mc1r1_dsp_model::seg0468::SEG_0468);
}

#[test]
// probe_pending
fn golden_seg0469() {
    replay(include_str!("../golden/seg0469.csv"), &mc1r1_dsp_model::seg0469::SEG_0469);
}

#[test]
// probe_pending
fn golden_seg0470() {
    replay(include_str!("../golden/seg0470.csv"), &mc1r1_dsp_model::seg0470::SEG_0470);
}

#[test]
// probe_pending
fn golden_seg0471() {
    replay(include_str!("../golden/seg0471.csv"), &mc1r1_dsp_model::seg0471::SEG_0471);
}

#[test]
// probe_pending
fn golden_seg0472() {
    replay(include_str!("../golden/seg0472.csv"), &mc1r1_dsp_model::seg0472::SEG_0472);
}

#[test]
// probe_pending
fn golden_seg0473() {
    replay(include_str!("../golden/seg0473.csv"), &mc1r1_dsp_model::seg0473::SEG_0473);
}

#[test]
// probe_pending
fn golden_seg0474() {
    replay(include_str!("../golden/seg0474.csv"), &mc1r1_dsp_model::seg0474::SEG_0474);
}

#[test]
// probe_pending
fn golden_seg0475() {
    replay(include_str!("../golden/seg0475.csv"), &mc1r1_dsp_model::seg0475::SEG_0475);
}

#[test]
// probe_pending
fn golden_seg0476() {
    replay(include_str!("../golden/seg0476.csv"), &mc1r1_dsp_model::seg0476::SEG_0476);
}

#[test]
// probe_pending
fn golden_seg0477() {
    replay(include_str!("../golden/seg0477.csv"), &mc1r1_dsp_model::seg0477::SEG_0477);
}

#[test]
// probe_pending
fn golden_seg0478() {
    replay(include_str!("../golden/seg0478.csv"), &mc1r1_dsp_model::seg0478::SEG_0478);
}

#[test]
// probe_pending
fn golden_seg0479() {
    replay(include_str!("../golden/seg0479.csv"), &mc1r1_dsp_model::seg0479::SEG_0479);
}

#[test]
// probe_pending
fn golden_seg0480() {
    replay(include_str!("../golden/seg0480.csv"), &mc1r1_dsp_model::seg0480::SEG_0480);
}

#[test]
// probe_pending
fn golden_seg0481() {
    replay(include_str!("../golden/seg0481.csv"), &mc1r1_dsp_model::seg0481::SEG_0481);
}

#[test]
// probe_pending
fn golden_seg0482() {
    replay(include_str!("../golden/seg0482.csv"), &mc1r1_dsp_model::seg0482::SEG_0482);
}

#[test]
// probe_pending
fn golden_seg0483() {
    replay(include_str!("../golden/seg0483.csv"), &mc1r1_dsp_model::seg0483::SEG_0483);
}

#[test]
// trusted
fn golden_seg0486() {
    replay(include_str!("../golden/seg0486.csv"), &mc1r1_dsp_model::seg0486::SEG_0486);
}

#[test]
// trusted
fn golden_seg0487() {
    replay(include_str!("../golden/seg0487.csv"), &mc1r1_dsp_model::seg0487::SEG_0487);
}

#[test]
// trusted
fn golden_seg0488() {
    replay(include_str!("../golden/seg0488.csv"), &mc1r1_dsp_model::seg0488::SEG_0488);
}

#[test]
// trusted
fn golden_seg0489() {
    replay(include_str!("../golden/seg0489.csv"), &mc1r1_dsp_model::seg0489::SEG_0489);
}

#[test]
// trusted
fn golden_seg0490() {
    replay(include_str!("../golden/seg0490.csv"), &mc1r1_dsp_model::seg0490::SEG_0490);
}

#[test]
// trusted
fn golden_seg0491() {
    replay(include_str!("../golden/seg0491.csv"), &mc1r1_dsp_model::seg0491::SEG_0491);
}

#[test]
// trusted
fn golden_seg0492() {
    replay(include_str!("../golden/seg0492.csv"), &mc1r1_dsp_model::seg0492::SEG_0492);
}

#[test]
// trusted
fn golden_seg0493() {
    replay(include_str!("../golden/seg0493.csv"), &mc1r1_dsp_model::seg0493::SEG_0493);
}

#[test]
// trusted
fn golden_seg0494() {
    replay(include_str!("../golden/seg0494.csv"), &mc1r1_dsp_model::seg0494::SEG_0494);
}

#[test]
// trusted
fn golden_seg0495() {
    replay(include_str!("../golden/seg0495.csv"), &mc1r1_dsp_model::seg0495::SEG_0495);
}

#[test]
// trusted
fn golden_seg0496() {
    replay(include_str!("../golden/seg0496.csv"), &mc1r1_dsp_model::seg0496::SEG_0496);
}

#[test]
// trusted
fn golden_seg0497() {
    replay(include_str!("../golden/seg0497.csv"), &mc1r1_dsp_model::seg0497::SEG_0497);
}

#[test]
// trusted
fn golden_seg0498() {
    replay(include_str!("../golden/seg0498.csv"), &mc1r1_dsp_model::seg0498::SEG_0498);
}

#[test]
// trusted
fn golden_seg0499() {
    replay(include_str!("../golden/seg0499.csv"), &mc1r1_dsp_model::seg0499::SEG_0499);
}

#[test]
// trusted
fn golden_seg0500() {
    replay(include_str!("../golden/seg0500.csv"), &mc1r1_dsp_model::seg0500::SEG_0500);
}

#[test]
// trusted
fn golden_seg0501() {
    replay(include_str!("../golden/seg0501.csv"), &mc1r1_dsp_model::seg0501::SEG_0501);
}

#[test]
// trusted
fn golden_seg0502() {
    replay(include_str!("../golden/seg0502.csv"), &mc1r1_dsp_model::seg0502::SEG_0502);
}

#[test]
// probe_pending
fn golden_seg0508() {
    replay(include_str!("../golden/seg0508.csv"), &mc1r1_dsp_model::seg0508::SEG_0508);
}

#[test]
// probe_pending
fn golden_seg0509() {
    replay(include_str!("../golden/seg0509.csv"), &mc1r1_dsp_model::seg0509::SEG_0509);
}

#[test]
// probe_pending
fn golden_seg0510() {
    replay(include_str!("../golden/seg0510.csv"), &mc1r1_dsp_model::seg0510::SEG_0510);
}

#[test]
// probe_pending
fn golden_seg0511() {
    replay(include_str!("../golden/seg0511.csv"), &mc1r1_dsp_model::seg0511::SEG_0511);
}

#[test]
// probe_pending
fn golden_seg0512() {
    replay(include_str!("../golden/seg0512.csv"), &mc1r1_dsp_model::seg0512::SEG_0512);
}

#[test]
// probe_pending
fn golden_seg0513() {
    replay(include_str!("../golden/seg0513.csv"), &mc1r1_dsp_model::seg0513::SEG_0513);
}

#[test]
// probe_pending
fn golden_seg0514() {
    replay(include_str!("../golden/seg0514.csv"), &mc1r1_dsp_model::seg0514::SEG_0514);
}

#[test]
// probe_pending
fn golden_seg0515() {
    replay(include_str!("../golden/seg0515.csv"), &mc1r1_dsp_model::seg0515::SEG_0515);
}

#[test]
// probe_pending
fn golden_seg0516() {
    replay(include_str!("../golden/seg0516.csv"), &mc1r1_dsp_model::seg0516::SEG_0516);
}

#[test]
// probe_pending
fn golden_seg0517() {
    replay(include_str!("../golden/seg0517.csv"), &mc1r1_dsp_model::seg0517::SEG_0517);
}

#[test]
// probe_pending
fn golden_seg0518() {
    replay(include_str!("../golden/seg0518.csv"), &mc1r1_dsp_model::seg0518::SEG_0518);
}

#[test]
// probe_pending
fn golden_seg0519() {
    replay(include_str!("../golden/seg0519.csv"), &mc1r1_dsp_model::seg0519::SEG_0519);
}

#[test]
// probe_pending
fn golden_seg0520() {
    replay(include_str!("../golden/seg0520.csv"), &mc1r1_dsp_model::seg0520::SEG_0520);
}

#[test]
// probe_pending
fn golden_seg0521() {
    replay(include_str!("../golden/seg0521.csv"), &mc1r1_dsp_model::seg0521::SEG_0521);
}

#[test]
// probe_pending
fn golden_seg0522() {
    replay(include_str!("../golden/seg0522.csv"), &mc1r1_dsp_model::seg0522::SEG_0522);
}

#[test]
// probe_pending
fn golden_seg0523() {
    replay(include_str!("../golden/seg0523.csv"), &mc1r1_dsp_model::seg0523::SEG_0523);
}

#[test]
// probe_pending
fn golden_seg0524() {
    replay(include_str!("../golden/seg0524.csv"), &mc1r1_dsp_model::seg0524::SEG_0524);
}

#[test]
// probe_pending
fn golden_seg0525() {
    replay(include_str!("../golden/seg0525.csv"), &mc1r1_dsp_model::seg0525::SEG_0525);
}

#[test]
// probe_pending
fn golden_seg0526() {
    replay(include_str!("../golden/seg0526.csv"), &mc1r1_dsp_model::seg0526::SEG_0526);
}

#[test]
// probe_pending
fn golden_seg0527() {
    replay(include_str!("../golden/seg0527.csv"), &mc1r1_dsp_model::seg0527::SEG_0527);
}

#[test]
// probe_pending
fn golden_seg0528() {
    replay(include_str!("../golden/seg0528.csv"), &mc1r1_dsp_model::seg0528::SEG_0528);
}

#[test]
// probe_pending
fn golden_seg0529() {
    replay(include_str!("../golden/seg0529.csv"), &mc1r1_dsp_model::seg0529::SEG_0529);
}

#[test]
// probe_pending
fn golden_seg0530() {
    replay(include_str!("../golden/seg0530.csv"), &mc1r1_dsp_model::seg0530::SEG_0530);
}

#[test]
// probe_pending
fn golden_seg0531() {
    replay(include_str!("../golden/seg0531.csv"), &mc1r1_dsp_model::seg0531::SEG_0531);
}

#[test]
// probe_pending
fn golden_seg0532() {
    replay(include_str!("../golden/seg0532.csv"), &mc1r1_dsp_model::seg0532::SEG_0532);
}

#[test]
// probe_pending
fn golden_seg0533() {
    replay(include_str!("../golden/seg0533.csv"), &mc1r1_dsp_model::seg0533::SEG_0533);
}

#[test]
// probe_pending
fn golden_seg0534() {
    replay(include_str!("../golden/seg0534.csv"), &mc1r1_dsp_model::seg0534::SEG_0534);
}

#[test]
// probe_pending
fn golden_seg0535() {
    replay(include_str!("../golden/seg0535.csv"), &mc1r1_dsp_model::seg0535::SEG_0535);
}

#[test]
// probe_pending
fn golden_seg0536() {
    replay(include_str!("../golden/seg0536.csv"), &mc1r1_dsp_model::seg0536::SEG_0536);
}

#[test]
// probe_pending
fn golden_seg0537() {
    replay(include_str!("../golden/seg0537.csv"), &mc1r1_dsp_model::seg0537::SEG_0537);
}

#[test]
// probe_pending
fn golden_seg0538() {
    replay(include_str!("../golden/seg0538.csv"), &mc1r1_dsp_model::seg0538::SEG_0538);
}

#[test]
// probe_pending
fn golden_seg0539() {
    replay(include_str!("../golden/seg0539.csv"), &mc1r1_dsp_model::seg0539::SEG_0539);
}

#[test]
// probe_pending
fn golden_seg0540() {
    replay(include_str!("../golden/seg0540.csv"), &mc1r1_dsp_model::seg0540::SEG_0540);
}

#[test]
// trusted
fn golden_seg0541() {
    replay(include_str!("../golden/seg0541.csv"), &mc1r1_dsp_model::seg0541::SEG_0541);
}

#[test]
// trusted
fn golden_seg0542() {
    replay(include_str!("../golden/seg0542.csv"), &mc1r1_dsp_model::seg0542::SEG_0542);
}

#[test]
// trusted
fn golden_seg0543() {
    replay(include_str!("../golden/seg0543.csv"), &mc1r1_dsp_model::seg0543::SEG_0543);
}

#[test]
// trusted
fn golden_seg0544() {
    replay(include_str!("../golden/seg0544.csv"), &mc1r1_dsp_model::seg0544::SEG_0544);
}

#[test]
// trusted
fn golden_seg0545() {
    replay(include_str!("../golden/seg0545.csv"), &mc1r1_dsp_model::seg0545::SEG_0545);
}

#[test]
// trusted
fn golden_seg0546() {
    replay(include_str!("../golden/seg0546.csv"), &mc1r1_dsp_model::seg0546::SEG_0546);
}

#[test]
// trusted
fn golden_seg0547() {
    replay(include_str!("../golden/seg0547.csv"), &mc1r1_dsp_model::seg0547::SEG_0547);
}

#[test]
// trusted
fn golden_seg0548() {
    replay(include_str!("../golden/seg0548.csv"), &mc1r1_dsp_model::seg0548::SEG_0548);
}

#[test]
// trusted
fn golden_seg0549() {
    replay(include_str!("../golden/seg0549.csv"), &mc1r1_dsp_model::seg0549::SEG_0549);
}

#[test]
// trusted
fn golden_seg0550() {
    replay(include_str!("../golden/seg0550.csv"), &mc1r1_dsp_model::seg0550::SEG_0550);
}

#[test]
// trusted
fn golden_seg0551() {
    replay(include_str!("../golden/seg0551.csv"), &mc1r1_dsp_model::seg0551::SEG_0551);
}

#[test]
// trusted
fn golden_seg0552() {
    replay(include_str!("../golden/seg0552.csv"), &mc1r1_dsp_model::seg0552::SEG_0552);
}

#[test]
// trusted
fn golden_seg0553() {
    replay(include_str!("../golden/seg0553.csv"), &mc1r1_dsp_model::seg0553::SEG_0553);
}

#[test]
// trusted
fn golden_seg0554() {
    replay(include_str!("../golden/seg0554.csv"), &mc1r1_dsp_model::seg0554::SEG_0554);
}

#[test]
// trusted
fn golden_seg0555() {
    replay(include_str!("../golden/seg0555.csv"), &mc1r1_dsp_model::seg0555::SEG_0555);
}

#[test]
// trusted
fn golden_seg0556() {
    replay(include_str!("../golden/seg0556.csv"), &mc1r1_dsp_model::seg0556::SEG_0556);
}

#[test]
// trusted
fn golden_seg0557() {
    replay(include_str!("../golden/seg0557.csv"), &mc1r1_dsp_model::seg0557::SEG_0557);
}

#[test]
// trusted
fn golden_seg0558() {
    replay(include_str!("../golden/seg0558.csv"), &mc1r1_dsp_model::seg0558::SEG_0558);
}

#[test]
// probe_pending
fn golden_seg0564() {
    replay(include_str!("../golden/seg0564.csv"), &mc1r1_dsp_model::seg0564::SEG_0564);
}

#[test]
// probe_pending
fn golden_seg0565() {
    replay(include_str!("../golden/seg0565.csv"), &mc1r1_dsp_model::seg0565::SEG_0565);
}

#[test]
// probe_pending
fn golden_seg0566() {
    replay(include_str!("../golden/seg0566.csv"), &mc1r1_dsp_model::seg0566::SEG_0566);
}

#[test]
// probe_pending
fn golden_seg0567() {
    replay(include_str!("../golden/seg0567.csv"), &mc1r1_dsp_model::seg0567::SEG_0567);
}

#[test]
// probe_pending
fn golden_seg0568() {
    replay(include_str!("../golden/seg0568.csv"), &mc1r1_dsp_model::seg0568::SEG_0568);
}

#[test]
// probe_pending
fn golden_seg0569() {
    replay(include_str!("../golden/seg0569.csv"), &mc1r1_dsp_model::seg0569::SEG_0569);
}

#[test]
// probe_pending
fn golden_seg0570() {
    replay(include_str!("../golden/seg0570.csv"), &mc1r1_dsp_model::seg0570::SEG_0570);
}

#[test]
// probe_pending
fn golden_seg0571() {
    replay(include_str!("../golden/seg0571.csv"), &mc1r1_dsp_model::seg0571::SEG_0571);
}

#[test]
// probe_pending
fn golden_seg0572() {
    replay(include_str!("../golden/seg0572.csv"), &mc1r1_dsp_model::seg0572::SEG_0572);
}

#[test]
// probe_pending
fn golden_seg0573() {
    replay(include_str!("../golden/seg0573.csv"), &mc1r1_dsp_model::seg0573::SEG_0573);
}

#[test]
// probe_pending
fn golden_seg0574() {
    replay(include_str!("../golden/seg0574.csv"), &mc1r1_dsp_model::seg0574::SEG_0574);
}

#[test]
// probe_pending
fn golden_seg0575() {
    replay(include_str!("../golden/seg0575.csv"), &mc1r1_dsp_model::seg0575::SEG_0575);
}

#[test]
// probe_pending
fn golden_seg0576() {
    replay(include_str!("../golden/seg0576.csv"), &mc1r1_dsp_model::seg0576::SEG_0576);
}

#[test]
// probe_pending
fn golden_seg0577() {
    replay(include_str!("../golden/seg0577.csv"), &mc1r1_dsp_model::seg0577::SEG_0577);
}

#[test]
// probe_pending
fn golden_seg0578() {
    replay(include_str!("../golden/seg0578.csv"), &mc1r1_dsp_model::seg0578::SEG_0578);
}

#[test]
// trusted
fn golden_seg0579() {
    replay(include_str!("../golden/seg0579.csv"), &mc1r1_dsp_model::seg0579::SEG_0579);
}

#[test]
// trusted
fn golden_seg0580() {
    replay(include_str!("../golden/seg0580.csv"), &mc1r1_dsp_model::seg0580::SEG_0580);
}

#[test]
// trusted
fn golden_seg0581() {
    replay(include_str!("../golden/seg0581.csv"), &mc1r1_dsp_model::seg0581::SEG_0581);
}

#[test]
// trusted
fn golden_seg0582() {
    replay(include_str!("../golden/seg0582.csv"), &mc1r1_dsp_model::seg0582::SEG_0582);
}

#[test]
// trusted
fn golden_seg0583() {
    replay(include_str!("../golden/seg0583.csv"), &mc1r1_dsp_model::seg0583::SEG_0583);
}

#[test]
// trusted
fn golden_seg0584() {
    replay(include_str!("../golden/seg0584.csv"), &mc1r1_dsp_model::seg0584::SEG_0584);
}

#[test]
// trusted
fn golden_seg0585() {
    replay(include_str!("../golden/seg0585.csv"), &mc1r1_dsp_model::seg0585::SEG_0585);
}

#[test]
// trusted
fn golden_seg0586() {
    replay(include_str!("../golden/seg0586.csv"), &mc1r1_dsp_model::seg0586::SEG_0586);
}

#[test]
// trusted
fn golden_seg0587() {
    replay(include_str!("../golden/seg0587.csv"), &mc1r1_dsp_model::seg0587::SEG_0587);
}

#[test]
// trusted
fn golden_seg0588() {
    replay(include_str!("../golden/seg0588.csv"), &mc1r1_dsp_model::seg0588::SEG_0588);
}

#[test]
// trusted
fn golden_seg0589() {
    replay(include_str!("../golden/seg0589.csv"), &mc1r1_dsp_model::seg0589::SEG_0589);
}

#[test]
// trusted
fn golden_seg0591() {
    replay(include_str!("../golden/seg0591.csv"), &mc1r1_dsp_model::seg0591::SEG_0591);
}

#[test]
// trusted
fn golden_seg0592() {
    replay(include_str!("../golden/seg0592.csv"), &mc1r1_dsp_model::seg0592::SEG_0592);
}

#[test]
// trusted
fn golden_seg0593() {
    replay(include_str!("../golden/seg0593.csv"), &mc1r1_dsp_model::seg0593::SEG_0593);
}

#[test]
// trusted
fn golden_seg0594() {
    replay(include_str!("../golden/seg0594.csv"), &mc1r1_dsp_model::seg0594::SEG_0594);
}

#[test]
// trusted
fn golden_seg0595() {
    replay(include_str!("../golden/seg0595.csv"), &mc1r1_dsp_model::seg0595::SEG_0595);
}

#[test]
// trusted
fn golden_seg0596() {
    replay(include_str!("../golden/seg0596.csv"), &mc1r1_dsp_model::seg0596::SEG_0596);
}

#[test]
// trusted
fn golden_seg0597() {
    replay(include_str!("../golden/seg0597.csv"), &mc1r1_dsp_model::seg0597::SEG_0597);
}

#[test]
// probe_clean
fn golden_seg0601() {
    replay(include_str!("../golden/seg0601.csv"), &mc1r1_dsp_model::seg0601::SEG_0601);
}

#[test]
// probe_clean
fn golden_seg0602() {
    replay(include_str!("../golden/seg0602.csv"), &mc1r1_dsp_model::seg0602::SEG_0602);
}

#[test]
// probe_clean
fn golden_seg0603() {
    replay(include_str!("../golden/seg0603.csv"), &mc1r1_dsp_model::seg0603::SEG_0603);
}

#[test]
// probe_clean
fn golden_seg0604() {
    replay(include_str!("../golden/seg0604.csv"), &mc1r1_dsp_model::seg0604::SEG_0604);
}

#[test]
// probe_clean
fn golden_seg0605() {
    replay(include_str!("../golden/seg0605.csv"), &mc1r1_dsp_model::seg0605::SEG_0605);
}

#[test]
// probe_clean
fn golden_seg0606() {
    replay(include_str!("../golden/seg0606.csv"), &mc1r1_dsp_model::seg0606::SEG_0606);
}

#[test]
// probe_clean
fn golden_seg0607() {
    replay(include_str!("../golden/seg0607.csv"), &mc1r1_dsp_model::seg0607::SEG_0607);
}

#[test]
// probe_clean
fn golden_seg0608() {
    replay(include_str!("../golden/seg0608.csv"), &mc1r1_dsp_model::seg0608::SEG_0608);
}

#[test]
// probe_clean
fn golden_seg0609() {
    replay(include_str!("../golden/seg0609.csv"), &mc1r1_dsp_model::seg0609::SEG_0609);
}

#[test]
// probe_clean
fn golden_seg0610() {
    replay(include_str!("../golden/seg0610.csv"), &mc1r1_dsp_model::seg0610::SEG_0610);
}

#[test]
// probe_clean
fn golden_seg0611() {
    replay(include_str!("../golden/seg0611.csv"), &mc1r1_dsp_model::seg0611::SEG_0611);
}

#[test]
// probe_clean
fn golden_seg0612() {
    replay(include_str!("../golden/seg0612.csv"), &mc1r1_dsp_model::seg0612::SEG_0612);
}

#[test]
// probe_clean
fn golden_seg0613() {
    replay(include_str!("../golden/seg0613.csv"), &mc1r1_dsp_model::seg0613::SEG_0613);
}

#[test]
// probe_clean
fn golden_seg0614() {
    replay(include_str!("../golden/seg0614.csv"), &mc1r1_dsp_model::seg0614::SEG_0614);
}

#[test]
// probe_clean
fn golden_seg0615() {
    replay(include_str!("../golden/seg0615.csv"), &mc1r1_dsp_model::seg0615::SEG_0615);
}

#[test]
// probe_clean
fn golden_seg0616() {
    replay(include_str!("../golden/seg0616.csv"), &mc1r1_dsp_model::seg0616::SEG_0616);
}

#[test]
// probe_pending
fn golden_seg0619() {
    replay(include_str!("../golden/seg0619.csv"), &mc1r1_dsp_model::seg0619::SEG_0619);
}

#[test]
// probe_pending
fn golden_seg0620() {
    replay(include_str!("../golden/seg0620.csv"), &mc1r1_dsp_model::seg0620::SEG_0620);
}

#[test]
// probe_pending
fn golden_seg0621() {
    replay(include_str!("../golden/seg0621.csv"), &mc1r1_dsp_model::seg0621::SEG_0621);
}

#[test]
// probe_pending
fn golden_seg0622() {
    replay(include_str!("../golden/seg0622.csv"), &mc1r1_dsp_model::seg0622::SEG_0622);
}

#[test]
// probe_pending
fn golden_seg0623() {
    replay(include_str!("../golden/seg0623.csv"), &mc1r1_dsp_model::seg0623::SEG_0623);
}

#[test]
// probe_pending
fn golden_seg0624() {
    replay(include_str!("../golden/seg0624.csv"), &mc1r1_dsp_model::seg0624::SEG_0624);
}

#[test]
// probe_pending
fn golden_seg0625() {
    replay(include_str!("../golden/seg0625.csv"), &mc1r1_dsp_model::seg0625::SEG_0625);
}

#[test]
// probe_pending
fn golden_seg0626() {
    replay(include_str!("../golden/seg0626.csv"), &mc1r1_dsp_model::seg0626::SEG_0626);
}

#[test]
// probe_pending
fn golden_seg0627() {
    replay(include_str!("../golden/seg0627.csv"), &mc1r1_dsp_model::seg0627::SEG_0627);
}

#[test]
// probe_pending
fn golden_seg0628() {
    replay(include_str!("../golden/seg0628.csv"), &mc1r1_dsp_model::seg0628::SEG_0628);
}

#[test]
// probe_pending
fn golden_seg0629() {
    replay(include_str!("../golden/seg0629.csv"), &mc1r1_dsp_model::seg0629::SEG_0629);
}

#[test]
// probe_pending
fn golden_seg0630() {
    replay(include_str!("../golden/seg0630.csv"), &mc1r1_dsp_model::seg0630::SEG_0630);
}

#[test]
// probe_pending
fn golden_seg0631() {
    replay(include_str!("../golden/seg0631.csv"), &mc1r1_dsp_model::seg0631::SEG_0631);
}

#[test]
// probe_pending
fn golden_seg0632() {
    replay(include_str!("../golden/seg0632.csv"), &mc1r1_dsp_model::seg0632::SEG_0632);
}

#[test]
// probe_pending
fn golden_seg0633() {
    replay(include_str!("../golden/seg0633.csv"), &mc1r1_dsp_model::seg0633::SEG_0633);
}

#[test]
// probe_pending
fn golden_seg0634() {
    replay(include_str!("../golden/seg0634.csv"), &mc1r1_dsp_model::seg0634::SEG_0634);
}

#[test]
// probe_pending
fn golden_seg0635() {
    replay(include_str!("../golden/seg0635.csv"), &mc1r1_dsp_model::seg0635::SEG_0635);
}

#[test]
// trusted
fn golden_seg0636() {
    replay(include_str!("../golden/seg0636.csv"), &mc1r1_dsp_model::seg0636::SEG_0636);
}

#[test]
// trusted
fn golden_seg0637() {
    replay(include_str!("../golden/seg0637.csv"), &mc1r1_dsp_model::seg0637::SEG_0637);
}

#[test]
// trusted
fn golden_seg0638() {
    replay(include_str!("../golden/seg0638.csv"), &mc1r1_dsp_model::seg0638::SEG_0638);
}

#[test]
// trusted
fn golden_seg0639() {
    replay(include_str!("../golden/seg0639.csv"), &mc1r1_dsp_model::seg0639::SEG_0639);
}

#[test]
// trusted
fn golden_seg0640() {
    replay(include_str!("../golden/seg0640.csv"), &mc1r1_dsp_model::seg0640::SEG_0640);
}

#[test]
// trusted
fn golden_seg0641() {
    replay(include_str!("../golden/seg0641.csv"), &mc1r1_dsp_model::seg0641::SEG_0641);
}

#[test]
// trusted
fn golden_seg0642() {
    replay(include_str!("../golden/seg0642.csv"), &mc1r1_dsp_model::seg0642::SEG_0642);
}

#[test]
// trusted
fn golden_seg0643() {
    replay(include_str!("../golden/seg0643.csv"), &mc1r1_dsp_model::seg0643::SEG_0643);
}

#[test]
// trusted
fn golden_seg0644() {
    replay(include_str!("../golden/seg0644.csv"), &mc1r1_dsp_model::seg0644::SEG_0644);
}

#[test]
// trusted
fn golden_seg0645() {
    replay(include_str!("../golden/seg0645.csv"), &mc1r1_dsp_model::seg0645::SEG_0645);
}

#[test]
// trusted
fn golden_seg0646() {
    replay(include_str!("../golden/seg0646.csv"), &mc1r1_dsp_model::seg0646::SEG_0646);
}

#[test]
// trusted
fn golden_seg0647() {
    replay(include_str!("../golden/seg0647.csv"), &mc1r1_dsp_model::seg0647::SEG_0647);
}

#[test]
// trusted
fn golden_seg0648() {
    replay(include_str!("../golden/seg0648.csv"), &mc1r1_dsp_model::seg0648::SEG_0648);
}

#[test]
// trusted
fn golden_seg0649() {
    replay(include_str!("../golden/seg0649.csv"), &mc1r1_dsp_model::seg0649::SEG_0649);
}

#[test]
// trusted
fn golden_seg0650() {
    replay(include_str!("../golden/seg0650.csv"), &mc1r1_dsp_model::seg0650::SEG_0650);
}

#[test]
// trusted
fn golden_seg0651() {
    replay(include_str!("../golden/seg0651.csv"), &mc1r1_dsp_model::seg0651::SEG_0651);
}

#[test]
// trusted
fn golden_seg0652() {
    replay(include_str!("../golden/seg0652.csv"), &mc1r1_dsp_model::seg0652::SEG_0652);
}

#[test]
// trusted
fn golden_seg0653() {
    replay(include_str!("../golden/seg0653.csv"), &mc1r1_dsp_model::seg0653::SEG_0653);
}

#[test]
// trusted
fn golden_seg0654() {
    replay(include_str!("../golden/seg0654.csv"), &mc1r1_dsp_model::seg0654::SEG_0654);
}

#[test]
// probe_pending
fn golden_seg0655() {
    replay(include_str!("../golden/seg0655.csv"), &mc1r1_dsp_model::seg0655::SEG_0655);
}

#[test]
// probe_pending
fn golden_seg0656() {
    replay(include_str!("../golden/seg0656.csv"), &mc1r1_dsp_model::seg0656::SEG_0656);
}

#[test]
// probe_pending
fn golden_seg0657() {
    replay(include_str!("../golden/seg0657.csv"), &mc1r1_dsp_model::seg0657::SEG_0657);
}

#[test]
// probe_pending
fn golden_seg0658() {
    replay(include_str!("../golden/seg0658.csv"), &mc1r1_dsp_model::seg0658::SEG_0658);
}

#[test]
// probe_pending
fn golden_seg0659() {
    replay(include_str!("../golden/seg0659.csv"), &mc1r1_dsp_model::seg0659::SEG_0659);
}

#[test]
// probe_pending
fn golden_seg0660() {
    replay(include_str!("../golden/seg0660.csv"), &mc1r1_dsp_model::seg0660::SEG_0660);
}

#[test]
// probe_pending
fn golden_seg0661() {
    replay(include_str!("../golden/seg0661.csv"), &mc1r1_dsp_model::seg0661::SEG_0661);
}

#[test]
// probe_pending
fn golden_seg0662() {
    replay(include_str!("../golden/seg0662.csv"), &mc1r1_dsp_model::seg0662::SEG_0662);
}

#[test]
// probe_pending
fn golden_seg0663() {
    replay(include_str!("../golden/seg0663.csv"), &mc1r1_dsp_model::seg0663::SEG_0663);
}

#[test]
// probe_pending
fn golden_seg0664() {
    replay(include_str!("../golden/seg0664.csv"), &mc1r1_dsp_model::seg0664::SEG_0664);
}

#[test]
// probe_pending
fn golden_seg0665() {
    replay(include_str!("../golden/seg0665.csv"), &mc1r1_dsp_model::seg0665::SEG_0665);
}

#[test]
// probe_pending
fn golden_seg0666() {
    replay(include_str!("../golden/seg0666.csv"), &mc1r1_dsp_model::seg0666::SEG_0666);
}

#[test]
// probe_pending
fn golden_seg0667() {
    replay(include_str!("../golden/seg0667.csv"), &mc1r1_dsp_model::seg0667::SEG_0667);
}

#[test]
// probe_pending
fn golden_seg0668() {
    replay(include_str!("../golden/seg0668.csv"), &mc1r1_dsp_model::seg0668::SEG_0668);
}

#[test]
// probe_pending
fn golden_seg0669() {
    replay(include_str!("../golden/seg0669.csv"), &mc1r1_dsp_model::seg0669::SEG_0669);
}

#[test]
// probe_pending
fn golden_seg0670() {
    replay(include_str!("../golden/seg0670.csv"), &mc1r1_dsp_model::seg0670::SEG_0670);
}

#[test]
// probe_pending
fn golden_seg0671() {
    replay(include_str!("../golden/seg0671.csv"), &mc1r1_dsp_model::seg0671::SEG_0671);
}

#[test]
// probe_pending
fn golden_seg0672() {
    replay(include_str!("../golden/seg0672.csv"), &mc1r1_dsp_model::seg0672::SEG_0672);
}

#[test]
// probe_pending
fn golden_seg0673() {
    replay(include_str!("../golden/seg0673.csv"), &mc1r1_dsp_model::seg0673::SEG_0673);
}

#[test]
// trusted
fn golden_seg0679() {
    replay(include_str!("../golden/seg0679.csv"), &mc1r1_dsp_model::seg0679::SEG_0679);
}

#[test]
// trusted
fn golden_seg0680() {
    replay(include_str!("../golden/seg0680.csv"), &mc1r1_dsp_model::seg0680::SEG_0680);
}

#[test]
// trusted
fn golden_seg0681() {
    replay(include_str!("../golden/seg0681.csv"), &mc1r1_dsp_model::seg0681::SEG_0681);
}

#[test]
// trusted
fn golden_seg0682() {
    replay(include_str!("../golden/seg0682.csv"), &mc1r1_dsp_model::seg0682::SEG_0682);
}

#[test]
// trusted
fn golden_seg0683() {
    replay(include_str!("../golden/seg0683.csv"), &mc1r1_dsp_model::seg0683::SEG_0683);
}

#[test]
// trusted
fn golden_seg0684() {
    replay(include_str!("../golden/seg0684.csv"), &mc1r1_dsp_model::seg0684::SEG_0684);
}

#[test]
// trusted
fn golden_seg0685() {
    replay(include_str!("../golden/seg0685.csv"), &mc1r1_dsp_model::seg0685::SEG_0685);
}

#[test]
// trusted
fn golden_seg0686() {
    replay(include_str!("../golden/seg0686.csv"), &mc1r1_dsp_model::seg0686::SEG_0686);
}

#[test]
// trusted
fn golden_seg0687() {
    replay(include_str!("../golden/seg0687.csv"), &mc1r1_dsp_model::seg0687::SEG_0687);
}

#[test]
// trusted
fn golden_seg0688() {
    replay(include_str!("../golden/seg0688.csv"), &mc1r1_dsp_model::seg0688::SEG_0688);
}

#[test]
// trusted
fn golden_seg0689() {
    replay(include_str!("../golden/seg0689.csv"), &mc1r1_dsp_model::seg0689::SEG_0689);
}

#[test]
// trusted
fn golden_seg0690() {
    replay(include_str!("../golden/seg0690.csv"), &mc1r1_dsp_model::seg0690::SEG_0690);
}

#[test]
// trusted
fn golden_seg0691() {
    replay(include_str!("../golden/seg0691.csv"), &mc1r1_dsp_model::seg0691::SEG_0691);
}

#[test]
// trusted
fn golden_seg0692() {
    replay(include_str!("../golden/seg0692.csv"), &mc1r1_dsp_model::seg0692::SEG_0692);
}

#[test]
// trusted
fn golden_seg0693() {
    replay(include_str!("../golden/seg0693.csv"), &mc1r1_dsp_model::seg0693::SEG_0693);
}

#[test]
// trusted
fn golden_seg0694() {
    replay(include_str!("../golden/seg0694.csv"), &mc1r1_dsp_model::seg0694::SEG_0694);
}

#[test]
// trusted
fn golden_seg0695() {
    replay(include_str!("../golden/seg0695.csv"), &mc1r1_dsp_model::seg0695::SEG_0695);
}

#[test]
// trusted
fn golden_seg0696() {
    replay(include_str!("../golden/seg0696.csv"), &mc1r1_dsp_model::seg0696::SEG_0696);
}

#[test]
// trusted
fn golden_seg0697() {
    replay(include_str!("../golden/seg0697.csv"), &mc1r1_dsp_model::seg0697::SEG_0697);
}

#[test]
// trusted
fn golden_seg0698() {
    replay(include_str!("../golden/seg0698.csv"), &mc1r1_dsp_model::seg0698::SEG_0698);
}

#[test]
// trusted
fn golden_seg0699() {
    replay(include_str!("../golden/seg0699.csv"), &mc1r1_dsp_model::seg0699::SEG_0699);
}

#[test]
// trusted
fn golden_seg0700() {
    replay(include_str!("../golden/seg0700.csv"), &mc1r1_dsp_model::seg0700::SEG_0700);
}

#[test]
// trusted
fn golden_seg0701() {
    replay(include_str!("../golden/seg0701.csv"), &mc1r1_dsp_model::seg0701::SEG_0701);
}

#[test]
// trusted
fn golden_seg0702() {
    replay(include_str!("../golden/seg0702.csv"), &mc1r1_dsp_model::seg0702::SEG_0702);
}

#[test]
// trusted
fn golden_seg0703() {
    replay(include_str!("../golden/seg0703.csv"), &mc1r1_dsp_model::seg0703::SEG_0703);
}

#[test]
// trusted
fn golden_seg0704() {
    replay(include_str!("../golden/seg0704.csv"), &mc1r1_dsp_model::seg0704::SEG_0704);
}

#[test]
// trusted
fn golden_seg0705() {
    replay(include_str!("../golden/seg0705.csv"), &mc1r1_dsp_model::seg0705::SEG_0705);
}

#[test]
// trusted
fn golden_seg0706() {
    replay(include_str!("../golden/seg0706.csv"), &mc1r1_dsp_model::seg0706::SEG_0706);
}

#[test]
// trusted
fn golden_seg0707() {
    replay(include_str!("../golden/seg0707.csv"), &mc1r1_dsp_model::seg0707::SEG_0707);
}

#[test]
// trusted
fn golden_seg0708() {
    replay(include_str!("../golden/seg0708.csv"), &mc1r1_dsp_model::seg0708::SEG_0708);
}

#[test]
// trusted
fn golden_seg0709() {
    replay(include_str!("../golden/seg0709.csv"), &mc1r1_dsp_model::seg0709::SEG_0709);
}

#[test]
// trusted
fn golden_seg0710() {
    replay(include_str!("../golden/seg0710.csv"), &mc1r1_dsp_model::seg0710::SEG_0710);
}

#[test]
// trusted
fn golden_seg0711() {
    replay(include_str!("../golden/seg0711.csv"), &mc1r1_dsp_model::seg0711::SEG_0711);
}

#[test]
// probe_pending
fn golden_seg0731() {
    replay(include_str!("../golden/seg0731.csv"), &mc1r1_dsp_model::seg0731::SEG_0731);
}

#[test]
// probe_pending
fn golden_seg0732() {
    replay(include_str!("../golden/seg0732.csv"), &mc1r1_dsp_model::seg0732::SEG_0732);
}

#[test]
// probe_pending
fn golden_seg0733() {
    replay(include_str!("../golden/seg0733.csv"), &mc1r1_dsp_model::seg0733::SEG_0733);
}

#[test]
// probe_pending
fn golden_seg0734() {
    replay(include_str!("../golden/seg0734.csv"), &mc1r1_dsp_model::seg0734::SEG_0734);
}

#[test]
// probe_pending
fn golden_seg0735() {
    replay(include_str!("../golden/seg0735.csv"), &mc1r1_dsp_model::seg0735::SEG_0735);
}

#[test]
// probe_pending
fn golden_seg0736() {
    replay(include_str!("../golden/seg0736.csv"), &mc1r1_dsp_model::seg0736::SEG_0736);
}

#[test]
// probe_pending
fn golden_seg0737() {
    replay(include_str!("../golden/seg0737.csv"), &mc1r1_dsp_model::seg0737::SEG_0737);
}

#[test]
// probe_pending
fn golden_seg0738() {
    replay(include_str!("../golden/seg0738.csv"), &mc1r1_dsp_model::seg0738::SEG_0738);
}

#[test]
// probe_pending
fn golden_seg0739() {
    replay(include_str!("../golden/seg0739.csv"), &mc1r1_dsp_model::seg0739::SEG_0739);
}

#[test]
// probe_pending
fn golden_seg0740() {
    replay(include_str!("../golden/seg0740.csv"), &mc1r1_dsp_model::seg0740::SEG_0740);
}

#[test]
// probe_pending
fn golden_seg0741() {
    replay(include_str!("../golden/seg0741.csv"), &mc1r1_dsp_model::seg0741::SEG_0741);
}

#[test]
// probe_pending
fn golden_seg0742() {
    replay(include_str!("../golden/seg0742.csv"), &mc1r1_dsp_model::seg0742::SEG_0742);
}

#[test]
// probe_pending
fn golden_seg0743() {
    replay(include_str!("../golden/seg0743.csv"), &mc1r1_dsp_model::seg0743::SEG_0743);
}

#[test]
// probe_pending
fn golden_seg0744() {
    replay(include_str!("../golden/seg0744.csv"), &mc1r1_dsp_model::seg0744::SEG_0744);
}

#[test]
// probe_pending
fn golden_seg0745() {
    replay(include_str!("../golden/seg0745.csv"), &mc1r1_dsp_model::seg0745::SEG_0745);
}

#[test]
// probe_pending
fn golden_seg0746() {
    replay(include_str!("../golden/seg0746.csv"), &mc1r1_dsp_model::seg0746::SEG_0746);
}

#[test]
// probe_pending
fn golden_seg0747() {
    replay(include_str!("../golden/seg0747.csv"), &mc1r1_dsp_model::seg0747::SEG_0747);
}

#[test]
// probe_pending
fn golden_seg0748() {
    replay(include_str!("../golden/seg0748.csv"), &mc1r1_dsp_model::seg0748::SEG_0748);
}

#[test]
// probe_pending
fn golden_seg0749() {
    replay(include_str!("../golden/seg0749.csv"), &mc1r1_dsp_model::seg0749::SEG_0749);
}

#[test]
// trusted
fn golden_seg0751() {
    replay(include_str!("../golden/seg0751.csv"), &mc1r1_dsp_model::seg0751::SEG_0751);
}

#[test]
// trusted
fn golden_seg0752() {
    replay(include_str!("../golden/seg0752.csv"), &mc1r1_dsp_model::seg0752::SEG_0752);
}

#[test]
// trusted
fn golden_seg0753() {
    replay(include_str!("../golden/seg0753.csv"), &mc1r1_dsp_model::seg0753::SEG_0753);
}

#[test]
// trusted
fn golden_seg0754() {
    replay(include_str!("../golden/seg0754.csv"), &mc1r1_dsp_model::seg0754::SEG_0754);
}

#[test]
// trusted
fn golden_seg0755() {
    replay(include_str!("../golden/seg0755.csv"), &mc1r1_dsp_model::seg0755::SEG_0755);
}

#[test]
// trusted
fn golden_seg0756() {
    replay(include_str!("../golden/seg0756.csv"), &mc1r1_dsp_model::seg0756::SEG_0756);
}

#[test]
// trusted
fn golden_seg0757() {
    replay(include_str!("../golden/seg0757.csv"), &mc1r1_dsp_model::seg0757::SEG_0757);
}

#[test]
// trusted
fn golden_seg0758() {
    replay(include_str!("../golden/seg0758.csv"), &mc1r1_dsp_model::seg0758::SEG_0758);
}

#[test]
// trusted
fn golden_seg0759() {
    replay(include_str!("../golden/seg0759.csv"), &mc1r1_dsp_model::seg0759::SEG_0759);
}

#[test]
// trusted
fn golden_seg0760() {
    replay(include_str!("../golden/seg0760.csv"), &mc1r1_dsp_model::seg0760::SEG_0760);
}

#[test]
// trusted
fn golden_seg0761() {
    replay(include_str!("../golden/seg0761.csv"), &mc1r1_dsp_model::seg0761::SEG_0761);
}

#[test]
// trusted
fn golden_seg0762() {
    replay(include_str!("../golden/seg0762.csv"), &mc1r1_dsp_model::seg0762::SEG_0762);
}

#[test]
// trusted
fn golden_seg0763() {
    replay(include_str!("../golden/seg0763.csv"), &mc1r1_dsp_model::seg0763::SEG_0763);
}

#[test]
// trusted
fn golden_seg0764() {
    replay(include_str!("../golden/seg0764.csv"), &mc1r1_dsp_model::seg0764::SEG_0764);
}

#[test]
// trusted
fn golden_seg0765() {
    replay(include_str!("../golden/seg0765.csv"), &mc1r1_dsp_model::seg0765::SEG_0765);
}

#[test]
// trusted
fn golden_seg0766() {
    replay(include_str!("../golden/seg0766.csv"), &mc1r1_dsp_model::seg0766::SEG_0766);
}

#[test]
// trusted
fn golden_seg0767() {
    replay(include_str!("../golden/seg0767.csv"), &mc1r1_dsp_model::seg0767::SEG_0767);
}

#[test]
// trusted
fn golden_seg0768() {
    replay(include_str!("../golden/seg0768.csv"), &mc1r1_dsp_model::seg0768::SEG_0768);
}

#[test]
// probe_pending
fn golden_seg0769() {
    replay(include_str!("../golden/seg0769.csv"), &mc1r1_dsp_model::seg0769::SEG_0769);
}

#[test]
// probe_pending
fn golden_seg0770() {
    replay(include_str!("../golden/seg0770.csv"), &mc1r1_dsp_model::seg0770::SEG_0770);
}

#[test]
// probe_pending
fn golden_seg0771() {
    replay(include_str!("../golden/seg0771.csv"), &mc1r1_dsp_model::seg0771::SEG_0771);
}

#[test]
// probe_pending
fn golden_seg0772() {
    replay(include_str!("../golden/seg0772.csv"), &mc1r1_dsp_model::seg0772::SEG_0772);
}

#[test]
// probe_pending
fn golden_seg0773() {
    replay(include_str!("../golden/seg0773.csv"), &mc1r1_dsp_model::seg0773::SEG_0773);
}

#[test]
// probe_pending
fn golden_seg0774() {
    replay(include_str!("../golden/seg0774.csv"), &mc1r1_dsp_model::seg0774::SEG_0774);
}

#[test]
// probe_pending
fn golden_seg0775() {
    replay(include_str!("../golden/seg0775.csv"), &mc1r1_dsp_model::seg0775::SEG_0775);
}

#[test]
// probe_pending
fn golden_seg0776() {
    replay(include_str!("../golden/seg0776.csv"), &mc1r1_dsp_model::seg0776::SEG_0776);
}

#[test]
// probe_pending
fn golden_seg0777() {
    replay(include_str!("../golden/seg0777.csv"), &mc1r1_dsp_model::seg0777::SEG_0777);
}

#[test]
// probe_pending
fn golden_seg0778() {
    replay(include_str!("../golden/seg0778.csv"), &mc1r1_dsp_model::seg0778::SEG_0778);
}

#[test]
// probe_pending
fn golden_seg0779() {
    replay(include_str!("../golden/seg0779.csv"), &mc1r1_dsp_model::seg0779::SEG_0779);
}

#[test]
// probe_pending
fn golden_seg0780() {
    replay(include_str!("../golden/seg0780.csv"), &mc1r1_dsp_model::seg0780::SEG_0780);
}

#[test]
// probe_pending
fn golden_seg0781() {
    replay(include_str!("../golden/seg0781.csv"), &mc1r1_dsp_model::seg0781::SEG_0781);
}

#[test]
// probe_pending
fn golden_seg0782() {
    replay(include_str!("../golden/seg0782.csv"), &mc1r1_dsp_model::seg0782::SEG_0782);
}

#[test]
// probe_pending
fn golden_seg0783() {
    replay(include_str!("../golden/seg0783.csv"), &mc1r1_dsp_model::seg0783::SEG_0783);
}

#[test]
// probe_pending
fn golden_seg0784() {
    replay(include_str!("../golden/seg0784.csv"), &mc1r1_dsp_model::seg0784::SEG_0784);
}

#[test]
// probe_pending
fn golden_seg0785() {
    replay(include_str!("../golden/seg0785.csv"), &mc1r1_dsp_model::seg0785::SEG_0785);
}

#[test]
// probe_pending
fn golden_seg0786() {
    replay(include_str!("../golden/seg0786.csv"), &mc1r1_dsp_model::seg0786::SEG_0786);
}

#[test]
// probe_pending
fn golden_seg0787() {
    replay(include_str!("../golden/seg0787.csv"), &mc1r1_dsp_model::seg0787::SEG_0787);
}

#[test]
// probe_pending
fn golden_seg0793() {
    replay(include_str!("../golden/seg0793.csv"), &mc1r1_dsp_model::seg0793::SEG_0793);
}

#[test]
// probe_pending
fn golden_seg0794() {
    replay(include_str!("../golden/seg0794.csv"), &mc1r1_dsp_model::seg0794::SEG_0794);
}

#[test]
// probe_pending
fn golden_seg0795() {
    replay(include_str!("../golden/seg0795.csv"), &mc1r1_dsp_model::seg0795::SEG_0795);
}

#[test]
// probe_pending
fn golden_seg0796() {
    replay(include_str!("../golden/seg0796.csv"), &mc1r1_dsp_model::seg0796::SEG_0796);
}

#[test]
// probe_pending
fn golden_seg0797() {
    replay(include_str!("../golden/seg0797.csv"), &mc1r1_dsp_model::seg0797::SEG_0797);
}

#[test]
// probe_pending
fn golden_seg0798() {
    replay(include_str!("../golden/seg0798.csv"), &mc1r1_dsp_model::seg0798::SEG_0798);
}

#[test]
// probe_pending
fn golden_seg0799() {
    replay(include_str!("../golden/seg0799.csv"), &mc1r1_dsp_model::seg0799::SEG_0799);
}

#[test]
// probe_pending
fn golden_seg0800() {
    replay(include_str!("../golden/seg0800.csv"), &mc1r1_dsp_model::seg0800::SEG_0800);
}

#[test]
// probe_pending
fn golden_seg0801() {
    replay(include_str!("../golden/seg0801.csv"), &mc1r1_dsp_model::seg0801::SEG_0801);
}

#[test]
// probe_pending
fn golden_seg0802() {
    replay(include_str!("../golden/seg0802.csv"), &mc1r1_dsp_model::seg0802::SEG_0802);
}

#[test]
// probe_pending
fn golden_seg0803() {
    replay(include_str!("../golden/seg0803.csv"), &mc1r1_dsp_model::seg0803::SEG_0803);
}

#[test]
// probe_pending
fn golden_seg0804() {
    replay(include_str!("../golden/seg0804.csv"), &mc1r1_dsp_model::seg0804::SEG_0804);
}

#[test]
// probe_pending
fn golden_seg0805() {
    replay(include_str!("../golden/seg0805.csv"), &mc1r1_dsp_model::seg0805::SEG_0805);
}

#[test]
// probe_pending
fn golden_seg0806() {
    replay(include_str!("../golden/seg0806.csv"), &mc1r1_dsp_model::seg0806::SEG_0806);
}

#[test]
// probe_pending
fn golden_seg0812() {
    replay(include_str!("../golden/seg0812.csv"), &mc1r1_dsp_model::seg0812::SEG_0812);
}

#[test]
// probe_pending
fn golden_seg0813() {
    replay(include_str!("../golden/seg0813.csv"), &mc1r1_dsp_model::seg0813::SEG_0813);
}

#[test]
// probe_pending
fn golden_seg0814() {
    replay(include_str!("../golden/seg0814.csv"), &mc1r1_dsp_model::seg0814::SEG_0814);
}

#[test]
// probe_pending
fn golden_seg0815() {
    replay(include_str!("../golden/seg0815.csv"), &mc1r1_dsp_model::seg0815::SEG_0815);
}

#[test]
// probe_pending
fn golden_seg0816() {
    replay(include_str!("../golden/seg0816.csv"), &mc1r1_dsp_model::seg0816::SEG_0816);
}

#[test]
// probe_pending
fn golden_seg0817() {
    replay(include_str!("../golden/seg0817.csv"), &mc1r1_dsp_model::seg0817::SEG_0817);
}

#[test]
// probe_pending
fn golden_seg0818() {
    replay(include_str!("../golden/seg0818.csv"), &mc1r1_dsp_model::seg0818::SEG_0818);
}

#[test]
// probe_pending
fn golden_seg0819() {
    replay(include_str!("../golden/seg0819.csv"), &mc1r1_dsp_model::seg0819::SEG_0819);
}

#[test]
// probe_pending
fn golden_seg0820() {
    replay(include_str!("../golden/seg0820.csv"), &mc1r1_dsp_model::seg0820::SEG_0820);
}

#[test]
// probe_pending
fn golden_seg0821() {
    replay(include_str!("../golden/seg0821.csv"), &mc1r1_dsp_model::seg0821::SEG_0821);
}

#[test]
// probe_pending
fn golden_seg0822() {
    replay(include_str!("../golden/seg0822.csv"), &mc1r1_dsp_model::seg0822::SEG_0822);
}

#[test]
// probe_pending
fn golden_seg0823() {
    replay(include_str!("../golden/seg0823.csv"), &mc1r1_dsp_model::seg0823::SEG_0823);
}

#[test]
// probe_pending
fn golden_seg0824() {
    replay(include_str!("../golden/seg0824.csv"), &mc1r1_dsp_model::seg0824::SEG_0824);
}

#[test]
// probe_pending
fn golden_seg0825() {
    replay(include_str!("../golden/seg0825.csv"), &mc1r1_dsp_model::seg0825::SEG_0825);
}

#[test]
// trusted
fn golden_seg0826() {
    replay(include_str!("../golden/seg0826.csv"), &mc1r1_dsp_model::seg0826::SEG_0826);
}

#[test]
// trusted
fn golden_seg0827() {
    replay(include_str!("../golden/seg0827.csv"), &mc1r1_dsp_model::seg0827::SEG_0827);
}

#[test]
// trusted
fn golden_seg0828() {
    replay(include_str!("../golden/seg0828.csv"), &mc1r1_dsp_model::seg0828::SEG_0828);
}

#[test]
// trusted
fn golden_seg0829() {
    replay(include_str!("../golden/seg0829.csv"), &mc1r1_dsp_model::seg0829::SEG_0829);
}

#[test]
// trusted
fn golden_seg0830() {
    replay(include_str!("../golden/seg0830.csv"), &mc1r1_dsp_model::seg0830::SEG_0830);
}

#[test]
// trusted
fn golden_seg0831() {
    replay(include_str!("../golden/seg0831.csv"), &mc1r1_dsp_model::seg0831::SEG_0831);
}

#[test]
// trusted
fn golden_seg0832() {
    replay(include_str!("../golden/seg0832.csv"), &mc1r1_dsp_model::seg0832::SEG_0832);
}

#[test]
// trusted
fn golden_seg0833() {
    replay(include_str!("../golden/seg0833.csv"), &mc1r1_dsp_model::seg0833::SEG_0833);
}

#[test]
// trusted
fn golden_seg0834() {
    replay(include_str!("../golden/seg0834.csv"), &mc1r1_dsp_model::seg0834::SEG_0834);
}

#[test]
// trusted
fn golden_seg0835() {
    replay(include_str!("../golden/seg0835.csv"), &mc1r1_dsp_model::seg0835::SEG_0835);
}

#[test]
// trusted
fn golden_seg0836() {
    replay(include_str!("../golden/seg0836.csv"), &mc1r1_dsp_model::seg0836::SEG_0836);
}

#[test]
// trusted
fn golden_seg0837() {
    replay(include_str!("../golden/seg0837.csv"), &mc1r1_dsp_model::seg0837::SEG_0837);
}

#[test]
// trusted
fn golden_seg0838() {
    replay(include_str!("../golden/seg0838.csv"), &mc1r1_dsp_model::seg0838::SEG_0838);
}

#[test]
// trusted
fn golden_seg0839() {
    replay(include_str!("../golden/seg0839.csv"), &mc1r1_dsp_model::seg0839::SEG_0839);
}

#[test]
// trusted
fn golden_seg0840() {
    replay(include_str!("../golden/seg0840.csv"), &mc1r1_dsp_model::seg0840::SEG_0840);
}

#[test]
// trusted
fn golden_seg0841() {
    replay(include_str!("../golden/seg0841.csv"), &mc1r1_dsp_model::seg0841::SEG_0841);
}

#[test]
// trusted
fn golden_seg0842() {
    replay(include_str!("../golden/seg0842.csv"), &mc1r1_dsp_model::seg0842::SEG_0842);
}

#[test]
// trusted
fn golden_seg0843() {
    replay(include_str!("../golden/seg0843.csv"), &mc1r1_dsp_model::seg0843::SEG_0843);
}

#[test]
// trusted
fn golden_seg0844() {
    replay(include_str!("../golden/seg0844.csv"), &mc1r1_dsp_model::seg0844::SEG_0844);
}

#[test]
// trusted
fn golden_seg0845() {
    replay(include_str!("../golden/seg0845.csv"), &mc1r1_dsp_model::seg0845::SEG_0845);
}

#[test]
// trusted
fn golden_seg0846() {
    replay(include_str!("../golden/seg0846.csv"), &mc1r1_dsp_model::seg0846::SEG_0846);
}

#[test]
// trusted
fn golden_seg0847() {
    replay(include_str!("../golden/seg0847.csv"), &mc1r1_dsp_model::seg0847::SEG_0847);
}

#[test]
// trusted
fn golden_seg0848() {
    replay(include_str!("../golden/seg0848.csv"), &mc1r1_dsp_model::seg0848::SEG_0848);
}

#[test]
// trusted
fn golden_seg0849() {
    replay(include_str!("../golden/seg0849.csv"), &mc1r1_dsp_model::seg0849::SEG_0849);
}

#[test]
// trusted
fn golden_seg0850() {
    replay(include_str!("../golden/seg0850.csv"), &mc1r1_dsp_model::seg0850::SEG_0850);
}

#[test]
// trusted
fn golden_seg0851() {
    replay(include_str!("../golden/seg0851.csv"), &mc1r1_dsp_model::seg0851::SEG_0851);
}

#[test]
// trusted
fn golden_seg0852() {
    replay(include_str!("../golden/seg0852.csv"), &mc1r1_dsp_model::seg0852::SEG_0852);
}

#[test]
// trusted
fn golden_seg0853() {
    replay(include_str!("../golden/seg0853.csv"), &mc1r1_dsp_model::seg0853::SEG_0853);
}

#[test]
// trusted
fn golden_seg0854() {
    replay(include_str!("../golden/seg0854.csv"), &mc1r1_dsp_model::seg0854::SEG_0854);
}

#[test]
// trusted
fn golden_seg0855() {
    replay(include_str!("../golden/seg0855.csv"), &mc1r1_dsp_model::seg0855::SEG_0855);
}

#[test]
// trusted
fn golden_seg0856() {
    replay(include_str!("../golden/seg0856.csv"), &mc1r1_dsp_model::seg0856::SEG_0856);
}

#[test]
// trusted
fn golden_seg0857() {
    replay(include_str!("../golden/seg0857.csv"), &mc1r1_dsp_model::seg0857::SEG_0857);
}

#[test]
// trusted
fn golden_seg0858() {
    replay(include_str!("../golden/seg0858.csv"), &mc1r1_dsp_model::seg0858::SEG_0858);
}

#[test]
// trusted
fn golden_seg0859() {
    replay(include_str!("../golden/seg0859.csv"), &mc1r1_dsp_model::seg0859::SEG_0859);
}

#[test]
// trusted
fn golden_seg0860() {
    replay(include_str!("../golden/seg0860.csv"), &mc1r1_dsp_model::seg0860::SEG_0860);
}

#[test]
// trusted
fn golden_seg0861() {
    replay(include_str!("../golden/seg0861.csv"), &mc1r1_dsp_model::seg0861::SEG_0861);
}

#[test]
// trusted
fn golden_seg0862() {
    replay(include_str!("../golden/seg0862.csv"), &mc1r1_dsp_model::seg0862::SEG_0862);
}

#[test]
// trusted
fn golden_seg0863() {
    replay(include_str!("../golden/seg0863.csv"), &mc1r1_dsp_model::seg0863::SEG_0863);
}

#[test]
// trusted
fn golden_seg0864() {
    replay(include_str!("../golden/seg0864.csv"), &mc1r1_dsp_model::seg0864::SEG_0864);
}

#[test]
// trusted
fn golden_seg0865() {
    replay(include_str!("../golden/seg0865.csv"), &mc1r1_dsp_model::seg0865::SEG_0865);
}

#[test]
// trusted
fn golden_seg0866() {
    replay(include_str!("../golden/seg0866.csv"), &mc1r1_dsp_model::seg0866::SEG_0866);
}

#[test]
// trusted
fn golden_seg0867() {
    replay(include_str!("../golden/seg0867.csv"), &mc1r1_dsp_model::seg0867::SEG_0867);
}

#[test]
// trusted
fn golden_seg0868() {
    replay(include_str!("../golden/seg0868.csv"), &mc1r1_dsp_model::seg0868::SEG_0868);
}

#[test]
// trusted
fn golden_seg0869() {
    replay(include_str!("../golden/seg0869.csv"), &mc1r1_dsp_model::seg0869::SEG_0869);
}

#[test]
// trusted
fn golden_seg0870() {
    replay(include_str!("../golden/seg0870.csv"), &mc1r1_dsp_model::seg0870::SEG_0870);
}

#[test]
// trusted
fn golden_seg0871() {
    replay(include_str!("../golden/seg0871.csv"), &mc1r1_dsp_model::seg0871::SEG_0871);
}

#[test]
// trusted
fn golden_seg0872() {
    replay(include_str!("../golden/seg0872.csv"), &mc1r1_dsp_model::seg0872::SEG_0872);
}

#[test]
// trusted
fn golden_seg0873() {
    replay(include_str!("../golden/seg0873.csv"), &mc1r1_dsp_model::seg0873::SEG_0873);
}

#[test]
// trusted
fn golden_seg0874() {
    replay(include_str!("../golden/seg0874.csv"), &mc1r1_dsp_model::seg0874::SEG_0874);
}

#[test]
// trusted
fn golden_seg0875() {
    replay(include_str!("../golden/seg0875.csv"), &mc1r1_dsp_model::seg0875::SEG_0875);
}

#[test]
// trusted
fn golden_seg0876() {
    replay(include_str!("../golden/seg0876.csv"), &mc1r1_dsp_model::seg0876::SEG_0876);
}

#[test]
// trusted
fn golden_seg0877() {
    replay(include_str!("../golden/seg0877.csv"), &mc1r1_dsp_model::seg0877::SEG_0877);
}

#[test]
// trusted
fn golden_seg0878() {
    replay(include_str!("../golden/seg0878.csv"), &mc1r1_dsp_model::seg0878::SEG_0878);
}

#[test]
// trusted
fn golden_seg0879() {
    replay(include_str!("../golden/seg0879.csv"), &mc1r1_dsp_model::seg0879::SEG_0879);
}

#[test]
// trusted
fn golden_seg0880() {
    replay(include_str!("../golden/seg0880.csv"), &mc1r1_dsp_model::seg0880::SEG_0880);
}

#[test]
// trusted
fn golden_seg0881() {
    replay(include_str!("../golden/seg0881.csv"), &mc1r1_dsp_model::seg0881::SEG_0881);
}

#[test]
// trusted
fn golden_seg0882() {
    replay(include_str!("../golden/seg0882.csv"), &mc1r1_dsp_model::seg0882::SEG_0882);
}

#[test]
// probe_pending
fn golden_seg0883() {
    replay(include_str!("../golden/seg0883.csv"), &mc1r1_dsp_model::seg0883::SEG_0883);
}

#[test]
// probe_pending
fn golden_seg0884() {
    replay(include_str!("../golden/seg0884.csv"), &mc1r1_dsp_model::seg0884::SEG_0884);
}

#[test]
// probe_pending
fn golden_seg0885() {
    replay(include_str!("../golden/seg0885.csv"), &mc1r1_dsp_model::seg0885::SEG_0885);
}

#[test]
// probe_pending
fn golden_seg0886() {
    replay(include_str!("../golden/seg0886.csv"), &mc1r1_dsp_model::seg0886::SEG_0886);
}

#[test]
// probe_pending
fn golden_seg0887() {
    replay(include_str!("../golden/seg0887.csv"), &mc1r1_dsp_model::seg0887::SEG_0887);
}

#[test]
// probe_pending
fn golden_seg0888() {
    replay(include_str!("../golden/seg0888.csv"), &mc1r1_dsp_model::seg0888::SEG_0888);
}

#[test]
// probe_pending
fn golden_seg0889() {
    replay(include_str!("../golden/seg0889.csv"), &mc1r1_dsp_model::seg0889::SEG_0889);
}

#[test]
// probe_pending
fn golden_seg0891() {
    replay(include_str!("../golden/seg0891.csv"), &mc1r1_dsp_model::seg0891::SEG_0891);
}

#[test]
// probe_pending
fn golden_seg0892() {
    replay(include_str!("../golden/seg0892.csv"), &mc1r1_dsp_model::seg0892::SEG_0892);
}

#[test]
// probe_pending
fn golden_seg0893() {
    replay(include_str!("../golden/seg0893.csv"), &mc1r1_dsp_model::seg0893::SEG_0893);
}

#[test]
// probe_pending
fn golden_seg0894() {
    replay(include_str!("../golden/seg0894.csv"), &mc1r1_dsp_model::seg0894::SEG_0894);
}

#[test]
// probe_pending
fn golden_seg0895() {
    replay(include_str!("../golden/seg0895.csv"), &mc1r1_dsp_model::seg0895::SEG_0895);
}

#[test]
// probe_pending
fn golden_seg0896() {
    replay(include_str!("../golden/seg0896.csv"), &mc1r1_dsp_model::seg0896::SEG_0896);
}

#[test]
// probe_pending
fn golden_seg0897() {
    replay(include_str!("../golden/seg0897.csv"), &mc1r1_dsp_model::seg0897::SEG_0897);
}

#[test]
// probe_pending
fn golden_seg0898() {
    replay(include_str!("../golden/seg0898.csv"), &mc1r1_dsp_model::seg0898::SEG_0898);
}

#[test]
// probe_pending
fn golden_seg0899() {
    replay(include_str!("../golden/seg0899.csv"), &mc1r1_dsp_model::seg0899::SEG_0899);
}

#[test]
// probe_pending
fn golden_seg0900() {
    replay(include_str!("../golden/seg0900.csv"), &mc1r1_dsp_model::seg0900::SEG_0900);
}

#[test]
// probe_pending
fn golden_seg0901() {
    replay(include_str!("../golden/seg0901.csv"), &mc1r1_dsp_model::seg0901::SEG_0901);
}

#[test]
// trusted
fn golden_seg0902() {
    replay(include_str!("../golden/seg0902.csv"), &mc1r1_dsp_model::seg0902::SEG_0902);
}

#[test]
// trusted
fn golden_seg0903() {
    replay(include_str!("../golden/seg0903.csv"), &mc1r1_dsp_model::seg0903::SEG_0903);
}

#[test]
// trusted
fn golden_seg0904() {
    replay(include_str!("../golden/seg0904.csv"), &mc1r1_dsp_model::seg0904::SEG_0904);
}

#[test]
// trusted
fn golden_seg0905() {
    replay(include_str!("../golden/seg0905.csv"), &mc1r1_dsp_model::seg0905::SEG_0905);
}

#[test]
// trusted
fn golden_seg0906() {
    replay(include_str!("../golden/seg0906.csv"), &mc1r1_dsp_model::seg0906::SEG_0906);
}

#[test]
// trusted
fn golden_seg0907() {
    replay(include_str!("../golden/seg0907.csv"), &mc1r1_dsp_model::seg0907::SEG_0907);
}

#[test]
// trusted
fn golden_seg0908() {
    replay(include_str!("../golden/seg0908.csv"), &mc1r1_dsp_model::seg0908::SEG_0908);
}

#[test]
// trusted
fn golden_seg0909() {
    replay(include_str!("../golden/seg0909.csv"), &mc1r1_dsp_model::seg0909::SEG_0909);
}

#[test]
// trusted
fn golden_seg0910() {
    replay(include_str!("../golden/seg0910.csv"), &mc1r1_dsp_model::seg0910::SEG_0910);
}

#[test]
// trusted
fn golden_seg0911() {
    replay(include_str!("../golden/seg0911.csv"), &mc1r1_dsp_model::seg0911::SEG_0911);
}

#[test]
// trusted
fn golden_seg0912() {
    replay(include_str!("../golden/seg0912.csv"), &mc1r1_dsp_model::seg0912::SEG_0912);
}

#[test]
// trusted
fn golden_seg0913() {
    replay(include_str!("../golden/seg0913.csv"), &mc1r1_dsp_model::seg0913::SEG_0913);
}

#[test]
// trusted
fn golden_seg0914() {
    replay(include_str!("../golden/seg0914.csv"), &mc1r1_dsp_model::seg0914::SEG_0914);
}

#[test]
// trusted
fn golden_seg0915() {
    replay(include_str!("../golden/seg0915.csv"), &mc1r1_dsp_model::seg0915::SEG_0915);
}

#[test]
// trusted
fn golden_seg0916() {
    replay(include_str!("../golden/seg0916.csv"), &mc1r1_dsp_model::seg0916::SEG_0916);
}

#[test]
// trusted
fn golden_seg0917() {
    replay(include_str!("../golden/seg0917.csv"), &mc1r1_dsp_model::seg0917::SEG_0917);
}

#[test]
// trusted
fn golden_seg0918() {
    replay(include_str!("../golden/seg0918.csv"), &mc1r1_dsp_model::seg0918::SEG_0918);
}

#[test]
// trusted
fn golden_seg0919() {
    replay(include_str!("../golden/seg0919.csv"), &mc1r1_dsp_model::seg0919::SEG_0919);
}

#[test]
// trusted
fn golden_seg0920() {
    replay(include_str!("../golden/seg0920.csv"), &mc1r1_dsp_model::seg0920::SEG_0920);
}

#[test]
// trusted
fn golden_seg0921() {
    replay(include_str!("../golden/seg0921.csv"), &mc1r1_dsp_model::seg0921::SEG_0921);
}

#[test]
// trusted
fn golden_seg0922() {
    replay(include_str!("../golden/seg0922.csv"), &mc1r1_dsp_model::seg0922::SEG_0922);
}

#[test]
// trusted
fn golden_seg0923() {
    replay(include_str!("../golden/seg0923.csv"), &mc1r1_dsp_model::seg0923::SEG_0923);
}

#[test]
// trusted
fn golden_seg0924() {
    replay(include_str!("../golden/seg0924.csv"), &mc1r1_dsp_model::seg0924::SEG_0924);
}

#[test]
// trusted
fn golden_seg0925() {
    replay(include_str!("../golden/seg0925.csv"), &mc1r1_dsp_model::seg0925::SEG_0925);
}

#[test]
// trusted
fn golden_seg0926() {
    replay(include_str!("../golden/seg0926.csv"), &mc1r1_dsp_model::seg0926::SEG_0926);
}

#[test]
// trusted
fn golden_seg0927() {
    replay(include_str!("../golden/seg0927.csv"), &mc1r1_dsp_model::seg0927::SEG_0927);
}

#[test]
// trusted
fn golden_seg0928() {
    replay(include_str!("../golden/seg0928.csv"), &mc1r1_dsp_model::seg0928::SEG_0928);
}

#[test]
// trusted
fn golden_seg0929() {
    replay(include_str!("../golden/seg0929.csv"), &mc1r1_dsp_model::seg0929::SEG_0929);
}

#[test]
// trusted
fn golden_seg0930() {
    replay(include_str!("../golden/seg0930.csv"), &mc1r1_dsp_model::seg0930::SEG_0930);
}

#[test]
// trusted
fn golden_seg0931() {
    replay(include_str!("../golden/seg0931.csv"), &mc1r1_dsp_model::seg0931::SEG_0931);
}

#[test]
// trusted
fn golden_seg0932() {
    replay(include_str!("../golden/seg0932.csv"), &mc1r1_dsp_model::seg0932::SEG_0932);
}

#[test]
// trusted
fn golden_seg0933() {
    replay(include_str!("../golden/seg0933.csv"), &mc1r1_dsp_model::seg0933::SEG_0933);
}

#[test]
// trusted
fn golden_seg0934() {
    replay(include_str!("../golden/seg0934.csv"), &mc1r1_dsp_model::seg0934::SEG_0934);
}

#[test]
// trusted
fn golden_seg0935() {
    replay(include_str!("../golden/seg0935.csv"), &mc1r1_dsp_model::seg0935::SEG_0935);
}

#[test]
// trusted
fn golden_seg0936() {
    replay(include_str!("../golden/seg0936.csv"), &mc1r1_dsp_model::seg0936::SEG_0936);
}

#[test]
// trusted
fn golden_seg0937() {
    replay(include_str!("../golden/seg0937.csv"), &mc1r1_dsp_model::seg0937::SEG_0937);
}

#[test]
// trusted
fn golden_seg0938() {
    replay(include_str!("../golden/seg0938.csv"), &mc1r1_dsp_model::seg0938::SEG_0938);
}

#[test]
// trusted
fn golden_seg0939() {
    replay(include_str!("../golden/seg0939.csv"), &mc1r1_dsp_model::seg0939::SEG_0939);
}

#[test]
// trusted
fn golden_seg0940() {
    replay(include_str!("../golden/seg0940.csv"), &mc1r1_dsp_model::seg0940::SEG_0940);
}

#[test]
// trusted
fn golden_seg0941() {
    replay(include_str!("../golden/seg0941.csv"), &mc1r1_dsp_model::seg0941::SEG_0941);
}

#[test]
// trusted
fn golden_seg0942() {
    replay(include_str!("../golden/seg0942.csv"), &mc1r1_dsp_model::seg0942::SEG_0942);
}

#[test]
// trusted
fn golden_seg0943() {
    replay(include_str!("../golden/seg0943.csv"), &mc1r1_dsp_model::seg0943::SEG_0943);
}

#[test]
// trusted
fn golden_seg0944() {
    replay(include_str!("../golden/seg0944.csv"), &mc1r1_dsp_model::seg0944::SEG_0944);
}

#[test]
// trusted
fn golden_seg0945() {
    replay(include_str!("../golden/seg0945.csv"), &mc1r1_dsp_model::seg0945::SEG_0945);
}

#[test]
// trusted
fn golden_seg0946() {
    replay(include_str!("../golden/seg0946.csv"), &mc1r1_dsp_model::seg0946::SEG_0946);
}

#[test]
// trusted
fn golden_seg0947() {
    replay(include_str!("../golden/seg0947.csv"), &mc1r1_dsp_model::seg0947::SEG_0947);
}

#[test]
// trusted
fn golden_seg0948() {
    replay(include_str!("../golden/seg0948.csv"), &mc1r1_dsp_model::seg0948::SEG_0948);
}

#[test]
// trusted
fn golden_seg0949() {
    replay(include_str!("../golden/seg0949.csv"), &mc1r1_dsp_model::seg0949::SEG_0949);
}

#[test]
// trusted
fn golden_seg0950() {
    replay(include_str!("../golden/seg0950.csv"), &mc1r1_dsp_model::seg0950::SEG_0950);
}

#[test]
// trusted
fn golden_seg0951() {
    replay(include_str!("../golden/seg0951.csv"), &mc1r1_dsp_model::seg0951::SEG_0951);
}

#[test]
// trusted
fn golden_seg0952() {
    replay(include_str!("../golden/seg0952.csv"), &mc1r1_dsp_model::seg0952::SEG_0952);
}

#[test]
// trusted
fn golden_seg0953() {
    replay(include_str!("../golden/seg0953.csv"), &mc1r1_dsp_model::seg0953::SEG_0953);
}

#[test]
// trusted
fn golden_seg0954() {
    replay(include_str!("../golden/seg0954.csv"), &mc1r1_dsp_model::seg0954::SEG_0954);
}

#[test]
// trusted
fn golden_seg0955() {
    replay(include_str!("../golden/seg0955.csv"), &mc1r1_dsp_model::seg0955::SEG_0955);
}

#[test]
// trusted
fn golden_seg0956() {
    replay(include_str!("../golden/seg0956.csv"), &mc1r1_dsp_model::seg0956::SEG_0956);
}

#[test]
// trusted
fn golden_seg0957() {
    replay(include_str!("../golden/seg0957.csv"), &mc1r1_dsp_model::seg0957::SEG_0957);
}

#[test]
// trusted
fn golden_seg0958() {
    replay(include_str!("../golden/seg0958.csv"), &mc1r1_dsp_model::seg0958::SEG_0958);
}

#[test]
// trusted
fn golden_seg0959() {
    replay(include_str!("../golden/seg0959.csv"), &mc1r1_dsp_model::seg0959::SEG_0959);
}

#[test]
// trusted
fn golden_seg0960() {
    replay(include_str!("../golden/seg0960.csv"), &mc1r1_dsp_model::seg0960::SEG_0960);
}

#[test]
// trusted
fn golden_seg0961() {
    replay(include_str!("../golden/seg0961.csv"), &mc1r1_dsp_model::seg0961::SEG_0961);
}

#[test]
// trusted
fn golden_seg0962() {
    replay(include_str!("../golden/seg0962.csv"), &mc1r1_dsp_model::seg0962::SEG_0962);
}

#[test]
// trusted
fn golden_seg0963() {
    replay(include_str!("../golden/seg0963.csv"), &mc1r1_dsp_model::seg0963::SEG_0963);
}

#[test]
// trusted
fn golden_seg0964() {
    replay(include_str!("../golden/seg0964.csv"), &mc1r1_dsp_model::seg0964::SEG_0964);
}

#[test]
// trusted
fn golden_seg0965() {
    replay(include_str!("../golden/seg0965.csv"), &mc1r1_dsp_model::seg0965::SEG_0965);
}

#[test]
// trusted
fn golden_seg0966() {
    replay(include_str!("../golden/seg0966.csv"), &mc1r1_dsp_model::seg0966::SEG_0966);
}

#[test]
// trusted
fn golden_seg0967() {
    replay(include_str!("../golden/seg0967.csv"), &mc1r1_dsp_model::seg0967::SEG_0967);
}

#[test]
// trusted
fn golden_seg0968() {
    replay(include_str!("../golden/seg0968.csv"), &mc1r1_dsp_model::seg0968::SEG_0968);
}

#[test]
// trusted
fn golden_seg0969() {
    replay(include_str!("../golden/seg0969.csv"), &mc1r1_dsp_model::seg0969::SEG_0969);
}

#[test]
// trusted
fn golden_seg0970() {
    replay(include_str!("../golden/seg0970.csv"), &mc1r1_dsp_model::seg0970::SEG_0970);
}

#[test]
// trusted
fn golden_seg0971() {
    replay(include_str!("../golden/seg0971.csv"), &mc1r1_dsp_model::seg0971::SEG_0971);
}

#[test]
// trusted
fn golden_seg0972() {
    replay(include_str!("../golden/seg0972.csv"), &mc1r1_dsp_model::seg0972::SEG_0972);
}

#[test]
// trusted
fn golden_seg0973() {
    replay(include_str!("../golden/seg0973.csv"), &mc1r1_dsp_model::seg0973::SEG_0973);
}

#[test]
// trusted
fn golden_seg0974() {
    replay(include_str!("../golden/seg0974.csv"), &mc1r1_dsp_model::seg0974::SEG_0974);
}

#[test]
// trusted
fn golden_seg0975() {
    replay(include_str!("../golden/seg0975.csv"), &mc1r1_dsp_model::seg0975::SEG_0975);
}

#[test]
// trusted
fn golden_seg0976() {
    replay(include_str!("../golden/seg0976.csv"), &mc1r1_dsp_model::seg0976::SEG_0976);
}

#[test]
// trusted
fn golden_seg0977() {
    replay(include_str!("../golden/seg0977.csv"), &mc1r1_dsp_model::seg0977::SEG_0977);
}

#[test]
// probe_pending
fn golden_seg0978() {
    replay(include_str!("../golden/seg0978.csv"), &mc1r1_dsp_model::seg0978::SEG_0978);
}

#[test]
// probe_pending
fn golden_seg0979() {
    replay(include_str!("../golden/seg0979.csv"), &mc1r1_dsp_model::seg0979::SEG_0979);
}

#[test]
// probe_pending
fn golden_seg0980() {
    replay(include_str!("../golden/seg0980.csv"), &mc1r1_dsp_model::seg0980::SEG_0980);
}

#[test]
// probe_pending
fn golden_seg0981() {
    replay(include_str!("../golden/seg0981.csv"), &mc1r1_dsp_model::seg0981::SEG_0981);
}

#[test]
// probe_pending
fn golden_seg0982() {
    replay(include_str!("../golden/seg0982.csv"), &mc1r1_dsp_model::seg0982::SEG_0982);
}

#[test]
// probe_pending
fn golden_seg0983() {
    replay(include_str!("../golden/seg0983.csv"), &mc1r1_dsp_model::seg0983::SEG_0983);
}

#[test]
// probe_pending
fn golden_seg0984() {
    replay(include_str!("../golden/seg0984.csv"), &mc1r1_dsp_model::seg0984::SEG_0984);
}

#[test]
// probe_pending
fn golden_seg0985() {
    replay(include_str!("../golden/seg0985.csv"), &mc1r1_dsp_model::seg0985::SEG_0985);
}

#[test]
// probe_pending
fn golden_seg0986() {
    replay(include_str!("../golden/seg0986.csv"), &mc1r1_dsp_model::seg0986::SEG_0986);
}

#[test]
// probe_pending
fn golden_seg0987() {
    replay(include_str!("../golden/seg0987.csv"), &mc1r1_dsp_model::seg0987::SEG_0987);
}

#[test]
// probe_pending
fn golden_seg0988() {
    replay(include_str!("../golden/seg0988.csv"), &mc1r1_dsp_model::seg0988::SEG_0988);
}

#[test]
// probe_pending
fn golden_seg0989() {
    replay(include_str!("../golden/seg0989.csv"), &mc1r1_dsp_model::seg0989::SEG_0989);
}

#[test]
// probe_pending
fn golden_seg0990() {
    replay(include_str!("../golden/seg0990.csv"), &mc1r1_dsp_model::seg0990::SEG_0990);
}

#[test]
// probe_pending
fn golden_seg0991() {
    replay(include_str!("../golden/seg0991.csv"), &mc1r1_dsp_model::seg0991::SEG_0991);
}

#[test]
// probe_pending
fn golden_seg0992() {
    replay(include_str!("../golden/seg0992.csv"), &mc1r1_dsp_model::seg0992::SEG_0992);
}

#[test]
// probe_pending
fn golden_seg0993() {
    replay(include_str!("../golden/seg0993.csv"), &mc1r1_dsp_model::seg0993::SEG_0993);
}

#[test]
// probe_pending
fn golden_seg0994() {
    replay(include_str!("../golden/seg0994.csv"), &mc1r1_dsp_model::seg0994::SEG_0994);
}

#[test]
// probe_pending
fn golden_seg0995() {
    replay(include_str!("../golden/seg0995.csv"), &mc1r1_dsp_model::seg0995::SEG_0995);
}

#[test]
// probe_pending
fn golden_seg0996() {
    replay(include_str!("../golden/seg0996.csv"), &mc1r1_dsp_model::seg0996::SEG_0996);
}

#[test]
// trusted
fn golden_seg1000() {
    replay(include_str!("../golden/seg1000.csv"), &mc1r1_dsp_model::seg1000::SEG_1000);
}

#[test]
// trusted
fn golden_seg1001() {
    replay(include_str!("../golden/seg1001.csv"), &mc1r1_dsp_model::seg1001::SEG_1001);
}

#[test]
// trusted
fn golden_seg1002() {
    replay(include_str!("../golden/seg1002.csv"), &mc1r1_dsp_model::seg1002::SEG_1002);
}

#[test]
// trusted
fn golden_seg1003() {
    replay(include_str!("../golden/seg1003.csv"), &mc1r1_dsp_model::seg1003::SEG_1003);
}

#[test]
// trusted
fn golden_seg1004() {
    replay(include_str!("../golden/seg1004.csv"), &mc1r1_dsp_model::seg1004::SEG_1004);
}

#[test]
// trusted
fn golden_seg1005() {
    replay(include_str!("../golden/seg1005.csv"), &mc1r1_dsp_model::seg1005::SEG_1005);
}

#[test]
// trusted
fn golden_seg1006() {
    replay(include_str!("../golden/seg1006.csv"), &mc1r1_dsp_model::seg1006::SEG_1006);
}

#[test]
// trusted
fn golden_seg1007() {
    replay(include_str!("../golden/seg1007.csv"), &mc1r1_dsp_model::seg1007::SEG_1007);
}

#[test]
// trusted
fn golden_seg1008() {
    replay(include_str!("../golden/seg1008.csv"), &mc1r1_dsp_model::seg1008::SEG_1008);
}

#[test]
// trusted
fn golden_seg1009() {
    replay(include_str!("../golden/seg1009.csv"), &mc1r1_dsp_model::seg1009::SEG_1009);
}

#[test]
// trusted
fn golden_seg1010() {
    replay(include_str!("../golden/seg1010.csv"), &mc1r1_dsp_model::seg1010::SEG_1010);
}

#[test]
// trusted
fn golden_seg1011() {
    replay(include_str!("../golden/seg1011.csv"), &mc1r1_dsp_model::seg1011::SEG_1011);
}

#[test]
// trusted
fn golden_seg1012() {
    replay(include_str!("../golden/seg1012.csv"), &mc1r1_dsp_model::seg1012::SEG_1012);
}

#[test]
// trusted
fn golden_seg1013() {
    replay(include_str!("../golden/seg1013.csv"), &mc1r1_dsp_model::seg1013::SEG_1013);
}

#[test]
// trusted
fn golden_seg1014() {
    replay(include_str!("../golden/seg1014.csv"), &mc1r1_dsp_model::seg1014::SEG_1014);
}

#[test]
// trusted
fn golden_seg1015() {
    replay(include_str!("../golden/seg1015.csv"), &mc1r1_dsp_model::seg1015::SEG_1015);
}

#[test]
// trusted
fn golden_seg1016() {
    replay(include_str!("../golden/seg1016.csv"), &mc1r1_dsp_model::seg1016::SEG_1016);
}

#[test]
// trusted
fn golden_seg1017() {
    replay(include_str!("../golden/seg1017.csv"), &mc1r1_dsp_model::seg1017::SEG_1017);
}

#[test]
// trusted
fn golden_seg1018() {
    replay(include_str!("../golden/seg1018.csv"), &mc1r1_dsp_model::seg1018::SEG_1018);
}

#[test]
// trusted
fn golden_seg1019() {
    replay(include_str!("../golden/seg1019.csv"), &mc1r1_dsp_model::seg1019::SEG_1019);
}

#[test]
// trusted
fn golden_seg1020() {
    replay(include_str!("../golden/seg1020.csv"), &mc1r1_dsp_model::seg1020::SEG_1020);
}

#[test]
// trusted
fn golden_seg1021() {
    replay(include_str!("../golden/seg1021.csv"), &mc1r1_dsp_model::seg1021::SEG_1021);
}

#[test]
// trusted
fn golden_seg1022() {
    replay(include_str!("../golden/seg1022.csv"), &mc1r1_dsp_model::seg1022::SEG_1022);
}

#[test]
// trusted
fn golden_seg1023() {
    replay(include_str!("../golden/seg1023.csv"), &mc1r1_dsp_model::seg1023::SEG_1023);
}

#[test]
// trusted
fn golden_seg1024() {
    replay(include_str!("../golden/seg1024.csv"), &mc1r1_dsp_model::seg1024::SEG_1024);
}

#[test]
// trusted
fn golden_seg1025() {
    replay(include_str!("../golden/seg1025.csv"), &mc1r1_dsp_model::seg1025::SEG_1025);
}

#[test]
// trusted
fn golden_seg1026() {
    replay(include_str!("../golden/seg1026.csv"), &mc1r1_dsp_model::seg1026::SEG_1026);
}

#[test]
// trusted
fn golden_seg1027() {
    replay(include_str!("../golden/seg1027.csv"), &mc1r1_dsp_model::seg1027::SEG_1027);
}

#[test]
// trusted
fn golden_seg1028() {
    replay(include_str!("../golden/seg1028.csv"), &mc1r1_dsp_model::seg1028::SEG_1028);
}

#[test]
// trusted
fn golden_seg1029() {
    replay(include_str!("../golden/seg1029.csv"), &mc1r1_dsp_model::seg1029::SEG_1029);
}

#[test]
// trusted
fn golden_seg1030() {
    replay(include_str!("../golden/seg1030.csv"), &mc1r1_dsp_model::seg1030::SEG_1030);
}

#[test]
// trusted
fn golden_seg1031() {
    replay(include_str!("../golden/seg1031.csv"), &mc1r1_dsp_model::seg1031::SEG_1031);
}

#[test]
// trusted
fn golden_seg1032() {
    replay(include_str!("../golden/seg1032.csv"), &mc1r1_dsp_model::seg1032::SEG_1032);
}

#[test]
// trusted
fn golden_seg1033() {
    replay(include_str!("../golden/seg1033.csv"), &mc1r1_dsp_model::seg1033::SEG_1033);
}

#[test]
// trusted
fn golden_seg1034() {
    replay(include_str!("../golden/seg1034.csv"), &mc1r1_dsp_model::seg1034::SEG_1034);
}

#[test]
// probe_clean
fn golden_seg1039() {
    replay(include_str!("../golden/seg1039.csv"), &mc1r1_dsp_model::seg1039::SEG_1039);
}

#[test]
// probe_clean
fn golden_seg1040() {
    replay(include_str!("../golden/seg1040.csv"), &mc1r1_dsp_model::seg1040::SEG_1040);
}

#[test]
// probe_clean
fn golden_seg1041() {
    replay(include_str!("../golden/seg1041.csv"), &mc1r1_dsp_model::seg1041::SEG_1041);
}

#[test]
// probe_clean
fn golden_seg1042() {
    replay(include_str!("../golden/seg1042.csv"), &mc1r1_dsp_model::seg1042::SEG_1042);
}

#[test]
// probe_clean
fn golden_seg1043() {
    replay(include_str!("../golden/seg1043.csv"), &mc1r1_dsp_model::seg1043::SEG_1043);
}

#[test]
// probe_clean
fn golden_seg1044() {
    replay(include_str!("../golden/seg1044.csv"), &mc1r1_dsp_model::seg1044::SEG_1044);
}

#[test]
// probe_clean
fn golden_seg1045() {
    replay(include_str!("../golden/seg1045.csv"), &mc1r1_dsp_model::seg1045::SEG_1045);
}

#[test]
// probe_clean
fn golden_seg1046() {
    replay(include_str!("../golden/seg1046.csv"), &mc1r1_dsp_model::seg1046::SEG_1046);
}

#[test]
// probe_clean
fn golden_seg1047() {
    replay(include_str!("../golden/seg1047.csv"), &mc1r1_dsp_model::seg1047::SEG_1047);
}

#[test]
// probe_clean
fn golden_seg1048() {
    replay(include_str!("../golden/seg1048.csv"), &mc1r1_dsp_model::seg1048::SEG_1048);
}

#[test]
// probe_clean
fn golden_seg1049() {
    replay(include_str!("../golden/seg1049.csv"), &mc1r1_dsp_model::seg1049::SEG_1049);
}

#[test]
// probe_clean
fn golden_seg1050() {
    replay(include_str!("../golden/seg1050.csv"), &mc1r1_dsp_model::seg1050::SEG_1050);
}

#[test]
// probe_clean
fn golden_seg1051() {
    replay(include_str!("../golden/seg1051.csv"), &mc1r1_dsp_model::seg1051::SEG_1051);
}

#[test]
// probe_clean
fn golden_seg1052() {
    replay(include_str!("../golden/seg1052.csv"), &mc1r1_dsp_model::seg1052::SEG_1052);
}

#[test]
// probe_clean
fn golden_seg1053() {
    replay(include_str!("../golden/seg1053.csv"), &mc1r1_dsp_model::seg1053::SEG_1053);
}

#[test]
// probe_pending
fn golden_seg1056() {
    replay(include_str!("../golden/seg1056.csv"), &mc1r1_dsp_model::seg1056::SEG_1056);
}

#[test]
// probe_pending
fn golden_seg1057() {
    replay(include_str!("../golden/seg1057.csv"), &mc1r1_dsp_model::seg1057::SEG_1057);
}

#[test]
// probe_pending
fn golden_seg1058() {
    replay(include_str!("../golden/seg1058.csv"), &mc1r1_dsp_model::seg1058::SEG_1058);
}

#[test]
// probe_pending
fn golden_seg1059() {
    replay(include_str!("../golden/seg1059.csv"), &mc1r1_dsp_model::seg1059::SEG_1059);
}

#[test]
// probe_pending
fn golden_seg1060() {
    replay(include_str!("../golden/seg1060.csv"), &mc1r1_dsp_model::seg1060::SEG_1060);
}

#[test]
// probe_pending
fn golden_seg1061() {
    replay(include_str!("../golden/seg1061.csv"), &mc1r1_dsp_model::seg1061::SEG_1061);
}

#[test]
// probe_pending
fn golden_seg1062() {
    replay(include_str!("../golden/seg1062.csv"), &mc1r1_dsp_model::seg1062::SEG_1062);
}

#[test]
// probe_pending
fn golden_seg1063() {
    replay(include_str!("../golden/seg1063.csv"), &mc1r1_dsp_model::seg1063::SEG_1063);
}

#[test]
// probe_pending
fn golden_seg1064() {
    replay(include_str!("../golden/seg1064.csv"), &mc1r1_dsp_model::seg1064::SEG_1064);
}

#[test]
// probe_pending
fn golden_seg1065() {
    replay(include_str!("../golden/seg1065.csv"), &mc1r1_dsp_model::seg1065::SEG_1065);
}

#[test]
// probe_pending
fn golden_seg1066() {
    replay(include_str!("../golden/seg1066.csv"), &mc1r1_dsp_model::seg1066::SEG_1066);
}

#[test]
// probe_pending
fn golden_seg1067() {
    replay(include_str!("../golden/seg1067.csv"), &mc1r1_dsp_model::seg1067::SEG_1067);
}

#[test]
// probe_pending
fn golden_seg1068() {
    replay(include_str!("../golden/seg1068.csv"), &mc1r1_dsp_model::seg1068::SEG_1068);
}

#[test]
// probe_pending
fn golden_seg1069() {
    replay(include_str!("../golden/seg1069.csv"), &mc1r1_dsp_model::seg1069::SEG_1069);
}

#[test]
// probe_pending
fn golden_seg1070() {
    replay(include_str!("../golden/seg1070.csv"), &mc1r1_dsp_model::seg1070::SEG_1070);
}

#[test]
// probe_pending
fn golden_seg1071() {
    replay(include_str!("../golden/seg1071.csv"), &mc1r1_dsp_model::seg1071::SEG_1071);
}

#[test]
// probe_pending
fn golden_seg1072() {
    replay(include_str!("../golden/seg1072.csv"), &mc1r1_dsp_model::seg1072::SEG_1072);
}

#[test]
// trusted
fn golden_seg1073() {
    replay(include_str!("../golden/seg1073.csv"), &mc1r1_dsp_model::seg1073::SEG_1073);
}

#[test]
// trusted
fn golden_seg1074() {
    replay(include_str!("../golden/seg1074.csv"), &mc1r1_dsp_model::seg1074::SEG_1074);
}

#[test]
// trusted
fn golden_seg1075() {
    replay(include_str!("../golden/seg1075.csv"), &mc1r1_dsp_model::seg1075::SEG_1075);
}

#[test]
// trusted
fn golden_seg1076() {
    replay(include_str!("../golden/seg1076.csv"), &mc1r1_dsp_model::seg1076::SEG_1076);
}

#[test]
// trusted
fn golden_seg1077() {
    replay(include_str!("../golden/seg1077.csv"), &mc1r1_dsp_model::seg1077::SEG_1077);
}

#[test]
// trusted
fn golden_seg1078() {
    replay(include_str!("../golden/seg1078.csv"), &mc1r1_dsp_model::seg1078::SEG_1078);
}

#[test]
// trusted
fn golden_seg1079() {
    replay(include_str!("../golden/seg1079.csv"), &mc1r1_dsp_model::seg1079::SEG_1079);
}

#[test]
// trusted
fn golden_seg1080() {
    replay(include_str!("../golden/seg1080.csv"), &mc1r1_dsp_model::seg1080::SEG_1080);
}

#[test]
// trusted
fn golden_seg1081() {
    replay(include_str!("../golden/seg1081.csv"), &mc1r1_dsp_model::seg1081::SEG_1081);
}

#[test]
// trusted
fn golden_seg1082() {
    replay(include_str!("../golden/seg1082.csv"), &mc1r1_dsp_model::seg1082::SEG_1082);
}

#[test]
// trusted
fn golden_seg1083() {
    replay(include_str!("../golden/seg1083.csv"), &mc1r1_dsp_model::seg1083::SEG_1083);
}

#[test]
// trusted
fn golden_seg1084() {
    replay(include_str!("../golden/seg1084.csv"), &mc1r1_dsp_model::seg1084::SEG_1084);
}

#[test]
// trusted
fn golden_seg1085() {
    replay(include_str!("../golden/seg1085.csv"), &mc1r1_dsp_model::seg1085::SEG_1085);
}

#[test]
// trusted
fn golden_seg1086() {
    replay(include_str!("../golden/seg1086.csv"), &mc1r1_dsp_model::seg1086::SEG_1086);
}

#[test]
// trusted
fn golden_seg1087() {
    replay(include_str!("../golden/seg1087.csv"), &mc1r1_dsp_model::seg1087::SEG_1087);
}

#[test]
// trusted
fn golden_seg1088() {
    replay(include_str!("../golden/seg1088.csv"), &mc1r1_dsp_model::seg1088::SEG_1088);
}

#[test]
// trusted
fn golden_seg1089() {
    replay(include_str!("../golden/seg1089.csv"), &mc1r1_dsp_model::seg1089::SEG_1089);
}

#[test]
// trusted
fn golden_seg1090() {
    replay(include_str!("../golden/seg1090.csv"), &mc1r1_dsp_model::seg1090::SEG_1090);
}

#[test]
// trusted
fn golden_seg1091() {
    replay(include_str!("../golden/seg1091.csv"), &mc1r1_dsp_model::seg1091::SEG_1091);
}

#[test]
// trusted
fn golden_seg1092() {
    replay(include_str!("../golden/seg1092.csv"), &mc1r1_dsp_model::seg1092::SEG_1092);
}

#[test]
// trusted
fn golden_seg1093() {
    replay(include_str!("../golden/seg1093.csv"), &mc1r1_dsp_model::seg1093::SEG_1093);
}

#[test]
// trusted
fn golden_seg1094() {
    replay(include_str!("../golden/seg1094.csv"), &mc1r1_dsp_model::seg1094::SEG_1094);
}

#[test]
// trusted
fn golden_seg1095() {
    replay(include_str!("../golden/seg1095.csv"), &mc1r1_dsp_model::seg1095::SEG_1095);
}

#[test]
// trusted
fn golden_seg1096() {
    replay(include_str!("../golden/seg1096.csv"), &mc1r1_dsp_model::seg1096::SEG_1096);
}

#[test]
// trusted
fn golden_seg1097() {
    replay(include_str!("../golden/seg1097.csv"), &mc1r1_dsp_model::seg1097::SEG_1097);
}

#[test]
// trusted
fn golden_seg1098() {
    replay(include_str!("../golden/seg1098.csv"), &mc1r1_dsp_model::seg1098::SEG_1098);
}

#[test]
// trusted
fn golden_seg1099() {
    replay(include_str!("../golden/seg1099.csv"), &mc1r1_dsp_model::seg1099::SEG_1099);
}

#[test]
// trusted
fn golden_seg1100() {
    replay(include_str!("../golden/seg1100.csv"), &mc1r1_dsp_model::seg1100::SEG_1100);
}

#[test]
// trusted
fn golden_seg1101() {
    replay(include_str!("../golden/seg1101.csv"), &mc1r1_dsp_model::seg1101::SEG_1101);
}

#[test]
// trusted
fn golden_seg1102() {
    replay(include_str!("../golden/seg1102.csv"), &mc1r1_dsp_model::seg1102::SEG_1102);
}

#[test]
// trusted
fn golden_seg1103() {
    replay(include_str!("../golden/seg1103.csv"), &mc1r1_dsp_model::seg1103::SEG_1103);
}

#[test]
// trusted
fn golden_seg1104() {
    replay(include_str!("../golden/seg1104.csv"), &mc1r1_dsp_model::seg1104::SEG_1104);
}

#[test]
// trusted
fn golden_seg1105() {
    replay(include_str!("../golden/seg1105.csv"), &mc1r1_dsp_model::seg1105::SEG_1105);
}

#[test]
// trusted
fn golden_seg1106() {
    replay(include_str!("../golden/seg1106.csv"), &mc1r1_dsp_model::seg1106::SEG_1106);
}

#[test]
// trusted
fn golden_seg1107() {
    replay(include_str!("../golden/seg1107.csv"), &mc1r1_dsp_model::seg1107::SEG_1107);
}

#[test]
// trusted
fn golden_seg1108() {
    replay(include_str!("../golden/seg1108.csv"), &mc1r1_dsp_model::seg1108::SEG_1108);
}

#[test]
// trusted
fn golden_seg1109() {
    replay(include_str!("../golden/seg1109.csv"), &mc1r1_dsp_model::seg1109::SEG_1109);
}

#[test]
// trusted
fn golden_seg1110() {
    replay(include_str!("../golden/seg1110.csv"), &mc1r1_dsp_model::seg1110::SEG_1110);
}

#[test]
// trusted
fn golden_seg1111() {
    replay(include_str!("../golden/seg1111.csv"), &mc1r1_dsp_model::seg1111::SEG_1111);
}

#[test]
// trusted
fn golden_seg1112() {
    replay(include_str!("../golden/seg1112.csv"), &mc1r1_dsp_model::seg1112::SEG_1112);
}

#[test]
// trusted
fn golden_seg1113() {
    replay(include_str!("../golden/seg1113.csv"), &mc1r1_dsp_model::seg1113::SEG_1113);
}

#[test]
// trusted
fn golden_seg1114() {
    replay(include_str!("../golden/seg1114.csv"), &mc1r1_dsp_model::seg1114::SEG_1114);
}

#[test]
// trusted
fn golden_seg1115() {
    replay(include_str!("../golden/seg1115.csv"), &mc1r1_dsp_model::seg1115::SEG_1115);
}

#[test]
// trusted
fn golden_seg1116() {
    replay(include_str!("../golden/seg1116.csv"), &mc1r1_dsp_model::seg1116::SEG_1116);
}

#[test]
// trusted
fn golden_seg1117() {
    replay(include_str!("../golden/seg1117.csv"), &mc1r1_dsp_model::seg1117::SEG_1117);
}

#[test]
// trusted
fn golden_seg1118() {
    replay(include_str!("../golden/seg1118.csv"), &mc1r1_dsp_model::seg1118::SEG_1118);
}

#[test]
// trusted
fn golden_seg1119() {
    replay(include_str!("../golden/seg1119.csv"), &mc1r1_dsp_model::seg1119::SEG_1119);
}

#[test]
// trusted
fn golden_seg1120() {
    replay(include_str!("../golden/seg1120.csv"), &mc1r1_dsp_model::seg1120::SEG_1120);
}

#[test]
// trusted
fn golden_seg1121() {
    replay(include_str!("../golden/seg1121.csv"), &mc1r1_dsp_model::seg1121::SEG_1121);
}

#[test]
// trusted
fn golden_seg1122() {
    replay(include_str!("../golden/seg1122.csv"), &mc1r1_dsp_model::seg1122::SEG_1122);
}

#[test]
// trusted
fn golden_seg1123() {
    replay(include_str!("../golden/seg1123.csv"), &mc1r1_dsp_model::seg1123::SEG_1123);
}

#[test]
// trusted
fn golden_seg1124() {
    replay(include_str!("../golden/seg1124.csv"), &mc1r1_dsp_model::seg1124::SEG_1124);
}

#[test]
// trusted
fn golden_seg1125() {
    replay(include_str!("../golden/seg1125.csv"), &mc1r1_dsp_model::seg1125::SEG_1125);
}

#[test]
// trusted
fn golden_seg1126() {
    replay(include_str!("../golden/seg1126.csv"), &mc1r1_dsp_model::seg1126::SEG_1126);
}

#[test]
// trusted
fn golden_seg1127() {
    replay(include_str!("../golden/seg1127.csv"), &mc1r1_dsp_model::seg1127::SEG_1127);
}

#[test]
// trusted
fn golden_seg1128() {
    replay(include_str!("../golden/seg1128.csv"), &mc1r1_dsp_model::seg1128::SEG_1128);
}

#[test]
// trusted
fn golden_seg1129() {
    replay(include_str!("../golden/seg1129.csv"), &mc1r1_dsp_model::seg1129::SEG_1129);
}

#[test]
// probe_pending
fn golden_seg1132() {
    replay(include_str!("../golden/seg1132.csv"), &mc1r1_dsp_model::seg1132::SEG_1132);
}

#[test]
// probe_pending
fn golden_seg1133() {
    replay(include_str!("../golden/seg1133.csv"), &mc1r1_dsp_model::seg1133::SEG_1133);
}

#[test]
// probe_pending
fn golden_seg1134() {
    replay(include_str!("../golden/seg1134.csv"), &mc1r1_dsp_model::seg1134::SEG_1134);
}

#[test]
// probe_pending
fn golden_seg1135() {
    replay(include_str!("../golden/seg1135.csv"), &mc1r1_dsp_model::seg1135::SEG_1135);
}

#[test]
// probe_pending
fn golden_seg1136() {
    replay(include_str!("../golden/seg1136.csv"), &mc1r1_dsp_model::seg1136::SEG_1136);
}

#[test]
// probe_pending
fn golden_seg1137() {
    replay(include_str!("../golden/seg1137.csv"), &mc1r1_dsp_model::seg1137::SEG_1137);
}

#[test]
// probe_pending
fn golden_seg1138() {
    replay(include_str!("../golden/seg1138.csv"), &mc1r1_dsp_model::seg1138::SEG_1138);
}

#[test]
// probe_pending
fn golden_seg1139() {
    replay(include_str!("../golden/seg1139.csv"), &mc1r1_dsp_model::seg1139::SEG_1139);
}

#[test]
// probe_pending
fn golden_seg1140() {
    replay(include_str!("../golden/seg1140.csv"), &mc1r1_dsp_model::seg1140::SEG_1140);
}

#[test]
// probe_pending
fn golden_seg1141() {
    replay(include_str!("../golden/seg1141.csv"), &mc1r1_dsp_model::seg1141::SEG_1141);
}

#[test]
// probe_pending
fn golden_seg1142() {
    replay(include_str!("../golden/seg1142.csv"), &mc1r1_dsp_model::seg1142::SEG_1142);
}

#[test]
// probe_pending
fn golden_seg1143() {
    replay(include_str!("../golden/seg1143.csv"), &mc1r1_dsp_model::seg1143::SEG_1143);
}

#[test]
// probe_pending
fn golden_seg1144() {
    replay(include_str!("../golden/seg1144.csv"), &mc1r1_dsp_model::seg1144::SEG_1144);
}

#[test]
// probe_pending
fn golden_seg1145() {
    replay(include_str!("../golden/seg1145.csv"), &mc1r1_dsp_model::seg1145::SEG_1145);
}

#[test]
// probe_pending
fn golden_seg1146() {
    replay(include_str!("../golden/seg1146.csv"), &mc1r1_dsp_model::seg1146::SEG_1146);
}

#[test]
// probe_pending
fn golden_seg1147() {
    replay(include_str!("../golden/seg1147.csv"), &mc1r1_dsp_model::seg1147::SEG_1147);
}

#[test]
// probe_pending
fn golden_seg1148() {
    replay(include_str!("../golden/seg1148.csv"), &mc1r1_dsp_model::seg1148::SEG_1148);
}

#[test]
// trusted
fn golden_seg1149() {
    replay(include_str!("../golden/seg1149.csv"), &mc1r1_dsp_model::seg1149::SEG_1149);
}

#[test]
// trusted
fn golden_seg1150() {
    replay(include_str!("../golden/seg1150.csv"), &mc1r1_dsp_model::seg1150::SEG_1150);
}

#[test]
// trusted
fn golden_seg1151() {
    replay(include_str!("../golden/seg1151.csv"), &mc1r1_dsp_model::seg1151::SEG_1151);
}

#[test]
// trusted
fn golden_seg1152() {
    replay(include_str!("../golden/seg1152.csv"), &mc1r1_dsp_model::seg1152::SEG_1152);
}

#[test]
// trusted
fn golden_seg1153() {
    replay(include_str!("../golden/seg1153.csv"), &mc1r1_dsp_model::seg1153::SEG_1153);
}

#[test]
// trusted
fn golden_seg1154() {
    replay(include_str!("../golden/seg1154.csv"), &mc1r1_dsp_model::seg1154::SEG_1154);
}

#[test]
// trusted
fn golden_seg1155() {
    replay(include_str!("../golden/seg1155.csv"), &mc1r1_dsp_model::seg1155::SEG_1155);
}

#[test]
// trusted
fn golden_seg1156() {
    replay(include_str!("../golden/seg1156.csv"), &mc1r1_dsp_model::seg1156::SEG_1156);
}

#[test]
// trusted
fn golden_seg1157() {
    replay(include_str!("../golden/seg1157.csv"), &mc1r1_dsp_model::seg1157::SEG_1157);
}

#[test]
// trusted
fn golden_seg1158() {
    replay(include_str!("../golden/seg1158.csv"), &mc1r1_dsp_model::seg1158::SEG_1158);
}

#[test]
// trusted
fn golden_seg1159() {
    replay(include_str!("../golden/seg1159.csv"), &mc1r1_dsp_model::seg1159::SEG_1159);
}

#[test]
// trusted
fn golden_seg1160() {
    replay(include_str!("../golden/seg1160.csv"), &mc1r1_dsp_model::seg1160::SEG_1160);
}

#[test]
// trusted
fn golden_seg1161() {
    replay(include_str!("../golden/seg1161.csv"), &mc1r1_dsp_model::seg1161::SEG_1161);
}

#[test]
// trusted
fn golden_seg1162() {
    replay(include_str!("../golden/seg1162.csv"), &mc1r1_dsp_model::seg1162::SEG_1162);
}

#[test]
// trusted
fn golden_seg1163() {
    replay(include_str!("../golden/seg1163.csv"), &mc1r1_dsp_model::seg1163::SEG_1163);
}

#[test]
// trusted
fn golden_seg1164() {
    replay(include_str!("../golden/seg1164.csv"), &mc1r1_dsp_model::seg1164::SEG_1164);
}

#[test]
// trusted
fn golden_seg1165() {
    replay(include_str!("../golden/seg1165.csv"), &mc1r1_dsp_model::seg1165::SEG_1165);
}

#[test]
// trusted
fn golden_seg1166() {
    replay(include_str!("../golden/seg1166.csv"), &mc1r1_dsp_model::seg1166::SEG_1166);
}

#[test]
// trusted
fn golden_seg1167() {
    replay(include_str!("../golden/seg1167.csv"), &mc1r1_dsp_model::seg1167::SEG_1167);
}

#[test]
// trusted
fn golden_seg1168() {
    replay(include_str!("../golden/seg1168.csv"), &mc1r1_dsp_model::seg1168::SEG_1168);
}

#[test]
// trusted
fn golden_seg1169() {
    replay(include_str!("../golden/seg1169.csv"), &mc1r1_dsp_model::seg1169::SEG_1169);
}

#[test]
// trusted
fn golden_seg1170() {
    replay(include_str!("../golden/seg1170.csv"), &mc1r1_dsp_model::seg1170::SEG_1170);
}

#[test]
// trusted
fn golden_seg1171() {
    replay(include_str!("../golden/seg1171.csv"), &mc1r1_dsp_model::seg1171::SEG_1171);
}

#[test]
// trusted
fn golden_seg1172() {
    replay(include_str!("../golden/seg1172.csv"), &mc1r1_dsp_model::seg1172::SEG_1172);
}

#[test]
// trusted
fn golden_seg1173() {
    replay(include_str!("../golden/seg1173.csv"), &mc1r1_dsp_model::seg1173::SEG_1173);
}

#[test]
// trusted
fn golden_seg1174() {
    replay(include_str!("../golden/seg1174.csv"), &mc1r1_dsp_model::seg1174::SEG_1174);
}

#[test]
// trusted
fn golden_seg1175() {
    replay(include_str!("../golden/seg1175.csv"), &mc1r1_dsp_model::seg1175::SEG_1175);
}

#[test]
// trusted
fn golden_seg1176() {
    replay(include_str!("../golden/seg1176.csv"), &mc1r1_dsp_model::seg1176::SEG_1176);
}

#[test]
// trusted
fn golden_seg1177() {
    replay(include_str!("../golden/seg1177.csv"), &mc1r1_dsp_model::seg1177::SEG_1177);
}

#[test]
// trusted
fn golden_seg1178() {
    replay(include_str!("../golden/seg1178.csv"), &mc1r1_dsp_model::seg1178::SEG_1178);
}

#[test]
// trusted
fn golden_seg1179() {
    replay(include_str!("../golden/seg1179.csv"), &mc1r1_dsp_model::seg1179::SEG_1179);
}

#[test]
// trusted
fn golden_seg1180() {
    replay(include_str!("../golden/seg1180.csv"), &mc1r1_dsp_model::seg1180::SEG_1180);
}

#[test]
// trusted
fn golden_seg1181() {
    replay(include_str!("../golden/seg1181.csv"), &mc1r1_dsp_model::seg1181::SEG_1181);
}

#[test]
// trusted
fn golden_seg1182() {
    replay(include_str!("../golden/seg1182.csv"), &mc1r1_dsp_model::seg1182::SEG_1182);
}

#[test]
// trusted
fn golden_seg1183() {
    replay(include_str!("../golden/seg1183.csv"), &mc1r1_dsp_model::seg1183::SEG_1183);
}

#[test]
// trusted
fn golden_seg1184() {
    replay(include_str!("../golden/seg1184.csv"), &mc1r1_dsp_model::seg1184::SEG_1184);
}

#[test]
// trusted
fn golden_seg1185() {
    replay(include_str!("../golden/seg1185.csv"), &mc1r1_dsp_model::seg1185::SEG_1185);
}

#[test]
// trusted
fn golden_seg1186() {
    replay(include_str!("../golden/seg1186.csv"), &mc1r1_dsp_model::seg1186::SEG_1186);
}

#[test]
// trusted
fn golden_seg1187() {
    replay(include_str!("../golden/seg1187.csv"), &mc1r1_dsp_model::seg1187::SEG_1187);
}

#[test]
// trusted
fn golden_seg1188() {
    replay(include_str!("../golden/seg1188.csv"), &mc1r1_dsp_model::seg1188::SEG_1188);
}

#[test]
// trusted
fn golden_seg1189() {
    replay(include_str!("../golden/seg1189.csv"), &mc1r1_dsp_model::seg1189::SEG_1189);
}

#[test]
// trusted
fn golden_seg1190() {
    replay(include_str!("../golden/seg1190.csv"), &mc1r1_dsp_model::seg1190::SEG_1190);
}

#[test]
// trusted
fn golden_seg1191() {
    replay(include_str!("../golden/seg1191.csv"), &mc1r1_dsp_model::seg1191::SEG_1191);
}

#[test]
// trusted
fn golden_seg1192() {
    replay(include_str!("../golden/seg1192.csv"), &mc1r1_dsp_model::seg1192::SEG_1192);
}

#[test]
// trusted
fn golden_seg1193() {
    replay(include_str!("../golden/seg1193.csv"), &mc1r1_dsp_model::seg1193::SEG_1193);
}

#[test]
// trusted
fn golden_seg1194() {
    replay(include_str!("../golden/seg1194.csv"), &mc1r1_dsp_model::seg1194::SEG_1194);
}

#[test]
// trusted
fn golden_seg1195() {
    replay(include_str!("../golden/seg1195.csv"), &mc1r1_dsp_model::seg1195::SEG_1195);
}

#[test]
// trusted
fn golden_seg1196() {
    replay(include_str!("../golden/seg1196.csv"), &mc1r1_dsp_model::seg1196::SEG_1196);
}

#[test]
// trusted
fn golden_seg1197() {
    replay(include_str!("../golden/seg1197.csv"), &mc1r1_dsp_model::seg1197::SEG_1197);
}

#[test]
// trusted
fn golden_seg1198() {
    replay(include_str!("../golden/seg1198.csv"), &mc1r1_dsp_model::seg1198::SEG_1198);
}

#[test]
// trusted
fn golden_seg1199() {
    replay(include_str!("../golden/seg1199.csv"), &mc1r1_dsp_model::seg1199::SEG_1199);
}

#[test]
// trusted
fn golden_seg1200() {
    replay(include_str!("../golden/seg1200.csv"), &mc1r1_dsp_model::seg1200::SEG_1200);
}

#[test]
// trusted
fn golden_seg1201() {
    replay(include_str!("../golden/seg1201.csv"), &mc1r1_dsp_model::seg1201::SEG_1201);
}

#[test]
// trusted
fn golden_seg1202() {
    replay(include_str!("../golden/seg1202.csv"), &mc1r1_dsp_model::seg1202::SEG_1202);
}

#[test]
// trusted
fn golden_seg1203() {
    replay(include_str!("../golden/seg1203.csv"), &mc1r1_dsp_model::seg1203::SEG_1203);
}

#[test]
// trusted
fn golden_seg1204() {
    replay(include_str!("../golden/seg1204.csv"), &mc1r1_dsp_model::seg1204::SEG_1204);
}

#[test]
// trusted
fn golden_seg1205() {
    replay(include_str!("../golden/seg1205.csv"), &mc1r1_dsp_model::seg1205::SEG_1205);
}

#[test]
// probe_pending
fn golden_seg1206() {
    replay(include_str!("../golden/seg1206.csv"), &mc1r1_dsp_model::seg1206::SEG_1206);
}

#[test]
// probe_pending
fn golden_seg1207() {
    replay(include_str!("../golden/seg1207.csv"), &mc1r1_dsp_model::seg1207::SEG_1207);
}

#[test]
// probe_pending
fn golden_seg1208() {
    replay(include_str!("../golden/seg1208.csv"), &mc1r1_dsp_model::seg1208::SEG_1208);
}

#[test]
// probe_pending
fn golden_seg1209() {
    replay(include_str!("../golden/seg1209.csv"), &mc1r1_dsp_model::seg1209::SEG_1209);
}

#[test]
// probe_pending
fn golden_seg1210() {
    replay(include_str!("../golden/seg1210.csv"), &mc1r1_dsp_model::seg1210::SEG_1210);
}

#[test]
// probe_pending
fn golden_seg1211() {
    replay(include_str!("../golden/seg1211.csv"), &mc1r1_dsp_model::seg1211::SEG_1211);
}

#[test]
// probe_pending
fn golden_seg1212() {
    replay(include_str!("../golden/seg1212.csv"), &mc1r1_dsp_model::seg1212::SEG_1212);
}

#[test]
// probe_pending
fn golden_seg1213() {
    replay(include_str!("../golden/seg1213.csv"), &mc1r1_dsp_model::seg1213::SEG_1213);
}

#[test]
// probe_pending
fn golden_seg1214() {
    replay(include_str!("../golden/seg1214.csv"), &mc1r1_dsp_model::seg1214::SEG_1214);
}

#[test]
// probe_pending
fn golden_seg1215() {
    replay(include_str!("../golden/seg1215.csv"), &mc1r1_dsp_model::seg1215::SEG_1215);
}

#[test]
// probe_pending
fn golden_seg1216() {
    replay(include_str!("../golden/seg1216.csv"), &mc1r1_dsp_model::seg1216::SEG_1216);
}

#[test]
// probe_pending
fn golden_seg1217() {
    replay(include_str!("../golden/seg1217.csv"), &mc1r1_dsp_model::seg1217::SEG_1217);
}

#[test]
// probe_pending
fn golden_seg1218() {
    replay(include_str!("../golden/seg1218.csv"), &mc1r1_dsp_model::seg1218::SEG_1218);
}

#[test]
// probe_pending
fn golden_seg1219() {
    replay(include_str!("../golden/seg1219.csv"), &mc1r1_dsp_model::seg1219::SEG_1219);
}

#[test]
// probe_pending
fn golden_seg1220() {
    replay(include_str!("../golden/seg1220.csv"), &mc1r1_dsp_model::seg1220::SEG_1220);
}

#[test]
// probe_pending
fn golden_seg1221() {
    replay(include_str!("../golden/seg1221.csv"), &mc1r1_dsp_model::seg1221::SEG_1221);
}

#[test]
// probe_pending
fn golden_seg1222() {
    replay(include_str!("../golden/seg1222.csv"), &mc1r1_dsp_model::seg1222::SEG_1222);
}

#[test]
// probe_pending
fn golden_seg1223() {
    replay(include_str!("../golden/seg1223.csv"), &mc1r1_dsp_model::seg1223::SEG_1223);
}

#[test]
// probe_pending
fn golden_seg1224() {
    replay(include_str!("../golden/seg1224.csv"), &mc1r1_dsp_model::seg1224::SEG_1224);
}

#[test]
// probe_pending
fn golden_seg1225() {
    replay(include_str!("../golden/seg1225.csv"), &mc1r1_dsp_model::seg1225::SEG_1225);
}

#[test]
// probe_pending
fn golden_seg1226() {
    replay(include_str!("../golden/seg1226.csv"), &mc1r1_dsp_model::seg1226::SEG_1226);
}

#[test]
// probe_pending
fn golden_seg1227() {
    replay(include_str!("../golden/seg1227.csv"), &mc1r1_dsp_model::seg1227::SEG_1227);
}

#[test]
// probe_pending
fn golden_seg1228() {
    replay(include_str!("../golden/seg1228.csv"), &mc1r1_dsp_model::seg1228::SEG_1228);
}

#[test]
// probe_pending
fn golden_seg1229() {
    replay(include_str!("../golden/seg1229.csv"), &mc1r1_dsp_model::seg1229::SEG_1229);
}

#[test]
// probe_pending
fn golden_seg1230() {
    replay(include_str!("../golden/seg1230.csv"), &mc1r1_dsp_model::seg1230::SEG_1230);
}

#[test]
// probe_pending
fn golden_seg1231() {
    replay(include_str!("../golden/seg1231.csv"), &mc1r1_dsp_model::seg1231::SEG_1231);
}

#[test]
// probe_pending
fn golden_seg1232() {
    replay(include_str!("../golden/seg1232.csv"), &mc1r1_dsp_model::seg1232::SEG_1232);
}

#[test]
// probe_pending
fn golden_seg1233() {
    replay(include_str!("../golden/seg1233.csv"), &mc1r1_dsp_model::seg1233::SEG_1233);
}

#[test]
// probe_pending
fn golden_seg1234() {
    replay(include_str!("../golden/seg1234.csv"), &mc1r1_dsp_model::seg1234::SEG_1234);
}

#[test]
// probe_pending
fn golden_seg1235() {
    replay(include_str!("../golden/seg1235.csv"), &mc1r1_dsp_model::seg1235::SEG_1235);
}

#[test]
// probe_pending
fn golden_seg1236() {
    replay(include_str!("../golden/seg1236.csv"), &mc1r1_dsp_model::seg1236::SEG_1236);
}

#[test]
// probe_pending
fn golden_seg1237() {
    replay(include_str!("../golden/seg1237.csv"), &mc1r1_dsp_model::seg1237::SEG_1237);
}

#[test]
// probe_pending
fn golden_seg1238() {
    replay(include_str!("../golden/seg1238.csv"), &mc1r1_dsp_model::seg1238::SEG_1238);
}

#[test]
// probe_pending
fn golden_seg1239() {
    replay(include_str!("../golden/seg1239.csv"), &mc1r1_dsp_model::seg1239::SEG_1239);
}

#[test]
// probe_pending
fn golden_seg1240() {
    replay(include_str!("../golden/seg1240.csv"), &mc1r1_dsp_model::seg1240::SEG_1240);
}

#[test]
// probe_pending
fn golden_seg1241() {
    replay(include_str!("../golden/seg1241.csv"), &mc1r1_dsp_model::seg1241::SEG_1241);
}

#[test]
// probe_pending
fn golden_seg1242() {
    replay(include_str!("../golden/seg1242.csv"), &mc1r1_dsp_model::seg1242::SEG_1242);
}

#[test]
// probe_pending
fn golden_seg1243() {
    replay(include_str!("../golden/seg1243.csv"), &mc1r1_dsp_model::seg1243::SEG_1243);
}

#[test]
// probe_clean
fn golden_seg1244() {
    replay(include_str!("../golden/seg1244.csv"), &mc1r1_dsp_model::seg1244::SEG_1244);
}

#[test]
// probe_clean
fn golden_seg1245() {
    replay(include_str!("../golden/seg1245.csv"), &mc1r1_dsp_model::seg1245::SEG_1245);
}

#[test]
// probe_clean
fn golden_seg1246() {
    replay(include_str!("../golden/seg1246.csv"), &mc1r1_dsp_model::seg1246::SEG_1246);
}

#[test]
// probe_clean
fn golden_seg1247() {
    replay(include_str!("../golden/seg1247.csv"), &mc1r1_dsp_model::seg1247::SEG_1247);
}

#[test]
// probe_clean
fn golden_seg1248() {
    replay(include_str!("../golden/seg1248.csv"), &mc1r1_dsp_model::seg1248::SEG_1248);
}

#[test]
// probe_clean
fn golden_seg1249() {
    replay(include_str!("../golden/seg1249.csv"), &mc1r1_dsp_model::seg1249::SEG_1249);
}

#[test]
// probe_clean
fn golden_seg1250() {
    replay(include_str!("../golden/seg1250.csv"), &mc1r1_dsp_model::seg1250::SEG_1250);
}

#[test]
// probe_clean
fn golden_seg1251() {
    replay(include_str!("../golden/seg1251.csv"), &mc1r1_dsp_model::seg1251::SEG_1251);
}

#[test]
// probe_clean
fn golden_seg1252() {
    replay(include_str!("../golden/seg1252.csv"), &mc1r1_dsp_model::seg1252::SEG_1252);
}

#[test]
// probe_clean
fn golden_seg1253() {
    replay(include_str!("../golden/seg1253.csv"), &mc1r1_dsp_model::seg1253::SEG_1253);
}

#[test]
// probe_clean
fn golden_seg1254() {
    replay(include_str!("../golden/seg1254.csv"), &mc1r1_dsp_model::seg1254::SEG_1254);
}

#[test]
// probe_clean
fn golden_seg1255() {
    replay(include_str!("../golden/seg1255.csv"), &mc1r1_dsp_model::seg1255::SEG_1255);
}

#[test]
// probe_clean
fn golden_seg1256() {
    replay(include_str!("../golden/seg1256.csv"), &mc1r1_dsp_model::seg1256::SEG_1256);
}

#[test]
// probe_clean
fn golden_seg1257() {
    replay(include_str!("../golden/seg1257.csv"), &mc1r1_dsp_model::seg1257::SEG_1257);
}

#[test]
// probe_clean
fn golden_seg1258() {
    replay(include_str!("../golden/seg1258.csv"), &mc1r1_dsp_model::seg1258::SEG_1258);
}

#[test]
// probe_clean
fn golden_seg1259() {
    replay(include_str!("../golden/seg1259.csv"), &mc1r1_dsp_model::seg1259::SEG_1259);
}

#[test]
// probe_clean
fn golden_seg1260() {
    replay(include_str!("../golden/seg1260.csv"), &mc1r1_dsp_model::seg1260::SEG_1260);
}

#[test]
// probe_clean
fn golden_seg1261() {
    replay(include_str!("../golden/seg1261.csv"), &mc1r1_dsp_model::seg1261::SEG_1261);
}

#[test]
// probe_clean
fn golden_seg1262() {
    replay(include_str!("../golden/seg1262.csv"), &mc1r1_dsp_model::seg1262::SEG_1262);
}

#[test]
// probe_pending
fn golden_seg1263() {
    replay(include_str!("../golden/seg1263.csv"), &mc1r1_dsp_model::seg1263::SEG_1263);
}

#[test]
// probe_pending
fn golden_seg1264() {
    replay(include_str!("../golden/seg1264.csv"), &mc1r1_dsp_model::seg1264::SEG_1264);
}

#[test]
// probe_pending
fn golden_seg1265() {
    replay(include_str!("../golden/seg1265.csv"), &mc1r1_dsp_model::seg1265::SEG_1265);
}

#[test]
// probe_pending
fn golden_seg1266() {
    replay(include_str!("../golden/seg1266.csv"), &mc1r1_dsp_model::seg1266::SEG_1266);
}

#[test]
// probe_pending
fn golden_seg1267() {
    replay(include_str!("../golden/seg1267.csv"), &mc1r1_dsp_model::seg1267::SEG_1267);
}

#[test]
// probe_pending
fn golden_seg1268() {
    replay(include_str!("../golden/seg1268.csv"), &mc1r1_dsp_model::seg1268::SEG_1268);
}

#[test]
// probe_pending
fn golden_seg1269() {
    replay(include_str!("../golden/seg1269.csv"), &mc1r1_dsp_model::seg1269::SEG_1269);
}

#[test]
// probe_pending
fn golden_seg1270() {
    replay(include_str!("../golden/seg1270.csv"), &mc1r1_dsp_model::seg1270::SEG_1270);
}

#[test]
// probe_pending
fn golden_seg1271() {
    replay(include_str!("../golden/seg1271.csv"), &mc1r1_dsp_model::seg1271::SEG_1271);
}

#[test]
// probe_pending
fn golden_seg1272() {
    replay(include_str!("../golden/seg1272.csv"), &mc1r1_dsp_model::seg1272::SEG_1272);
}

#[test]
// probe_pending
fn golden_seg1273() {
    replay(include_str!("../golden/seg1273.csv"), &mc1r1_dsp_model::seg1273::SEG_1273);
}

#[test]
// probe_pending
fn golden_seg1274() {
    replay(include_str!("../golden/seg1274.csv"), &mc1r1_dsp_model::seg1274::SEG_1274);
}

#[test]
// probe_pending
fn golden_seg1275() {
    replay(include_str!("../golden/seg1275.csv"), &mc1r1_dsp_model::seg1275::SEG_1275);
}

#[test]
// probe_pending
fn golden_seg1276() {
    replay(include_str!("../golden/seg1276.csv"), &mc1r1_dsp_model::seg1276::SEG_1276);
}

#[test]
// probe_pending
fn golden_seg1277() {
    replay(include_str!("../golden/seg1277.csv"), &mc1r1_dsp_model::seg1277::SEG_1277);
}

#[test]
// probe_pending
fn golden_seg1278() {
    replay(include_str!("../golden/seg1278.csv"), &mc1r1_dsp_model::seg1278::SEG_1278);
}

#[test]
// probe_pending
fn golden_seg1279() {
    replay(include_str!("../golden/seg1279.csv"), &mc1r1_dsp_model::seg1279::SEG_1279);
}

#[test]
// probe_pending
fn golden_seg1280() {
    replay(include_str!("../golden/seg1280.csv"), &mc1r1_dsp_model::seg1280::SEG_1280);
}

#[test]
// probe_pending
fn golden_seg1281() {
    replay(include_str!("../golden/seg1281.csv"), &mc1r1_dsp_model::seg1281::SEG_1281);
}

#[test]
// trusted
fn golden_seg1282() {
    replay(include_str!("../golden/seg1282.csv"), &mc1r1_dsp_model::seg1282::SEG_1282);
}

#[test]
// trusted
fn golden_seg1283() {
    replay(include_str!("../golden/seg1283.csv"), &mc1r1_dsp_model::seg1283::SEG_1283);
}

#[test]
// trusted
fn golden_seg1284() {
    replay(include_str!("../golden/seg1284.csv"), &mc1r1_dsp_model::seg1284::SEG_1284);
}

#[test]
// trusted
fn golden_seg1285() {
    replay(include_str!("../golden/seg1285.csv"), &mc1r1_dsp_model::seg1285::SEG_1285);
}

#[test]
// trusted
fn golden_seg1286() {
    replay(include_str!("../golden/seg1286.csv"), &mc1r1_dsp_model::seg1286::SEG_1286);
}

#[test]
// trusted
fn golden_seg1287() {
    replay(include_str!("../golden/seg1287.csv"), &mc1r1_dsp_model::seg1287::SEG_1287);
}

#[test]
// trusted
fn golden_seg1288() {
    replay(include_str!("../golden/seg1288.csv"), &mc1r1_dsp_model::seg1288::SEG_1288);
}

#[test]
// trusted
fn golden_seg1289() {
    replay(include_str!("../golden/seg1289.csv"), &mc1r1_dsp_model::seg1289::SEG_1289);
}

#[test]
// trusted
fn golden_seg1290() {
    replay(include_str!("../golden/seg1290.csv"), &mc1r1_dsp_model::seg1290::SEG_1290);
}

#[test]
// trusted
fn golden_seg1291() {
    replay(include_str!("../golden/seg1291.csv"), &mc1r1_dsp_model::seg1291::SEG_1291);
}

#[test]
// trusted
fn golden_seg1292() {
    replay(include_str!("../golden/seg1292.csv"), &mc1r1_dsp_model::seg1292::SEG_1292);
}

#[test]
// trusted
fn golden_seg1293() {
    replay(include_str!("../golden/seg1293.csv"), &mc1r1_dsp_model::seg1293::SEG_1293);
}

#[test]
// trusted
fn golden_seg1294() {
    replay(include_str!("../golden/seg1294.csv"), &mc1r1_dsp_model::seg1294::SEG_1294);
}

#[test]
// trusted
fn golden_seg1295() {
    replay(include_str!("../golden/seg1295.csv"), &mc1r1_dsp_model::seg1295::SEG_1295);
}

#[test]
// trusted
fn golden_seg1296() {
    replay(include_str!("../golden/seg1296.csv"), &mc1r1_dsp_model::seg1296::SEG_1296);
}

#[test]
// trusted
fn golden_seg1297() {
    replay(include_str!("../golden/seg1297.csv"), &mc1r1_dsp_model::seg1297::SEG_1297);
}

#[test]
// trusted
fn golden_seg1298() {
    replay(include_str!("../golden/seg1298.csv"), &mc1r1_dsp_model::seg1298::SEG_1298);
}

#[test]
// trusted
fn golden_seg1299() {
    replay(include_str!("../golden/seg1299.csv"), &mc1r1_dsp_model::seg1299::SEG_1299);
}

#[test]
// trusted
fn golden_seg1300() {
    replay(include_str!("../golden/seg1300.csv"), &mc1r1_dsp_model::seg1300::SEG_1300);
}

#[test]
// trusted
fn golden_seg1304() {
    replay(include_str!("../golden/seg1304.csv"), &mc1r1_dsp_model::seg1304::SEG_1304);
}

#[test]
// trusted
fn golden_seg1305() {
    replay(include_str!("../golden/seg1305.csv"), &mc1r1_dsp_model::seg1305::SEG_1305);
}

#[test]
// trusted
fn golden_seg1306() {
    replay(include_str!("../golden/seg1306.csv"), &mc1r1_dsp_model::seg1306::SEG_1306);
}

#[test]
// trusted
fn golden_seg1307() {
    replay(include_str!("../golden/seg1307.csv"), &mc1r1_dsp_model::seg1307::SEG_1307);
}

#[test]
// trusted
fn golden_seg1308() {
    replay(include_str!("../golden/seg1308.csv"), &mc1r1_dsp_model::seg1308::SEG_1308);
}

#[test]
// trusted
fn golden_seg1309() {
    replay(include_str!("../golden/seg1309.csv"), &mc1r1_dsp_model::seg1309::SEG_1309);
}

#[test]
// trusted
fn golden_seg1310() {
    replay(include_str!("../golden/seg1310.csv"), &mc1r1_dsp_model::seg1310::SEG_1310);
}

#[test]
// trusted
fn golden_seg1311() {
    replay(include_str!("../golden/seg1311.csv"), &mc1r1_dsp_model::seg1311::SEG_1311);
}

#[test]
// trusted
fn golden_seg1312() {
    replay(include_str!("../golden/seg1312.csv"), &mc1r1_dsp_model::seg1312::SEG_1312);
}

#[test]
// trusted
fn golden_seg1313() {
    replay(include_str!("../golden/seg1313.csv"), &mc1r1_dsp_model::seg1313::SEG_1313);
}

#[test]
// trusted
fn golden_seg1314() {
    replay(include_str!("../golden/seg1314.csv"), &mc1r1_dsp_model::seg1314::SEG_1314);
}

#[test]
// trusted
fn golden_seg1315() {
    replay(include_str!("../golden/seg1315.csv"), &mc1r1_dsp_model::seg1315::SEG_1315);
}

#[test]
// trusted
fn golden_seg1316() {
    replay(include_str!("../golden/seg1316.csv"), &mc1r1_dsp_model::seg1316::SEG_1316);
}

#[test]
// trusted
fn golden_seg1317() {
    replay(include_str!("../golden/seg1317.csv"), &mc1r1_dsp_model::seg1317::SEG_1317);
}

#[test]
// trusted
fn golden_seg1318() {
    replay(include_str!("../golden/seg1318.csv"), &mc1r1_dsp_model::seg1318::SEG_1318);
}

#[test]
// trusted
fn golden_seg1319() {
    replay(include_str!("../golden/seg1319.csv"), &mc1r1_dsp_model::seg1319::SEG_1319);
}

#[test]
// trusted
fn golden_seg1321() {
    replay(include_str!("../golden/seg1321.csv"), &mc1r1_dsp_model::seg1321::SEG_1321);
}

#[test]
// trusted
fn golden_seg1322() {
    replay(include_str!("../golden/seg1322.csv"), &mc1r1_dsp_model::seg1322::SEG_1322);
}

#[test]
// trusted
fn golden_seg1323() {
    replay(include_str!("../golden/seg1323.csv"), &mc1r1_dsp_model::seg1323::SEG_1323);
}

#[test]
// trusted
fn golden_seg1324() {
    replay(include_str!("../golden/seg1324.csv"), &mc1r1_dsp_model::seg1324::SEG_1324);
}

#[test]
// trusted
fn golden_seg1325() {
    replay(include_str!("../golden/seg1325.csv"), &mc1r1_dsp_model::seg1325::SEG_1325);
}

#[test]
// trusted
fn golden_seg1326() {
    replay(include_str!("../golden/seg1326.csv"), &mc1r1_dsp_model::seg1326::SEG_1326);
}

#[test]
// trusted
fn golden_seg1327() {
    replay(include_str!("../golden/seg1327.csv"), &mc1r1_dsp_model::seg1327::SEG_1327);
}

#[test]
// trusted
fn golden_seg1328() {
    replay(include_str!("../golden/seg1328.csv"), &mc1r1_dsp_model::seg1328::SEG_1328);
}

#[test]
// trusted
fn golden_seg1329() {
    replay(include_str!("../golden/seg1329.csv"), &mc1r1_dsp_model::seg1329::SEG_1329);
}

#[test]
// trusted
fn golden_seg1330() {
    replay(include_str!("../golden/seg1330.csv"), &mc1r1_dsp_model::seg1330::SEG_1330);
}

#[test]
// trusted
fn golden_seg1331() {
    replay(include_str!("../golden/seg1331.csv"), &mc1r1_dsp_model::seg1331::SEG_1331);
}

#[test]
// trusted
fn golden_seg1332() {
    replay(include_str!("../golden/seg1332.csv"), &mc1r1_dsp_model::seg1332::SEG_1332);
}

#[test]
// trusted
fn golden_seg1333() {
    replay(include_str!("../golden/seg1333.csv"), &mc1r1_dsp_model::seg1333::SEG_1333);
}

#[test]
// trusted
fn golden_seg1334() {
    replay(include_str!("../golden/seg1334.csv"), &mc1r1_dsp_model::seg1334::SEG_1334);
}

#[test]
// trusted
fn golden_seg1335() {
    replay(include_str!("../golden/seg1335.csv"), &mc1r1_dsp_model::seg1335::SEG_1335);
}

#[test]
// trusted
fn golden_seg1336() {
    replay(include_str!("../golden/seg1336.csv"), &mc1r1_dsp_model::seg1336::SEG_1336);
}

#[test]
// trusted
fn golden_seg1337() {
    replay(include_str!("../golden/seg1337.csv"), &mc1r1_dsp_model::seg1337::SEG_1337);
}

#[test]
// trusted
fn golden_seg1338() {
    replay(include_str!("../golden/seg1338.csv"), &mc1r1_dsp_model::seg1338::SEG_1338);
}

#[test]
// trusted
fn golden_seg1339() {
    replay(include_str!("../golden/seg1339.csv"), &mc1r1_dsp_model::seg1339::SEG_1339);
}

#[test]
// trusted
fn golden_seg1340() {
    replay(include_str!("../golden/seg1340.csv"), &mc1r1_dsp_model::seg1340::SEG_1340);
}

#[test]
// trusted
fn golden_seg1341() {
    replay(include_str!("../golden/seg1341.csv"), &mc1r1_dsp_model::seg1341::SEG_1341);
}

#[test]
// trusted
fn golden_seg1342() {
    replay(include_str!("../golden/seg1342.csv"), &mc1r1_dsp_model::seg1342::SEG_1342);
}

#[test]
// trusted
fn golden_seg1343() {
    replay(include_str!("../golden/seg1343.csv"), &mc1r1_dsp_model::seg1343::SEG_1343);
}

#[test]
// trusted
fn golden_seg1344() {
    replay(include_str!("../golden/seg1344.csv"), &mc1r1_dsp_model::seg1344::SEG_1344);
}

#[test]
// trusted
fn golden_seg1345() {
    replay(include_str!("../golden/seg1345.csv"), &mc1r1_dsp_model::seg1345::SEG_1345);
}

#[test]
// trusted
fn golden_seg1346() {
    replay(include_str!("../golden/seg1346.csv"), &mc1r1_dsp_model::seg1346::SEG_1346);
}

#[test]
// trusted
fn golden_seg1347() {
    replay(include_str!("../golden/seg1347.csv"), &mc1r1_dsp_model::seg1347::SEG_1347);
}

#[test]
// trusted
fn golden_seg1348() {
    replay(include_str!("../golden/seg1348.csv"), &mc1r1_dsp_model::seg1348::SEG_1348);
}

#[test]
// trusted
fn golden_seg1349() {
    replay(include_str!("../golden/seg1349.csv"), &mc1r1_dsp_model::seg1349::SEG_1349);
}

#[test]
// trusted
fn golden_seg1350() {
    replay(include_str!("../golden/seg1350.csv"), &mc1r1_dsp_model::seg1350::SEG_1350);
}

#[test]
// trusted
fn golden_seg1351() {
    replay(include_str!("../golden/seg1351.csv"), &mc1r1_dsp_model::seg1351::SEG_1351);
}

#[test]
// trusted
fn golden_seg1352() {
    replay(include_str!("../golden/seg1352.csv"), &mc1r1_dsp_model::seg1352::SEG_1352);
}

#[test]
// trusted
fn golden_seg1353() {
    replay(include_str!("../golden/seg1353.csv"), &mc1r1_dsp_model::seg1353::SEG_1353);
}

#[test]
// trusted
fn golden_seg1354() {
    replay(include_str!("../golden/seg1354.csv"), &mc1r1_dsp_model::seg1354::SEG_1354);
}

#[test]
// trusted
fn golden_seg1355() {
    replay(include_str!("../golden/seg1355.csv"), &mc1r1_dsp_model::seg1355::SEG_1355);
}

#[test]
// trusted
fn golden_seg1356() {
    replay(include_str!("../golden/seg1356.csv"), &mc1r1_dsp_model::seg1356::SEG_1356);
}

#[test]
// trusted
fn golden_seg1357() {
    replay(include_str!("../golden/seg1357.csv"), &mc1r1_dsp_model::seg1357::SEG_1357);
}

#[test]
// trusted
fn golden_seg1358() {
    replay(include_str!("../golden/seg1358.csv"), &mc1r1_dsp_model::seg1358::SEG_1358);
}

#[test]
// trusted
fn golden_seg1359() {
    replay(include_str!("../golden/seg1359.csv"), &mc1r1_dsp_model::seg1359::SEG_1359);
}

#[test]
// trusted
fn golden_seg1360() {
    replay(include_str!("../golden/seg1360.csv"), &mc1r1_dsp_model::seg1360::SEG_1360);
}

#[test]
// trusted
fn golden_seg1361() {
    replay(include_str!("../golden/seg1361.csv"), &mc1r1_dsp_model::seg1361::SEG_1361);
}

#[test]
// trusted
fn golden_seg1362() {
    replay(include_str!("../golden/seg1362.csv"), &mc1r1_dsp_model::seg1362::SEG_1362);
}

#[test]
// trusted
fn golden_seg1363() {
    replay(include_str!("../golden/seg1363.csv"), &mc1r1_dsp_model::seg1363::SEG_1363);
}

#[test]
// trusted
fn golden_seg1364() {
    replay(include_str!("../golden/seg1364.csv"), &mc1r1_dsp_model::seg1364::SEG_1364);
}

#[test]
// trusted
fn golden_seg1365() {
    replay(include_str!("../golden/seg1365.csv"), &mc1r1_dsp_model::seg1365::SEG_1365);
}

#[test]
// trusted
fn golden_seg1366() {
    replay(include_str!("../golden/seg1366.csv"), &mc1r1_dsp_model::seg1366::SEG_1366);
}

#[test]
// trusted
fn golden_seg1367() {
    replay(include_str!("../golden/seg1367.csv"), &mc1r1_dsp_model::seg1367::SEG_1367);
}

#[test]
// trusted
fn golden_seg1368() {
    replay(include_str!("../golden/seg1368.csv"), &mc1r1_dsp_model::seg1368::SEG_1368);
}

#[test]
// trusted
fn golden_seg1369() {
    replay(include_str!("../golden/seg1369.csv"), &mc1r1_dsp_model::seg1369::SEG_1369);
}

#[test]
// trusted
fn golden_seg1370() {
    replay(include_str!("../golden/seg1370.csv"), &mc1r1_dsp_model::seg1370::SEG_1370);
}

#[test]
// trusted
fn golden_seg1371() {
    replay(include_str!("../golden/seg1371.csv"), &mc1r1_dsp_model::seg1371::SEG_1371);
}

#[test]
// trusted
fn golden_seg1372() {
    replay(include_str!("../golden/seg1372.csv"), &mc1r1_dsp_model::seg1372::SEG_1372);
}

#[test]
// trusted
fn golden_seg1373() {
    replay(include_str!("../golden/seg1373.csv"), &mc1r1_dsp_model::seg1373::SEG_1373);
}

#[test]
// trusted
fn golden_seg1374() {
    replay(include_str!("../golden/seg1374.csv"), &mc1r1_dsp_model::seg1374::SEG_1374);
}

#[test]
// trusted
fn golden_seg1375() {
    replay(include_str!("../golden/seg1375.csv"), &mc1r1_dsp_model::seg1375::SEG_1375);
}

#[test]
// trusted
fn golden_seg1376() {
    replay(include_str!("../golden/seg1376.csv"), &mc1r1_dsp_model::seg1376::SEG_1376);
}

#[test]
// probe_pending
fn golden_seg1377() {
    replay(include_str!("../golden/seg1377.csv"), &mc1r1_dsp_model::seg1377::SEG_1377);
}

#[test]
// probe_pending
fn golden_seg1378() {
    replay(include_str!("../golden/seg1378.csv"), &mc1r1_dsp_model::seg1378::SEG_1378);
}

#[test]
// probe_pending
fn golden_seg1379() {
    replay(include_str!("../golden/seg1379.csv"), &mc1r1_dsp_model::seg1379::SEG_1379);
}

#[test]
// probe_pending
fn golden_seg1380() {
    replay(include_str!("../golden/seg1380.csv"), &mc1r1_dsp_model::seg1380::SEG_1380);
}

#[test]
// probe_pending
fn golden_seg1381() {
    replay(include_str!("../golden/seg1381.csv"), &mc1r1_dsp_model::seg1381::SEG_1381);
}

#[test]
// probe_pending
fn golden_seg1382() {
    replay(include_str!("../golden/seg1382.csv"), &mc1r1_dsp_model::seg1382::SEG_1382);
}

#[test]
// probe_pending
fn golden_seg1383() {
    replay(include_str!("../golden/seg1383.csv"), &mc1r1_dsp_model::seg1383::SEG_1383);
}

#[test]
// probe_pending
fn golden_seg1384() {
    replay(include_str!("../golden/seg1384.csv"), &mc1r1_dsp_model::seg1384::SEG_1384);
}

#[test]
// probe_pending
fn golden_seg1385() {
    replay(include_str!("../golden/seg1385.csv"), &mc1r1_dsp_model::seg1385::SEG_1385);
}

#[test]
// probe_pending
fn golden_seg1386() {
    replay(include_str!("../golden/seg1386.csv"), &mc1r1_dsp_model::seg1386::SEG_1386);
}

#[test]
// probe_pending
fn golden_seg1387() {
    replay(include_str!("../golden/seg1387.csv"), &mc1r1_dsp_model::seg1387::SEG_1387);
}

#[test]
// probe_pending
fn golden_seg1388() {
    replay(include_str!("../golden/seg1388.csv"), &mc1r1_dsp_model::seg1388::SEG_1388);
}

#[test]
// probe_pending
fn golden_seg1389() {
    replay(include_str!("../golden/seg1389.csv"), &mc1r1_dsp_model::seg1389::SEG_1389);
}

#[test]
// probe_pending
fn golden_seg1390() {
    replay(include_str!("../golden/seg1390.csv"), &mc1r1_dsp_model::seg1390::SEG_1390);
}

#[test]
// probe_pending
fn golden_seg1391() {
    replay(include_str!("../golden/seg1391.csv"), &mc1r1_dsp_model::seg1391::SEG_1391);
}

#[test]
// probe_pending
fn golden_seg1392() {
    replay(include_str!("../golden/seg1392.csv"), &mc1r1_dsp_model::seg1392::SEG_1392);
}

#[test]
// probe_pending
fn golden_seg1393() {
    replay(include_str!("../golden/seg1393.csv"), &mc1r1_dsp_model::seg1393::SEG_1393);
}

#[test]
// probe_pending
fn golden_seg1394() {
    replay(include_str!("../golden/seg1394.csv"), &mc1r1_dsp_model::seg1394::SEG_1394);
}

#[test]
// probe_pending
fn golden_seg1395() {
    replay(include_str!("../golden/seg1395.csv"), &mc1r1_dsp_model::seg1395::SEG_1395);
}

#[test]
// probe_pending
fn golden_seg1396() {
    replay(include_str!("../golden/seg1396.csv"), &mc1r1_dsp_model::seg1396::SEG_1396);
}

#[test]
// probe_pending
fn golden_seg1397() {
    replay(include_str!("../golden/seg1397.csv"), &mc1r1_dsp_model::seg1397::SEG_1397);
}

#[test]
// probe_pending
fn golden_seg1398() {
    replay(include_str!("../golden/seg1398.csv"), &mc1r1_dsp_model::seg1398::SEG_1398);
}

#[test]
// probe_pending
fn golden_seg1399() {
    replay(include_str!("../golden/seg1399.csv"), &mc1r1_dsp_model::seg1399::SEG_1399);
}

#[test]
// probe_pending
fn golden_seg1400() {
    replay(include_str!("../golden/seg1400.csv"), &mc1r1_dsp_model::seg1400::SEG_1400);
}

#[test]
// probe_pending
fn golden_seg1401() {
    replay(include_str!("../golden/seg1401.csv"), &mc1r1_dsp_model::seg1401::SEG_1401);
}

#[test]
// probe_pending
fn golden_seg1402() {
    replay(include_str!("../golden/seg1402.csv"), &mc1r1_dsp_model::seg1402::SEG_1402);
}

#[test]
// probe_pending
fn golden_seg1403() {
    replay(include_str!("../golden/seg1403.csv"), &mc1r1_dsp_model::seg1403::SEG_1403);
}

#[test]
// probe_pending
fn golden_seg1404() {
    replay(include_str!("../golden/seg1404.csv"), &mc1r1_dsp_model::seg1404::SEG_1404);
}

#[test]
// probe_pending
fn golden_seg1405() {
    replay(include_str!("../golden/seg1405.csv"), &mc1r1_dsp_model::seg1405::SEG_1405);
}

#[test]
// probe_pending
fn golden_seg1406() {
    replay(include_str!("../golden/seg1406.csv"), &mc1r1_dsp_model::seg1406::SEG_1406);
}

#[test]
// probe_pending
fn golden_seg1407() {
    replay(include_str!("../golden/seg1407.csv"), &mc1r1_dsp_model::seg1407::SEG_1407);
}

#[test]
// probe_pending
fn golden_seg1408() {
    replay(include_str!("../golden/seg1408.csv"), &mc1r1_dsp_model::seg1408::SEG_1408);
}

#[test]
// probe_pending
fn golden_seg1409() {
    replay(include_str!("../golden/seg1409.csv"), &mc1r1_dsp_model::seg1409::SEG_1409);
}

#[test]
// probe_pending
fn golden_seg1410() {
    replay(include_str!("../golden/seg1410.csv"), &mc1r1_dsp_model::seg1410::SEG_1410);
}

#[test]
// probe_pending
fn golden_seg1411() {
    replay(include_str!("../golden/seg1411.csv"), &mc1r1_dsp_model::seg1411::SEG_1411);
}

#[test]
// probe_pending
fn golden_seg1412() {
    replay(include_str!("../golden/seg1412.csv"), &mc1r1_dsp_model::seg1412::SEG_1412);
}

#[test]
// probe_pending
fn golden_seg1413() {
    replay(include_str!("../golden/seg1413.csv"), &mc1r1_dsp_model::seg1413::SEG_1413);
}

#[test]
// probe_pending
fn golden_seg1414() {
    replay(include_str!("../golden/seg1414.csv"), &mc1r1_dsp_model::seg1414::SEG_1414);
}

#[test]
// probe_pending
fn golden_seg1415() {
    replay(include_str!("../golden/seg1415.csv"), &mc1r1_dsp_model::seg1415::SEG_1415);
}

#[test]
// probe_pending
fn golden_seg1416() {
    replay(include_str!("../golden/seg1416.csv"), &mc1r1_dsp_model::seg1416::SEG_1416);
}

#[test]
// probe_pending
fn golden_seg1417() {
    replay(include_str!("../golden/seg1417.csv"), &mc1r1_dsp_model::seg1417::SEG_1417);
}

#[test]
// probe_pending
fn golden_seg1418() {
    replay(include_str!("../golden/seg1418.csv"), &mc1r1_dsp_model::seg1418::SEG_1418);
}

#[test]
// probe_pending
fn golden_seg1419() {
    replay(include_str!("../golden/seg1419.csv"), &mc1r1_dsp_model::seg1419::SEG_1419);
}

#[test]
// probe_pending
fn golden_seg1420() {
    replay(include_str!("../golden/seg1420.csv"), &mc1r1_dsp_model::seg1420::SEG_1420);
}

#[test]
// probe_pending
fn golden_seg1421() {
    replay(include_str!("../golden/seg1421.csv"), &mc1r1_dsp_model::seg1421::SEG_1421);
}

#[test]
// probe_pending
fn golden_seg1422() {
    replay(include_str!("../golden/seg1422.csv"), &mc1r1_dsp_model::seg1422::SEG_1422);
}

#[test]
// probe_pending
fn golden_seg1423() {
    replay(include_str!("../golden/seg1423.csv"), &mc1r1_dsp_model::seg1423::SEG_1423);
}

#[test]
// probe_pending
fn golden_seg1424() {
    replay(include_str!("../golden/seg1424.csv"), &mc1r1_dsp_model::seg1424::SEG_1424);
}

#[test]
// probe_pending
fn golden_seg1425() {
    replay(include_str!("../golden/seg1425.csv"), &mc1r1_dsp_model::seg1425::SEG_1425);
}

#[test]
// probe_pending
fn golden_seg1426() {
    replay(include_str!("../golden/seg1426.csv"), &mc1r1_dsp_model::seg1426::SEG_1426);
}

#[test]
// probe_pending
fn golden_seg1427() {
    replay(include_str!("../golden/seg1427.csv"), &mc1r1_dsp_model::seg1427::SEG_1427);
}

#[test]
// probe_pending
fn golden_seg1428() {
    replay(include_str!("../golden/seg1428.csv"), &mc1r1_dsp_model::seg1428::SEG_1428);
}

#[test]
// probe_pending
fn golden_seg1429() {
    replay(include_str!("../golden/seg1429.csv"), &mc1r1_dsp_model::seg1429::SEG_1429);
}

#[test]
// probe_pending
fn golden_seg1430() {
    replay(include_str!("../golden/seg1430.csv"), &mc1r1_dsp_model::seg1430::SEG_1430);
}

#[test]
// probe_pending
fn golden_seg1431() {
    replay(include_str!("../golden/seg1431.csv"), &mc1r1_dsp_model::seg1431::SEG_1431);
}

#[test]
// probe_pending
fn golden_seg1432() {
    replay(include_str!("../golden/seg1432.csv"), &mc1r1_dsp_model::seg1432::SEG_1432);
}

#[test]
// probe_pending
fn golden_seg1433() {
    replay(include_str!("../golden/seg1433.csv"), &mc1r1_dsp_model::seg1433::SEG_1433);
}

#[test]
// trusted
fn golden_seg1434() {
    replay(include_str!("../golden/seg1434.csv"), &mc1r1_dsp_model::seg1434::SEG_1434);
}

#[test]
// trusted
fn golden_seg1435() {
    replay(include_str!("../golden/seg1435.csv"), &mc1r1_dsp_model::seg1435::SEG_1435);
}

#[test]
// trusted
fn golden_seg1436() {
    replay(include_str!("../golden/seg1436.csv"), &mc1r1_dsp_model::seg1436::SEG_1436);
}

#[test]
// trusted
fn golden_seg1437() {
    replay(include_str!("../golden/seg1437.csv"), &mc1r1_dsp_model::seg1437::SEG_1437);
}

#[test]
// trusted
fn golden_seg1438() {
    replay(include_str!("../golden/seg1438.csv"), &mc1r1_dsp_model::seg1438::SEG_1438);
}

#[test]
// trusted
fn golden_seg1439() {
    replay(include_str!("../golden/seg1439.csv"), &mc1r1_dsp_model::seg1439::SEG_1439);
}

#[test]
// trusted
fn golden_seg1440() {
    replay(include_str!("../golden/seg1440.csv"), &mc1r1_dsp_model::seg1440::SEG_1440);
}

#[test]
// trusted
fn golden_seg1441() {
    replay(include_str!("../golden/seg1441.csv"), &mc1r1_dsp_model::seg1441::SEG_1441);
}

#[test]
// trusted
fn golden_seg1442() {
    replay(include_str!("../golden/seg1442.csv"), &mc1r1_dsp_model::seg1442::SEG_1442);
}

#[test]
// trusted
fn golden_seg1443() {
    replay(include_str!("../golden/seg1443.csv"), &mc1r1_dsp_model::seg1443::SEG_1443);
}

#[test]
// trusted
fn golden_seg1444() {
    replay(include_str!("../golden/seg1444.csv"), &mc1r1_dsp_model::seg1444::SEG_1444);
}

#[test]
// trusted
fn golden_seg1445() {
    replay(include_str!("../golden/seg1445.csv"), &mc1r1_dsp_model::seg1445::SEG_1445);
}

#[test]
// trusted
fn golden_seg1446() {
    replay(include_str!("../golden/seg1446.csv"), &mc1r1_dsp_model::seg1446::SEG_1446);
}

#[test]
// trusted
fn golden_seg1447() {
    replay(include_str!("../golden/seg1447.csv"), &mc1r1_dsp_model::seg1447::SEG_1447);
}

#[test]
// trusted
fn golden_seg1448() {
    replay(include_str!("../golden/seg1448.csv"), &mc1r1_dsp_model::seg1448::SEG_1448);
}

#[test]
// trusted
fn golden_seg1449() {
    replay(include_str!("../golden/seg1449.csv"), &mc1r1_dsp_model::seg1449::SEG_1449);
}

#[test]
// trusted
fn golden_seg1450() {
    replay(include_str!("../golden/seg1450.csv"), &mc1r1_dsp_model::seg1450::SEG_1450);
}

#[test]
// trusted
fn golden_seg1451() {
    replay(include_str!("../golden/seg1451.csv"), &mc1r1_dsp_model::seg1451::SEG_1451);
}

#[test]
// trusted
fn golden_seg1452() {
    replay(include_str!("../golden/seg1452.csv"), &mc1r1_dsp_model::seg1452::SEG_1452);
}

#[test]
// trusted
fn golden_seg1453() {
    replay(include_str!("../golden/seg1453.csv"), &mc1r1_dsp_model::seg1453::SEG_1453);
}

#[test]
// trusted
fn golden_seg1454() {
    replay(include_str!("../golden/seg1454.csv"), &mc1r1_dsp_model::seg1454::SEG_1454);
}

#[test]
// trusted
fn golden_seg1455() {
    replay(include_str!("../golden/seg1455.csv"), &mc1r1_dsp_model::seg1455::SEG_1455);
}

#[test]
// trusted
fn golden_seg1458() {
    replay(include_str!("../golden/seg1458.csv"), &mc1r1_dsp_model::seg1458::SEG_1458);
}

#[test]
// probe_pending
fn golden_seg1459() {
    replay(include_str!("../golden/seg1459.csv"), &mc1r1_dsp_model::seg1459::SEG_1459);
}

#[test]
// probe_pending
fn golden_seg1460() {
    replay(include_str!("../golden/seg1460.csv"), &mc1r1_dsp_model::seg1460::SEG_1460);
}

#[test]
// probe_pending
fn golden_seg1462() {
    replay(include_str!("../golden/seg1462.csv"), &mc1r1_dsp_model::seg1462::SEG_1462);
}

#[test]
// probe_pending
fn golden_seg1464() {
    replay(include_str!("../golden/seg1464.csv"), &mc1r1_dsp_model::seg1464::SEG_1464);
}

#[test]
// probe_pending
fn golden_seg1466() {
    replay(include_str!("../golden/seg1466.csv"), &mc1r1_dsp_model::seg1466::SEG_1466);
}

#[test]
// probe_pending
fn golden_seg1468() {
    replay(include_str!("../golden/seg1468.csv"), &mc1r1_dsp_model::seg1468::SEG_1468);
}

#[test]
// probe_pending
fn golden_seg1470() {
    replay(include_str!("../golden/seg1470.csv"), &mc1r1_dsp_model::seg1470::SEG_1470);
}

#[test]
// probe_pending
fn golden_seg1472() {
    replay(include_str!("../golden/seg1472.csv"), &mc1r1_dsp_model::seg1472::SEG_1472);
}

#[test]
// probe_pending
fn golden_seg1473() {
    replay(include_str!("../golden/seg1473.csv"), &mc1r1_dsp_model::seg1473::SEG_1473);
}

#[test]
// probe_pending
fn golden_seg1474() {
    replay(include_str!("../golden/seg1474.csv"), &mc1r1_dsp_model::seg1474::SEG_1474);
}

#[test]
// probe_pending
fn golden_seg1475() {
    replay(include_str!("../golden/seg1475.csv"), &mc1r1_dsp_model::seg1475::SEG_1475);
}

#[test]
// probe_pending
fn golden_seg1476() {
    replay(include_str!("../golden/seg1476.csv"), &mc1r1_dsp_model::seg1476::SEG_1476);
}

#[test]
// probe_pending
fn golden_seg1477() {
    replay(include_str!("../golden/seg1477.csv"), &mc1r1_dsp_model::seg1477::SEG_1477);
}

#[test]
// probe_pending
fn golden_seg1478() {
    replay(include_str!("../golden/seg1478.csv"), &mc1r1_dsp_model::seg1478::SEG_1478);
}

#[test]
// probe_pending
fn golden_seg1479() {
    replay(include_str!("../golden/seg1479.csv"), &mc1r1_dsp_model::seg1479::SEG_1479);
}

#[test]
// probe_pending
fn golden_seg1480() {
    replay(include_str!("../golden/seg1480.csv"), &mc1r1_dsp_model::seg1480::SEG_1480);
}

#[test]
// probe_pending
fn golden_seg1481() {
    replay(include_str!("../golden/seg1481.csv"), &mc1r1_dsp_model::seg1481::SEG_1481);
}

#[test]
// probe_pending
fn golden_seg1482() {
    replay(include_str!("../golden/seg1482.csv"), &mc1r1_dsp_model::seg1482::SEG_1482);
}

#[test]
// probe_pending
fn golden_seg1483() {
    replay(include_str!("../golden/seg1483.csv"), &mc1r1_dsp_model::seg1483::SEG_1483);
}

#[test]
// probe_pending
fn golden_seg1484() {
    replay(include_str!("../golden/seg1484.csv"), &mc1r1_dsp_model::seg1484::SEG_1484);
}

#[test]
// probe_pending
fn golden_seg1485() {
    replay(include_str!("../golden/seg1485.csv"), &mc1r1_dsp_model::seg1485::SEG_1485);
}

#[test]
// probe_pending
fn golden_seg1486() {
    replay(include_str!("../golden/seg1486.csv"), &mc1r1_dsp_model::seg1486::SEG_1486);
}

#[test]
// probe_pending
fn golden_seg1487() {
    replay(include_str!("../golden/seg1487.csv"), &mc1r1_dsp_model::seg1487::SEG_1487);
}

#[test]
// probe_pending
fn golden_seg1488() {
    replay(include_str!("../golden/seg1488.csv"), &mc1r1_dsp_model::seg1488::SEG_1488);
}

#[test]
// probe_pending
fn golden_seg1489() {
    replay(include_str!("../golden/seg1489.csv"), &mc1r1_dsp_model::seg1489::SEG_1489);
}

#[test]
// probe_pending
fn golden_seg1490() {
    replay(include_str!("../golden/seg1490.csv"), &mc1r1_dsp_model::seg1490::SEG_1490);
}

#[test]
// trusted
fn golden_seg1491() {
    replay(include_str!("../golden/seg1491.csv"), &mc1r1_dsp_model::seg1491::SEG_1491);
}

#[test]
// trusted
fn golden_seg1492() {
    replay(include_str!("../golden/seg1492.csv"), &mc1r1_dsp_model::seg1492::SEG_1492);
}

#[test]
// trusted
fn golden_seg1493() {
    replay(include_str!("../golden/seg1493.csv"), &mc1r1_dsp_model::seg1493::SEG_1493);
}

#[test]
// trusted
fn golden_seg1494() {
    replay(include_str!("../golden/seg1494.csv"), &mc1r1_dsp_model::seg1494::SEG_1494);
}

#[test]
// trusted
fn golden_seg1495() {
    replay(include_str!("../golden/seg1495.csv"), &mc1r1_dsp_model::seg1495::SEG_1495);
}

#[test]
// trusted
fn golden_seg1496() {
    replay(include_str!("../golden/seg1496.csv"), &mc1r1_dsp_model::seg1496::SEG_1496);
}

#[test]
// trusted
fn golden_seg1497() {
    replay(include_str!("../golden/seg1497.csv"), &mc1r1_dsp_model::seg1497::SEG_1497);
}

#[test]
// trusted
fn golden_seg1498() {
    replay(include_str!("../golden/seg1498.csv"), &mc1r1_dsp_model::seg1498::SEG_1498);
}

#[test]
// trusted
fn golden_seg1499() {
    replay(include_str!("../golden/seg1499.csv"), &mc1r1_dsp_model::seg1499::SEG_1499);
}

#[test]
// trusted
fn golden_seg1500() {
    replay(include_str!("../golden/seg1500.csv"), &mc1r1_dsp_model::seg1500::SEG_1500);
}

#[test]
// trusted
fn golden_seg1501() {
    replay(include_str!("../golden/seg1501.csv"), &mc1r1_dsp_model::seg1501::SEG_1501);
}

#[test]
// trusted
fn golden_seg1502() {
    replay(include_str!("../golden/seg1502.csv"), &mc1r1_dsp_model::seg1502::SEG_1502);
}

#[test]
// trusted
fn golden_seg1503() {
    replay(include_str!("../golden/seg1503.csv"), &mc1r1_dsp_model::seg1503::SEG_1503);
}

#[test]
// trusted
fn golden_seg1504() {
    replay(include_str!("../golden/seg1504.csv"), &mc1r1_dsp_model::seg1504::SEG_1504);
}

#[test]
// trusted
fn golden_seg1505() {
    replay(include_str!("../golden/seg1505.csv"), &mc1r1_dsp_model::seg1505::SEG_1505);
}

#[test]
// trusted
fn golden_seg1506() {
    replay(include_str!("../golden/seg1506.csv"), &mc1r1_dsp_model::seg1506::SEG_1506);
}

#[test]
// trusted
fn golden_seg1507() {
    replay(include_str!("../golden/seg1507.csv"), &mc1r1_dsp_model::seg1507::SEG_1507);
}

#[test]
// trusted
fn golden_seg1508() {
    replay(include_str!("../golden/seg1508.csv"), &mc1r1_dsp_model::seg1508::SEG_1508);
}

#[test]
// trusted
fn golden_seg1509() {
    replay(include_str!("../golden/seg1509.csv"), &mc1r1_dsp_model::seg1509::SEG_1509);
}

#[test]
// trusted
fn golden_seg1510() {
    replay(include_str!("../golden/seg1510.csv"), &mc1r1_dsp_model::seg1510::SEG_1510);
}

#[test]
// trusted
fn golden_seg1511() {
    replay(include_str!("../golden/seg1511.csv"), &mc1r1_dsp_model::seg1511::SEG_1511);
}

#[test]
// trusted
fn golden_seg1512() {
    replay(include_str!("../golden/seg1512.csv"), &mc1r1_dsp_model::seg1512::SEG_1512);
}

#[test]
// trusted
fn golden_seg1513() {
    replay(include_str!("../golden/seg1513.csv"), &mc1r1_dsp_model::seg1513::SEG_1513);
}

#[test]
// trusted
fn golden_seg1514() {
    replay(include_str!("../golden/seg1514.csv"), &mc1r1_dsp_model::seg1514::SEG_1514);
}

#[test]
// trusted
fn golden_seg1515() {
    replay(include_str!("../golden/seg1515.csv"), &mc1r1_dsp_model::seg1515::SEG_1515);
}

#[test]
// trusted
fn golden_seg1516() {
    replay(include_str!("../golden/seg1516.csv"), &mc1r1_dsp_model::seg1516::SEG_1516);
}

#[test]
// trusted
fn golden_seg1517() {
    replay(include_str!("../golden/seg1517.csv"), &mc1r1_dsp_model::seg1517::SEG_1517);
}

#[test]
// trusted
fn golden_seg1518() {
    replay(include_str!("../golden/seg1518.csv"), &mc1r1_dsp_model::seg1518::SEG_1518);
}

#[test]
// trusted
fn golden_seg1519() {
    replay(include_str!("../golden/seg1519.csv"), &mc1r1_dsp_model::seg1519::SEG_1519);
}

#[test]
// trusted
fn golden_seg1520() {
    replay(include_str!("../golden/seg1520.csv"), &mc1r1_dsp_model::seg1520::SEG_1520);
}

#[test]
// trusted
fn golden_seg1521() {
    replay(include_str!("../golden/seg1521.csv"), &mc1r1_dsp_model::seg1521::SEG_1521);
}

#[test]
// trusted
fn golden_seg1522() {
    replay(include_str!("../golden/seg1522.csv"), &mc1r1_dsp_model::seg1522::SEG_1522);
}

#[test]
// trusted
fn golden_seg1523() {
    replay(include_str!("../golden/seg1523.csv"), &mc1r1_dsp_model::seg1523::SEG_1523);
}

#[test]
// trusted
fn golden_seg1524() {
    replay(include_str!("../golden/seg1524.csv"), &mc1r1_dsp_model::seg1524::SEG_1524);
}

#[test]
// trusted
fn golden_seg1525() {
    replay(include_str!("../golden/seg1525.csv"), &mc1r1_dsp_model::seg1525::SEG_1525);
}

#[test]
// trusted
fn golden_seg1526() {
    replay(include_str!("../golden/seg1526.csv"), &mc1r1_dsp_model::seg1526::SEG_1526);
}

#[test]
// trusted
fn golden_seg1527() {
    replay(include_str!("../golden/seg1527.csv"), &mc1r1_dsp_model::seg1527::SEG_1527);
}

#[test]
// trusted
fn golden_seg1528() {
    replay(include_str!("../golden/seg1528.csv"), &mc1r1_dsp_model::seg1528::SEG_1528);
}

#[test]
// trusted
fn golden_seg1529() {
    replay(include_str!("../golden/seg1529.csv"), &mc1r1_dsp_model::seg1529::SEG_1529);
}

#[test]
// trusted
fn golden_seg1530() {
    replay(include_str!("../golden/seg1530.csv"), &mc1r1_dsp_model::seg1530::SEG_1530);
}

#[test]
// trusted
fn golden_seg1531() {
    replay(include_str!("../golden/seg1531.csv"), &mc1r1_dsp_model::seg1531::SEG_1531);
}

#[test]
// trusted
fn golden_seg1532() {
    replay(include_str!("../golden/seg1532.csv"), &mc1r1_dsp_model::seg1532::SEG_1532);
}

#[test]
// trusted
fn golden_seg1533() {
    replay(include_str!("../golden/seg1533.csv"), &mc1r1_dsp_model::seg1533::SEG_1533);
}

#[test]
// trusted
fn golden_seg1534() {
    replay(include_str!("../golden/seg1534.csv"), &mc1r1_dsp_model::seg1534::SEG_1534);
}

#[test]
// trusted
fn golden_seg1535() {
    replay(include_str!("../golden/seg1535.csv"), &mc1r1_dsp_model::seg1535::SEG_1535);
}

#[test]
// trusted
fn golden_seg1536() {
    replay(include_str!("../golden/seg1536.csv"), &mc1r1_dsp_model::seg1536::SEG_1536);
}

#[test]
// trusted
fn golden_seg1537() {
    replay(include_str!("../golden/seg1537.csv"), &mc1r1_dsp_model::seg1537::SEG_1537);
}

#[test]
// trusted
fn golden_seg1538() {
    replay(include_str!("../golden/seg1538.csv"), &mc1r1_dsp_model::seg1538::SEG_1538);
}

#[test]
// trusted
fn golden_seg1539() {
    replay(include_str!("../golden/seg1539.csv"), &mc1r1_dsp_model::seg1539::SEG_1539);
}

#[test]
// trusted
fn golden_seg1540() {
    replay(include_str!("../golden/seg1540.csv"), &mc1r1_dsp_model::seg1540::SEG_1540);
}

#[test]
// trusted
fn golden_seg1541() {
    replay(include_str!("../golden/seg1541.csv"), &mc1r1_dsp_model::seg1541::SEG_1541);
}

#[test]
// trusted
fn golden_seg1542() {
    replay(include_str!("../golden/seg1542.csv"), &mc1r1_dsp_model::seg1542::SEG_1542);
}

#[test]
// trusted
fn golden_seg1543() {
    replay(include_str!("../golden/seg1543.csv"), &mc1r1_dsp_model::seg1543::SEG_1543);
}

#[test]
// trusted
fn golden_seg1544() {
    replay(include_str!("../golden/seg1544.csv"), &mc1r1_dsp_model::seg1544::SEG_1544);
}

#[test]
// trusted
fn golden_seg1545() {
    replay(include_str!("../golden/seg1545.csv"), &mc1r1_dsp_model::seg1545::SEG_1545);
}

#[test]
// trusted
fn golden_seg1546() {
    replay(include_str!("../golden/seg1546.csv"), &mc1r1_dsp_model::seg1546::SEG_1546);
}

#[test]
// trusted
fn golden_seg1547() {
    replay(include_str!("../golden/seg1547.csv"), &mc1r1_dsp_model::seg1547::SEG_1547);
}

#[test]
// trusted
fn golden_seg1548() {
    replay(include_str!("../golden/seg1548.csv"), &mc1r1_dsp_model::seg1548::SEG_1548);
}

#[test]
// trusted
fn golden_seg1549() {
    replay(include_str!("../golden/seg1549.csv"), &mc1r1_dsp_model::seg1549::SEG_1549);
}

#[test]
// trusted
fn golden_seg1550() {
    replay(include_str!("../golden/seg1550.csv"), &mc1r1_dsp_model::seg1550::SEG_1550);
}

#[test]
// trusted
fn golden_seg1551() {
    replay(include_str!("../golden/seg1551.csv"), &mc1r1_dsp_model::seg1551::SEG_1551);
}

#[test]
// trusted
fn golden_seg1552() {
    replay(include_str!("../golden/seg1552.csv"), &mc1r1_dsp_model::seg1552::SEG_1552);
}

#[test]
// trusted
fn golden_seg1553() {
    replay(include_str!("../golden/seg1553.csv"), &mc1r1_dsp_model::seg1553::SEG_1553);
}

#[test]
// trusted
fn golden_seg1554() {
    replay(include_str!("../golden/seg1554.csv"), &mc1r1_dsp_model::seg1554::SEG_1554);
}

#[test]
// trusted
fn golden_seg1555() {
    replay(include_str!("../golden/seg1555.csv"), &mc1r1_dsp_model::seg1555::SEG_1555);
}

#[test]
// trusted
fn golden_seg1556() {
    replay(include_str!("../golden/seg1556.csv"), &mc1r1_dsp_model::seg1556::SEG_1556);
}

#[test]
// trusted
fn golden_seg1557() {
    replay(include_str!("../golden/seg1557.csv"), &mc1r1_dsp_model::seg1557::SEG_1557);
}

#[test]
// trusted
fn golden_seg1558() {
    replay(include_str!("../golden/seg1558.csv"), &mc1r1_dsp_model::seg1558::SEG_1558);
}

#[test]
// trusted
fn golden_seg1559() {
    replay(include_str!("../golden/seg1559.csv"), &mc1r1_dsp_model::seg1559::SEG_1559);
}

#[test]
// trusted
fn golden_seg1560() {
    replay(include_str!("../golden/seg1560.csv"), &mc1r1_dsp_model::seg1560::SEG_1560);
}

#[test]
// trusted
fn golden_seg1561() {
    replay(include_str!("../golden/seg1561.csv"), &mc1r1_dsp_model::seg1561::SEG_1561);
}

#[test]
// trusted
fn golden_seg1562() {
    replay(include_str!("../golden/seg1562.csv"), &mc1r1_dsp_model::seg1562::SEG_1562);
}

#[test]
// trusted
fn golden_seg1563() {
    replay(include_str!("../golden/seg1563.csv"), &mc1r1_dsp_model::seg1563::SEG_1563);
}

#[test]
// trusted
fn golden_seg1564() {
    replay(include_str!("../golden/seg1564.csv"), &mc1r1_dsp_model::seg1564::SEG_1564);
}

#[test]
// trusted
fn golden_seg1565() {
    replay(include_str!("../golden/seg1565.csv"), &mc1r1_dsp_model::seg1565::SEG_1565);
}

#[test]
// trusted
fn golden_seg1566() {
    replay(include_str!("../golden/seg1566.csv"), &mc1r1_dsp_model::seg1566::SEG_1566);
}

#[test]
// trusted
fn golden_seg0005() {
    replay(include_str!("../golden/seg0005.csv"), &mc1r1_dsp_model::seg0005::SEG_0005);
}

#[test]
// trusted
fn golden_seg0006() {
    replay(include_str!("../golden/seg0006.csv"), &mc1r1_dsp_model::seg0006::SEG_0006);
}

#[test]
// trusted
fn golden_seg0007() {
    replay(include_str!("../golden/seg0007.csv"), &mc1r1_dsp_model::seg0007::SEG_0007);
}

#[test]
// trusted
fn golden_seg0008() {
    replay(include_str!("../golden/seg0008.csv"), &mc1r1_dsp_model::seg0008::SEG_0008);
}

#[test]
// trusted
fn golden_seg0009() {
    replay(include_str!("../golden/seg0009.csv"), &mc1r1_dsp_model::seg0009::SEG_0009);
}

#[test]
// trusted
fn golden_seg0010() {
    replay(include_str!("../golden/seg0010.csv"), &mc1r1_dsp_model::seg0010::SEG_0010);
}

#[test]
// trusted
fn golden_seg0011() {
    replay(include_str!("../golden/seg0011.csv"), &mc1r1_dsp_model::seg0011::SEG_0011);
}

#[test]
// trusted
fn golden_seg0012() {
    replay(include_str!("../golden/seg0012.csv"), &mc1r1_dsp_model::seg0012::SEG_0012);
}

#[test]
// trusted
fn golden_seg0013() {
    replay(include_str!("../golden/seg0013.csv"), &mc1r1_dsp_model::seg0013::SEG_0013);
}

#[test]
// trusted
fn golden_seg0014() {
    replay(include_str!("../golden/seg0014.csv"), &mc1r1_dsp_model::seg0014::SEG_0014);
}

#[test]
// trusted
fn golden_seg0015() {
    replay(include_str!("../golden/seg0015.csv"), &mc1r1_dsp_model::seg0015::SEG_0015);
}

#[test]
// trusted
fn golden_seg0016() {
    replay(include_str!("../golden/seg0016.csv"), &mc1r1_dsp_model::seg0016::SEG_0016);
}

#[test]
// trusted
fn golden_seg0017() {
    replay(include_str!("../golden/seg0017.csv"), &mc1r1_dsp_model::seg0017::SEG_0017);
}

#[test]
// trusted
fn golden_seg0018() {
    replay(include_str!("../golden/seg0018.csv"), &mc1r1_dsp_model::seg0018::SEG_0018);
}

#[test]
// trusted
fn golden_seg0019() {
    replay(include_str!("../golden/seg0019.csv"), &mc1r1_dsp_model::seg0019::SEG_0019);
}

#[test]
// trusted
fn golden_seg0020() {
    replay(include_str!("../golden/seg0020.csv"), &mc1r1_dsp_model::seg0020::SEG_0020);
}

#[test]
// trusted
fn golden_seg0021() {
    replay(include_str!("../golden/seg0021.csv"), &mc1r1_dsp_model::seg0021::SEG_0021);
}

#[test]
// trusted
fn golden_seg0022() {
    replay(include_str!("../golden/seg0022.csv"), &mc1r1_dsp_model::seg0022::SEG_0022);
}

#[test]
// trusted
fn golden_seg0023() {
    replay(include_str!("../golden/seg0023.csv"), &mc1r1_dsp_model::seg0023::SEG_0023);
}

#[test]
// trusted
fn golden_seg0026() {
    replay(include_str!("../golden/seg0026.csv"), &mc1r1_dsp_model::seg0026::SEG_0026);
}

#[test]
// trusted
fn golden_seg0029() {
    replay(include_str!("../golden/seg0029.csv"), &mc1r1_dsp_model::seg0029::SEG_0029);
}

#[test]
// trusted
fn golden_seg0030() {
    replay(include_str!("../golden/seg0030.csv"), &mc1r1_dsp_model::seg0030::SEG_0030);
}

#[test]
// trusted
fn golden_seg0031() {
    replay(include_str!("../golden/seg0031.csv"), &mc1r1_dsp_model::seg0031::SEG_0031);
}

#[test]
// trusted
fn golden_seg0032() {
    replay(include_str!("../golden/seg0032.csv"), &mc1r1_dsp_model::seg0032::SEG_0032);
}

#[test]
// trusted
fn golden_seg0033() {
    replay(include_str!("../golden/seg0033.csv"), &mc1r1_dsp_model::seg0033::SEG_0033);
}

#[test]
// trusted
fn golden_seg0034() {
    replay(include_str!("../golden/seg0034.csv"), &mc1r1_dsp_model::seg0034::SEG_0034);
}

#[test]
// trusted
fn golden_seg0035() {
    replay(include_str!("../golden/seg0035.csv"), &mc1r1_dsp_model::seg0035::SEG_0035);
}

#[test]
// trusted
fn golden_seg0036() {
    replay(include_str!("../golden/seg0036.csv"), &mc1r1_dsp_model::seg0036::SEG_0036);
}

#[test]
// trusted
fn golden_seg0037() {
    replay(include_str!("../golden/seg0037.csv"), &mc1r1_dsp_model::seg0037::SEG_0037);
}

#[test]
// trusted
fn golden_seg0039() {
    replay(include_str!("../golden/seg0039.csv"), &mc1r1_dsp_model::seg0039::SEG_0039);
}

#[test]
// trusted
fn golden_seg0043() {
    replay(include_str!("../golden/seg0043.csv"), &mc1r1_dsp_model::seg0043::SEG_0043);
}

#[test]
// trusted
fn golden_seg0044() {
    replay(include_str!("../golden/seg0044.csv"), &mc1r1_dsp_model::seg0044::SEG_0044);
}

#[test]
// trusted
fn golden_seg0045() {
    replay(include_str!("../golden/seg0045.csv"), &mc1r1_dsp_model::seg0045::SEG_0045);
}

#[test]
// trusted
fn golden_seg0046() {
    replay(include_str!("../golden/seg0046.csv"), &mc1r1_dsp_model::seg0046::SEG_0046);
}

#[test]
// trusted
fn golden_seg0047() {
    replay(include_str!("../golden/seg0047.csv"), &mc1r1_dsp_model::seg0047::SEG_0047);
}

#[test]
// trusted
fn golden_seg1461() {
    replay(include_str!("../golden/seg1461.csv"), &mc1r1_dsp_model::seg1461::SEG_1461);
}

#[test]
// trusted
fn golden_seg1463() {
    replay(include_str!("../golden/seg1463.csv"), &mc1r1_dsp_model::seg1463::SEG_1463);
}

#[test]
// trusted
fn golden_seg1465() {
    replay(include_str!("../golden/seg1465.csv"), &mc1r1_dsp_model::seg1465::SEG_1465);
}

#[test]
// trusted
fn golden_seg1467() {
    replay(include_str!("../golden/seg1467.csv"), &mc1r1_dsp_model::seg1467::SEG_1467);
}

#[test]
// trusted
fn golden_seg1469() {
    replay(include_str!("../golden/seg1469.csv"), &mc1r1_dsp_model::seg1469::SEG_1469);
}

#[test]
// trusted
fn golden_seg1471() {
    replay(include_str!("../golden/seg1471.csv"), &mc1r1_dsp_model::seg1471::SEG_1471);
}




// ---- the two acceptance modes (G9.3 rung 3a, 2026-12-09) -------------------------
// `replay` pins the vendor's register allocation register-for-register; `replay_outputs`
// accepts a compiled kernel on its audio-out words alone. The program here is a window
// copy: seg1054's raw grid words (666.5062411112533 - the |v| >= 512 band `quant` leaves
// alone - 319.6940641403198, 46.334595680236816, -2.5) move from input cells to output
// cells by transfers only: no A/B/M unit runs, so the per-instruction re-quantization
// (dspcore.c:565) never touches them and every word round-trips bit-exact. The golden is
// the reference model's own record of the pinned allocation (tools/gen_replay_mode_fixture.py).

/// The pinned allocation, as the golden records it: each cell travels in its own register.
static ALLOC_LOADS: [Op; 4] = [
    Op::Ld { reg: 0, addr: 0x0100 },
    Op::Ld { reg: 1, addr: 0x0101 },
    Op::Ld { reg: 2, addr: 0x0102 },
    Op::Ld { reg: 3, addr: 0x0103 },
];
static ALLOC_STORES: [Op; 4] = [
    Op::St { reg: 0, addr: 0x0200 },
    Op::St { reg: 1, addr: 0x0201 },
    Op::St { reg: 2, addr: 0x0202 },
    Op::St { reg: 3, addr: 0x0203 },
];
static ALLOC: [Insn; 2] = [
    Insn { ops: &ALLOC_LOADS, conds: &[] },
    Insn { ops: &ALLOC_STORES, conds: &[] },
];

/// The relabeling `(r0 r1)(r2 r3)` — a permutation of the register file. Applied
/// mechanically to every register index of a pure-transfer program it is provably free:
/// a transfer moves the value its register holds, so every cell still receives the value
/// its load read (identical outputs) while the registers themselves hold permuted words.
const RELABEL: [u8; 8] = [1, 0, 3, 2, 4, 5, 6, 7];

fn relabel(prog: &[Insn]) -> Vec<Insn> {
    prog.iter()
        .map(|insn| Insn {
            ops: Box::leak(
                insn.ops
                    .iter()
                    .map(|op| match *op {
                        Op::Ld { reg, addr } => Op::Ld { reg: RELABEL[reg as usize], addr },
                        Op::St { reg, addr } => Op::St { reg: RELABEL[reg as usize], addr },
                        _ => panic!("relabel: the mode test's program is pure-transfer"),
                    })
                    .collect::<Vec<Op>>()
                    .into_boxed_slice(),
            ),
            conds: insn.conds,
        })
        .collect()
}

#[test]
fn modes_pinned_allocation_replays_the_fixture() {
    // the fixture is the model's own record: pinned mode passes it (and outputs-only, its
    // weaker superset, must pass it too)
    replay(include_str!("../golden/replay_modes.csv"), &ALLOC);
    replay_outputs(include_str!("../golden/replay_modes.csv"), &ALLOC);
}

#[test]
fn modes_outputs_only_accepts_a_free_register_relabeling() {
    // the same program with the registers permuted: semantically identical, so its audio
    // outputs are bit-identical and outputs-only mode accepts it
    let perm = relabel(&ALLOC);
    replay_outputs(include_str!("../golden/replay_modes.csv"), &perm);
}

#[test]
fn modes_pinned_rejects_the_same_relabeling() {
    // wall 3, stated as a test: the permuted allocation diverges from the golden's r0..r7
    // at the first sample, so the pinned mode fails what the outputs-only mode accepts
    let perm = relabel(&ALLOC);
    let csv = include_str!("../golden/replay_modes.csv");
    let pinned = std::panic::catch_unwind(|| replay(csv, &perm));
    assert!(pinned.is_err(), "pinned mode accepted a register relabeling");
    assert!(std::panic::catch_unwind(|| replay_outputs(csv, &perm)).is_ok());
}

/// The stores alone relabeled: the loads stay pinned, so each output cell now receives
/// another cell's input — the outputs change and outputs-only mode must fail it too (the
/// mode asserts the audio words, it does not skip the sample).
static MISWIRED_STORES: [Op; 4] = [
    Op::St { reg: 1, addr: 0x0200 },
    Op::St { reg: 0, addr: 0x0201 },
    Op::St { reg: 3, addr: 0x0202 },
    Op::St { reg: 2, addr: 0x0203 },
];
static MISWIRED: [Insn; 2] = [
    Insn { ops: &ALLOC_LOADS, conds: &[] },
    Insn { ops: &MISWIRED_STORES, conds: &[] },
];

#[test]
fn modes_outputs_only_still_asserts_the_audio_words() {
    let csv = include_str!("../golden/replay_modes.csv");
    assert!(
        std::panic::catch_unwind(|| replay_outputs(csv, &MISWIRED)).is_err(),
        "outputs-only mode accepted a program whose output words differ"
    );
}

#[test]
fn modes_outputs_only_is_column_driven() {
    // a golden with no register / flag / hidden columns at all: the mode reads the `o`
    // columns and needs nothing else (the pinned mode, by contrast, requires r0..r7)
    let csv = include_str!("../golden/replay_modes.csv");
    let head = csv.lines().next().unwrap().split(',').collect::<Vec<_>>();
    let keep: Vec<usize> = head
        .iter()
        .enumerate()
        .filter(|(_, c)| !(c.starts_with('r') || c.starts_with('h') || **c == "flags"))
        .map(|(k, _)| k)
        .collect();
    let trimmed: String = csv
        .lines()
        .map(|l| {
            let v = l.split(',').collect::<Vec<_>>();
            keep.iter().map(|k| v[*k]).collect::<Vec<_>>().join(",") + "\n"
        })
        .collect();
    replay_outputs(&trimmed, &ALLOC);
    assert!(
        std::panic::catch_unwind(|| replay(&trimmed, &ALLOC)).is_err(),
        "pinned mode accepted a golden without register columns"
    );
}

#[test]
// trusted
fn golden_seg0712() {
    replay(include_str!("../golden/seg0712.csv"), &mc1r1_dsp_model::seg0712::SEG_0712);
}

#[test]
// trusted
fn golden_seg0713() {
    replay(include_str!("../golden/seg0713.csv"), &mc1r1_dsp_model::seg0713::SEG_0713);
}

#[test]
// trusted
fn golden_seg0714() {
    replay(include_str!("../golden/seg0714.csv"), &mc1r1_dsp_model::seg0714::SEG_0714);
}

#[test]
// trusted
fn golden_seg0715() {
    replay(include_str!("../golden/seg0715.csv"), &mc1r1_dsp_model::seg0715::SEG_0715);
}

#[test]
// trusted
fn golden_seg0716() {
    replay(include_str!("../golden/seg0716.csv"), &mc1r1_dsp_model::seg0716::SEG_0716);
}

#[test]
// trusted
fn golden_seg0717() {
    replay(include_str!("../golden/seg0717.csv"), &mc1r1_dsp_model::seg0717::SEG_0717);
}

#[test]
// trusted
fn golden_seg0718() {
    replay(include_str!("../golden/seg0718.csv"), &mc1r1_dsp_model::seg0718::SEG_0718);
}

#[test]
// trusted
fn golden_seg0719() {
    replay(include_str!("../golden/seg0719.csv"), &mc1r1_dsp_model::seg0719::SEG_0719);
}

#[test]
// trusted
fn golden_seg0720() {
    replay(include_str!("../golden/seg0720.csv"), &mc1r1_dsp_model::seg0720::SEG_0720);
}

#[test]
// trusted
fn golden_seg0721() {
    replay(include_str!("../golden/seg0721.csv"), &mc1r1_dsp_model::seg0721::SEG_0721);
}

#[test]
// trusted
fn golden_seg0722() {
    replay(include_str!("../golden/seg0722.csv"), &mc1r1_dsp_model::seg0722::SEG_0722);
}

#[test]
// trusted
fn golden_seg0723() {
    replay(include_str!("../golden/seg0723.csv"), &mc1r1_dsp_model::seg0723::SEG_0723);
}

#[test]
// trusted
fn golden_seg0724() {
    replay(include_str!("../golden/seg0724.csv"), &mc1r1_dsp_model::seg0724::SEG_0724);
}

#[test]
// trusted
fn golden_seg0725() {
    replay(include_str!("../golden/seg0725.csv"), &mc1r1_dsp_model::seg0725::SEG_0725);
}

#[test]
// trusted
fn golden_seg0726() {
    replay(include_str!("../golden/seg0726.csv"), &mc1r1_dsp_model::seg0726::SEG_0726);
}

#[test]
// trusted
fn golden_seg0727() {
    replay(include_str!("../golden/seg0727.csv"), &mc1r1_dsp_model::seg0727::SEG_0727);
}

#[test]
// trusted
fn golden_seg0728() {
    replay(include_str!("../golden/seg0728.csv"), &mc1r1_dsp_model::seg0728::SEG_0728);
}

#[test]
// trusted
fn golden_seg0729() {
    replay(include_str!("../golden/seg0729.csv"), &mc1r1_dsp_model::seg0729::SEG_0729);
}

#[test]
// trusted
fn golden_seg0730() {
    replay(include_str!("../golden/seg0730.csv"), &mc1r1_dsp_model::seg0730::SEG_0730);
}

#[test]
// probe_pending
fn golden_seg0049() {
    replay(include_str!("../golden/seg0049.csv"), &mc1r1_dsp_model::seg0049::SEG_0049);
}

#[test]
// probe_pending
fn golden_seg0050() {
    replay(include_str!("../golden/seg0050.csv"), &mc1r1_dsp_model::seg0050::SEG_0050);
}

#[test]
// probe_pending
fn golden_seg0051() {
    replay(include_str!("../golden/seg0051.csv"), &mc1r1_dsp_model::seg0051::SEG_0051);
}

#[test]
// probe_pending
fn golden_seg0052() {
    replay(include_str!("../golden/seg0052.csv"), &mc1r1_dsp_model::seg0052::SEG_0052);
}

#[test]
// probe_pending
fn golden_seg0053() {
    replay(include_str!("../golden/seg0053.csv"), &mc1r1_dsp_model::seg0053::SEG_0053);
}

#[test]
// probe_pending
fn golden_seg0054() {
    replay(include_str!("../golden/seg0054.csv"), &mc1r1_dsp_model::seg0054::SEG_0054);
}

#[test]
// probe_pending
fn golden_seg0055() {
    replay(include_str!("../golden/seg0055.csv"), &mc1r1_dsp_model::seg0055::SEG_0055);
}

#[test]
// probe_pending
fn golden_seg0056() {
    replay(include_str!("../golden/seg0056.csv"), &mc1r1_dsp_model::seg0056::SEG_0056);
}

#[test]
// probe_pending
fn golden_seg0057() {
    replay(include_str!("../golden/seg0057.csv"), &mc1r1_dsp_model::seg0057::SEG_0057);
}

#[test]
// probe_pending
fn golden_seg0058() {
    replay(include_str!("../golden/seg0058.csv"), &mc1r1_dsp_model::seg0058::SEG_0058);
}

#[test]
// probe_pending
fn golden_seg0237() {
    replay(include_str!("../golden/seg0237.csv"), &mc1r1_dsp_model::seg0237::SEG_0237);
}

#[test]
// probe_pending
fn golden_seg0238() {
    replay(include_str!("../golden/seg0238.csv"), &mc1r1_dsp_model::seg0238::SEG_0238);
}

#[test]
// probe_pending
fn golden_seg0239() {
    replay(include_str!("../golden/seg0239.csv"), &mc1r1_dsp_model::seg0239::SEG_0239);
}

#[test]
// probe_pending
fn golden_seg0240() {
    replay(include_str!("../golden/seg0240.csv"), &mc1r1_dsp_model::seg0240::SEG_0240);
}

#[test]
// probe_pending
fn golden_seg0241() {
    replay(include_str!("../golden/seg0241.csv"), &mc1r1_dsp_model::seg0241::SEG_0241);
}

#[test]
// probe_pending
fn golden_seg0242() {
    replay(include_str!("../golden/seg0242.csv"), &mc1r1_dsp_model::seg0242::SEG_0242);
}

#[test]
// probe_pending
fn golden_seg0243() {
    replay(include_str!("../golden/seg0243.csv"), &mc1r1_dsp_model::seg0243::SEG_0243);
}

#[test]
// probe_pending
fn golden_seg0244() {
    replay(include_str!("../golden/seg0244.csv"), &mc1r1_dsp_model::seg0244::SEG_0244);
}

#[test]
// probe_pending
fn golden_seg0245() {
    replay(include_str!("../golden/seg0245.csv"), &mc1r1_dsp_model::seg0245::SEG_0245);
}

#[test]
// probe_pending
fn golden_seg0246() {
    replay(include_str!("../golden/seg0246.csv"), &mc1r1_dsp_model::seg0246::SEG_0246);
}

#[test]
// probe_pending
fn golden_seg0247() {
    replay(include_str!("../golden/seg0247.csv"), &mc1r1_dsp_model::seg0247::SEG_0247);
}

#[test]
// probe_pending
fn golden_seg0248() {
    replay(include_str!("../golden/seg0248.csv"), &mc1r1_dsp_model::seg0248::SEG_0248);
}

#[test]
// probe_pending
fn golden_seg0249() {
    replay(include_str!("../golden/seg0249.csv"), &mc1r1_dsp_model::seg0249::SEG_0249);
}

#[test]
// probe_pending
fn golden_seg0250() {
    replay(include_str!("../golden/seg0250.csv"), &mc1r1_dsp_model::seg0250::SEG_0250);
}

#[test]
// probe_pending
fn golden_seg0251() {
    replay(include_str!("../golden/seg0251.csv"), &mc1r1_dsp_model::seg0251::SEG_0251);
}

#[test]
// probe_pending
fn golden_seg0252() {
    replay(include_str!("../golden/seg0252.csv"), &mc1r1_dsp_model::seg0252::SEG_0252);
}

#[test]
// probe_pending
fn golden_seg0253() {
    replay(include_str!("../golden/seg0253.csv"), &mc1r1_dsp_model::seg0253::SEG_0253);
}

#[test]
// probe_pending
fn golden_seg0254() {
    replay(include_str!("../golden/seg0254.csv"), &mc1r1_dsp_model::seg0254::SEG_0254);
}

#[test]
// probe_pending
fn golden_seg0255() {
    replay(include_str!("../golden/seg0255.csv"), &mc1r1_dsp_model::seg0255::SEG_0255);
}

#[test]
// probe_pending
fn golden_seg0890() {
    replay(include_str!("../golden/seg0890.csv"), &mc1r1_dsp_model::seg0890::SEG_0890);
}

#[test]
// trusted stub0-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0001() {
    replay(include_str!("../golden/seg0001.csv"), &mc1r1_dsp_model::seg0001::SEG_0001);
}

#[test]
// trusted stub0-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0002() {
    replay(include_str!("../golden/seg0002.csv"), &mc1r1_dsp_model::seg0002::SEG_0002);
}

#[test]
// trusted stub0-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0003() {
    replay(include_str!("../golden/seg0003.csv"), &mc1r1_dsp_model::seg0003::SEG_0003);
}

#[test]
// probe_pending stub0-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0025() {
    replay(include_str!("../golden/seg0025.csv"), &mc1r1_dsp_model::seg0025::SEG_0025);
}

#[test]
// probe_pending stub1-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0001_s1() {
    replay(include_str!("../golden/seg0001_s1.csv"), &mc1r1_dsp_model::seg0001_s1::SEG_0001_S1);
}

#[test]
// probe_pending stub2-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0001_s2() {
    replay(include_str!("../golden/seg0001_s2.csv"), &mc1r1_dsp_model::seg0001_s2::SEG_0001_S2);
}

#[test]
// probe_pending stub1-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0002_s1() {
    replay(include_str!("../golden/seg0002_s1.csv"), &mc1r1_dsp_model::seg0002_s1::SEG_0002_S1);
}

#[test]
// probe_clean stub2-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0002_s2() {
    replay(include_str!("../golden/seg0002_s2.csv"), &mc1r1_dsp_model::seg0002_s2::SEG_0002_S2);
}

#[test]
// probe_pending stub1-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0003_s1() {
    replay(include_str!("../golden/seg0003_s1.csv"), &mc1r1_dsp_model::seg0003_s1::SEG_0003_S1);
}

#[test]
// probe_pending stub1-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0004_s1() {
    replay(include_str!("../golden/seg0004_s1.csv"), &mc1r1_dsp_model::seg0004_s1::SEG_0004_S1);
}

#[test]
// probe_pending stub1-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0025_s1() {
    replay(include_str!("../golden/seg0025_s1.csv"), &mc1r1_dsp_model::seg0025_s1::SEG_0025_S1);
}

#[test]
// probe_pending stub1-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0028_s1() {
    replay(include_str!("../golden/seg0028_s1.csv"), &mc1r1_dsp_model::seg0028_s1::SEG_0028_S1);
}

#[test]
// probe_pending stub1-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0042_s1() {
    replay(include_str!("../golden/seg0042_s1.csv"), &mc1r1_dsp_model::seg0042_s1::SEG_0042_S1);
}

#[test]
// probe_pending stub0-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0028() {
    replay(include_str!("../golden/seg0028.csv"), &mc1r1_dsp_model::seg0028::SEG_0028);
}

#[test]
// probe_pending stub0-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0004() {
    replay(include_str!("../golden/seg0004.csv"), &mc1r1_dsp_model::seg0004::SEG_0004);
}

#[test]
// probe_pending stub0-dispatched (0x001F boundary, structural_segs.json)
fn golden_seg0042() {
    replay(include_str!("../golden/seg0042.csv"), &mc1r1_dsp_model::seg0042::SEG_0042);
}
