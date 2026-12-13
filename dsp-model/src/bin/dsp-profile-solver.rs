// MC-101: CLI from solver-temp.md; crate path dsp_float -> mc1r1_dsp_model::numfmt.
use std::env;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use mc1r1_dsp_model::numfmt::{AccumulatorModel, DspWord, MultiplierPorts, RoundingMode};
use mc1r1_dsp_model::numfmt::solver::{
    Opcode, ProbeRecommendation, SearchSpace, load_csv_file, solve_mode,
    survivor_probe_buckets,
};

struct CliArgs {
    trace_csv: PathBuf,
    exhaustive: bool,
    value_eq: bool,
    max_probes: usize,
    probes_out: Option<PathBuf>,
    probe_dests: Option<PathBuf>,
    only_opcodes: Option<Vec<Opcode>>,
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS, // --help printed
        Err(msg) => {
            eprintln!("error: {msg}\n");
            print_usage();
            return ExitCode::from(1);
        }
    };

    let vectors = match load_csv_file(&args.trace_csv) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };

    if vectors.is_empty() {
        eprintln!("error: '{}' contains no trace vectors", args.trace_csv.display());
        return ExitCode::from(1);
    }

    let space = if args.exhaustive {
        build_exhaustive_space()
    } else {
        SearchSpace::standard()
    };

    let start = Instant::now();
    let report = solve_mode(
        &vectors,
        &space,
        args.max_probes,
        args.only_opcodes.as_deref(),
        !args.value_eq,
    );
    let elapsed = start.elapsed();

    println!("{report}");
    eprintln!(
        "[mode={} sweep={} vectors={} profiles={} matches={} elapsed={:.2?}]",
        if args.value_eq { "value_eq" } else { "bit_exact" },
        if args.exhaustive { "exhaustive" } else { "standard" },
        report.vector_count,
        report.tested_profiles,
        report.exact_matches.len(),
        elapsed,
    );

    if let Some(out_path) = &args.probes_out {
        if report.recommended_probes.is_empty() {
            eprintln!(
                "note: no probes recommended (exact_matches={}); '{}' not written",
                report.exact_matches.len(),
                out_path.display()
            );
        } else if let Err(e) = write_probes_csv(out_path, &report.recommended_probes) {
            eprintln!("error writing '{}': {e}", out_path.display());
            return ExitCode::from(1);
        } else {
            eprintln!(
                "wrote {} probe(s) to '{}'",
                report.recommended_probes.len(),
                out_path.display()
            );
        }
    }

    if let Some(path) = &args.probe_dests {
        let probes = match load_probe_dests_file(path) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(1);
            }
        };
        if report.exact_matches.is_empty() {
            eprintln!(
                "note: --probe-dests needs a surviving 100%-exact class \
                 (exact_matches=0); nothing emitted"
            );
        } else {
            let n = report.exact_matches.len();
            let buckets = survivor_probe_buckets(&probes, &report.exact_matches);
            println!(
                "--- Surviving-class predicted dest buckets \
                 ({} profiles, bit-exact) ---",
                n
            );
            for (idx, (name, buck)) in buckets.iter().enumerate() {
                println!("# Probe {}: {} | profiles={}", idx + 1, name, n);
                println!("# Why: full surviving-class evaluation (no shopping)");
                print!("# Predicted:");
                for (b_idx, (raw, cnt)) in buck.iter().enumerate() {
                    print!("{}0x{:08X} ({})", if b_idx > 0 { "," } else { "" }, raw, cnt);
                    if b_idx >= 23 {
                        print!(", ... ({} buckets)", buck.len());
                        break;
                    }
                }
                println!();
                let (_, op, round, ops) = &probes[idx];
                if op.arity() == 4 {
                    println!(
                        "{},0x{:08X},0x{:08X},0x{:08X},0x{:08X}",
                        op.mnemonic(*round),
                        ops[0].0,
                        ops[1].0,
                        ops[2].0,
                        ops[3].0
                    );
                } else {
                    println!(
                        "{},0x{:08X},0x{:08X},,",
                        op.mnemonic(*round),
                        ops[0].0,
                        ops[1].0
                    );
                }
            }
        }
    }

    if report.exact_matches.is_empty() {
        // Non-zero exit lets automated loops detect an unmodeled silicon quirk.
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}

/// Parse `--probe-dests` files: `name,opcode,op0,op1,op2,op3` (raw hex
/// words; name has no commas; `#` comments and blank lines skipped).
fn load_probe_dests_file(path: &Path) -> Result<Vec<(String, Opcode, bool, [DspWord; 4])>, String> {
    use std::fs::File;
    use std::io::{BufRead, BufReader};
    let file = File::open(path).map_err(|e| format!("open '{}': {e}", path.display()))?;
    let mut out = Vec::new();
    for (i, line) in BufReader::new(file).lines().enumerate() {
        let line = line.map_err(|e| format!("read '{}': {e}", path.display()))?;
        let line = line.split('#').next().unwrap_or("").trim().to_string();
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split(',').map(str::trim).collect();
        if cols.len() < 3 {
            return Err(format!("line {}: expected name,opcode,op0..", i + 1));
        }
        let (opcode, default_round) = Opcode::parse_mnemonic(cols[1])
            .ok_or_else(|| format!("line {}: unknown opcode '{}'", i + 1, cols[1]))?;
        let mut ops = [DspWord::ZERO; 4];
        for (k, col) in cols[2..6].iter().enumerate().take(4) {
            if col.is_empty() {
                if opcode.arity() == 4 {
                    return Err(format!("line {}: missing op{}", i + 1, k));
                }
                continue;
            }
            let v = u32::from_str_radix(col.trim_start_matches("0x").trim_start_matches("0X"), 16)
                .map_err(|e| format!("line {}: bad word '{}': {e}", i + 1, col))?;
            ops[k] = DspWord(v);
        }
        out.push((cols[0].to_string(), opcode, default_round, ops));
    }
    Ok(out)
}

fn parse_args() -> Result<Option<CliArgs>, String> {
    let mut trace_csv: Option<PathBuf> = None;
    let mut exhaustive = false;
    let mut value_eq = false;
    let mut max_probes: usize = 8;
    let mut probes_out: Option<PathBuf> = None;
    let mut probe_dests: Option<PathBuf> = None;
    let mut only_opcodes: Option<Vec<Opcode>> = None;

    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage();
                return Ok(None);
            }
            "--standard" => exhaustive = false,
            "--exhaustive" => exhaustive = true,
            "--value-eq" => value_eq = true,
            "-o" | "--probes-out" => {
                let val = it.next().ok_or("missing path after --probes-out")?;
                probes_out = Some(PathBuf::from(val));
            }
            "--probe-dests" => {
                let val = it.next().ok_or("missing path after --probe-dests")?;
                probe_dests = Some(PathBuf::from(val));
            }
            "-n" | "--max-probes" => {
                let val = it.next().ok_or("missing count after --max-probes")?;
                max_probes = val
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --max-probes value '{val}'"))?;
            }
            "--only-opcodes" => {
                let val = it.next().ok_or("missing list after --only-opcodes")?;
                let mut ops = Vec::new();
                for tok in val.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    let (op, _) = Opcode::parse_mnemonic(tok)
                        .ok_or_else(|| format!("unknown opcode '{tok}' in --only-opcodes"))?;
                    if !ops.contains(&op) {
                        ops.push(op);
                    }
                }
                if ops.is_empty() {
                    return Err("--only-opcodes requires at least one opcode".into());
                }
                only_opcodes = Some(ops);
            }
            flag if flag.starts_with('-') => {
                return Err(format!("unknown option '{flag}'"));
            }
            positional => {
                if trace_csv.is_some() {
                    return Err(format!("unexpected extra positional argument '{positional}'"));
                }
                trace_csv = Some(PathBuf::from(positional));
            }
        }
    }

    let trace_csv = trace_csv.ok_or("missing required <trace.csv> path")?;
    Ok(Some(CliArgs {
        trace_csv,
        exhaustive,
        value_eq,
        max_probes,
        probes_out,
        probe_dests,
        only_opcodes,
    }))
}

fn print_usage() {
    eprintln!(
        "\
Usage: dsp-profile-solver <trace.csv> [OPTIONS]

Options:
  --standard                 Use the standard SiliconProfile search space (default)
  --value-eq                 Match on decoded VALUE+sign (ignores the writeback
                             representation axis: canonical vs exp-floor words)
  --exhaustive               Expand sweep to finer port widths and accumulator frac_bits
  -o, --probes-out <PATH>    Write recommended next probes as a runnable CSV file
  --probe-dests <PATH>       Evaluate `name,opcode,op0..op3` points on the surviving
                             100%-exact class and emit predicted dest buckets
  -n, --max-probes <N>       Maximum probes to select (default: 8)
  --only-opcodes <LIST>      Restrict probe recommendations (e.g. mul,add,mac_p1p2wp2c3)
  -h, --help                 Show this help message

Exit codes:
  0  One or more bit-exact SiliconProfiles matched all vectors
  1  Invalid CLI arguments, I/O failure, or CSV parse error
  2  Zero matching profiles (unmodeled quirk or cross-opcode divergence)"
    );
}

fn build_exhaustive_space() -> SearchSpace {
    let mut s = SearchSpace::standard();
    for coeff_bits in [27, 26, 25, 22, 19, 17, 15, 14] {
        for round_narrowed_port in [false, true] {
            s.mul_ports.push(MultiplierPorts {
                data_bits: 29,
                coeff_bits,
                round_narrowed_port,
            });
        }
    }
    for frac_bits in [34, 38, 42, 46, 52, 60] {
        for quantize_per_product in [false, true] {
            for product_quant_mode in [
                RoundingMode::TruncateTowardZero,
                RoundingMode::FloorTowardNegInf,
                RoundingMode::RoundHalfAwayFromZero,
                RoundingMode::RoundHalfToEven,
            ] {
                s.accumulators.push(AccumulatorModel::FixedGrid {
                    frac_bits,
                    int_bits: 24,
                    quantize_per_product,
                    product_quant_mode,
                    saturate_accumulator: false,
                });
            }
        }
    }
    s
}

/// Writes probes using the exact column layout accepted by `load_csv_file`.
/// Column 6 (`expected_dest`) is left blank so your hardware harness can fill it
/// in and append the completed file directly back into the master trace CSV.
fn write_probes_csv(path: &Path, recs: &[ProbeRecommendation]) -> io::Result<()> {
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);

    writeln!(
        w,
        "# Recommended silicon probes generated by dsp-profile-solver"
    )?;
    writeln!(
        w,
        "# Fill in column 6 (expected_dest) from hardware, then append to your trace CSV."
    )?;
    writeln!(w, "opcode,op0,op1,op2,op3,expected_dest")?;

    for (idx, rec) in recs.iter().enumerate() {
        writeln!(
            w,
            "# Probe {}: {} | gain={:.2} bits | outputs={} | worst_class={}",
            idx + 1,
            rec.probe.name,
            rec.conditional_gain_bits,
            rec.distinct_outputs,
            rec.worst_remaining_class,
        )?;
        writeln!(w, "# Why: {}", rec.probe.rationale)?;
        write!(w, "# Predicted:")?;
        for (b_idx, (&raw, &cnt)) in rec.predicted_buckets.iter().enumerate() {
            if b_idx > 0 {
                write!(w, ",")?;
            }
            if b_idx >= 6 {
                write!(w, " ... (+{} buckets)", rec.predicted_buckets.len() - b_idx)?;
                break;
            }
            write!(w, " 0x{raw:08X} ({cnt})")?;
        }
        writeln!(w)?;
        // Trailing comma leaves `expected_dest` as an empty 6th column.
        writeln!(w, "{},", rec.probe.format_csv_inputs())?;
    }

    w.flush()
}

