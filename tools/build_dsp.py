#!/usr/bin/env python3
"""Compile Rust BMC DSP kernels (`mc-1r1/dsp/*.rs`) to Rust microcode tables.

Pipeline:
  1. `rustc --edition 2021 -O --emit=llvm-ir -C panic=abort` -> LLVM IR (.ll)
  2. `s1cc prof` + host range profile (`s1rt.c`) -> `s1cc lower` -> `.s1k` kernel
  3. Map `{P:dpc:k}` -> `DPC4[A000 + k]`, `{S<k>}` -> `DT40` ring, `{OUT}` -> `IOMD0[6020..6021]`
  4. `dspsched.py` (VLIW bundler) -> `asm.py` (BMC halfword encoder)
  5. Emit `mc-1r1/core1/src/dsp_gen.rs`
"""

import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent          # mc-1r1/
REPO = ROOT.parent                                     # repo root
REVENG = REPO / "external" / "roland-plugout-reveng"
S1CC_DIR = REVENG / "sdk" / "s1cc"
S1CC_BIN = S1CC_DIR / "build" / "s1cc"
ASM_DIR = REVENG / "asm"

DSP_SRC = ROOT / "dsp" / "poly4_saw.rs"
OUT_RS = ROOT / "core1" / "src" / "dsp_gen.rs"
BUILD_DIR = ROOT / "target" / "dsp" / "poly4_saw"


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


DPC_SHIM_C = """\
#include "s1dsp.h"
S1_PARAM(dpc, 0, 8) {
    float t = (float)knob * (1.0f / 255.0f);
    for (int v = 0; v < 4; ++v) {
        /* Span up to 1.0 so s1cc keeps unity DPC4 scale (s = 1.0, exact IEEE-754 values). */
        out[v * 2]     = 0.004f + 0.996f * t;
        out[v * 2 + 1] = 0.25f * t;
    }
}
"""


def is_up_to_date():
    if not OUT_RS.exists():
        return False
    out_mtime = OUT_RS.stat().st_mtime
    for dep in (DSP_SRC, Path(__file__)):
        if dep.stat().st_mtime > out_mtime:
            return False
    return True


def compile_poly4_saw():
    ensure_s1cc()
    BUILD_DIR.mkdir(parents=True, exist_ok=True)
    clang = find_llvm_tool("clang")
    llvm_link = find_llvm_tool("llvm-link")

    rust_ll = BUILD_DIR / "rust.ll"
    shim_c = BUILD_DIR / "dpc_shim.c"
    shim_ll = BUILD_DIR / "dpc_shim.ll"
    linked_ll = BUILD_DIR / "linked.ll"
    prof_ll = BUILD_DIR / "prof.ll"
    ref_bin = BUILD_DIR / "ref"
    prof_bin = BUILD_DIR / "prof"
    tables_txt = BUILD_DIR / "tables.txt"
    profile_txt = BUILD_DIR / "profile.txt"
    sweep_txt = BUILD_DIR / "sweep.txt"
    kernel_s1k = BUILD_DIR / "voice.s1k"
    report_txt = BUILD_DIR / "report.txt"

    # 1. Rust -> LLVM IR (scalar, no panics, no AVX vectorization)
    run([
        "rustc",
        "--edition", "2021",
        "-O",
        "--emit=llvm-ir",
        "-C", "panic=abort",
        "-C", "target-feature=-avx,-avx2",
        str(DSP_SRC),
        "-o", str(rust_ll),
    ])

    # Normalize LLVM 20+ parameter attributes (`captures(...)`, `initializes(...)`)
    # so LLVM 19's IR reader (`s1cc` / `clang-19` / `llvm-link-19`) parses rustc's `.ll` cleanly.
    ir_txt = rust_ll.read_text()
    ir_txt = re.sub(r"\bcaptures\([^)]*\)\s*", "", ir_txt)
    ir_txt = re.sub(r"\binitializes\(\([^)]*\)\)\s*", "", ir_txt)
    rust_ll.write_text(ir_txt)

    # Compile & link the tiny s1_param_desc_dpc profiling shim
    shim_c.write_text(DPC_SHIM_C)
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

    # 3. Map s1cc placeholders to MC-101 DSP4 standalone addresses
    body = []
    in_dsp = False
    for raw in kernel_s1k.read_text().splitlines():
        if raw.startswith(".param dpc "):
            parts = raw.split()
            scale = float(parts[3])
            if abs(scale - 1.0) > 1e-6:
                raise RuntimeError(
                    f"expected unity DPC4 scale (1.0) in .s1k, got {raw!r}; "
                    f"ensure DPC_SHIM_C spans up to 1.0"
                )
            continue
        if raw.startswith(".dsp "):
            in_dsp = True
            continue
        if raw.startswith(".end"):
            in_dsp = False
            continue
        if not in_dsp:
            continue
        line = re.sub(
            r"\{P:dpc:(\d+)\}",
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
        if "{OUT}" in line:
            body.append(line.replace("{OUT}", "6020"))
            body.append(line.replace("{OUT}", "6021"))
        else:
            body.append(line)

    # Check no unresolved s1cc placeholders remain
    for line in body:
        if "{" in line or "}" in line:
            raise RuntimeError(f"unresolved s1cc placeholder in lowered line: {line}")

    # 4. Schedule VLIW bundles & assemble to BMC halfwords
    sys.path.insert(0, str(ASM_DIR))
    import asm as bmc_asm
    import dspsched
    import isa as bmc_isa

    sched_lines = dspsched.schedule(body)
    prog_txt = "\n".join(sched_lines) + "\nend\n"
    (BUILD_DIR / "poly4_saw.sched.s").write_text(prog_txt)

    tbl = bmc_isa.Table(json.loads(Path(bmc_isa.DEFAULT).read_text()))
    words = list(bmc_asm.assemble(prog_txt, tbl).words)

    # 5. Emit Rust source module
    rows = []
    for i in range(0, len(words), 12):
        chunk = ", ".join(f"0x{w:04X}" for w in words[i : i + 12])
        rows.append(f"    {chunk},")
    body_rs = "\n".join(rows)

    OUT_RS.write_text(
        f"// @generated by `mc-1r1/tools/build_dsp.py` from `mc-1r1/dsp/poly4_saw.rs`.\n"
        f"// Do not edit manually; run `make -C mc-1r1` or `python3 mc-1r1/tools/build_dsp.py`.\n\n"
        f"/// Clean-room 4-voice polyphonic sawtooth oscillator compiled from Rust (`dsp/poly4_saw.rs`)\n"
        f"/// via `rustc --emit=llvm-ir` -> `s1cc` -> `dspsched.py` -> `asm.py`.\n"
        f"/// ({len(sched_lines)} VLIW instructions, {len(words)} halfwords = {len(words) * 2} bytes)\n"
        f"///\n"
        f"/// Live `DPC4` IEEE-754 parameter map (`0x4112_4000`, ISA `A000..A007`):\n"
        f"/// - `DPC4[2 * v]`     = voice `v` phase step (`2.0 * freq_hz / 44_100.0`)\n"
        f"/// - `DPC4[2 * v + 1]` = voice `v` gain (`0.0` = mute, `0.0..=0.25`)\n"
        f"pub const POLY4_SAW_MICROCODE: [u16; {len(words)}] = [\n"
        f"{body_rs}\n"
        f"];\n"
    )
    print(
        f"  [dsp] compiled dsp/poly4_saw.rs -> core1/src/dsp_gen.rs "
        f"({len(sched_lines)} VLIW insns, {len(words)} halfwords / {len(words) * 2} B)"
    )


def main():
    force = "--force" in sys.argv[1:]
    if not force and is_up_to_date():
        print("  [dsp] core1/src/dsp_gen.rs is up to date")
        return
    compile_poly4_saw()


if __name__ == "__main__":
    main()
