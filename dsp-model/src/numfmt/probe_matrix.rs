use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::numfmt::{
    AccumulatorModel, DspAlu, DspWord, MANT_MASK, MultiplierPorts, OneMinusYMode,
    RoundFlagScope, RoundOverflowPolicy, RoundingMode, SiliconProfile, ZeroPolicy,
};

// =============================================================================
// 1. Observed Hardware Vectors & Probe Definitions
// =============================================================================

/// Single observed execution of `mac_p1p2wp2c3[r]` on real silicon.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct ObservedVector {
    pub r5: DspWord,
    pub c: DspWord,
    pub r6: DspWord,
    pub y: DspWord,
    /// `true` for `mac_p1p2wp2c3r`, `false` for unrounded `mac_p1p2wp2c3`.
    pub round: bool,
    pub expected_dest: DspWord,
}

impl ObservedVector {
    /// Convenience constructor for `mac_p1p2wp2c3r` (`round = true`) from raw hex.
    pub const fn from_hex_r(r5: u32, c: u32, r6: u32, y: u32, expected_dest: u32) -> Self {
        Self {
            r5: DspWord::from_raw(r5),
            c: DspWord::from_raw(c),
            r6: DspWord::from_raw(r6),
            y: DspWord::from_raw(y),
            round: true,
            expected_dest: DspWord::from_raw(expected_dest),
        }
    }

    pub const fn from_hex(
        r5: u32,
        c: u32,
        r6: u32,
        y: u32,
        round: bool,
        expected_dest: u32,
    ) -> Self {
        Self {
            r5: DspWord::from_raw(r5),
            c: DspWord::from_raw(c),
            r6: DspWord::from_raw(r6),
            y: DspWord::from_raw(y),
            round,
            expected_dest: DspWord::from_raw(expected_dest),
        }
    }
}

/// Candidate input vector to run on silicon to split tied profiles.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProbeCandidate {
    pub name: String,
    pub rationale: String,
    pub r5: DspWord,
    pub c: DspWord,
    pub r6: DspWord,
    pub y: DspWord,
    pub round: bool,
}

// =============================================================================
// 2. Configurable Search Space
// =============================================================================

/// Parameter grid swept by the solver.
///
/// Note on accumulator saturation: clamping `q_sum` at `int_bits >= 9` is
/// unobservable on a standalone single-cycle MAC because `normalize_and_pack`
/// already saturates above 512.0 (`2^9`). Sweep `saturate_accumulator = true`
/// only if you add per-product saturation or multi-cycle accumulation.
#[derive(Clone, Debug)]
pub struct SearchSpace {
    pub mul_ports: Vec<MultiplierPorts>,
    pub one_minus_y: Vec<OneMinusYMode>,
    pub accumulators: Vec<AccumulatorModel>,
    pub unrounded_modes: Vec<RoundingMode>,
    pub rounded_modes: Vec<RoundingMode>,
    pub round_overflows: Vec<RoundOverflowPolicy>,
    pub zero_policies: Vec<ZeroPolicy>,
    pub allow_products_and_writeback_scope: bool,
    /// Cap on near-miss diagnostics returned when 0 profiles match 100%.
    pub max_near_misses: usize,
    /// If more than this many profiles survive, deterministically stride-sample
    /// survivors when scoring probes to keep interactive runs fast.
    pub probe_scoring_sample_cap: usize,
}

impl SearchSpace {
    /// Practical default (~90k–140k profiles; milliseconds in `--release`).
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
            allow_products_and_writeback_scope: true,
            max_near_misses: 5,
            probe_scoring_sample_cap: 8_192,
        }
    }

    /// Expanded sweep adding finer port widths, intermediate `frac_bits`, and
    /// all product quantization rounding modes. Run with `--release`.
    pub fn exhaustive() -> Self {
        let mut s = Self::standard();
        for c in [27, 26, 25, 22, 19, 17, 15, 14] {
            for round_narrowed_port in [false, true] {
                s.mul_ports.push(MultiplierPorts {
                    data_bits: 29,
                    coeff_bits: c,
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

    /// Materialize the pruned Cartesian product of candidate profiles.
    pub fn generate_profiles(&self, has_rounded: bool, has_unrounded: bool) -> Vec<SiliconProfile> {
        let unrounded_slice: &[RoundingMode] = if has_unrounded {
            &self.unrounded_modes
        } else {
            &[RoundingMode::TruncateTowardZero]
        };
        let rounded_slice: &[RoundingMode] = if has_rounded {
            &self.rounded_modes
        } else {
            &[RoundingMode::RoundHalfToEven]
        };

        let mut out = Vec::new();
        for &mul_ports in &self.mul_ports {
            for &one_minus_y in &self.one_minus_y {
                for &accumulator in &self.accumulators {
                    for &unrounded_mode in unrounded_slice {
                        for &rounded_mode in rounded_slice {
                            // `ProductsAndWriteback` only differs from `WritebackOnly` when
                            // `round = true`, accumulator is a FixedGrid with `frac_bits < 64`,
                            // and `rounded_mode != product_quant_mode`.
                            let test_both_scopes = self.allow_products_and_writeback_scope
                                && has_rounded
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
                                        adder_bypass_single_product: false,
                                        });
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
// 3. Report Structures
// =============================================================================

#[derive(Clone, Debug)]
pub struct NearMiss {
    pub profile: SiliconProfile,
    pub mismatches: usize,
    pub max_abs_diff_q64: u128,
    pub first_failure_index: usize,
    pub first_expected: DspWord,
    pub first_actual: DspWord,
}

#[derive(Clone, Debug)]
pub struct ProbeRecommendation {
    pub probe: ProbeCandidate,
    /// Conditional information gain (bits) on the remaining tied equivalence classes.
    pub conditional_gain_bits: f64,
    /// Number of distinct raw 32-bit outputs predicted across survivors.
    pub distinct_outputs: usize,
    /// Largest remaining tied equivalence class after running this probe (and all earlier probes).
    pub worst_remaining_class: usize,
    /// Map of predicted raw output word -> count of surviving profiles (within the scoring set).
    pub predicted_buckets: BTreeMap<u32, usize>,
}

#[derive(Clone, Debug)]
pub struct SolveReport {
    pub vector_count: usize,
    pub tested_profiles: usize,
    pub exact_matches: Vec<SiliconProfile>,
    pub near_misses: Vec<NearMiss>,
    /// Field name -> set of distinct values still present across `exact_matches`.
    /// A set of length 1 means that hardware parameter is uniquely locked down.
    pub field_summary: BTreeMap<&'static str, BTreeSet<String>>,
    pub recommended_probes: Vec<ProbeRecommendation>,
    /// True if probe scoring used deterministic subsampling over a very large survivor set.
    pub probe_scoring_subsampled: bool,
    /// Number of profiles in the largest equivalence class left unseparated after all
    /// recommended probes (if > 1, those profiles are either equivalent on `mac_p1p2wp2c3`
    /// or need a custom probe outside the default bank).
    pub residual_max_class: usize,
}

impl fmt::Display for SolveReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "=== SiliconProfile Sweep ({} vectors, {} profiles tested) ===",
            self.vector_count, self.tested_profiles
        )?;
        writeln!(f, "100% bit-exact matches: {}", self.exact_matches.len())?;

        if self.exact_matches.is_empty() {
            writeln!(
                f,
                "\nNo exact match in search space. Closest near-misses (check for unmodeled silicon behavior):"
            )?;
            for (rank, nm) in self.near_misses.iter().enumerate() {
                writeln!(
                    f,
                    "  #{}: {}/{} mismatches | max |delta| = 0x{:X} * 2^-64 | first fail vec[{}]: exp=0x{:08X} got=0x{:08X}",
                    rank + 1,
                    nm.mismatches,
                    self.vector_count,
                    nm.max_abs_diff_q64,
                    nm.first_failure_index,
                    nm.first_expected.to_raw(),
                    nm.first_actual.to_raw(),
                )?;
                writeln!(f, "      profile: {:?}", nm.profile)?;
            }
            return Ok(());
        }

        writeln!(f, "\n--- Parameter Convergence ---")?;
        for (field, vals) in &self.field_summary {
            if vals.len() == 1 {
                let only = vals.iter().next().unwrap();
                writeln!(f, "  [LOCKED]    {field:<18} = {only}")?;
            } else {
                writeln!(f, "  [AMBIGUOUS] {field:<18} ({} options)", vals.len())?;
                for v in vals.iter().take(4) {
                    writeln!(f, "                - {v}")?;
                }
                if vals.len() > 4 {
                    writeln!(f, "                - ... (+{} more)", vals.len() - 4)?;
                }
            }
        }

        if self.exact_matches.len() == 1 {
            writeln!(f, "\nUnique SiliconProfile identified:")?;
            writeln!(f, "{:#?}", self.exact_matches[0])?;
            return Ok(());
        }

        writeln!(
            f,
            "\n--- Recommended Next Silicon Probes (greedy split{}) ---",
            if self.probe_scoring_subsampled {
                ", subsampled"
            } else {
                ""
            }
        )?;
        for (i, rec) in self.recommended_probes.iter().enumerate() {
            writeln!(
                f,
                "  {}. {} (gain={:.2} bits, {} outputs, worst_class={})",
                i + 1,
                rec.probe.name,
                rec.conditional_gain_bits,
                rec.distinct_outputs,
                rec.worst_remaining_class
            )?;
            writeln!(
                f,
                "     vec: r5=0x{:08X} c=0x{:08X} r6=0x{:08X} y=0x{:08X} round={}",
                rec.probe.r5.to_raw(),
                rec.probe.c.to_raw(),
                rec.probe.r6.to_raw(),
                rec.probe.y.to_raw(),
                rec.probe.round
            )?;
            writeln!(f, "     why: {}", rec.probe.rationale)?;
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
            writeln!(
                f,
                "(Remaining ties are either unobservable on `mac_p1p2wp2c3` alone or need a targeted custom probe.)"
            )?;
        }

        Ok(())
    }
}

// =============================================================================
// 4. Solver & Greedy Probe Selector
// =============================================================================

/// Convenience wrapper for `mac_p1p2wp2c3r` (`round = true`) taking raw hex
/// `(r5, c, r6, y, expected_dest)` tuples.
pub fn solve_from_hex_tuples(
    vectors: &[(u32, u32, u32, u32, u32)],
    space: &SearchSpace,
    max_probes: usize,
) -> SolveReport {
    let obs: Vec<ObservedVector> = vectors
        .iter()
        .map(|&(r5, c, r6, y, dest)| ObservedVector::from_hex_r(r5, c, r6, y, dest))
        .collect();
    solve(&obs, space, max_probes)
}

/// Sweep `space` against `vectors`, returning all 100% bit-exact profiles plus
/// either near-miss diagnostics (if 0 matched) or separating probes (if >1 matched).
pub fn solve(vectors: &[ObservedVector], space: &SearchSpace, max_probes: usize) -> SolveReport {
    let has_rounded = vectors.iter().any(|v| v.round) || vectors.is_empty();
    let has_unrounded = vectors.iter().any(|v| !v.round);
    let profiles = space.generate_profiles(has_rounded, has_unrounded);
    let tested_profiles = profiles.len();

    let mut exact_matches = Vec::new();
    for &profile in &profiles {
        let alu = DspAlu::new(profile);
        let mut all_ok = true;
        for v in vectors {
            if alu.mac_p1p2wp2c3(v.r5, v.c, v.r6, v.y, v.round) != v.expected_dest {
                all_ok = false;
                break;
            }
        }
        if all_ok {
            exact_matches.push(profile);
        }
    }

    // If zero profiles matched 100%, run a second diagnostic pass to rank near-misses.
    let mut near_misses = Vec::new();
    if exact_matches.is_empty() && !vectors.is_empty() && space.max_near_misses > 0 {
        for &profile in &profiles {
            let alu = DspAlu::new(profile);
            let mut mismatches = 0usize;
            let mut max_abs_diff_q64 = 0u128;
            let mut first_fail: Option<(usize, DspWord, DspWord)> = None;

            for (idx, v) in vectors.iter().enumerate() {
                let actual = alu.mac_p1p2wp2c3(v.r5, v.c, v.r6, v.y, v.round);
                if actual != v.expected_dest {
                    mismatches += 1;
                    let diff = (actual.to_q64() - v.expected_dest.to_q64()).unsigned_abs();
                    if diff > max_abs_diff_q64 {
                        max_abs_diff_q64 = diff;
                    }
                    if first_fail.is_none() {
                        first_fail = Some((idx, v.expected_dest, actual));
                    }
                }
            }

            if let Some((first_failure_index, first_expected, first_actual)) = first_fail {
                near_misses.push(NearMiss {
                    profile,
                    mismatches,
                    max_abs_diff_q64,
                    first_failure_index,
                    first_expected,
                    first_actual,
                });
            }
        }
        near_misses.sort_by_key(|nm| (nm.mismatches, nm.max_abs_diff_q64));
        near_misses.truncate(space.max_near_misses);
    }

    let field_summary = summarize_fields(&exact_matches);

    let (recommended_probes, probe_scoring_subsampled, residual_max_class) =
        if exact_matches.len() > 1 && max_probes > 0 {
            let candidates = build_probe_bank(has_unrounded);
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
        exact_matches,
        near_misses,
        field_summary,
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
        map.entry("round_overflow")
            .or_default()
            .insert(format!("{:?}", p.round_overflow));
        map.entry("zero_policy")
            .or_default()
            .insert(format!("{:?}", p.zero_policy));
    }
    map
}

/// Greedy equivalence-class refinement: picks each probe to maximize conditional
/// entropy across the classes left tied by previously selected probes.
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

    // Precompute output matrix: outputs[probe_idx][profile_idx] = raw u32 dest.
    let outputs: Vec<Vec<u32>> = candidates
        .iter()
        .map(|pr| {
            alus.iter()
                .map(|alu| alu.mac_p1p2wp2c3(pr.r5, pr.c, pr.r6, pr.y, pr.round).to_raw())
                .collect()
        })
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

            let better = gain > best_gain + 1e-9
                || ((gain - best_gain).abs() <= 1e-9
                    && gain > 0.0
                    && worst_after < best_worst_class);
            if better {
                best_idx = Some(p_idx);
                best_gain = gain;
                best_worst_class = worst_after;
            }
        }

        let Some(chosen) = best_idx else {
            break;
        };
        used[chosen] = true;

        // Refine equivalence classes using the chosen probe.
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
// 5. Built-In Discriminating Probe Bank
// =============================================================================

/// Curated bank of orthogonal silicon probes targeting every axis of `SiliconProfile`.
pub fn build_probe_bank(include_unrounded: bool) -> Vec<ProbeCandidate> {
    let mut probes = Vec::new();

    let zero = DspWord::ZERO;
    let one = DspWord::ONE;
    let neg_one = one.negate();
    let half = DspWord::from_parts(false, 1, 0x0800_0000); // 0.5
    let neg_half = half.negate();

    // --- A. Multiplier port widths & port rounding ---
    // Walking-1 across low bits of `c` (isolates coeff_bits & round_narrowed_port).
    for bit in [0u32, 1, 4, 5, 8, 9, 10, 12, 13] {
        probes.push(ProbeCandidate {
            name: format!("coeff_port_bit_{bit}"),
            rationale: format!(
                "Tests coeff_bits <= {} and round_narrowed_port via 1.0 * (e=1, 1<<{bit})",
                29 - bit
            ),
            r5: one,
            c: DspWord::from_parts(false, 1, 1 << bit),
            r6: zero,
            y: one, // 1 - y = 0
            round: true,
        });
    }
    // Data port check (separates 29-bit vs 24-bit data port).
    for bit in [0u32, 4] {
        probes.push(ProbeCandidate {
            name: format!("data_port_bit_{bit}"),
            rationale: format!(
                "Tests data_bits <= {} and round_narrowed_port via (e=1, 1<<{bit}) * 1.0",
                29 - bit
            ),
            r5: DspWord::from_parts(false, 1, 1 << bit),
            c: one,
            r6: zero,
            y: one,
            round: true,
        });
    }

    // --- B. Rounding tie-breakers (positive/negative, even/odd, slight bias) ---
    let half_lsb_e1 = DspWord::from_parts(false, 0, 8); // 2^-29 = 0.5 LSB at e=1
    let quarter_lsb_e1 = DspWord::from_parts(false, 0, 4); // 2^-30 = 0.25 LSB at e=1
    let one_odd = DspWord::from_parts(false, 1, 0x1000_0001);

    let rounding_cases = [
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

    let round_flags: &[bool] = if include_unrounded {
        &[true, false]
    } else {
        &[true]
    };
    for &rnd in round_flags {
        let tag = if rnd { "r" } else { "nr" };
        for (name, rationale, a, b) in rounding_cases {
            probes.push(ProbeCandidate {
                name: format!("{name}_{tag}"),
                rationale: rationale.to_string(),
                r5: a,
                c: one,
                r6: b,
                y: zero, // 1 - y = 1.0
                round: rnd,
            });
        }
        // Pure-product tie splitters (r6 = 0 -> p2 = 0 -> adder bypass,
        // measured k1 2026-12-13: the add form's 0.5-LSB tail is shaved
        // by the alignment adder, so rounded_mode splits ONLY in pure
        // products). 2^-14 * 3/2^16 = 1.5 LSB (odd int);
        // 2^-14 * 5/2^16 = 2.5 LSB (even int); sign flip for the
        // negative ties. Together these split all six RoundingMode arms.
        let tie_x = DspWord::from_parts(false, 0, 0x0000_2000); // 2^-19
        let tie_y_odd = DspWord::from_parts(false, 0, 0x000C_0000); // product 1.5 LSB (odd int)
        let tie_y_even = DspWord::from_parts(false, 0, 0x0014_0000); // product 2.5 LSB (even int)
        probes.push(ProbeCandidate {
            name: format!("pure_tie_odd_{tag}"),
            rationale: "Pure product 2^-14 * 3/2^16 = 1.5 LSB, odd int (adder bypass): ToEven/Away/ToOdd/PlusInf up vs Trunc/Floor keep".into(),
            r5: tie_x,
            c: tie_y_odd,
            r6: zero,
            y: zero,
            round: rnd,
        });
        probes.push(ProbeCandidate {
            name: format!("pure_tie_even_{tag}"),
            rationale: "Pure product 2^-14 * 5/2^16 = 2.5 LSB, even int (adder bypass): Away/ToOdd/PlusInf up vs ToEven/Trunc/Floor keep".into(),
            r5: tie_x,
            c: tie_y_even,
            r6: zero,
            y: zero,
            round: rnd,
        });
        probes.push(ProbeCandidate {
            name: format!("pure_tie_odd_neg_{tag}"),
            rationale: "Pure product -(2^-14) * 3/2^16 = -1.5 LSB (adder bypass): Trunc/PlusInf/ToOdd keep vs ToEven/Floor/Away up".into(),
            r5: tie_x.negate(),
            c: tie_y_odd,
            r6: zero,
            y: zero,
            round: rnd,
        });
    }

    // --- B2. Lattice-arm splitters (added with the 2026-12-13 k1 arms) ---
    // adder_bypass_single_product: pure product (r6 = 0 -> p2 = 0) with
    // the LSB below the RelativeBase16Align adder grid.
    probes.push(ProbeCandidate {
        name: "adder_bypass_lsb_split".into(),
        rationale: "(e=1, 0x1000_0001) * 1.0 pure product: bypass keeps the LSB, the alignment adder shaves it (k1 lsb_plus/acc_far, 2026-12-13)".into(),
        r5: DspWord::from_parts(false, 1, 0x1000_0001),
        c: one,
        r6: zero,
        y: zero,
        round: true,
    });
    probes.push(ProbeCandidate {
        name: "wrap_600_split".into(),
        rationale: "300 * 2 = 600: WrapMagnitudeMod512 (88) vs saturate (k1 sat_pos, 2026-12-13)".into(),
        r5: DspWord::from_parts(false, 3, 0x12C0_0000),
        c: DspWord::from_parts(false, 2, 0x0200_0000),
        r6: zero,
        y: zero,
        round: true,
    });
    probes.push(ProbeCandidate {
        name: "wrap_512_zero_split".into(),
        rationale: "256 * 2 = 512: wrap to +0 (k1 sat_edge, 2026-12-13)".into(),
        r5: DspWord::from_parts(false, 3, 0x1000_0000),
        c: DspWord::from_parts(false, 2, 0x0200_0000),
        r6: zero,
        y: zero,
        round: true,
    });

    // --- C. `1 - Y` datapath semantics ---
    probes.push(ProbeCandidate {
        name: "omy_tiny_exp0_lsb".into(),
        rationale: "Y = 2^-32 (e=0, m=1): separates ExactBeforeMul, RepackToDspWord, and MantissaComplement shift/ignore".into(),
        r5: zero,
        c: zero,
        r6: one,
        y: DspWord::from_parts(false, 0, 1),
        round: true,
    });
    probes.push(ProbeCandidate {
        name: "omy_exp0_half_nibble".into(),
        rationale: "Y = 2^-29 (e=0, m=8 = 0.5 LSB at e=1): separates RepackToDspWord(round=true vs false)".into(),
        r5: zero,
        c: zero,
        r6: one,
        y: DspWord::from_parts(false, 0, 8),
        round: true,
    });
    probes.push(ProbeCandidate {
        name: "omy_non_canonical_half".into(),
        rationale: "Y = non-canonical 0.5 at e=2 (0x4080_0000): detects honor_exponent=false in MantissaComplement".into(),
        r5: zero,
        c: zero,
        r6: one,
        y: DspWord::from_parts(false, 2, 0x0080_0000),
        round: true,
    });
    probes.push(ProbeCandidate {
        name: "omy_negative_y".into(),
        rationale: "Y = -0.25 (e=1): detects honor_sign=false (yields 0.75 instead of 1.25)".into(),
        r5: zero,
        c: zero,
        r6: one,
        y: DspWord::from_parts(true, 1, 0x0400_0000),
        round: true,
    });
    probes.push(ProbeCandidate {
        name: "omy_y_gt_one".into(),
        rationale: "Y = +1.5 (e=1): detects clamp_below_zero=true (yields 0.0 instead of -0.5)".into(),
        r5: zero,
        c: zero,
        r6: one,
        y: DspWord::from_parts(false, 1, 0x1800_0000),
        round: true,
    });

    // --- D. Rounding overflow at exponent boundary ---
    probes.push(ProbeCandidate {
        name: "round_overflow_e0_to_e1".into(),
        rationale: "(e=0, 0x1FFF_FFFF) + 2^-33: PromoteExponent -> e=1 0x0200_0000 vs Clamp -> e=0 0x1FFF_FFFF".into(),
        r5: DspWord::from_parts(false, 0, 1),
        c: half, // p1 = 2^-33 = 0.5 LSB at e=0
        r6: DspWord::from_parts(false, 0, MANT_MASK),
        y: zero,
        round: true,
    });
    probes.push(ProbeCandidate {
        name: "round_overflow_e1_to_e2".into(),
        rationale: "(e=1, 0x1FFF_FFFF) + 2^-29: tests exponent promotion at 2.0 boundary independent of coeff_bits".into(),
        r5: half_lsb_e1,
        c: one,
        r6: DspWord::from_parts(false, 1, MANT_MASK),
        y: zero,
        round: true,
    });

    // --- E. Zero sign preservation (`ZeroPolicy`) ---
    probes.push(ProbeCandidate {
        name: "neg_zero_mul_exact".into(),
        rationale: "(-1.0)*0.0 + (-1.0)*0.0: distinguishes PreserveSignExpZero (0x8000_0000) vs CanonicalPositiveZero".into(),
        r5: neg_one,
        c: zero,
        r6: neg_one,
        y: one, // 1 - y = 0
        round: true,
    });
    probes.push(ProbeCandidate {
        name: "neg_zero_underflow".into(),
        rationale: "(-2^-32) * 0.25 underflows to zero: tests sign bit preservation on magnitude underflow".into(),
        r5: DspWord::from_parts(true, 0, 1),
        c: DspWord::from_parts(false, 1, 0x0400_0000), // 0.25
        r6: zero,
        y: one,
        round: true,
    });

    // --- F. Accumulator `frac_bits` & `RelativeBase16Align` vs `FixedGrid` ---
    // Put an exact 0.5 LSB tie in p2 (r6 * 0.5), and sweep a tiny nudge in p1 = r5 * c.
    // Using c = (e=0, 1<<13) = 2^-19 avoids truncation for any coeff_bits >= 16!
    let c_e0_b13 = DspWord::from_parts(false, 0, 1 << 13); // 2^-19
    let tie_r6_e1 = DspWord::from_parts(false, 1, 0x1000_0001); // * 0.5 = 0.5 + 2^-29 (even tie at e=1)
    let tie_r6_e3 = DspWord::from_parts(false, 3, 0x1000_0001); // * 0.5 = 128 + 2^-21 (even tie at e=3)

    // Sweep p1 = 2^-k across k = 33..51 at e=1 (tie at 2^-29) and k = 25..47 at e=3 (tie at 2^-21).
    for shift_r5 in [0u32, 4, 8, 12, 16, 18] {
        let k = 19 + (32 - shift_r5); // p1 = 2^-k
        probes.push(ProbeCandidate {
            name: format!("acc_tie_nudge_e1_2m{k}"),
            rationale: format!("Tie at e=1 (0.5 + 2^-29) nudged by +2^-{k}; detects frac_bits < {k} or narrow adder"),
            r5: DspWord::from_parts(false, 0, 1 << shift_r5),
            c: c_e0_b13,
            r6: tie_r6_e1,
            y: half, // 1 - y = 0.5
            round: true,
        });
    }
    // Same nudge against a larger e=3 tie: separates FixedGrid from RelativeBase16Align!
    for shift_r5 in [4u32, 8, 12, 16, 20, 24] {
        let k = 19 + (32 - shift_r5);
        probes.push(ProbeCandidate {
            name: format!("acc_tie_nudge_e3_2m{k}"),
            rationale: format!("Tie at e=3 (128 + 2^-21) nudged by +2^-{k}; separates FixedGrid vs RelativeBase16Align & sticky_bit"),
            r5: DspWord::from_parts(false, 0, 1 << shift_r5),
            c: c_e0_b13,
            r6: tie_r6_e3,
            y: half,
            round: true,
        });
    }
    // Deepest nudge (2^-58) for separating frac_bits 56 vs 64 (requires full 29-bit ports).
    probes.push(ProbeCandidate {
        name: "acc_tie_nudge_e1_2m58".into(),
        rationale: "Tie at e=1 nudged by +2^-58; separates frac_bits = 56 vs 64".into(),
        r5: DspWord::from_parts(false, 0, 1 << 3), // 2^-29
        c: DspWord::from_parts(false, 0, 1 << 3),  // 2^-29 -> prod = 2^-58
        r6: tie_r6_e1,
        y: half,
        round: true,
    });

    // --- G. `quantize_per_product` & `product_quant_mode` & `round_flag_scope` ---
    // Each product equals `2^-34 + 2^-(f+1)`.
    // - If quantized per-product by truncation at `f`: both tails drop -> sum = 2^-33 (exact 0.5 LSB at e=0).
    // - If summed first (or rounded per-product): sum >= 2^-33 + 2^-f -> strictly above 0.5 LSB!
    for &(f, c_bit, y_sub) in &[
        (36u8, 27u32, 1u32 << 23), // c = 1-y = 2^-5
        (40u8, 23u32, 1u32 << 19), // c = 1-y = 2^-9
        (44u8, 19u32, 1u32 << 15), // c = 1-y = 2^-13
        (48u8, 15u32, 1u32 << 11), // c = 1-y = 2^-17
    ] {
        let r_val = DspWord::from_parts(false, 0, (1 << (f - 33)) | 1);
        let c_val = DspWord::from_parts(false, 0, 1 << c_bit);
        let y_val = DspWord::from_parts(false, 1, 0x1000_0000 - y_sub);
        probes.push(ProbeCandidate {
            name: format!("acc_per_product_quant_f{f}"),
            rationale: format!(
                "p1 = p2 = 2^-34 + 2^-{}: separates quantize_per_product, product_quant_mode, and round_flag_scope at frac_bits={f}",
                f + 1
            ),
            r5: r_val,
            c: c_val,
            r6: r_val,
            y: y_val,
            round: true,
        });
    }

    // Also include a negative-tie nudge to catch asymmetric product_quant_mode.
    probes.push(ProbeCandidate {
        name: "acc_neg_tie_nudge_e1_2m46".into(),
        rationale: "Negative tie (-0.5 - 2^-29) nudged by -2^-46; separates asymmetric product rounding".into(),
        r5: DspWord::from_parts(true, 0, 1 << 5), // -2^-27
        c: c_e0_b13,                              // 2^-19 -> -2^-46
        r6: tie_r6_e1.negate(),
        y: neg_half.negate(), // +0.5 -> 1 - y = 0.5
        round: true,
    });

    probes
}

// =============================================================================
// 6. End-to-End Closed-Loop Verification Test
// =============================================================================
/// Compare computed vs observed output words.
///
/// `BitExact` is the promotion-grade standard (every bit explained).
/// `ValueEq` requires identical decoded value AND sign bit: it ignores
/// only the writeback REPRESENTATION axis (canonical vs exponent-floor
/// retention - device-observed on non-canonical output words), so the
/// datapath axes (ports/alignment/rounding) stay under test.
pub fn word_eq(actual: DspWord, expected: DspWord, bit_exact: bool) -> bool {
    if bit_exact {
        actual.0 == expected.0
    } else {
        actual.to_q64() == expected.to_q64() && actual.sign() == expected.sign()
    }
}


#[cfg(test)]
mod word_eq_tests {
    use super::*;

    /// ISA spec 2 (value = m * 2^(4e-32)): 0.5 canonical = exp1
    /// (m = 2^27; exp0 needs m = 2^31 > mask). The SAME value retained
    /// at exp2 (m = 2^23) is the device's observed writeback
    /// exponent-floor form - e.g. dest 0x4AD0_0000-style words.
    #[test]
    fn value_eq_ignores_representation_retains_sign() {
        let canon = DspWord::from_parts(false, 1, 1 << 27); // 0.5 canonical
        let floor = DspWord::from_parts(false, 2, 1 << 23); // 0.5 at exp2
        assert_eq!(canon.to_q64(), floor.to_q64(), "test words must agree in value");
        assert_ne!(canon.to_raw(), floor.to_raw());
        assert!(word_eq(canon, floor, false), "value-eq must match");
        assert!(!word_eq(canon, floor, true), "bit-exact must NOT match");
        // -0.0 vs +0.0: value equal, sign differs -> value-eq must fail
        let pz = DspWord::ZERO;
        let nz = DspWord::NEG_ZERO;
        assert!(!word_eq(pz, nz, false), "value-eq retains sign");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simulate reverse-engineering an unknown DSP (`CLASSIC_AUDIO_DSP_HYPOTHESIS`)
    /// starting from 2 generic vectors, then feeding back the solver's own
    /// recommended probes until the core silicon parameters lock down.
    #[test]
    fn closed_loop_silicon_identification() {
        let mystery_silicon = DspAlu::new(SiliconProfile::CLASSIC_AUDIO_DSP_HYPOTHESIS);
        // Closed-loop self-consistency requires the TRUE profile to be
        // reachable in the sweep space: standard() uses int_bits=24 and
        // saturate=false, so inject the mystery profile's accumulator
        // axes (the solver must still never eliminate the true profile).
        let mut space = SearchSpace::standard();
        space
            .accumulators
            .push(SiliconProfile::CLASSIC_AUDIO_DSP_HYPOTHESIS.accumulator);

        let eval_hw = |r5: u32, c: u32, r6: u32, y: u32, round: bool| -> ObservedVector {
            let dest = mystery_silicon.mac_p1p2wp2c3(
                DspWord::from_raw(r5),
                DspWord::from_raw(c),
                DspWord::from_raw(r6),
                DspWord::from_raw(y),
                round,
            );
            ObservedVector::from_hex(r5, c, r6, y, round, dest.to_raw())
        };

        // Start with just two ordinary observed vectors.
        let mut observed = vec![
            eval_hw(0x3000_0000, 0x2800_0000, 0x2400_0000, 0x2400_0000, true),
            eval_hw(0xB000_0000, 0x2800_0001, 0x2800_0000, 0x2800_0000, true),
        ];

        // Iteratively execute the solver's top recommended probes on the mystery DSP.
        // Budget raised 4x5 -> 6x8: the 2026-12-13 lattice arms (wrap,
        // adder bypass, pure-product ties) enlarge the bank and the
        // tied-class set the closed loop must cut.
        for _round in 0..6 {
            let report = solve(&observed, &space, 8);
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
                observed.push(eval_hw(
                    rec.probe.r5.to_raw(),
                    rec.probe.c.to_raw(),
                    rec.probe.r6.to_raw(),
                    rec.probe.y.to_raw(),
                    rec.probe.round,
                ));
            }
        }

        let final_report = solve(&observed, &space, 8);
        assert!(final_report
            .exact_matches
            .contains(&SiliconProfile::CLASSIC_AUDIO_DSP_HYPOTHESIS));
        // Core behavioral parameters should all be uniquely locked down.
        assert_eq!(final_report.field_summary["mul_ports"].len(), 1);
        assert_eq!(final_report.field_summary["rounded_mode"].len(), 1);
        assert_eq!(final_report.field_summary["round_overflow"].len(), 1);
        assert_eq!(final_report.field_summary["zero_policy"].len(), 1);
    }

    #[test]
    fn near_miss_report_on_corrupted_vector() {
        let space = SearchSpace::standard();
        // Deliberately impossible output (sign flipped on positive inputs).
        let bad = &[(0x3000_0000, 0x3000_0000, 0x0000_0000, 0x3000_0000, 0xB000_0000)];
        let report = solve_from_hex_tuples(bad, &space, 3);
        assert!(report.exact_matches.is_empty());
        assert!(!report.near_misses.is_empty());
        assert_eq!(report.near_misses[0].mismatches, 1);
    }
}