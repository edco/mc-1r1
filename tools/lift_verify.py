#!/usr/bin/env python3
"""Lift-loop rig: compiled kernel words -> op-table kernel -> bit-exact
replay against a family's vendor goldens.

The G9.3 lift loop: hand-written idiomatic Rust kernel (s1cc subset) ->
`tools/build_dsp.py` (s1cc -> dspsched -> asm) emits an instruction-word
stream; this rig decodes that stream into a `LIFT<seg>` op-table kernel,
wires replay tests against every segment golden of the family, and runs
them. Acceptance = bit-exact on all 19 (64 samples each). A parameterized
lift MUST pass all family goldens; a constant-baked copy fails the
param-sensitivity law (goldens differ per segment).

The wired tests use the rig's OUTPUTS-ONLY mode (`replay_outputs`, rung 3a): a lift is
compiled, so s1cc / dspsched / asm own its register allocation, and rung 1 proved those
laws preserve behavior, not the vendor's allocation — the recorded audio-out words are
the acceptance, the `r0..r7` / flag columns are not asserted. The register-pinned mode
(`replay`) stays the law for the transcribed op-table ports (1,521 of them, unchanged).

    # from a word file (space/newline-separated hex):
    python3 tools/lift_verify.py --words build/gtr_amp.words --family 32
    # rig self-test: lift the vendor words of one segment (must pass):
    python3 tools/lift_verify.py --selftest-seg 1054
    # remove the wired lift:
    python3 tools/lift_verify.py --remove 1054
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
import gen_prog_kernel  # noqa: E402

KERNELS = ROOT / "dsp-model" / "kernels"
LIB = ROOT / "dsp-model" / "src" / "lib.rs"
TESTS = ROOT / "dsp-model" / "tests" / "program.rs"
CARGO = ["cargo", "test", "-p", "mc1r1-dsp-model",
         "--target", "x86_64-unknown-linux-gnu", "--test", "program",
         "--", "--nocapture"]


def split_words(words):
    """word stream -> per-instruction word lists (length-header law)."""
    ins, i = [], 0
    while i < len(words):
        n = words[i] & 0x1F
        if n == 0:
            break
        ins.append(words[i:i + n])
        i += n
    return ins


def family_segments(fid):
    reg = json.load(open(ROOT / "docs" / "kernels" / "wavea_rederive.json"))
    return sorted(reg[str(fid)]["segments"])


def install_lift(name, ins):
    text = gen_prog_kernel.transcribe(ins, name)
    mod = name.lower()
    (KERNELS / f"{mod}.rs").write_text(text)
    s = LIB.read_text()
    if f"pub mod {mod}" not in s:
        s += f"pub mod {mod} {{\n    include!(\"../kernels/{mod}.rs\");\n}}\n"
        LIB.write_text(s)


def wire(name, segs):
    t = TESTS.read_text()
    for seg in segs:
        fn = f"golden_{name.lower()}_vs_{seg:04d}"
        if f"fn {fn}(" in t:
            continue
        # a lift is COMPILED: s1cc / dspsched / asm choose the register allocation, and
        # rung 1 proved those laws preserve behavior, not the vendor's allocation, so a
        # lift is accepted on its audio-out words (the outputs-only mode, rung 3a); the
        # register-pinned mode stays the law for transcribed op-table ports.
        t += (f"\n#[test]\nfn {fn}() {{\n"
              f"    replay_outputs(include_str!(\"../golden/seg{seg:04d}.csv\"), "
              f"&mc1r1_dsp_model::{name.lower()}::{name});\n}}\n")
    TESTS.write_text(t)


def remove(mod):
    (KERNELS / f"{mod}.rs").unlink(missing_ok=True)
    s = LIB.read_text()
    s = re.sub(rf"pub mod {mod} \{{\n    include!\(\"\.\./kernels/{mod}\.rs\"\);\n\}}\n", "", s)
    LIB.write_text(s)
    t = TESTS.read_text()
    t = re.sub(rf"\n#\[test\]\nfn golden_{mod}_vs_\d{{4}}\(\) \{{[^}}]*\}}\n", "", t)
    TESTS.write_text(t)


def run_tests(name):
    p = subprocess.run(CARGO + [f"golden_{name.lower()}"],
                       capture_output=True, text=True)
    out = p.stdout + p.stderr
    m = re.search(r"test result: (\w+)\. (\d+) passed; (\d+) failed", out)
    print(m.group(0) if m else out[-2000:])
    for line in out.splitlines():
        if "panicked" in line:
            print(line.strip()[:200])
    return p.returncode


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--words", type=Path)
    ap.add_argument("--family", type=int)
    ap.add_argument("--segs", help="comma list (default: family segments)")
    ap.add_argument("--selftest-seg", type=int)
    ap.add_argument("--remove", type=int)
    a = ap.parse_args()
    if a.remove:
        remove(f"lift{a.remove}")
        print(f"lift{a.remove} removed")
        return
    if a.selftest_seg:
        words = [w for x in gen_prog_kernel.program_insns(a.selftest_seg)
                 for w in x]
        name = f"LIFT{a.selftest_seg}"
        install_lift(name, split_words(words))
        wire(name, [a.selftest_seg])
        sys.exit(run_tests(name))
    if not a.words:
        ap.print_help()
        return
    words = [int(w, 16) for w in re.findall(r"[0-9a-fA-F]{4}",
                                            a.words.read_text())]
    segs = ([int(x) for x in a.segs.split(",")] if a.segs
            else family_segments(a.family))
    name = f"LIFT{segs[0]}"
    install_lift(name, split_words(words))
    wire(name, segs)
    print(f"{name}: {len(words)} words, replay vs {len(segs)} goldens")
    sys.exit(run_tests(name))


if __name__ == "__main__":
    main()
