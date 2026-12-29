#[allow(dead_code)]
#[path = "../../dsp/global_layout.rs"]
mod global_layout;

#[allow(dead_code)]
#[path = "../../dsp/k845_comp.rs"]
mod k845_comp;

#[allow(dead_code)]
#[path = "../../dsp/k1458_fx.rs"]
mod k1458_fx;

#[allow(dead_code)]
#[path = "../../dsp/k2_dsp2.rs"]
mod k2_dsp2;

#[allow(dead_code)]
#[path = "../../dsp/k1_dsp0.rs"]
mod k1_dsp0;

#[allow(dead_code)]
#[path = "../../dsp/k42_dsp5.rs"]
mod k42_dsp5;
#[path = "../../dsp/baselines/k42_dsp5_baselines.rs"]
mod k42_dsp5_baselines;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use bmc_edsl::bridge::BridgeSpec;
use bmc_edsl::bridge_validate::{IsaDoc, validate_bridge};
use bmc_edsl::ir::Kernel;
use bmc_edsl::program::Program;
use bmc_edsl::sched_export::{ExportConfig, export_kernel_bundle};

struct Target {
    name: &'static str,
    build: fn() -> Kernel,
}

struct ProgramTarget {
    name: &'static str,
    build: fn() -> Program,
    /// Default DSP PRG-RAM halfword base address used when `--prg-base` is omitted.
    default_prg_base: u16,
    mode: &'static str,
    window_time: Option<&'static str>,
    /// Full CP-SAT for single-window blocks (Tier 2b-B `sec1_clear_word*` pair loops).
    cpsat_small_blocks: bool,
    /// Rolling-scheduler improvement passes (bundle packing iterations).
    passes: Option<&'static str>,
    /// Rolling-window overlap cycles (wider overlap = more repacking freedom).
    overlap_cycles: Option<&'static str>,
}

const PROGRAM_TARGETS: &[ProgramTarget] = &[
    ProgramTarget {
        name: "k1_dsp0_prog",
        build: k1_dsp0::build_k1_program,
        default_prg_base: 0x0100,
        mode: "auto",
        window_time: None,
        cpsat_small_blocks: false,
        passes: None,
        overlap_cycles: None,
    },
    ProgramTarget {
        name: "k2_dsp2_prog",
        build: k2_dsp2::build_k2_program,
        default_prg_base: 0x0100,
        mode: "auto",
        window_time: None,
        cpsat_small_blocks: false,
        passes: None,
        overlap_cycles: None,
    },
    ProgramTarget {
        name: "k42_taps_prog",
        build: k42_dsp5::build_k42_taps_prog,
        default_prg_base: 0,
        mode: "auto",
        window_time: None,
        cpsat_small_blocks: false,
        passes: None,
        overlap_cycles: None,
    },
    ProgramTarget {
        name: "k42_dsp5",
        build: k42_dsp5::build_k42_dsp5_program,
        default_prg_base: 16,
        mode: "rolling",
        window_time: Some("1.2"),
        cpsat_small_blocks: true,
        // Measured A/B (2026-12-23): passes 1->4 cuts sec0 1,669->1,649;
        // overlap 18->28 cuts ~4 more (bigger windows regress: boundary
        // register pinning).
        passes: Some("4"),
        overlap_cycles: Some("28"),
    },
];

const TARGETS: &[Target] = &[
    Target { name: "k845_comp", build: k845_comp::seg0845 },
    Target { name: "k1458_fx", build: k1458_fx::seg1458 },
    Target { name: "k2_dsp2", build: k2_dsp2::build_k2_dsp2 },
    Target { name: "k2_voice_strip", build: k2_dsp2::build_k2_voice_strip },
    Target { name: "k1_dsp0", build: k1_dsp0::build_k1_dsp0 },
    Target { name: "k1_exp_curve", build: k1_dsp0::build_k1_exp_curve },
    Target { name: "k1_mix_tail", build: k1_dsp0::build_k1_mix_tail },
    Target { name: "k42_stage1", build: k42_dsp5::build_k42_stage1 },
    Target { name: "k42_stage1_baseline", build: k42_dsp5_baselines::build_k42_stage1_baseline },
    Target { name: "k42_meters", build: k42_dsp5::build_k42_meters },
    Target { name: "k42_mix_loop", build: k42_dsp5::build_k42_mix_loop },
    Target { name: "k42_mix_loop_baseline", build: k42_dsp5_baselines::build_k42_mix_loop_baseline },
    Target { name: "k42_tail", build: k42_dsp5::build_k42_tail },
    Target { name: "k42_band_bank", build: k42_dsp5::build_k42_band_bank },
    Target { name: "k42_band_bank_baseline", build: k42_dsp5_baselines::build_k42_band_bank_baseline },
    Target { name: "k42_stage1_tail", build: k42_dsp5::build_k42_stage1_tail },
    Target { name: "k42_stage1_tail_baseline", build: k42_dsp5_baselines::build_k42_stage1_tail_baseline },
    Target { name: "k42_resonator_gain", build: k42_dsp5::build_k42_resonator_gain },
    Target { name: "k42_resonator_gain_baseline", build: k42_dsp5_baselines::build_k42_resonator_gain_baseline },
    Target { name: "k42_synth_bank", build: k42_dsp5::build_k42_synth_bank },
    Target { name: "k42_synth_bank_baseline", build: k42_dsp5_baselines::build_k42_synth_bank_baseline },
    Target { name: "k42_output_sum", build: k42_dsp5::build_k42_output_sum },
    Target { name: "k42_output_sum_baseline", build: k42_dsp5_baselines::build_k42_output_sum_baseline },
    Target { name: "k42_param_stage", build: k42_dsp5::build_k42_param_stage },
    Target { name: "k42_band_bank2", build: k42_dsp5::build_k42_band_bank2 },
    Target { name: "k42_band_bank2_baseline", build: k42_dsp5_baselines::build_k42_band_bank2_baseline },
    Target { name: "k42_resonator_bank", build: k42_dsp5::build_k42_resonator_bank },
    Target { name: "k42_resonator_bank_baseline", build: k42_dsp5_baselines::build_k42_resonator_bank_baseline },
    Target { name: "k42_resonator_bank_ext", build: k42_dsp5::build_k42_resonator_bank_ext },
    Target { name: "k42_resonator_bank_ext_baseline", build: k42_dsp5_baselines::build_k42_resonator_bank_ext_baseline },
    Target { name: "k42_resonator_gain_ext", build: k42_dsp5::build_k42_resonator_gain_ext },
    Target { name: "k42_resonator_gain_ext_baseline", build: k42_dsp5_baselines::build_k42_resonator_gain_ext_baseline },
    Target { name: "k42_synth_bank_ext", build: k42_dsp5::build_k42_synth_bank_ext },
    Target { name: "k42_synth_bank_ext_baseline", build: k42_dsp5_baselines::build_k42_synth_bank_ext_baseline },
    Target { name: "k42_output_tail", build: k42_dsp5::build_k42_output_tail },
    Target { name: "k42_output_tail_baseline", build: k42_dsp5_baselines::build_k42_output_tail_baseline },
    Target { name: "k42_final_mix", build: k42_dsp5::build_k42_final_mix },
    Target { name: "k42_final_mix_baseline", build: k42_dsp5_baselines::build_k42_final_mix_baseline },
    Target { name: "k42_wet_dry_mix", build: k42_dsp5::build_k42_wet_dry_mix },
    Target { name: "k42_wet_dry_mix_baseline", build: k42_dsp5_baselines::build_k42_wet_dry_mix_baseline },
    Target { name: "k42_tap_filters", build: k42_dsp5::build_k42_tap_filters },
    Target { name: "k42_tap_filters_baseline", build: k42_dsp5_baselines::build_k42_tap_filters_baseline },
    Target { name: "k42_tap_envelopes", build: k42_dsp5::build_k42_tap_envelopes },
    Target { name: "k42_tap_envelopes_baseline", build: k42_dsp5_baselines::build_k42_tap_envelopes_baseline },
];

fn python_bin(edsl_root: &Path) -> PathBuf {
    let venv = edsl_root.join(".venv/bin/python");
    if venv.exists() {
        venv
    } else {
        PathBuf::from("python3")
    }
}

fn build_one(
    target: &Target,
    isa_path: &Path,
    isa: &IsaDoc,
    bridge: &BridgeSpec,
    validated: &bmc_edsl::bridge_validate::ValidatedIsa,
    edsl_root: &Path,
    out_dir: &Path,
) {
    let kernel = (target.build)();
    let exported = export_kernel_bundle(
        &kernel,
        isa,
        bridge,
        validated,
        &ExportConfig::default(),
        &BTreeMap::new(),
    )
    .unwrap_or_else(|e| panic!("export {} failed: {e:?}", target.name));

    let bundle_path = out_dir.join(format!("{}.bundle.json", target.name));
    let sched_path = out_dir.join(format!("{}.sched.json", target.name));
    let asm_path = out_dir.join(format!("{}.asm.json", target.name));
    std::fs::write(&bundle_path, serde_json::to_string_pretty(&exported).unwrap()).unwrap();

    // Deterministic gate mode: the bundle export (IR + candidates) is the
    // byte-reproducible artifact; scheduling (CP-SAT) is not, so refactors
    // gate on the export. Skip the scheduler + emitter in export-only mode.
    if std::env::var("DSP_EXPORT_ONLY").is_ok() {
        println!("exported {} -> {}", target.name, bundle_path.display());
        return;
    }

    let py = python_bin(edsl_root);
    let s = Command::new(&py)
        .arg(edsl_root.join("sched/cpsat_sched.py"))
        .args([
            "--isa",
            isa_path.to_str().unwrap(),
            "--block",
            bundle_path.to_str().unwrap(),
            "--out",
            sched_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        s.status.success(),
        "cpsat_sched failed for {}:\n{}",
        target.name,
        String::from_utf8_lossy(&s.stderr)
    );

    let e = Command::new(&py)
        .arg(edsl_root.join("sched/emit_asm.py"))
        .args([
            "--bundle",
            bundle_path.to_str().unwrap(),
            "--schedule",
            sched_path.to_str().unwrap(),
            "--out",
            asm_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        e.status.success(),
        "emit_asm failed for {}:\n{}",
        target.name,
        String::from_utf8_lossy(&e.stderr)
    );

    let asm_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&asm_path).unwrap()).unwrap();
    let words = asm_json["word_count"].as_u64().unwrap_or(0);
    println!("built {}: {} halfwords -> {}", target.name, words, asm_path.display());
}

fn build_program(
    target: &ProgramTarget,
    isa: &IsaDoc,
    bridge: &BridgeSpec,
    validated: &bmc_edsl::bridge_validate::ValidatedIsa,
    edsl_root: &Path,
    out_dir: &Path,
    prg_base_override: Option<u16>,
    mode_override: Option<&str>,
) {
    let prg_base = prg_base_override.unwrap_or(target.default_prg_base);
    let prog = (target.build)();
    let exported = prog
        .export_bundles(
            isa,
            bridge,
            validated,
            // Tier 2b-B: dual-store pair bundles are DISABLED: the cert b2
            // boundary readback showed two `stb2_8c` stores in one bundle
            // (even in stock's CCTT conds form) write only ONE word on DSP5
            // silicon (alias + drop). Infra kept, gated off.
            &ExportConfig {
                pair_indexed_stores: false,
                // IDM lane split (Phase 1): Bank-2 indexed stores (130 inline
                // delay-clear `stb2_8c`) no longer serialize against Bank-2
                // direct RAM traffic (disjoint address spaces, probe-verified).
                idm_lane_split: true,
                idm_cross_barrier: true,
                // Phase-4 dev lever (2026-12-24): capped fixed-cell load dedup,
                // env-gated for census experiments (DSP_LD_DEDUP=<cap>).
                fixed_load_dedup_cap: std::env::var("DSP_LD_DEDUP")
                    .ok().and_then(|v| v.parse().ok()).unwrap_or(0),
                // Co-liveness-gated Mul+Add -> ymacd fusion (default ON; set
                // DSP_FUSE_YMACD=0 to opt out for A/B debugging).
                fuse_ymacd: std::env::var("DSP_FUSE_YMACD").map(|v| v != "0").unwrap_or(true),
                // T2 shadow producer: Stage-B spills emit f6 SAVE+POP (B-unit,
                // reg free, no scratch) vs RAM st+ld (default ON; set
                // DSP_SHADOW_SPILL=0 to opt out for A/B debugging).
                shadow_spill: std::env::var("DSP_SHADOW_SPILL").map(|v| v != "0").unwrap_or(true),
                ..ExportConfig::default()
            },
        )
        .unwrap_or_else(|e| panic!("export program {} failed: {e:?}", target.name));

    let prog_path = out_dir.join(format!("{}.prog.json", target.name));
    let asm_path = out_dir.join(format!("{}.asm.json", target.name));
    std::fs::write(&prog_path, serde_json::to_string_pretty(&exported).unwrap()).unwrap();

    // Export metadata sidecar (relink-1 lesson): record the knob state this
    // export ACTUALLY used so k42_build_guard.py can fail fast on stale or
    // knob-mismatched prog.json. Metadata only: no IR/scheduling/codegen
    // behavior touches this file.
    let meta = serde_json::json!({
        "shadow_spill": std::env::var("DSP_SHADOW_SPILL").map(|v| v != "0").unwrap_or(true),
        "fuse_ymacd": std::env::var("DSP_FUSE_YMACD").map(|v| v != "0").unwrap_or(true),
    });
    std::fs::write(
        out_dir.join(format!("{}.export_meta.json", target.name)),
        serde_json::to_string_pretty(&meta).unwrap(),
    ).unwrap();

    if std::env::var("DSP_EXPORT_ONLY").is_ok() {
        println!("exported {} -> {}", target.name, prog_path.display());
        return;
    }

    let py = python_bin(edsl_root);
    let mode = mode_override.unwrap_or(target.mode);
    let mut cmd = Command::new(&py);
    cmd.arg(edsl_root.join("sched/link_program.py")).args([
        "--program",
        prog_path.to_str().unwrap(),
        "--prg-base",
        &prg_base.to_string(),
        "--mode",
        mode,
        "--out",
        asm_path.to_str().unwrap(),
    ]);
    if let Some(wt) = target.window_time {
        cmd.args(["--window-time", wt]);
    }
    if target.cpsat_small_blocks {
        cmd.args(["--cpsat-small-blocks"]);
    }
    if let Some(p) = target.passes {
        cmd.args(["--passes", p]);
    }
    if let Some(oc) = target.overlap_cycles {
        cmd.args(["--overlap-cycles", oc]);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "link_program failed for {}:\n{}",
        target.name,
        String::from_utf8_lossy(&out.stderr)
    );

    let asm_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&asm_path).unwrap()).unwrap();
    let words = asm_json["word_count"].as_u64().unwrap_or(0);
    let entries = asm_json["entries"].as_array().map(|a| a.len()).unwrap_or(0);
    let relocs = asm_json["call_relocations"].as_array().map(|a| a.len()).unwrap_or(0);
    println!(
        "linked {}: {} halfwords ({} entries, {} relocs, base=0x{:04x}, mode={}) -> {}",
        target.name,
        words,
        entries,
        relocs,
        prg_base,
        mode,
        asm_path.display()
    );
}

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mc1r1 = manifest_dir.parent().unwrap();
    let workspace = mc1r1.parent().unwrap();
    let reveng = workspace.join("roland-plugout-reveng");
    let edsl_root = reveng.join("sdk/bmc_edsl");
    let out_dir = mc1r1.join("target/dsp-edsl");
    std::fs::create_dir_all(&out_dir).unwrap();

    let mut prg_base_override: Option<u16> = None;
    let mut mode_override: Option<String> = None;
    let mut requested: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--prg-base" {
            let v = args.next().expect("--prg-base requires an integer");
            let parsed = if let Some(hex) = v.strip_prefix("0x") {
                u16::from_str_radix(hex, 16).expect("invalid hex --prg-base")
            } else {
                v.parse().expect("invalid --prg-base")
            };
            prg_base_override = Some(parsed);
        } else if arg == "--mode" {
            mode_override = Some(args.next().expect("--mode requires a value"));
        } else {
            requested.push(arg);
        }
    }
    let isa_path = reveng.join("asm/isa.json");
    let isa: IsaDoc = serde_json::from_str(&std::fs::read_to_string(&isa_path).unwrap()).unwrap();
    let bridge: BridgeSpec =
        toml::from_str(&std::fs::read_to_string(edsl_root.join("isa_bridge.toml")).unwrap())
            .unwrap();
    let validated = validate_bridge(&isa, &bridge).unwrap();

    let mut matched = 0usize;
    for t in TARGETS {
        if requested.is_empty() || requested.iter().any(|r| r == t.name) {
            build_one(t, &isa_path, &isa, &bridge, &validated, &edsl_root, &out_dir);
            matched += 1;
        }
    }
    for pt in PROGRAM_TARGETS {
        if requested.is_empty() || requested.iter().any(|r| r == pt.name) {
            build_program(
                pt,
                &isa,
                &bridge,
                &validated,
                &edsl_root,
                &out_dir,
                prg_base_override,
                mode_override.as_deref(),
            );
            matched += 1;
        }
    }
    if matched == 0 {
        let names: Vec<_> = TARGETS
            .iter()
            .map(|t| t.name)
            .chain(PROGRAM_TARGETS.iter().map(|t| t.name))
            .collect();
        eprintln!("No matching targets for {:?}. Available: {}", requested, names.join(", "));
        std::process::exit(1);
    }
}
