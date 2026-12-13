#!/usr/bin/env python3
"""4-layer MC-101 kernel-reimplementation progress dashboard (<0.2 s).

Reads committed corpus artifacts + runs the release `dsp-profile-solver`
(~18 ms) on the latest `traces/joint_iter*.csv` to report honest,
rung-separated progress across all 4 pipeline layers:

  Layer 1: Disassembler & Assembler / Emit Surface (raw lines, zero-raw segs,
           true mnemonic-assembled segs, quarantined backlog)
  Layer 2: Semantic Understanding (exact / measured / inferred rungs by family,
           word-ops, and fully-cleared segments + shared datapath lattice bits)
  Layer 3: Manual Semantic Rust Conversion (`dsp-model/kernels/semantics/*.rs`)
  Layer 4: Compiled DSP Kernels (`mc-1r1/dsp/*.rs`)

Usage:
    python3 tools/progress_report.py [--json] [--no-solver]
"""
import argparse
import collections
import glob
import hashlib
import json
import math
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
KDIR = os.path.join(ROOT, "docs", "kernels")


def current_isa_sha():
    return hashlib.sha256(
        open(os.path.join(RPR, "asm", "isa.json"), "rb").read()
    ).hexdigest()[:16]


def latest_joint_trace():
    cands = glob.glob(os.path.join(ROOT, "traces", "joint_iter*.csv"))
    if not cands:
        return None

    def key(p):
        m = re.search(r"joint_iter(\d+)\.csv$", p)
        return int(m.group(1)) if m else -1

    return max(cands, key=key)


def query_lattice(trace_path):
    solver = os.path.join(
        ROOT, "target", "x86_64-unknown-linux-gnu", "release", "dsp-profile-solver"
    )
    if not trace_path or not os.path.exists(solver):
        return None
    r = subprocess.run([solver, trace_path], cwd=ROOT, capture_output=True, text=True)
    text = r.stdout + "\n" + r.stderr
    m_vec = re.search(r"vectors=(\d+)\s+profiles=(\d+)\s+matches=(\d+)", text)
    if not m_vec:
        return {"trace": os.path.basename(trace_path), "rc": r.returncode}
    vecs, profs, matches = int(m_vec.group(1)), int(m_vec.group(2)), int(m_vec.group(3))
    locked = len(re.findall(r"^\s*\[LOCKED\]", r.stdout, re.M))
    ambig = len(re.findall(r"^\s*\[AMBIGUOUS\]", r.stdout, re.M))
    unex = len(re.findall(r"^\s*\[UNEXERCISED\]", r.stdout, re.M))
    bits = round(math.log2(matches), 2) if matches > 0 else None
    return {
        "trace": os.path.basename(trace_path),
        "vectors": vecs,
        "profiles": profs,
        "survivors": matches,
        "uncertainty_bits": bits,
        "axes_locked": locked,
        "axes_ambiguous": ambig,
        "axes_unexercised": unex,
        "rc": r.returncode,
    }


def collect(run_solver=True):
    isa_sha = current_isa_sha()
    ks = json.load(open(os.path.join(KDIR, "kernel_stats.json")))
    sc = json.load(open(os.path.join(KDIR, "softop_cohort.json")))
    rt = json.load(open(os.path.join(KDIR, "roundtrip_census.json")))
    ig = json.load(open(os.path.join(KDIR, "isa_gaps.json")))

    stale = [
        fn for fn, d in (
            ("kernel_stats.json", ks),
            ("softop_cohort.json", sc),
            ("roundtrip_census.json", rt),
            ("isa_gaps.json", ig),
        )
        if d.get("isa_sha") != isa_sha
    ]

    # Layer 1: decode & emit surface
    n_segs = ks["n_segments"]
    seg_exact = seg_meas_plus = seg_zero_raw = 0
    for r in ks["segments"]:
        st = r["statuses"]
        has_raw = st.get("raw", 0) > 0
        has_inf = st.get("inferred", 0) > 0
        has_meas = st.get("measured", 0) > 0
        if not has_raw:
            seg_zero_raw += 1
        if not has_raw and not has_inf:
            seg_meas_plus += 1
            if not has_meas:
                seg_exact += 1

    rt_c = rt["counts"]
    rt_ident = rt_c.get("identical", 0)
    rt_nosyn = rt_c.get("no-syntax", 0)
    quar_n = sum(len(v) for v in ig.get("quarantined_variants", {}).values())

    # Layer 2: semantic rungs
    fams = sc["families"]
    fam_by_st = collections.Counter(f["status"] for f in fams.values())
    ops_by_st = collections.Counter()
    for f in fams.values():
        ops_by_st[f["status"]] += f["ops"]

    top_inf = sorted(
        ((k, v["soft"], v["segments"]) for k, v in fams.items()
         if v["status"] == "inferred" and not v["quarantined"] and v["soft"] > 0),
        key=lambda x: -x[1],
    )[:5]
    top_meas = sorted(
        ((k, v["soft"], v["segments"]) for k, v in fams.items()
         if v["status"] == "measured" and not v["quarantined"] and v["soft"] > 0),
        key=lambda x: -x[1],
    )[:5]

    lattice = query_lattice(latest_joint_trace()) if run_solver else None

    # Layer 3 & 4: Rust kernels
    sem_rs = sorted(os.path.basename(p) for p in glob.glob(
        os.path.join(ROOT, "dsp-model", "kernels", "semantics", "*.rs")))
    goldens = len(glob.glob(os.path.join(ROOT, "dsp-model", "golden", "seg*.csv")))
    dsp_rs = sorted(os.path.basename(p) for p in glob.glob(
        os.path.join(ROOT, "dsp", "*.rs")))

    return {
        "isa_sha": isa_sha,
        "stale_artifacts": stale,
        "layer1_decode_emit": {
            "segments": n_segs,
            "raw_lines_quarantine_off": ks["totals"].get("raw", 0),
            "zero_raw_segments": seg_zero_raw,
            "roundtrip_identical": rt_ident,
            "true_mnemonic_assembled_segments": max(0, rt_ident - rt_nosyn),
            "quarantined_variants": quar_n,
        },
        "layer2_semantics": {
            "families_used": len(fams),
            "families_by_status": dict(fam_by_st),
            "word_ops_by_status": dict(ops_by_st),
            "word_level_totals": ks.get("totals_words", {}),
            "insn_floor_totals": {k: ks["totals"].get(k, 0)
                                  for k in ("exact", "measured", "inferred", "raw")},
            "segments_100pct_exact": seg_exact,
            "segments_100pct_measured_plus": seg_meas_plus,
            "top_inferred": [{"mnemonic": m, "ops": o, "segs": s} for m, o, s in top_inf],
            "top_measured": [{"mnemonic": m, "ops": o, "segs": s} for m, o, s in top_meas],
            "lattice": lattice,
        },
        "layer3_semantic_rust": {
            "modeled_kernels": len(sem_rs),
            "files": sem_rs,
            "golden_replay_segments": goldens,
        },
        "layer4_compiled_dsp": {
            "dsp_rs_kernels": len(dsp_rs),
            "files": dsp_rs,
        },
    }


def print_report(rep):
    l1 = rep["layer1_decode_emit"]
    l2 = rep["layer2_semantics"]
    l3 = rep["layer3_semantic_rust"]
    l4 = rep["layer4_compiled_dsp"]
    stale = rep["stale_artifacts"]
    print(f"=== MC-101 Progress Report (isa_sha={rep['isa_sha']}, quarantine=off) ===")
    if stale:
        print(f"  WARNING: stale artifacts -> {stale} (run `make refresh-census`)")

    print("\nLayer 1 — Disassembler & Emit Surface")
    print(f"  raw lines: {l1['raw_lines_quarantine_off']:,} | "
          f"zero-raw segs: {l1['zero_raw_segments']}/{l1['segments']} "
          f"({100*l1['zero_raw_segments']/l1['segments']:.1f}%) | "
          f"roundtrip: {l1['roundtrip_identical']}/{l1['roundtrip_identical']} "
          f"(true mnemonic-only: {l1['true_mnemonic_assembled_segments']}) | "
          f"quarantined: {l1['quarantined_variants']}")

    print("\nLayer 2 — Semantic Understanding (Rung-Separated)")
    fams, ops = l2["families_by_status"], l2["word_ops_by_status"]
    print(f"  exact:    {fams.get('exact',0):3d} fams | {ops.get('exact',0):7,} word-ops | "
          f"{l2['segments_100pct_exact']:4d}/{l1['segments']} segs 100% exact")
    print(f"  measured: {fams.get('measured',0):3d} fams | {ops.get('measured',0):7,} word-ops | "
          f"{l2['segments_100pct_measured_plus']:4d}/{l1['segments']} segs 100% measured+exact")
    print(f"  inferred: {fams.get('inferred',0):3d} fams | {ops.get('inferred',0):7,} word-ops")
    print("  top inferred:", ", ".join(f"{x['mnemonic']}({x['ops']})" for x in l2["top_inferred"]))
    print("  top measured:", ", ".join(f"{x['mnemonic']}({x['ops']})" for x in l2["top_measured"]))
    lat = l2["lattice"]
    if lat and "survivors" in lat:
        bits_s = f"{lat['uncertainty_bits']:.2f} bits" if lat["uncertainty_bits"] is not None else "REFUTED(0)"
        print(f"  lattice ({lat['trace']}): {lat['vectors']} vecs -> "
              f"{lat['survivors']}/{lat['profiles']:,} survivors ({bits_s}) | "
              f"axes locked/open/unex = {lat['axes_locked']}/{lat['axes_ambiguous']}/{lat['axes_unexercised']}")

    print("\nLayer 3 & 4 — Semantic Rust & Compiled DSP Kernels")
    print(f"  semantic Rust models: {l3['modeled_kernels']} ({', '.join(l3['files'])}) | "
          f"golden replay segs: {l3['golden_replay_segments']}/{l1['segments']}")
    print(f"  compiled mc-1r1/dsp/: {l4['dsp_rs_kernels']} ({', '.join(l4['files'])})")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true", help="emit JSON instead of text")
    ap.add_argument("--no-solver", action="store_true", help="skip live solver invocation")
    a = ap.parse_args()
    rep = collect(run_solver=not a.no_solver)
    if a.json:
        print(json.dumps(rep, indent=1))
    else:
        print_report(rep)
    return 0


if __name__ == "__main__":
    sys.exit(main())
