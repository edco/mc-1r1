#!/usr/bin/env python3
"""
Compile MC-1R1 Rust DSP kernels (`mc-1r1/dsp/*.rs`) to BMC VLIW microcode via `s1cc`,
`dspsched.py`, and `asm.py`, and emit `mc-1r1/core1/src/dsp_gen.rs`.

Pipeline:
  1. `rustc --edition 2021 -O --emit=llvm-ir` -> `<kernel>.ll`
  2. Link with minimal `s1_param_desc_dpc` C shim (unity scale 1.0)
  3. `s1cc prof` + host profile/tables/sweep + `s1cc lower` -> `<kernel>.s1k`
  4. Map `{P:dpc:N}` -> `A00N`, `{S0}` -> `0000`, `{OUT}` -> `6020`/`6021`
  5. `dspsched.py` -> `asm.py` -> halfword `[u16]` array
  6. Enforce per-channel program RAM capacity (`<= 0x4000` halfwords)
  7. Emit `core1/src/dsp_gen.rs` (`POLY4_SAW_MICROCODE` + per-kernel arrays + `DSP_KERNEL_BINARIES`)
"""

import json
import re
import shutil
import subprocess
import sys
import zlib
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent          # mc-1r1/
REPO = ROOT.parent                                     # repo root
REVENG = REPO / "roland-plugout-reveng"
S1CC_DIR = REVENG / "sdk" / "s1cc"
S1CC_BIN = S1CC_DIR / "build" / "s1cc"
ASM_DIR = REVENG / "asm"

OUT_RS = ROOT / "core1" / "src" / "dsp_gen.rs"
BUILD_ROOT = ROOT / "target" / "dsp"
MAX_HALFWORD_CAPACITY = 0x4000


@dataclass(frozen=True)
class KernelSpec:
    id: int
    name: str
    src: Path
    const_name: str
    role: str
    chan: int
    dpc_count: int
    doc: str


KERNEL_MANIFEST: tuple[KernelSpec, ...] = (
    KernelSpec(
        id=0,
        name="poly4_saw",
        src=ROOT / "dsp" / "poly4_saw.rs",
        const_name="POLY4_SAW_MICROCODE",
        role="Mix",
        chan=4,
        dpc_count=8,
        doc="4-voice polyphonic sawtooth oscillator (`DPC4[0..7]`)",
    ),
    KernelSpec(
        id=1,
        name="dsp0_osc",
        src=ROOT / "dsp" / "dsp0_osc.rs",
        const_name="DSP0_OSC_MICROCODE",
        role="Osc",
        chan=0,
        dpc_count=32,
        doc="VA / SuperSAW / Noise oscillator (`DPC0[0..31]`)",
    ),
    KernelSpec(
        id=2,
        name="dsp2_filt",
        src=ROOT / "dsp" / "dsp2_filt.rs",
        const_name="DSP2_FILT_MICROCODE",
        role="Filter",
        chan=2,
        dpc_count=32,
        doc="ZDF-SVF filter bank (`DPC2[0..31]`)",
    ),
    KernelSpec(
        id=3,
        name="dsp4_mix",
        src=ROOT / "dsp" / "dsp4_mix.rs",
        const_name="DSP4_MIX_MICROCODE",
        role="Mix",
        chan=4,
        dpc_count=32,
        doc="Per-track stereo mixer & send sum (`DPC4[0..31]`)",
    ),
    KernelSpec(
        id=4,
        name="fx_thru",
        src=ROOT / "dsp" / "fx_thru.rs",
        const_name="FX_THRU_MICROCODE",
        role="Fx",
        chan=5,
        dpc_count=2,
        doc="MFX thru / gain kernel (`DPC5[0..1]`)",
    ),
    KernelSpec(
        id=5,
        name="master_bus",
        src=ROOT / "dsp" / "master_bus.rs",
        const_name="MASTER_BUS_MICROCODE",
        role="MasterBus",
        chan=5,
        dpc_count=16,
        doc="Master bus limiter & USB/PC-IN/MetPos mix (`DPC5[0..15]`)",
    ),
)


def run(cmd, **kwargs):
    res = subprocess.run(cmd, **kwargs)
    if res.returncode != 0:
        raise RuntimeError(f"command failed ({res.returncode}): {' '.join(map(str, cmd))}")
    return res


def ensure_s1cc():
    if S1CC_BIN.exists():
        return
    print("  [dsp] building s1cc (LLVM 19)...")
    run(["make", "-s", "-C", str(S1CC_DIR), "build/s1cc"])


def find_llvm_tool(name):
    for cand in (f"{name}-19", f"/usr/lib/llvm-19/bin/{name}", name):
        if shutil.which(cand):
            return cand
    raise RuntimeError(f"{name}-19 (or {name}) not found in PATH")


def make_dpc_shim(dpc_count: int) -> str:
    return f"""\
#include "s1dsp.h"
S1_PARAM(dpc, 0, {dpc_count}) {{
    float t = (float)knob * (1.0f / 255.0f);
    for (int i = 0; i < {dpc_count}; ++i) {{
        /* Span [-1.0, 1.0] with alternating polarity so s1cc exercises +/- branches cleanly. */
        float v = -1.0f + 2.0f * t;
        out[i] = (i & 1) ? -v : v;
    }}
}}
"""


def is_up_to_date():
    if not OUT_RS.exists():
        return False
    out_mtime = OUT_RS.stat().st_mtime
    deps = [Path(__file__)] + [spec.src for spec in KERNEL_MANIFEST]
    for dep in deps:
        if not dep.exists() or dep.stat().st_mtime > out_mtime:
            return False
    return True


def compile_kernel(spec: KernelSpec, clang: str, llvm_link: str, tbl, bmc_asm, dspsched):
    build_dir = BUILD_ROOT / spec.name
    build_dir.mkdir(parents=True, exist_ok=True)

    rust_ll = build_dir / "rust.ll"
    shim_c = build_dir / "dpc_shim.c"
    shim_ll = build_dir / "dpc_shim.ll"
    linked_ll = build_dir / "linked.ll"
    prof_ll = build_dir / "prof.ll"
    ref_bin = build_dir / "ref"
    prof_bin = build_dir / "prof"
    tables_txt = build_dir / "tables.txt"
    profile_txt = build_dir / "profile.txt"
    sweep_txt = build_dir / "sweep.txt"
    kernel_s1k = build_dir / f"{spec.name}.s1k"
    report_txt = build_dir / "report.txt"

    # 1. Rust -> LLVM IR (scalar, no panics, no AVX vectorization)
    run([
        "rustc",
        "--edition", "2021",
        "-O",
        "--emit=llvm-ir",
        "-C", "panic=abort",
        "-C", "target-feature=-avx,-avx2",
        "-C", "llvm-args=-vectorize-slp=false",
        str(spec.src),
        "-o", str(rust_ll),
    ])

    # Normalize LLVM 20+ attributes so LLVM 19's IR reader parses rustc's .ll cleanly.
    ir_txt = rust_ll.read_text()
    ir_txt = re.sub(r"\bcaptures\([^)]*\)\s*", "", ir_txt)
    ir_txt = re.sub(r"\binitializes\(\([^)]*\)\)\s*", "", ir_txt)
    ir_txt = re.sub(r"\bnocreateundeforpoison\s*", "", ir_txt)
    rust_ll.write_text(ir_txt)

    # Compile & link the s1_param_desc_dpc profiling shim
    shim_c.write_text(make_dpc_shim(spec.dpc_count))
    run([
        clang, "-O2", "-S", "-emit-llvm", "-w",
        "-I", str(S1CC_DIR / "include"),
        str(shim_c), "-o", str(shim_ll),
    ])
    run([llvm_link, "-S", str(rust_ll), str(shim_ll), "-o", str(linked_ll)])

    # 2. s1cc range profiling + lowering
    run([str(S1CC_BIN), "prof", str(linked_ll), "-o", str(prof_ll)])
    s1rt_c = S1CC_DIR / "runtime" / "s1rt.c"
    run([clang, "-O1", "-w", str(linked_ll), str(s1rt_c), "-lm", "-o", str(ref_bin)])
    run([clang, "-O1", "-w", str(prof_ll), str(s1rt_c), "-lm", "-o", str(prof_bin)])
    run([str(ref_bin), "tables", str(tables_txt)])
    run([str(prof_bin), "prof", str(profile_txt)])
    run([str(prof_bin), "sweep", str(sweep_txt)])
    run([
        str(S1CC_BIN), "lower", str(linked_ll),
        "--profile", str(profile_txt),
        "--tables", str(tables_txt),
        "--sweep", str(sweep_txt),
        "-o", str(kernel_s1k),
        "--report", str(report_txt),
        "--regs", "0,1,2,3,4,5,6,7",
    ])

    # 3. Map s1cc placeholders to MC-101 BMC standalone addresses
    body = []
    in_dsp = False
    for raw in kernel_s1k.read_text().splitlines():
        if raw.startswith(".param dpc "):
            parts = raw.split()
            scale = float(parts[3])
            if abs(scale - 1.0) > 1e-6:
                raise RuntimeError(
                    f"{spec.name}: expected unity DPC scale (1.0) in .s1k, got {raw!r}"
                )
            continue
        if raw.startswith(".dsp "):
            in_dsp = True
            continue
        if raw.startswith(".end"):
            in_dsp = False
            continue
        if not in_dsp or raw.startswith(".scratch "):
            continue
        line = re.sub(
            r"\{P:dpc(?:~\d+)?:(\d+)\}",
            lambda m: f"{0xA000 + int(m.group(1)):04x}",
            raw,
        )
        line = re.sub(
            r"\{S(\d+)\+1\}",
            lambda m: f"{int(m.group(1)) * 2 + 1:04x}",
            line,
        )
        line = re.sub(
            r"\{S(\d+)\}",
            lambda m: f"{int(m.group(1)) * 2:04x}",
            line,
        )
        line = re.sub(
            r"\{T(\d+)\}",
            lambda m: f"{0x0200 + int(m.group(1)):04x}",
            line,
        )
        if "{OUT}" in line:
            body.append(line.replace("{OUT}", "6020"))
            body.append(line.replace("{OUT}", "6021"))
        else:
            body.append(line)

    for line in body:
        if "{" in line or "}" in line:
            raise RuntimeError(f"{spec.name}: unresolved s1cc placeholder in lowered line: {line}")

    # 4. Schedule VLIW bundles & assemble to BMC halfwords
    sched_lines = dspsched.schedule(body)
    prog_txt = "\n".join(sched_lines) + "\nend\n"
    (build_dir / f"{spec.name}.sched.s").write_text(prog_txt)
    words = list(bmc_asm.assemble(prog_txt, tbl).words)

    if len(words) > MAX_HALFWORD_CAPACITY:
        raise RuntimeError(
            f"{spec.name}: halfword count {len(words)} exceeds channel capacity {MAX_HALFWORD_CAPACITY}"
        )

    raw_bytes = b"".join(w.to_bytes(2, "little") for w in words)
    crc32 = zlib.crc32(raw_bytes) & 0xFFFF_FFFF

    print(
        f"  [dsp] compiled {spec.src.relative_to(ROOT)} -> "
        f"{len(sched_lines)} VLIW insns, {len(words)} halfwords ({len(words) * 2} B), crc=0x{crc32:08X}"
    )
    return words, len(sched_lines), crc32


def compile_all():
    ensure_s1cc()
    clang = find_llvm_tool("clang")
    llvm_link = find_llvm_tool("llvm-link")

    sys.path.insert(0, str(ASM_DIR))
    import asm as bmc_asm
    import dspsched
    import isa as bmc_isa

    tbl = bmc_isa.Table(json.loads(Path(bmc_isa.DEFAULT).read_text()))

    compiled = []
    for spec in KERNEL_MANIFEST:
        words, insns, crc32 = compile_kernel(spec, clang, llvm_link, tbl, bmc_asm, dspsched)
        compiled.append((spec, words, insns, crc32))

    parts = [
        "// @generated by `mc-1r1/tools/build_dsp.py` from `mc-1r1/dsp/*.rs`.\n"
        "// Do not edit manually; run `make -C mc-1r1` or `python3 mc-1r1/tools/build_dsp.py`.\n\n"
        "use mc1r1_shared::dsp_prog::{DspProgEntry, DspRole};\n\n"
        "/// Compiled DSP kernel binary descriptor.\n"
        "#[derive(Clone, Copy)]\n"
        "pub struct DspKernelBinary {\n"
        "    pub entry: DspProgEntry,\n"
        "    pub words: &'static [u16],\n"
        "}\n\n"
    ]

    for spec, words, insns, _crc32 in compiled:
        rows = []
        for i in range(0, len(words), 12):
            chunk = ", ".join(f"0x{w:04X}" for w in words[i : i + 12])
            rows.append(f"    {chunk},")
        body_rs = "\n".join(rows)
        parts.append(
            f"/// {spec.doc} ({insns} VLIW instructions, {len(words)} halfwords = {len(words) * 2} bytes)\n"
            f"pub const {spec.const_name}: [u16; {len(words)}] = [\n"
            f"{body_rs}\n"
            f"];\n\n"
        )

    parts.append(
        f"pub const DSP_KERNEL_BINARIES: [DspKernelBinary; {len(compiled)}] = [\n"
    )
    for spec, words, _insns, crc32 in compiled:
        parts.append(
            f"    DspKernelBinary {{\n"
            f"        entry: DspProgEntry {{\n"
            f"            id: {spec.id},\n"
            f"            role: DspRole::{spec.role},\n"
            f"            chan: {spec.chan},\n"
            f"            word_offset: 0,\n"
            f"            word_len: {len(words)},\n"
            f"            cpu_permille: 50,\n"
            f"            crc32: 0x{crc32:08X},\n"
            f"        }},\n"
            f"        words: &{spec.const_name},\n"
            f"    }},\n"
        )
    parts.append("];\n")

    OUT_RS.write_text("".join(parts))
    print(f"  [dsp] wrote {OUT_RS.relative_to(ROOT)} ({len(compiled)} kernels)")


def main():
    force = "--force" in sys.argv[1:]
    if not force and is_up_to_date():
        print("  [dsp] core1/src/dsp_gen.rs is up to date")
        return
    compile_all()


if __name__ == "__main__":
    main()
