> **STATUS: HISTORICAL / SUPERSEDED (2026-12-13).** Landed in `dsp-model/src/bin/dsp-profile-solver.rs` (commit `9f6d6cf`). Kept for historical reference only.

This zero-dependency `src/main.rs` wraps the multi-opcode solver, supports `--standard` (default) and `--exhaustive` sweeps, filters recommended probes by opcode if needed, and writes the next batch of hardware probes to a CSV file ready for your test harness.

### `src/main.rs`

```rust
use std::env;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use dsp_float::{AccumulatorModel, MultiplierPorts, RoundingMode};
use dsp_float::solver::{
    Opcode, ProbeRecommendation, SearchSpace, load_csv_file, solve_with_probe_filter,
};

struct CliArgs {
    trace_csv: PathBuf,
    exhaustive: bool,
    max_probes: usize,
    probes_out: Option<PathBuf>,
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
    let report = solve_with_probe_filter(
        &vectors,
        &space,
        args.max_probes,
        args.only_opcodes.as_deref(),
    );
    let elapsed = start.elapsed();

    println!("{report}");
    eprintln!(
        "[sweep={} vectors={} profiles={} matches={} elapsed={:.2?}]",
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

    if report.exact_matches.is_empty() {
        // Non-zero exit lets automated loops detect an unmodeled silicon quirk.
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}

fn parse_args() -> Result<Option<CliArgs>, String> {
    let mut trace_csv: Option<PathBuf> = None;
    let mut exhaustive = false;
    let mut max_probes: usize = 8;
    let mut probes_out: Option<PathBuf> = None;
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
            "-o" | "--probes-out" => {
                let val = it.next().ok_or("missing path after --probes-out")?;
                probes_out = Some(PathBuf::from(val));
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
        max_probes,
        probes_out,
        only_opcodes,
    }))
}

fn print_usage() {
    eprintln!(
        "\
Usage: dsp-profile-solver <trace.csv> [OPTIONS]

Options:
  --standard                 Use the standard SiliconProfile search space (default)
  --exhaustive               Expand sweep to finer port widths and accumulator frac_bits
  -o, --probes-out <PATH>    Write recommended next probes as a runnable CSV file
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

```

---

### Crate Wiring (`Cargo.toml` and `src/lib.rs`)

Keep the DSP core `no_std`-compatible while gating the host solver behind a default `std` feature:

```toml
# Cargo.toml
[package]
name = "dsp-float"
version = "0.1.0"
edition = "2024"

[features]
default = ["std"]
std = []

[[bin]]
name = "dsp-profile-solver"
path = "src/main.rs"
required-features = ["std"]

```

Replace the top line of `src/lib.rs` with:

```rust
#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(feature = "std")]
pub mod solver;

```

### Example Invocation

```bash
# Standard sweep, emitting the next 6 separating probes to next_probes.csv
cargo run --release -- traces/dsp_vectors.csv -n 6 -o traces/next_probes.csv

# Exhaustive sweep restricted to probes supported by your current test harness
cargo run --release -- traces/dsp_vectors.csv --exhaustive \
  --only-opcodes mul,add,mac_p1p2wp2c3 -o traces/next_probes.csv

```