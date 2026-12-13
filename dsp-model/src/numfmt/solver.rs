use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

use crate::numfmt::probe_matrix::word_eq;
use crate::numfmt::{
    AccumulatorModel, DspAlu, DspWord, MANT_MASK, MultiplierPorts, OneMinusYMode,
    RoundFlagScope, RoundOverflowPolicy, RoundingMode, SiliconProfile, ZeroPolicy,
};

// =============================================================================
// 1. Opcodes & Observed Hardware Trace Vectors
// =============================================================================

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Opcode {
    /// `dest = r5 * c + r6 * (1 - y)` (`op0=r5, op1=c, op2=r6, op3=y`)
    MacP1P2Wp2C3,
    /// `dest = a * b + c * d` (`op0=a, op1=b, op2=c, op3=d`)
    MacDual,
    /// `dest = data * coeff` (`op0=data, op1=coeff`)
    Mul,
    /// `dest = a + b` (`op0=a, op1=b`)
    Add,
    /// `dest = a - b` (`op0=a, op1=b`)
    Sub,
}

impl Opcode {
    pub const fn arity(self) -> usize {
        match self {
            Self::MacP1P2Wp2C3 | Self::MacDual => 4,
            Self::Mul | Self::Add | Self::Sub => 2,
        }
    }

    pub const fn uses_multiplier(self) -> bool {
        matches!(self, Self::MacP1P2Wp2C3 | Self::MacDual | Self::Mul)
    }

    pub const fn uses_one_minus_y(self) -> bool {
        matches!(self, Self::MacP1P2Wp2C3)
    }

    /// Canonical mnemonic string combining opcode and rounding flag.
    pub const fn mnemonic(self, round: bool) -> &'static str {
        match (self, round) {
            (Self::MacP1P2Wp2C3, false) => "mac_p1p2wp2c3",
            (Self::MacP1P2Wp2C3, true) => "mac_p1p2wp2c3r",
            (Self::MacDual, false) => "mac_dual",
            (Self::MacDual, true) => "mac_dualr",
            (Self::Mul, false) => "mul",
            (Self::Mul, true) => "mulr",
            (Self::Add, false) => "add",
            (Self::Add, true) => "addr",
            (Self::Sub, false) => "sub",
            (Self::Sub, true) => "subr",
        }
    }

    /// Parse mnemonic into `(Opcode, default_round)`.
    pub fn parse_mnemonic(s: &str) -> Option<(Self, bool)> {
        match s.trim().to_ascii_lowercase().as_str() {
            "mac_p1p2wp2c3" => Some((Self::MacP1P2Wp2C3, false)),
            "mac_p1p2wp2c3r" => Some((Self::MacP1P2Wp2C3, true)),
            "mac_dual" => Some((Self::MacDual, false)),
            "mac_dualr" => Some((Self::MacDual, true)),
            "mul" => Some((Self::Mul, false)),
            "mulr" => Some((Self::Mul, true)),
            "add" => Some((Self::Add, false)),
            "addr" => Some((Self::Add, true)),
            "sub" => Some((Self::Sub, false)),
            "subr" => Some((Self::Sub, true)),
            _ => None,
        }
    }
}

/// Exact opcode variant key (distinguishing e.g. `mac_p1p2wp2c3` vs `mac_p1p2wp2c3r`).
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct OpKey {
    pub opcode: Opcode,
    pub round: bool,
}

impl OpKey {
    pub const fn new(opcode: Opcode, round: bool) -> Self {
        Self { opcode, round }
    }
}

impl fmt::Display for OpKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.opcode.mnemonic(self.round))
    }
}

/// Single observed execution of any supported DSP opcode on real silicon.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct ObservedVector {
    pub opcode: Opcode,
    pub round: bool,
    /// Operands: `[r5, c, r6, y]` for 4-op instructions; `[op0, op1, 0, 0]` for 2-op.
    pub ops: [DspWord; 4],
    pub expected_dest: DspWord,
    /// Optional source line number from CSV for pinpointing mismatches.
    pub source_line: Option<usize>,
}

impl ObservedVector {
    pub const fn op_key(&self) -> OpKey {
        OpKey::new(self.opcode, self.round)
    }

    pub fn eval(&self, alu: &DspAlu) -> DspWord {
        eval_op(alu, self.opcode, self.round, self.ops)
    }

    pub fn format_csv_inputs(&self) -> String {
        format_csv_row(self.opcode, self.round, self.ops)
    }
}

/// Candidate input vector to run on silicon to split tied profiles.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProbeCandidate {
    pub name: String,
    pub rationale: String,
    pub opcode: Opcode,
    pub round: bool,
    pub ops: [DspWord; 4],
}

impl ProbeCandidate {
    pub fn eval(&self, alu: &DspAlu) -> DspWord {
        eval_op(alu, self.opcode, self.round, self.ops)
    }

    pub fn format_csv_inputs(&self) -> String {
        format_csv_row(self.opcode, self.round, self.ops)
    }
}

#[inline]
fn eval_op(alu: &DspAlu, opcode: Opcode, round: bool, ops: [DspWord; 4]) -> DspWord {
    match opcode {
        Opcode::MacP1P2Wp2C3 => alu.mac_p1p2wp2c3(ops[0], ops[1], ops[2], ops[3], round),
        Opcode::MacDual => alu.mac_dual(ops[0], ops[1], ops[2], ops[3], round),
        Opcode::Mul => alu.mul(ops[0], ops[1], round),
        Opcode::Add => alu.add(ops[0], ops[1], round),
        Opcode::Sub => alu.sub(ops[0], ops[1], round),
    }
}

fn format_csv_row(opcode: Opcode, round: bool, ops: [DspWord; 4]) -> String {
    let mnem = opcode.mnemonic(round);
    if opcode.arity() == 4 {
        format!(
            "{mnem},0x{:08X},0x{:08X},0x{:08X},0x{:08X}",
            ops[0].to_raw(),
            ops[1].to_raw(),
            ops[2].to_raw(),
            ops[3].to_raw()
        )
    } else {
        format!("{mnem},0x{:08X},0x{:08X},,", ops[0].to_raw(), ops[1].to_raw())
    }
}

// =============================================================================
// 2. Zero-Dependency CSV Trace Loader
// =============================================================================

#[derive(Debug)]
pub enum CsvLoadError {
    Io(io::Error),
    Parse { line: usize, message: String },
}

impl fmt::Display for CsvLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error reading trace CSV: {e}"),
            Self::Parse { line, message } => write!(f, "CSV parse error at line {line}: {message}"),
        }
    }
}

impl std::error::Error for CsvLoadError {}

impl From<io::Error> for CsvLoadError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Load observed vectors from a CSV file on disk.
pub fn load_csv_file(path: impl AsRef<Path>) -> Result<Vec<ObservedVector>, CsvLoadError> {
    let file = File::open(path)?;
    load_csv_reader(BufReader::new(file))
}

/// Load observed vectors from an in-memory CSV string.
pub fn load_csv_str(csv: &str) -> Result<Vec<ObservedVector>, CsvLoadError> {
    load_csv_reader(csv.as_bytes())
}

/// Load observed vectors from any `BufRead` source.
pub fn load_csv_reader<R: BufRead>(reader: R) -> Result<Vec<ObservedVector>, CsvLoadError> {
    let mut vectors = Vec::new();
    let mut saw_first_record = false;

    for (idx, line_res) in reader.lines().enumerate() {
        let line_no = idx + 1;
        let raw_line = line_res?;
        let trimmed = raw_line.trim();

        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        // Strip trailing inline `#` comments if present.
        let line = trimmed.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }

        let cols: Vec<&str> = line.split(',').map(str::trim).collect();

        // Skip optional header line.
        if !saw_first_record {
            saw_first_record = true;
            if cols[0].eq_ignore_ascii_case("opcode") || cols[0].eq_ignore_ascii_case("op") {
                continue;
            }
        }

        if cols.len() < 6 || cols.len() > 7 {
            return Err(CsvLoadError::Parse {
                line: line_no,
                message: format!(
                    "expected 6 or 7 columns (opcode,op0,op1,op2,op3,expected_dest[,round]), found {}",
                    cols.len()
                ),
            });
        }

        let (opcode, default_round) = Opcode::parse_mnemonic(cols[0]).ok_or_else(|| {
            CsvLoadError::Parse {
                line: line_no,
                message: format!("unknown opcode '{}'", cols[0]),
            }
        })?;

        let op0 = parse_required_word(cols[1], line_no, "op0")?;
        let op1 = parse_required_word(cols[2], line_no, "op1")?;

        let (op2, op3) = if opcode.arity() == 4 {
            (
                parse_required_word(cols[3], line_no, "op2")?,
                parse_required_word(cols[4], line_no, "op3")?,
            )
        } else {
            (
                parse_optional_word(cols[3], line_no, "op2")?,
                parse_optional_word(cols[4], line_no, "op3")?,
            )
        };

        let expected_dest = parse_required_word(cols[5], line_no, "expected_dest")?;

        let round = if cols.len() == 7 && !cols[6].is_empty() && cols[6] != "-" {
            parse_bool(cols[6], line_no)?
        } else {
            default_round
        };

        vectors.push(ObservedVector {
            opcode,
            round,
            ops: [op0, op1, op2, op3],
            expected_dest,
            source_line: Some(line_no),
        });
    }

    Ok(vectors)
}

fn parse_required_word(s: &str, line: usize, col: &str) -> Result<DspWord, CsvLoadError> {
    let raw = parse_hex_u32(s).ok_or_else(|| CsvLoadError::Parse {
        line,
        message: format!("invalid 32-bit hex word '{s}' in column '{col}'"),
    })?;
    Ok(DspWord::from_raw(raw))
}

fn parse_optional_word(s: &str, line: usize, col: &str) -> Result<DspWord, CsvLoadError> {
    if s.is_empty() || s == "-" || s.eq_ignore_ascii_case("na") {
        Ok(DspWord::ZERO)
    } else {
        parse_required_word(s, line, col)
    }
}

fn parse_hex_u32(s: &str) -> Option<u32> {
    let s = s.trim();
    let body = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    if body.is_empty() {
        return None;
    }
    let cleaned: String = body.chars().filter(|&c| c != '_').collect();
    if cleaned.is_empty() {
        return None;
    }
    u32::from_str_radix(&cleaned, 16).ok()
}

fn parse_bool(s: &str, line: usize) -> Result<bool, CsvLoadError> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "t" | "yes" | "y" | "r" => Ok(true),
        "0" | "false" | "f" | "no" | "n" | "nr" => Ok(false),
        _ => Err(CsvLoadError::Parse {
            line,
            message: format!("invalid boolean '{s}' in 'round' column"),
        }),
    }
}

// =============================================================================
// 3. Configurable Multi-Opcode Search Space (with Dead-Axis Pruning)
// =============================================================================

#[derive(Copy, Clone, Debug)]
struct ExercisedAxes {
    has_mul: bool,
    has_one_minus_y: bool,
    has_rounded: bool,
    has_unrounded: bool,
}

impl ExercisedAxes {
    fn from_vectors(vectors: &[ObservedVector]) -> Self {
        if vectors.is_empty() {
            return Self {
                has_mul: true,
                has_one_minus_y: true,
                has_rounded: true,
                has_unrounded: true,
            };
        }
        Self {
            has_mul: vectors.iter().any(|v| v.opcode.uses_multiplier()),
            has_one_minus_y: vectors.iter().any(|v| v.opcode.uses_one_minus_y()),
            has_rounded: vectors.iter().any(|v| v.round),
            has_unrounded: vectors.iter().any(|v| !v.round),
        }
    }

    fn unexercised_field_names(self) -> BTreeSet<&'static str> {
        let mut s = BTreeSet::new();
        if !self.has_mul {
            s.insert("mul_ports");
        }
        if !self.has_one_minus_y {
            s.insert("one_minus_y");
        }
        if !self.has_rounded {
            s.insert("rounded_mode");
            s.insert("round_flag_scope");
        }
        if !self.has_unrounded {
            s.insert("unrounded_mode");
        }
        s
    }
}

#[derive(Clone, Debug)]
pub struct SearchSpace {
    pub mul_ports: Vec<MultiplierPorts>,
    pub one_minus_y: Vec<OneMinusYMode>,
    pub accumulators: Vec<AccumulatorModel>,
    pub unrounded_modes: Vec<RoundingMode>,
    pub rounded_modes: Vec<RoundingMode>,
    pub round_overflows: Vec<RoundOverflowPolicy>,
    pub zero_policies: Vec<ZeroPolicy>,
    /// Sweep the single-product adder-bypass arm (k1 lsb_plus/acc_far split).
    pub bypass_arms: Vec<bool>,
    pub allow_products_and_writeback_scope: bool,
    pub max_near_misses: usize,
    pub probe_scoring_sample_cap: usize,
}

impl SearchSpace {
    pub fn standard() -> Self {
        let mut mul_ports = vec![MultiplierPorts {
            data_bits: 29,
            coeff_bits: 29,
            round_narrowed_port: false,
        }];
        for &(d, c) in &[(29, 28), (29, 24), (29, 20), (29, 18), (29, 16), (24, 24)] {
            for round_narrowed_port in [false, true] {
                mul_ports.push(MultiplierPorts {
                    data_bits: d,
                    coeff_bits: c,
                    round_narrowed_port,
                });
            }
        }

        let mut one_minus_y = vec![
            OneMinusYMode::ExactBeforeMul,
            OneMinusYMode::RepackToDspWord { round: false },
            OneMinusYMode::RepackToDspWord { round: true },
        ];
        for honor_exponent in [false, true] {
            for honor_sign in [false, true] {
                for clamp_below_zero in [false, true] {
                    one_minus_y.push(OneMinusYMode::MantissaComplementAtExp1 {
                        honor_exponent,
                        honor_sign,
                        clamp_below_zero,
                    });
                }
            }
        }

        let mut accumulators = vec![AccumulatorModel::FixedGrid {
            frac_bits: 64,
            int_bits: 24,
            quantize_per_product: false,
            product_quant_mode: RoundingMode::TruncateTowardZero,
            saturate_accumulator: false,
        }];
        for frac_bits in [32, 36, 40, 44, 48, 56] {
            for quantize_per_product in [false, true] {
                for product_quant_mode in [
                    RoundingMode::TruncateTowardZero,
                    RoundingMode::RoundHalfAwayFromZero,
                ] {
                    accumulators.push(AccumulatorModel::FixedGrid {
                        frac_bits,
                        int_bits: 24,
                        quantize_per_product,
                        product_quant_mode,
                        saturate_accumulator: false,
                    });
                }
            }
        }
        for adder_bits in [29, 32, 36, 40, 44, 48] {
            for sticky_bit in [false, true] {
                accumulators.push(AccumulatorModel::RelativeBase16Align {
                    adder_bits,
                    sticky_bit,
                });
            }
        }

        let all_rounding = vec![
            RoundingMode::TruncateTowardZero,
            RoundingMode::FloorTowardNegInf,
            RoundingMode::RoundHalfAwayFromZero,
            RoundingMode::RoundHalfTowardPlusInf,
            RoundingMode::RoundHalfToEven,
            RoundingMode::RoundHalfToOdd,
        ];

        Self {
            mul_ports,
            one_minus_y,
            accumulators,
            unrounded_modes: vec![
                RoundingMode::TruncateTowardZero,
                RoundingMode::FloorTowardNegInf,
            ],
            rounded_modes: all_rounding,
            round_overflows: vec![
                RoundOverflowPolicy::PromoteExponent,
                RoundOverflowPolicy::ClampAtProvisionalExponent,
                RoundOverflowPolicy::WrapMagnitudeMod512,
            ],
            zero_policies: vec![
                ZeroPolicy::CanonicalPositiveZero,
                ZeroPolicy::PreserveSignExpZero,
            ],
            bypass_arms: vec![false, true],
            allow_products_and_writeback_scope: true,
            max_near_misses: 5,
            probe_scoring_sample_cap: 8_192,
        }
    }

    fn generate_profiles(&self, axes: ExercisedAxes) -> Vec<SiliconProfile> {
        let default_ports = [MultiplierPorts {
            data_bits: 29,
            coeff_bits: 29,
            round_narrowed_port: false,
        }];
        let default_omy = [OneMinusYMode::ExactBeforeMul];
        let default_unrounded = [RoundingMode::TruncateTowardZero];
        let default_rounded = [RoundingMode::RoundHalfToEven];

        let mul_slice = if axes.has_mul {
            self.mul_ports.as_slice()
        } else {
            &default_ports
        };
        let omy_slice = if axes.has_one_minus_y {
            self.one_minus_y.as_slice()
        } else {
            &default_omy
        };
        let unrounded_slice = if axes.has_unrounded {
            self.unrounded_modes.as_slice()
        } else {
            &default_unrounded
        };
        let rounded_slice = if axes.has_rounded {
            self.rounded_modes.as_slice()
        } else {
            &default_rounded
        };

        let mut out = Vec::new();
        for &mul_ports in mul_slice {
            for &one_minus_y in omy_slice {
                for &accumulator in &self.accumulators {
                    for &unrounded_mode in unrounded_slice {
                        for &rounded_mode in rounded_slice {
                            let test_both_scopes = self.allow_products_and_writeback_scope
                                && axes.has_rounded
                                && matches!(
                                    accumulator,
                                    AccumulatorModel::FixedGrid {
                                        frac_bits,
                                        product_quant_mode,
                                        ..
                                    } if frac_bits < 64 && product_quant_mode != rounded_mode
                                );

                            let scopes: &[RoundFlagScope] = if test_both_scopes {
                                &[
                                    RoundFlagScope::WritebackOnly,
                                    RoundFlagScope::ProductsAndWriteback,
                                ]
                            } else {
                                &[RoundFlagScope::WritebackOnly]
                            };

                            for &round_flag_scope in scopes {
                                for &round_overflow in &self.round_overflows {
                                    for &zero_policy in &self.zero_policies {
                                        for &bypass in &self.bypass_arms {
                                            out.push(SiliconProfile {
                                                mul_ports,
                                                one_minus_y,
                                                accumulator,
                                                unrounded_mode,
                                                rounded_mode,
                                                round_flag_scope,
                                                round_overflow,
                                                zero_policy,
                                                canonicalize_writeback: true,
                                                adder_bypass_single_product: bypass,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }
}

// =============================================================================
// 4. Report Structures (with Per-Opcode Diagnostics)
// =============================================================================

#[derive(Clone, Debug)]
pub struct OpcodeDiagnostic {
    pub vector_count: usize,
    /// Number of profiles in the search space that match this opcode 100% on its own.
    /// Populated when the joint solve finds 0 shared profiles.
    pub standalone_exact_matches: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct NearMiss {
    pub profile: SiliconProfile,
    pub total_mismatches: usize,
    pub mismatches_by_opcode: BTreeMap<OpKey, usize>,
    pub max_abs_diff_q64: u128,
    pub first_failure_index: usize,
    pub first_failure_line: Option<usize>,
    pub first_failure_op: OpKey,
    pub first_expected: DspWord,
    pub first_actual: DspWord,
}

#[derive(Clone, Debug)]
pub struct ProbeRecommendation {
    pub probe: ProbeCandidate,
    pub conditional_gain_bits: f64,
    pub distinct_outputs: usize,
    pub worst_remaining_class: usize,
    pub predicted_buckets: BTreeMap<u32, usize>,
}

#[derive(Clone, Debug)]
pub struct SolveReport {
    pub vector_count: usize,
    pub tested_profiles: usize,
    pub opcode_diagnostics: BTreeMap<OpKey, OpcodeDiagnostic>,
    pub exact_matches: Vec<SiliconProfile>,
    pub near_misses: Vec<NearMiss>,
    pub field_summary: BTreeMap<&'static str, BTreeSet<String>>,
    /// Fields whose parameter axis was pruned because no input opcode exercised it.
    pub unexercised_fields: BTreeSet<&'static str>,
    pub recommended_probes: Vec<ProbeRecommendation>,
    pub probe_scoring_subsampled: bool,
    pub residual_max_class: usize,
}

impl fmt::Display for SolveReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "=== Joint Multi-Opcode SiliconProfile Sweep ({} vectors, {} profiles tested) ===",
            self.vector_count, self.tested_profiles
        )?;
        write!(f, "Opcodes in trace:")?;
        for (op, diag) in &self.opcode_diagnostics {
            write!(f, " {op}({})", diag.vector_count)?;
        }
        writeln!(f)?;
        writeln!(f, "100% bit-exact shared matches: {}", self.exact_matches.len())?;

        if self.exact_matches.is_empty() {
            writeln!(f, "\n--- Per-Opcode Standalone Solvability ---")?;
            let mut all_individually_solvable = !self.opcode_diagnostics.is_empty();
            for (op, diag) in &self.opcode_diagnostics {
                let cnt = diag.standalone_exact_matches.unwrap_or(0);
                if cnt == 0 {
                    all_individually_solvable = false;
                    writeln!(
                        f,
                        "  [UNSOLVABLE] {op:<16} ({} vecs) -> 0 matching profiles (unmodeled quirk in this opcode)",
                        diag.vector_count
                    )?;
                } else {
                    writeln!(
                        f,
                        "  [OK ALONE]   {op:<16} ({} vecs) -> {cnt} matching profiles",
                        diag.vector_count
                    )?;
                }
            }
            if all_individually_solvable {
                writeln!(
                    f,
                    "  => Every opcode is individually solvable, but NO single profile fits all of them!"
                )?;
                writeln!(
                    f,
                    "     This indicates divergent datapath rules across opcodes (e.g. different adder width or rounding mode)."
                )?;
            }

            writeln!(f, "\n--- Closest Joint Near-Misses ---")?;
            for (rank, nm) in self.near_misses.iter().enumerate() {
                let loc = match nm.first_failure_line {
                    Some(ln) => format!("CSV line {ln}"),
                    None => format!("vec[{}]", nm.first_failure_index),
                };
                write!(
                    f,
                    "  #{}: {}/{} mismatches (",
                    rank + 1,
                    nm.total_mismatches,
                    self.vector_count
                )?;
                for (i, (op, cnt)) in nm.mismatches_by_opcode.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{op}:{cnt}")?;
                }
                writeln!(
                    f,
                    ") | max |delta|=0x{:X}*2^-64 | first fail {} ({loc}): exp=0x{:08X} got=0x{:08X}",
                    nm.max_abs_diff_q64,
                    nm.first_failure_op,
                    nm.first_expected.to_raw(),
                    nm.first_actual.to_raw(),
                )?;
                writeln!(f, "      profile: {:?}", nm.profile)?;
            }
            return Ok(());
        }

        writeln!(f, "\n--- Parameter Convergence ---")?;
        for (field, vals) in &self.field_summary {
            if self.unexercised_fields.contains(field) {
                writeln!(f, "  [UNEXERCISED] {field:<18} (no trace vector exercises this axis)")?;
            } else if vals.len() == 1 {
                let only = vals.iter().next().unwrap();
                writeln!(f, "  [LOCKED]      {field:<18} = {only}")?;
            } else {
                writeln!(f, "  [AMBIGUOUS]   {field:<18} ({} options)", vals.len())?;
                for v in vals.iter().take(4) {
                    writeln!(f, "                  - {v}")?;
                }
                if vals.len() > 4 {
                    writeln!(f, "                  - ... (+{} more)", vals.len() - 4)?;
                }
            }
        }

        if self.exact_matches.len() == 1 {
            writeln!(f, "\nUnique shared SiliconProfile identified:")?;
            writeln!(f, "{:#?}", self.exact_matches[0])?;
            return Ok(());
        }

        writeln!(
            f,
            "\n--- Recommended Next Silicon Probes (CSV-ready{}) ---",
            if self.probe_scoring_subsampled {
                ", subsampled"
            } else {
                ""
            }
        )?;
        for (i, rec) in self.recommended_probes.iter().enumerate() {
            writeln!(
                f,
                "  {}. [{}] {} (gain={:.2} bits, {} outputs, worst_class={})",
                i + 1,
                OpKey::new(rec.probe.opcode, rec.probe.round),
                rec.probe.name,
                rec.conditional_gain_bits,
                rec.distinct_outputs,
                rec.worst_remaining_class
            )?;
            writeln!(f, "     csv:  {}", rec.probe.format_csv_inputs())?;
            writeln!(f, "     why:  {}", rec.probe.rationale)?;
            write!(f, "     pred:")?;
            for (idx, (&raw, &cnt)) in rec.predicted_buckets.iter().enumerate() {
                if idx > 0 {
                    write!(f, ",")?;
                }
                if idx >= 6 {
                    write!(f, " ... (+{} buckets)", rec.predicted_buckets.len() - idx)?;
                    break;
                }
                write!(f, " 0x{raw:08X} ({cnt})")?;
            }
            writeln!(f)?;
        }

        if self.residual_max_class > 1 {
            writeln!(
                f,
                "\nResidual largest tied class after recommended probes: {} profiles",
                self.residual_max_class
            )?;
        }

        Ok(())
    }
}

// =============================================================================
// 5. Joint Multi-Opcode Solver & Greedy Probe Selector
// =============================================================================

/// Solve directly from a CSV file on disk.
pub fn solve_csv_file(
    path: impl AsRef<Path>,
    space: &SearchSpace,
    max_probes: usize,
) -> Result<SolveReport, CsvLoadError> {
    let vectors = load_csv_file(path)?;
    Ok(solve(&vectors, space, max_probes))
}

/// Solve directly from an in-memory CSV string.
pub fn solve_csv_str(
    csv: &str,
    space: &SearchSpace,
    max_probes: usize,
) -> Result<SolveReport, CsvLoadError> {
    let vectors = load_csv_str(csv)?;
    Ok(solve(&vectors, space, max_probes))
}

/// CSV entry with explicit comparison mode (bit_exact = promotion
/// standard; value_eq ignores the writeback representation axis).
pub fn solve_csv_str_mode(
    csv: &str,
    space: &SearchSpace,
    max_probes: usize,
    bit_exact: bool,
) -> Result<SolveReport, CsvLoadError> {
    let vectors = load_csv_str(csv)?;
    Ok(solve_mode(&vectors, space, max_probes, None, bit_exact))
}

/// Jointly fit a single `SiliconProfile` across all vectors in `vectors`.
///
/// Probe recommendations draw from the full multi-opcode bank (restricted to
/// `probe_opcodes` if supplied; defaults to all supported opcodes).
pub fn solve(vectors: &[ObservedVector], space: &SearchSpace, max_probes: usize) -> SolveReport {
    solve_with_probe_filter(vectors, space, max_probes, None)
}

pub fn solve_with_probe_filter(
    vectors: &[ObservedVector],
    space: &SearchSpace,
    max_probes: usize,
    allowed_probe_opcodes: Option<&[Opcode]>,
) -> SolveReport {
    solve_mode(vectors, space, max_probes, allowed_probe_opcodes, true)
}

/// `bit_exact=false` selects VALUE-equality (value+sign; ignores the
/// writeback representation axis - see probe_matrix::word_eq).
pub fn solve_mode(
    vectors: &[ObservedVector],
    space: &SearchSpace,
    max_probes: usize,
    allowed_probe_opcodes: Option<&[Opcode]>,
    bit_exact: bool,
) -> SolveReport {
    let axes = ExercisedAxes::from_vectors(vectors);
    let profiles = space.generate_profiles(axes);
    let tested_profiles = profiles.len();

    let mut by_opcode: BTreeMap<OpKey, Vec<&ObservedVector>> = BTreeMap::new();
    for v in vectors {
        by_opcode.entry(v.op_key()).or_default().push(v);
    }

    let mut opcode_diagnostics: BTreeMap<OpKey, OpcodeDiagnostic> = by_opcode
        .iter()
        .map(|(&k, vecs)| {
            (
                k,
                OpcodeDiagnostic {
                    vector_count: vecs.len(),
                    standalone_exact_matches: None,
                },
            )
        })
        .collect();

    // Pass 1: Joint bit-exact filter across every vector of every opcode.
    // Reorder vectors by descending rejection rate on a small deterministic
    // pilot sample (commutative under `all`, so survivors are identical) and
    // shard across host threads via `std::thread::scope` (zero dependencies).
    let ordered_vecs: Vec<ObservedVector> = if vectors.len() > 4 && profiles.len() >= 256 {
        let step = (profiles.len() / 256).max(1);
        let mut rejects = vec![0usize; vectors.len()];
        for &p in profiles.iter().step_by(step).take(256) {
            let alu = DspAlu::new(p);
            for (i, v) in vectors.iter().enumerate() {
                if !word_eq(v.eval(&alu), v.expected_dest, bit_exact) {
                    rejects[i] += 1;
                }
            }
        }
        let mut idx: Vec<usize> = (0..vectors.len()).collect();
        idx.sort_by(|&a, &b| rejects[b].cmp(&rejects[a]).then(a.cmp(&b)));
        idx.into_iter().map(|i| vectors[i]).collect()
    } else {
        vectors.to_vec()
    };

    let n_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(profiles.len().max(1));

    let exact_matches: Vec<SiliconProfile> = if n_threads <= 1 || profiles.len() < 4096 {
        let mut matches = Vec::new();
        for &profile in &profiles {
            let alu = DspAlu::new(profile);
            if ordered_vecs
                .iter()
                .all(|v| word_eq(v.eval(&alu), v.expected_dest, bit_exact))
            {
                matches.push(profile);
            }
        }
        matches
    } else {
        let chunk_sz = profiles.len().div_ceil(n_threads);
        std::thread::scope(|s| {
            let handles: Vec<_> = profiles
                .chunks(chunk_sz)
                .map(|chunk| {
                    let vecs = &ordered_vecs;
                    s.spawn(move || {
                        let mut local = Vec::new();
                        for &profile in chunk {
                            let alu = DspAlu::new(profile);
                            if vecs
                                .iter()
                                .all(|v| word_eq(v.eval(&alu), v.expected_dest, bit_exact))
                            {
                                local.push(profile);
                            }
                        }
                        local
                    })
                })
                .collect();
            let mut out = Vec::new();
            for h in handles {
                out.extend(h.join().unwrap());
            }
            out
        })
    };

    // Pass 2 (only on failure): Standalone per-opcode solvability + ranked near-misses.
    let mut near_misses = Vec::new();
    if exact_matches.is_empty() && !vectors.is_empty() {
        for (&op_key, op_vecs) in &by_opcode {
            let mut standalone_count = 0usize;
            for &profile in &profiles {
                let alu = DspAlu::new(profile);
                if op_vecs.iter().all(|v| word_eq(v.eval(&alu), v.expected_dest, bit_exact)) {
                    standalone_count += 1;
                }
            }
            if let Some(diag) = opcode_diagnostics.get_mut(&op_key) {
                diag.standalone_exact_matches = Some(standalone_count);
            }
        }

        if space.max_near_misses > 0 {
            for &profile in &profiles {
                let alu = DspAlu::new(profile);
                let mut total_mismatches = 0usize;
                let mut mismatches_by_opcode: BTreeMap<OpKey, usize> = BTreeMap::new();
                let mut max_abs_diff_q64 = 0u128;
                let mut first_fail: Option<(usize, Option<usize>, OpKey, DspWord, DspWord)> = None;

                for (idx, v) in vectors.iter().enumerate() {
                    let actual = v.eval(&alu);
                    if !word_eq(actual, v.expected_dest, bit_exact) {
                        total_mismatches += 1;
                        *mismatches_by_opcode.entry(v.op_key()).or_insert(0) += 1;
                        let diff = (actual.to_q64() - v.expected_dest.to_q64()).unsigned_abs();
                        if diff > max_abs_diff_q64 {
                            max_abs_diff_q64 = diff;
                        }
                        if first_fail.is_none() {
                            first_fail = Some((
                                idx,
                                v.source_line,
                                v.op_key(),
                                v.expected_dest,
                                actual,
                            ));
                        }
                    }
                }

                if let Some((
                    first_failure_index,
                    first_failure_line,
                    first_failure_op,
                    first_expected,
                    first_actual,
                )) = first_fail
                {
                    near_misses.push(NearMiss {
                        profile,
                        total_mismatches,
                        mismatches_by_opcode,
                        max_abs_diff_q64,
                        first_failure_index,
                        first_failure_line,
                        first_failure_op,
                        first_expected,
                        first_actual,
                    });
                }
            }
            near_misses.sort_by_key(|nm| (nm.total_mismatches, nm.max_abs_diff_q64));
            near_misses.truncate(space.max_near_misses);
        }
    }

    let field_summary = summarize_fields(&exact_matches);
    let unexercised_fields = axes.unexercised_field_names();

    let (recommended_probes, probe_scoring_subsampled, residual_max_class) =
        if exact_matches.len() > 1 && max_probes > 0 {
            let mut candidates = build_multi_opcode_probe_bank(axes.has_rounded, axes.has_unrounded);
            if let Some(allowed) = allowed_probe_opcodes {
                candidates.retain(|p| allowed.contains(&p.opcode));
            }
            select_separating_probes(
                &exact_matches,
                &candidates,
                max_probes,
                space.probe_scoring_sample_cap,
            )
        } else {
            (Vec::new(), false, exact_matches.len())
        };

    SolveReport {
        vector_count: vectors.len(),
        tested_profiles,
        opcode_diagnostics,
        exact_matches,
        near_misses,
        field_summary,
        unexercised_fields,
        recommended_probes,
        probe_scoring_subsampled,
        residual_max_class,
    }
}

fn summarize_fields(profiles: &[SiliconProfile]) -> BTreeMap<&'static str, BTreeSet<String>> {
    let mut map: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
    for p in profiles {
        map.entry("mul_ports")
            .or_default()
            .insert(format!("{:?}", p.mul_ports));
        map.entry("one_minus_y")
            .or_default()
            .insert(format!("{:?}", p.one_minus_y));
        map.entry("accumulator")
            .or_default()
            .insert(format!("{:?}", p.accumulator));
        map.entry("rounded_mode")
            .or_default()
            .insert(format!("{:?}", p.rounded_mode));
        map.entry("unrounded_mode")
            .or_default()
            .insert(format!("{:?}", p.unrounded_mode));
        map.entry("round_flag_scope")
            .or_default()
            .insert(format!("{:?}", p.round_flag_scope));
        map.entry("adder_bypass_single_product")
            .or_default()
            .insert(format!("{}", p.adder_bypass_single_product));
        map.entry("round_overflow")
            .or_default()
            .insert(format!("{:?}", p.round_overflow));
        map.entry("zero_policy")
            .or_default()
            .insert(format!("{:?}", p.zero_policy));
    }
    map
}

fn select_separating_probes(
    survivors: &[SiliconProfile],
    candidates: &[ProbeCandidate],
    max_probes: usize,
    sample_cap: usize,
) -> (Vec<ProbeRecommendation>, bool, usize) {
    let (sample, subsampled): (Vec<SiliconProfile>, bool) = if survivors.len() > sample_cap {
        let step = survivors.len() / sample_cap;
        let picked = survivors
            .iter()
            .step_by(step.max(1))
            .take(sample_cap)
            .copied()
            .collect();
        (picked, true)
    } else {
        (survivors.to_vec(), false)
    };

    let n_total = sample.len() as f64;
    let alus: Vec<DspAlu> = sample.iter().copied().map(DspAlu::new).collect();

    let outputs: Vec<Vec<u32>> = candidates
        .iter()
        .map(|pr| alus.iter().map(|alu| pr.eval(alu).to_raw()).collect())
        .collect();

    let mut classes: Vec<Vec<usize>> = vec![(0..sample.len()).collect()];
    let mut used = vec![false; candidates.len()];
    let mut recs = Vec::new();

    for _ in 0..max_probes {
        if classes.iter().all(|c| c.len() <= 1) {
            break;
        }

        let mut best_idx: Option<usize> = None;
        let mut best_gain = 0.0f64;
        let mut best_worst_class = usize::MAX;
        let mut best_arity = usize::MAX;

        for p_idx in 0..candidates.len() {
            if used[p_idx] {
                continue;
            }
            let row = &outputs[p_idx];
            let mut gain = 0.0f64;
            let mut worst_after = 1usize;

            for class in &classes {
                if class.len() <= 1 {
                    continue;
                }
                let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
                for &prof_i in class {
                    *counts.entry(row[prof_i]).or_insert(0) += 1;
                }
                if counts.len() > 1 {
                    let c_len = class.len() as f64;
                    let mut h = 0.0f64;
                    for &cnt in counts.values() {
                        let p = (cnt as f64) / c_len;
                        h -= p * p.log2();
                        if cnt > worst_after {
                            worst_after = cnt;
                        }
                    }
                    gain += (c_len / n_total) * h;
                } else if class.len() > worst_after {
                    worst_after = class.len();
                }
            }

            let arity = candidates[p_idx].opcode.arity();
            // Tie-break equal gain by smaller worst class, then simpler (2-op) opcode.
            let better = gain > best_gain + 1e-9
                || ((gain - best_gain).abs() <= 1e-9
                    && gain > 0.0
                    && (worst_after < best_worst_class
                        || (worst_after == best_worst_class && arity < best_arity)));

            if better {
                best_idx = Some(p_idx);
                best_gain = gain;
                best_worst_class = worst_after;
                best_arity = arity;
            }
        }

        let Some(chosen) = best_idx else {
            break;
        };
        used[chosen] = true;

        let row = &outputs[chosen];
        let mut next_classes = Vec::new();
        for class in classes {
            if class.len() <= 1 {
                next_classes.push(class);
                continue;
            }
            let mut split: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
            for prof_i in class {
                split.entry(row[prof_i]).or_default().push(prof_i);
            }
            next_classes.extend(split.into_values());
        }
        classes = next_classes;

        let mut global_buckets: BTreeMap<u32, usize> = BTreeMap::new();
        for &raw in row {
            *global_buckets.entry(raw).or_insert(0) += 1;
        }
        let worst_remaining_class = classes.iter().map(Vec::len).max().unwrap_or(0);

        recs.push(ProbeRecommendation {
            probe: candidates[chosen].clone(),
            conditional_gain_bits: best_gain,
            distinct_outputs: global_buckets.len(),
            worst_remaining_class,
            predicted_buckets: global_buckets,
        });
    }

    let residual_max_class = classes.iter().map(Vec::len).max().unwrap_or(0);
    (recs, subsampled, residual_max_class)
}

// =============================================================================
// 6. Multi-Opcode Discriminating Probe Bank
// =============================================================================

/// Predicted dest buckets of a SURVIVING profile class for caller-supplied
/// design points (2026-12-13, P6-MACP7): every profile in `survivors` (the
/// 100%-bit-exact shared class of a sweep) is evaluated on each probe; the
/// outputs are bucketed by raw dest word with profile counts. Used to pin
/// next-window predictions from the class WITHOUT shopping the fit.
pub fn survivor_probe_buckets(
    probes: &[(String, Opcode, bool, [DspWord; 4])],
    survivors: &[SiliconProfile],
) -> Vec<(String, BTreeMap<u32, usize>)> {
    let alus: Vec<DspAlu> = survivors.iter().copied().map(DspAlu::new).collect();
    probes
        .iter()
        .map(|(name, op, round, ops)| {
            let mut buckets: BTreeMap<u32, usize> = BTreeMap::new();
            for alu in &alus {
                *buckets.entry(eval_op(alu, *op, *round, *ops).to_raw()).or_insert(0) += 1;
            }
            (name.clone(), buckets)
        })
        .collect()
}

/// Builds orthogonal silicon probes across `mul`, `add`, `sub`, `mac_p1p2wp2c3`,
/// and `mac_p1p2wp2c3r`. Simpler 2-op probes cleanly isolate multiplier ports,
/// rounding modes, and zero-sign behavior before 4-op MAC probes test `1 - Y`
/// and accumulator alignment.
pub fn build_multi_opcode_probe_bank(
    include_rounded: bool,
    include_unrounded: bool,
) -> Vec<ProbeCandidate> {
    let mut probes = Vec::new();

    let zero = DspWord::ZERO;
    let one = DspWord::ONE;
    let neg_one = one.negate();
    let half = DspWord::from_parts(false, 1, 0x0800_0000);
    let half_lsb_e1 = DspWord::from_parts(false, 0, 8); // 2^-29
    let quarter_lsb_e1 = DspWord::from_parts(false, 0, 4); // 2^-30
    let one_odd = DspWord::from_parts(false, 1, 0x1000_0001);

    let mut round_flags = Vec::new();
    if include_rounded {
        round_flags.push(true);
    }
    if include_unrounded {
        round_flags.push(false);
    }
    if round_flags.is_empty() {
        round_flags.push(true);
    }

    // --- A. Clean `mul` probes for multiplier port widths & zero sign ---
    let mul_round = !include_unrounded; // Prefer plain `mul` (round=false) when unrounded is exercised.
    for bit in [0u32, 1, 4, 5, 8, 9, 10, 12, 13] {
        probes.push(ProbeCandidate {
            name: format!("mul_coeff_bit_{bit}"),
            rationale: format!(
                "Pure mul 1.0 * (e=1, 1<<{bit}): isolates coeff_bits <= {} & port rounding without MAC/1-Y",
                29 - bit
            ),
            opcode: Opcode::Mul,
            round: mul_round,
            ops: [one, DspWord::from_parts(false, 1, 1 << bit), zero, zero],
        });
    }
    for bit in [0u32, 4] {
        probes.push(ProbeCandidate {
            name: format!("mul_data_bit_{bit}"),
            rationale: format!(
                "Pure mul (e=1, 1<<{bit}) * 1.0: isolates data_bits <= {} & port rounding",
                29 - bit
            ),
            opcode: Opcode::Mul,
            round: mul_round,
            ops: [DspWord::from_parts(false, 1, 1 << bit), one, zero, zero],
        });
    }
    probes.push(ProbeCandidate {
        name: "mul_neg_zero_exact".into(),
        rationale: "Pure mul (-1.0) * 0.0: isolates ZeroPolicy on exact negative zero".into(),
        opcode: Opcode::Mul,
        round: mul_round,
        ops: [neg_one, zero, zero, zero],
    });
    probes.push(ProbeCandidate {
        name: "mul_neg_underflow".into(),
        rationale: "Pure mul (-2^-32) * 0.25: isolates ZeroPolicy on magnitude underflow".into(),
        opcode: Opcode::Mul,
        round: mul_round,
        ops: [
            DspWord::from_parts(true, 0, 1),
            DspWord::from_parts(false, 1, 0x0400_0000),
            zero,
            zero,
        ],
    });

    // --- B. Clean `add` / `sub` probes for unrounded mode & exponent overflow ---
    if include_unrounded {
        probes.push(ProbeCandidate {
            name: "add_neg_quarter_unrounded".into(),
            rationale: "Pure add (-1.0) + (-2^-30): separates FloorTowardNegInf vs TruncateTowardZero".into(),
            opcode: Opcode::Add,
            round: false,
            ops: [neg_one, quarter_lsb_e1.negate(), zero, zero],
        });
        probes.push(ProbeCandidate {
            name: "sub_neg_quarter_unrounded".into(),
            rationale: "Pure sub (-1.0) - (+2^-30): verifies sub sign-negation matches add unrounded_mode".into(),
            opcode: Opcode::Sub,
            round: false,
            ops: [neg_one, quarter_lsb_e1, zero, zero],
        });
    }

    // --- C. Rounding tie-breakers & overflow (on `mac_p1p2wp2c3r` when rounded, plus `add` if needed) ---
    let tie_cases = [
        (
            "tie_pos_even",
            "Separates HalfToEven vs HalfAway/HalfPlusInf/HalfToOdd on +even + 0.5 LSB",
            one,
            half_lsb_e1,
        ),
        (
            "tie_pos_odd",
            "Separates HalfToOdd/Trunc/Floor vs HalfToEven/HalfAway/HalfPlusInf on +odd + 0.5 LSB",
            one_odd,
            half_lsb_e1,
        ),
        (
            "tie_neg_even",
            "Separates HalfAwayFromZero vs HalfTowardPlusInf vs Floor on -even - 0.5 LSB",
            neg_one,
            half_lsb_e1.negate(),
        ),
        (
            "tie_neg_odd",
            "Separates HalfToEven vs HalfTowardPlusInf on -odd - 0.5 LSB",
            one_odd.negate(),
            half_lsb_e1.negate(),
        ),
        (
            "nontie_neg_quarter",
            "Separates FloorTowardNegInf from TruncateTowardZero on -1.0 - 0.25 LSB",
            neg_one,
            quarter_lsb_e1.negate(),
        ),
    ];

    for &rnd in &round_flags {
        let tag = if rnd { "r" } else { "nr" };
        for (name, rationale, a, b) in tie_cases {
            // Use `mac_p1p2wp2c3[r]` for rounded probes (guaranteed to exist in the 5-opcode ISA).
            probes.push(ProbeCandidate {
                name: format!("mac_{name}_{tag}"),
                rationale: rationale.to_string(),
                opcode: Opcode::MacP1P2Wp2C3,
                round: rnd,
                ops: [a, one, b, zero],
            });
        }
        // Pure-product tie splitters (`mul`, k = c = 0): the ADD-form ties
        // above route through the alignment adder, which shaves the 0.5-LSB
        // tail (measured k1 2026-12-13: tie rows predict identically for
        // every mode once RelativeBase16Align is in the class). A pure
        // product bypasses the adder (adder_bypass_single_product) and
        // lands EXACTLY on 1.5 / 2.5 LSB at e=0, so writeback rounding
        // decides. Together these split all six RoundingMode arms:
        //   odd_pos:  up {ToEven,Away,ToOdd,PlusInf} vs keep {Trunc,Floor}
        //   even_pos: up {Away,ToOdd,PlusInf}        vs keep {ToEven,Trunc,Floor}
        //   odd_neg:  up {ToEven,Floor,Away}         vs keep {Trunc,PlusInf,ToOdd}
        let tie_x = DspWord::from_parts(false, 0, 0x0000_2000); // 2^-19
        let tie_y_odd = DspWord::from_parts(false, 0, 0x000C_0000); // product 1.5 LSB, odd int
        let tie_y_even = DspWord::from_parts(false, 0, 0x0014_0000); // product 2.5 LSB, even int
        probes.push(ProbeCandidate {
            name: format!("mul_pure_tie_odd_{tag}"),
            rationale: "Pure product 2^-14 * 3/2^16 = 1.5 LSB (odd int, adder bypass): splits ToEven/Away/ToOdd/PlusInf from Trunc/Floor".into(),
            opcode: Opcode::Mul,
            round: rnd,
            ops: [tie_x, tie_y_odd, zero, zero],
        });
        probes.push(ProbeCandidate {
            name: format!("mul_pure_tie_even_{tag}"),
            rationale: "Pure product 2^-14 * 5/2^16 = 2.5 LSB (even int, adder bypass): splits Away/ToOdd/PlusInf from ToEven/Trunc/Floor".into(),
            opcode: Opcode::Mul,
            round: rnd,
            ops: [tie_x, tie_y_even, zero, zero],
        });
        probes.push(ProbeCandidate {
            name: format!("mul_pure_tie_odd_neg_{tag}"),
            rationale: "Pure product -(2^-14) * 3/2^16 = -1.5 LSB (adder bypass): splits Trunc/PlusInf/ToOdd (keep) from ToEven/Floor/Away (up)".into(),
            opcode: Opcode::Mul,
            round: rnd,
            ops: [tie_x.negate(), tie_y_odd, zero, zero],
        });
    }

    if include_rounded {
        // --- Lattice-arm splitters (added with the 2026-12-13 k1 arms) ---
        // (i) adder_bypass_single_product: a product pair with a SMALL
        // nominal exponent whose LSB sits below the RelativeBase16Align
        // adder grid: 1.00000000372529 * 1.0 (adder off = LSB kept,
        // adder on at adder_bits 29-48 = LSB shaved).
        probes.push(ProbeCandidate {
            name: "adder_bypass_lsb_split".into(),
            rationale: "(e=1, 0x1000_0001) * 1.0 pure dual product: bypass keeps the product LSB, RelativeBase16Align adder shaves it (k1 lsb_plus/acc_far law, 2026-12-13)".into(),
            opcode: Opcode::MacDual,
            round: true,
            ops: [DspWord::from_parts(false, 1, 0x1000_0001), one, zero, zero],
        });
        // (ii) WrapMagnitudeMod512 vs saturation/clamp arms.
        probes.push(ProbeCandidate {
            name: "wrap_600_split".into(),
            rationale: "300 * 2 = 600: WrapMagnitudeMod512 (88) vs saturate (511.999...) (k1 sat_pos, 2026-12-13)".into(),
            opcode: Opcode::MacDual,
            round: true,
            ops: [
                DspWord::from_parts(false, 3, 0x12C0_0000),
                DspWord::from_parts(false, 2, 0x0200_0000),
                zero,
                zero,
            ],
        });
        probes.push(ProbeCandidate {
            name: "wrap_512_zero_split".into(),
            rationale: "256 * 2 = 512: wrap to +0 (k1 sat_edge, 2026-12-13)".into(),
            opcode: Opcode::MacDual,
            round: true,
            ops: [
                DspWord::from_parts(false, 3, 0x1000_0000),
                DspWord::from_parts(false, 2, 0x0200_0000),
                zero,
                zero,
            ],
        });
        probes.push(ProbeCandidate {
            name: "mac_round_overflow_e0_to_e1".into(),
            rationale: "(e=0, 0x1FFF_FFFF) + 2^-33: PromoteExponent (e=1 0x0200_0000) vs Clamp (e=0 0x1FFF_FFFF)".into(),
            opcode: Opcode::MacP1P2Wp2C3,
            round: true,
            ops: [
                DspWord::from_parts(false, 0, 1),
                half,
                DspWord::from_parts(false, 0, MANT_MASK),
                zero,
            ],
        });
        probes.push(ProbeCandidate {
            name: "mac_round_overflow_e1_to_e2".into(),
            rationale: "(e=1, 0x1FFF_FFFF) + 2^-29: tests exponent promotion at 2.0 boundary".into(),
            opcode: Opcode::MacP1P2Wp2C3,
            round: true,
            ops: [
                half_lsb_e1,
                one,
                DspWord::from_parts(false, 1, MANT_MASK),
                zero,
            ],
        });
    }

    // --- D. `1 - Y` datapath probes (`mac_p1p2wp2c3[r]`) ---
    let mac_round = include_rounded;
    probes.push(ProbeCandidate {
        name: "omy_tiny_exp0_lsb".into(),
        rationale: "Y = 2^-32 (e=0, m=1): separates ExactBeforeMul, RepackToDspWord, and MantissaComplement".into(),
        opcode: Opcode::MacP1P2Wp2C3,
        round: mac_round,
        ops: [zero, zero, one, DspWord::from_parts(false, 0, 1)],
    });
    probes.push(ProbeCandidate {
        name: "omy_exp0_half_nibble".into(),
        rationale: "Y = 2^-29 (e=0, m=8): separates RepackToDspWord(round=true vs false)".into(),
        opcode: Opcode::MacP1P2Wp2C3,
        round: mac_round,
        ops: [zero, zero, one, DspWord::from_parts(false, 0, 8)],
    });
    probes.push(ProbeCandidate {
        name: "omy_non_canonical_half".into(),
        rationale: "Y = non-canonical 0.5 at e=2 (0x4080_0000): detects honor_exponent=false".into(),
        opcode: Opcode::MacP1P2Wp2C3,
        round: mac_round,
        ops: [zero, zero, one, DspWord::from_parts(false, 2, 0x0080_0000)],
    });
    probes.push(ProbeCandidate {
        name: "omy_negative_y".into(),
        rationale: "Y = -0.25 (e=1): detects honor_sign=false (yields 0.75 instead of 1.25)".into(),
        opcode: Opcode::MacP1P2Wp2C3,
        round: mac_round,
        ops: [zero, zero, one, DspWord::from_parts(true, 1, 0x0400_0000)],
    });
    probes.push(ProbeCandidate {
        name: "omy_y_gt_one".into(),
        rationale: "Y = +1.5 (e=1): detects clamp_below_zero=true (yields 0.0 instead of -0.5)".into(),
        opcode: Opcode::MacP1P2Wp2C3,
        round: mac_round,
        ops: [zero, zero, one, DspWord::from_parts(false, 1, 0x1800_0000)],
    });

    // --- E. Accumulator `frac_bits`, `RelativeBase16Align`, and per-product quantization ---
    if include_rounded {
        let c_e0_b13 = DspWord::from_parts(false, 0, 1 << 13); // 2^-19 (safe for coeff_bits >= 16)
        let tie_r6_e1 = DspWord::from_parts(false, 1, 0x1000_0001);
        let tie_r6_e3 = DspWord::from_parts(false, 3, 0x1000_0001);

        for shift_r5 in [0u32, 4, 8, 12, 16, 18] {
            let k = 19 + (32 - shift_r5);
            probes.push(ProbeCandidate {
                name: format!("acc_tie_nudge_e1_2m{k}"),
                rationale: format!("Tie at e=1 nudged by +2^-{k}: probes frac_bits < {k} or narrow adder"),
                opcode: Opcode::MacP1P2Wp2C3,
                round: true,
                ops: [
                    DspWord::from_parts(false, 0, 1 << shift_r5),
                    c_e0_b13,
                    tie_r6_e1,
                    half,
                ],
            });
        }
        for shift_r5 in [4u32, 8, 12, 16, 20, 24] {
            let k = 19 + (32 - shift_r5);
            probes.push(ProbeCandidate {
                name: format!("acc_tie_nudge_e3_2m{k}"),
                rationale: format!("Tie at e=3 nudged by +2^-{k}: separates FixedGrid vs RelativeBase16Align"),
                opcode: Opcode::MacP1P2Wp2C3,
                round: true,
                ops: [
                    DspWord::from_parts(false, 0, 1 << shift_r5),
                    c_e0_b13,
                    tie_r6_e3,
                    half,
                ],
            });
        }
        probes.push(ProbeCandidate {
            name: "acc_tie_nudge_e1_2m58".into(),
            rationale: "Tie at e=1 nudged by +2^-58: separates frac_bits 56 vs 64".into(),
            opcode: Opcode::MacP1P2Wp2C3,
            round: true,
            ops: [
                DspWord::from_parts(false, 0, 1 << 3),
                DspWord::from_parts(false, 0, 1 << 3),
                tie_r6_e1,
                half,
            ],
        });

        for &(f, c_bit, y_sub) in &[
            (36u8, 27u32, 1u32 << 23),
            (40u8, 23u32, 1u32 << 19),
            (44u8, 19u32, 1u32 << 15),
            (48u8, 15u32, 1u32 << 11),
        ] {
            let r_val = DspWord::from_parts(false, 0, (1 << (f - 33)) | 1);
            let c_val = DspWord::from_parts(false, 0, 1 << c_bit);
            let y_val = DspWord::from_parts(false, 1, 0x1000_0000 - y_sub);
            probes.push(ProbeCandidate {
                name: format!("acc_per_product_quant_f{f}"),
                rationale: format!(
                    "Separates quantize_per_product, product_quant_mode, and round_flag_scope at frac_bits={f}"
                ),
                opcode: Opcode::MacP1P2Wp2C3,
                round: true,
                ops: [r_val, c_val, r_val, y_val],
            });
        }
    }

    probes
}

// =============================================================================
// 7. End-to-End Tests (Joint Convergence + Single-Opcode Quirk Isolation)
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn emit_csv_line(alu: &DspAlu, opcode: Opcode, round: bool, ops: [u32; 4]) -> String {
        let words = ops.map(DspWord::from_raw);
        let dest = eval_op(alu, opcode, round, words);
        format!(
            "{},0x{:08X}",
            format_csv_row(opcode, round, words),
            dest.to_raw()
        )
    }

    #[test]
    fn joint_csv_closed_loop_identification() {
        let hw = DspAlu::new(SiliconProfile::CLASSIC_AUDIO_DSP_HYPOTHESIS);
        // Closed-loop test needs the true profile's axes IN the sweep
        // space (standard() omits saturate=true / int_bits=12; the
        // accumulator const is public).
        let mut space = SearchSpace::standard();
        space
            .accumulators
            .push(SiliconProfile::CLASSIC_AUDIO_DSP_HYPOTHESIS.accumulator);

        // Seed CSV with one trace from each of the 5 opcodes.
        let mut csv = String::from("opcode,op0,op1,op2,op3,expected_dest\n");
        csv.push_str(&emit_csv_line(&hw, Opcode::Mul, false, [0x3000_0000, 0x2800_0001, 0, 0]));
        csv.push('\n');
        csv.push_str(&emit_csv_line(&hw, Opcode::Add, false, [0x3000_0000, 0x0000_0008, 0, 0]));
        csv.push('\n');
        csv.push_str(&emit_csv_line(&hw, Opcode::Sub, false, [0xB000_0000, 0x0000_0004, 0, 0]));
        csv.push('\n');
        csv.push_str(&emit_csv_line(
            &hw,
            Opcode::MacP1P2Wp2C3,
            false,
            [0x3000_0000, 0x2800_0000, 0x2400_0000, 0x2400_0000],
        ));
        csv.push('\n');
        csv.push_str(&emit_csv_line(
            &hw,
            Opcode::MacP1P2Wp2C3,
            true,
            [0xB000_0000, 0x2800_0001, 0x2800_0000, 0x2800_0000],
        ));
        csv.push('\n');

        // Iteratively append the solver's recommended probes back into the CSV.
        // Budget raised 4x6 -> 6x8: the 2026-12-13 lattice arms (wrap,
        // adder bypass, pure-product ties) enlarge the bank.
        for _ in 0..6 {
            let report = solve_csv_str(&csv, &space, 8).expect("valid CSV");
            assert!(
                report
                    .exact_matches
                    .contains(&SiliconProfile::CLASSIC_AUDIO_DSP_HYPOTHESIS),
                "true silicon profile was eliminated!"
            );
            if report.recommended_probes.is_empty() {
                break;
            }
            for rec in &report.recommended_probes {
                let raw_ops = rec.probe.ops.map(DspWord::to_raw);
                csv.push_str(&emit_csv_line(
                    &hw,
                    rec.probe.opcode,
                    rec.probe.round,
                    raw_ops,
                ));
                csv.push('\n');
            }
        }

        let final_report = solve_csv_str(&csv, &space, 8).expect("valid CSV");
        assert!(final_report.unexercised_fields.is_empty());
        assert_eq!(final_report.field_summary["mul_ports"].len(), 1);
        assert_eq!(final_report.field_summary["rounded_mode"].len(), 1);
        assert_eq!(final_report.field_summary["unrounded_mode"].len(), 1);
        assert_eq!(final_report.field_summary["round_overflow"].len(), 1);
        assert_eq!(final_report.field_summary["zero_policy"].len(), 1);
    }

    /// Demonstrates how the solver detects divergent datapath rules when two
    /// opcodes do NOT share the same SiliconProfile (e.g., `mul` uses 29-bit
    /// coefficients while `mac_p1p2wp2c3r` uses 24-bit coefficients).
    #[test]
    fn detects_cross_opcode_datapath_divergence() {
        let hw_29 = DspAlu::new(SiliconProfile::IDEAL_REFERENCE);
        let hw_24 = DspAlu::new(SiliconProfile::CLASSIC_AUDIO_DSP_HYPOTHESIS);

        let mut csv = String::from("opcode,op0,op1,op2,op3,expected_dest\n");
        // `mul` preserves bit 4 (requires coeff_bits >= 25)
        csv.push_str(&emit_csv_line(&hw_29, Opcode::Mul, false, [0x3000_0000, 0x2000_0010, 0, 0]));
        csv.push('\n');
        // `mac_p1p2wp2c3r` drops bit 4 (requires coeff_bits <= 24)
        csv.push_str(&emit_csv_line(
            &hw_24,
            Opcode::MacP1P2Wp2C3,
            true,
            [0x3000_0000, 0x2000_0010, 0x0000_0000, 0x3000_0000],
        ));
        csv.push('\n');

        let report = solve_csv_str(&csv, &SearchSpace::standard(), 3).expect("valid CSV");
        assert!(report.exact_matches.is_empty());
        // Both opcodes are individually solvable, proving cross-opcode divergence!
        assert!(
            report.opcode_diagnostics[&OpKey::new(Opcode::Mul, false)]
                .standalone_exact_matches
                .unwrap()
                > 0
        );
        assert!(
            report.opcode_diagnostics[&OpKey::new(Opcode::MacP1P2Wp2C3, true)]
                .standalone_exact_matches
                .unwrap()
                > 0
        );
    }
}