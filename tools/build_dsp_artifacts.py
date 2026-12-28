#!/usr/bin/env python3
"""Incremental 3-stage DSP artifact builder for `mc-1r1` (all outputs under `target/`).

Stages (content-hash stamped in `target/dsp-artifacts/stamps.json`):
  1. Master segment list: `target/dsp-artifacts/programs.json`
  2. Stock assembly listings: `target/dsp-artifacts/disasm/seg<id>.s` (all segments)
  3. Semantic eDSL builds (`dsp-build` -> `target/dsp-edsl/<name>.asm.json`) +
     stock -> semantic comparison tables (`target/dsp-stats/seg<id>_<name>.md`).

Usage:
    python3 tools/build_dsp_artifacts.py           # incremental
    python3 tools/build_dsp_artifacts.py --force   # rebuild everything
    python3 tools/build_dsp_artifacts.py --only k1_dsp0 k2_voice_strip
"""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
WORKSPACE = ROOT.parent
RPR = WORKSPACE / "roland-plugout-reveng"
EDSL = RPR / "sdk" / "bmc_edsl"

ART_DIR = ROOT / "target" / "dsp-artifacts"
PROGRAMS_OUT = ART_DIR / "programs.json"
DISASM_DIR = ART_DIR / "disasm"
EDSL_OUT = ROOT / "target" / "dsp-edsl"
STATS_OUT = ROOT / "target" / "dsp-stats"
STAMPS_PATH = ART_DIR / "stamps.json"

SDRAM_BIN = (
    WORKSPACE
    / "mc-101-re"
    / "vendor"
    / "mc101_sys_v182"
    / "extracts"
    / "RPG69_C1A"
    / "sdram1.bin"
)
ISA_JSON = RPR / "asm" / "isa.json"
DISASM_PY = RPR / "asm" / "disasm.py"
EXTRACT_PY = HERE / "extract_dsp_progs.py"
SEG_STATS_PY = HERE / "segment_stats.py"
BRIDGE_TOML = EDSL / "isa_bridge.toml"
CPSAT_PY = EDSL / "sched" / "cpsat_sched.py"
EMIT_PY = EDSL / "sched" / "emit_asm.py"

# (target_name, stock_seg_id, rust_source_rel_path)
SEMANTIC_TARGETS: list[tuple[str, int, str]] = [
    ("k845_comp", 845, "dsp/k845_comp.rs"),
    ("k1458_fx", 1458, "dsp/k1458_fx.rs"),
    ("k2_dsp2", 2, "dsp/k2_dsp2.rs"),
    ("k2_voice_strip", 2, "dsp/k2_dsp2.rs"),
    ("k1_dsp0", 1, "dsp/k1_dsp0.rs"),
    ("k1_exp_curve", 1, "dsp/k1_dsp0.rs"),
    ("k1_mix_tail", 1, "dsp/k1_dsp0.rs"),
    ("k42_stage1", 42, "dsp/k42_dsp5.rs"),
    ("k42_meters", 42, "dsp/k42_dsp5.rs"),
    ("k42_mix_loop", 42, "dsp/k42_dsp5.rs"),
    ("k42_tail", 42, "dsp/k42_dsp5.rs"),
    ("k42_band_bank", 42, "dsp/k42_dsp5.rs"),
    ("k42_stage1_tail", 42, "dsp/k42_dsp5.rs"),
    ("k42_resonator_gain", 42, "dsp/k42_dsp5.rs"),
    ("k42_synth_bank", 42, "dsp/k42_dsp5.rs"),
    ("k42_output_sum", 42, "dsp/k42_dsp5.rs"),
    ("k42_param_stage", 42, "dsp/k42_dsp5.rs"),
    ("k42_band_bank2", 42, "dsp/k42_dsp5.rs"),
    ("k42_resonator_bank", 42, "dsp/k42_dsp5.rs"),
    ("k42_resonator_gain_ext", 42, "dsp/k42_dsp5.rs"),
    ("k42_synth_bank_ext", 42, "dsp/k42_dsp5.rs"),
]


def hash_files(paths: list[Path]) -> str:
    h = hashlib.sha256()
    for p in paths:
        h.update(str(p).encode("utf-8"))
        h.update(b"\0")
        if p.exists():
            h.update(p.read_bytes())
        else:
            h.update(b"<MISSING>")
        h.update(b"\0")
    return h.hexdigest()


def load_stamps() -> dict[str, str]:
    if STAMPS_PATH.exists():
        try:
            return json.loads(STAMPS_PATH.read_text())
        except Exception:
            return {}
    return {}


def save_stamps(stamps: dict[str, str]) -> None:
    STAMPS_PATH.parent.mkdir(parents=True, exist_ok=True)
    STAMPS_PATH.write_text(json.dumps(stamps, indent=2, sort_keys=True) + "\n")


def stage_programs(stamps: dict[str, str], force: bool) -> bool:
    key = "programs"
    digest = hash_files([SDRAM_BIN, EXTRACT_PY])
    if not force and PROGRAMS_OUT.exists() and stamps.get(key) == digest:
        print(f"[up-to-date] {PROGRAMS_OUT.relative_to(ROOT)}")
        return False
    print(f"[build]      {PROGRAMS_OUT.relative_to(ROOT)}")
    subprocess.run(
        [sys.executable, str(EXTRACT_PY), "--out", str(PROGRAMS_OUT)],
        check=True,
    )
    stamps[key] = digest
    return True


def stage_disasm(stamps: dict[str, str], force: bool) -> bool:
    key = "disasm"
    digest = hash_files([PROGRAMS_OUT, SDRAM_BIN, ISA_JSON, DISASM_PY])
    if not force and DISASM_DIR.exists() and stamps.get(key) == digest:
        print(f"[up-to-date] {DISASM_DIR.relative_to(ROOT)}/")
        return False

    print(f"[build]      {DISASM_DIR.relative_to(ROOT)}/ (all stock segments)")
    sys.path.insert(0, str(RPR / "asm"))
    sys.path.insert(0, str(HERE))
    import disasm  # noqa: E402
    import dsp_silicon_harness as harness  # noqa: E402
    import isa  # noqa: E402

    table = isa.Table.load(quarantine="off")
    progs = json.loads(PROGRAMS_OUT.read_text())
    DISASM_DIR.mkdir(parents=True, exist_ok=True)
    count = 0
    for ent in progs:
        sid = ent["id"]
        words, chan = harness.load_stock_segment(sid)
        txt = disasm.program(words, table, f"SEG{sid} (DSP{chan})")[0]
        (DISASM_DIR / f"seg{sid}.s").write_text(txt + "\n")
        count += 1
    print(f"             wrote {count} listings")
    stamps[key] = digest
    return True


def detect_host_triple() -> str:
    out = subprocess.check_output(["rustc", "-vV"], text=True)
    for line in out.splitlines():
        if line.startswith("host:"):
            return line.split(":", 1)[1].strip()
    raise RuntimeError("Could not determine host target triple from `rustc -vV`")


def stage_semantics(
    stamps: dict[str, str],
    force: bool,
    only: set[str] | None,
) -> None:
    targets = [t for t in SEMANTIC_TARGETS if not only or t[0] in only]
    dirty_build: list[str] = []
    build_digests: dict[str, str] = {}
    bmc_edsl_rs = sorted((ROOT.parent / "roland-plugout-reveng" / "sdk" / "bmc_edsl" / "src").glob("*.rs"))
    for name, _seg_id, src_rel in targets:
        asm_path = EDSL_OUT / f"{name}.asm.json"
        digest = hash_files([ROOT / src_rel, ISA_JSON, BRIDGE_TOML, CPSAT_PY, EMIT_PY, *bmc_edsl_rs])
        build_digests[name] = digest
        if force or not asm_path.exists() or stamps.get(f"edsl:{name}") != digest:
            dirty_build.append(name)

    if dirty_build:
        host = detect_host_triple()
        print(f"[build]      dsp-build ({host}): {', '.join(dirty_build)}")
        subprocess.run(
            [
                "cargo",
                "run",
                "--manifest-path",
                str(ROOT / "dsp-build" / "Cargo.toml"),
                "--target",
                host,
                "--",
                *dirty_build,
            ],
            cwd=str(ROOT / "dsp-build"),
            check=True,
        )
        for name in dirty_build:
            stamps[f"edsl:{name}"] = build_digests[name]
        save_stamps(stamps)
    else:
        print(f"[up-to-date] {EDSL_OUT.relative_to(ROOT)}/ ({len(targets)} targets)")

    STATS_OUT.mkdir(parents=True, exist_ok=True)
    for name, seg_id, _src_rel in targets:
        asm_path = EDSL_OUT / f"{name}.asm.json"
        out_md = STATS_OUT / f"seg{seg_id}_{name}.md"
        digest = hash_files([asm_path, PROGRAMS_OUT, ISA_JSON, SEG_STATS_PY])
        key = f"stats:{name}"
        if not force and out_md.exists() and stamps.get(key) == digest:
            print(f"[up-to-date] {out_md.relative_to(ROOT)}")
            continue
        print(f"[build]      {out_md.relative_to(ROOT)}")
        subprocess.run(
            [
                sys.executable,
                str(SEG_STATS_PY),
                "--seg",
                str(seg_id),
                "--asm",
                str(asm_path),
                "--name",
                name,
                "--out",
                str(out_md),
            ],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        stamps[key] = digest
        save_stamps(stamps)


def main() -> int:
    ap = argparse.ArgumentParser(description="Incremental DSP artifact builder for mc-1r1.")
    ap.add_argument("--force", action="store_true", help="Rebuild all stages unconditionally")
    ap.add_argument("--only", nargs="*", help="Only build/update named semantic targets")
    args = ap.parse_args()

    stamps = load_stamps()
    only = set(args.only) if args.only else None
    if stage_programs(stamps, args.force):
        save_stamps(stamps)
    if stage_disasm(stamps, args.force):
        save_stamps(stamps)
    stage_semantics(stamps, args.force, only)
    save_stamps(stamps)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
