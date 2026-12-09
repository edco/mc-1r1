#!/usr/bin/env python3
"""Lift-ladder Rung 3 driver: the type-32 (Guitar Amp Simulator) kernel, compiled
per instance through the real pipeline, replayed against the 19 family goldens.

    python3 tools/lift32_gtr_amp.py --walls                 # construct/wall inventory (no compile)
    python3 tools/lift32_gtr_amp.py [--src dsp/gtr_amp_sim.rs] [--inst 0]
    python3 tools/lift32_gtr_amp.py --accept                # compile 19 + replay 19 + remove
    python3 tools/lift32_gtr_amp.py --remove

Every instance bakes its own window bases (the VERIFIED law, docs/kernels/lift32_contract.json):
param window `0xc1f4 + 0x14*i`, state window `0x0080 + 0x64*i`, bank-1 cells `0x2030 + 4*i`
(inputs MI0/MI1, outputs MO0/MO1 = the `{OUT}` pair). The schedule uses the MC-101 packing law
(4 ops / 6 transfers, asm/dspresched.py), and s1cc runs with `--no-fold-branches` so the
vendor's cmp/cond/setflags gating structure survives lowering.

Acceptance is the rig's law (tools/lift_verify.py): the compiled word stream is decoded into a
`LIFT<seg>` op-table kernel and replayed bit-exact (audio + state cells + r0..r7 + flags, every
sample) against the segment golden. `--walls` prints the constructs of the vendor program and,
for each state cell, the scale s1cc's state-representation law (sdk/s1cc/src/lower.cpp:1936,
`p2ceil(max|range|)`) would pick from the golden's recorded range: only scale 1.0 keeps a raw
window cell, so any cell with max|v| > 1 is a lowering wall for the raw-cell law.
"""
import argparse
import math
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
import build_dsp  # noqa: E402
import gen_prog_kernel  # noqa: E402

OUTDIR = ROOT / "build" / "lift32-gtramp"
SEG0 = 1054
NSEG = 19
GOLDEN = ROOT / "dsp-model" / "golden"
LAW = dict(param_base=0xC1F4, param_stride=0x14,
           state_base=0x0080, state_stride=0x64,
           misc_base=0x2030, misc_stride=4)


def spec_for(inst: int, src: Path) -> build_dsp.KernelSpec:
    return build_dsp.KernelSpec(
        id=32, name=f"gtr_amp_{inst}", src=src, const_name=f"GTR_AMP_{inst}",
        role="Fx", chan=5, dpc_count=20, doc=f"lift32 instance {inst} (SEG_{SEG0 + inst})",
        inst=inst, max_ops=4, max_xfer=6, bad_forms=False, fold_branches=False, **LAW,
    )


def cell_ranges(seg: int = SEG0) -> dict[str, float]:
    """max |value| per recorded data cell of the golden (seed + all samples)."""
    rows = (GOLDEN / f"seg{seg:04d}.csv").read_text().splitlines()
    cols = rows[0].split(",")
    m: dict[str, float] = {}
    for line in rows[1:]:
        for c, x in zip(cols[1:], line.split(",")[1:]):
            if c[0] in "so":
                v = abs(float(x))
                if v > m.get(c, 0.0):
                    m[c] = v
    return m


def walls() -> int:
    """The construct inventory that decides rung 3's reach: state-cell scales (the
    raw-cell law), the vendor word classes the disassembler keeps verbatim, and the
    gate structure the stream carries."""
    rng = cell_ranges()
    raw = [c for c, m in rng.items() if m > 1.0]
    print(f"state/window cells recorded in golden seg{SEG0}: {len(rng)}")
    print(f"  scale 1.0 (raw cell, s1cc law p2ceil(max|v|)): {len(rng) - len(raw)}")
    print(f"  scale > 1.0 (scaled cell, window law broken):  {len(raw)}")
    worst = sorted(raw, key=lambda c: -rng[c])[:6]
    for c in worst:
        print(f"    {c}: max|v| = {rng[c]:.4f} -> s1cc scale {2 ** math.ceil(math.log2(max(rng[c], 1.0))):.0f}")

    words = [w for x in gen_prog_kernel.program_insns(SEG0) for w in x]
    from collections import Counter
    import chain, dspcomp  # noqa: E402
    pl = dspcomp.decode_program(chain.Program(words, "S", strict=False))
    kinds = Counter()
    conds = 0
    for ops, cs in pl:
        for o in ops:
            kinds[f"k{o['kind']}"] += 1
        conds += len(cs)
    print(f"vendor structure: {len(pl)} instructions, units {dict(sorted(kinds.items()))}, {conds} conds")

    import disasm, isa  # noqa: E402  (gen_prog_kernel put the reveng asm/emu paths on sys.path)
    lst, rep = disasm.program(words, isa.Table.load(), "vendor")
    cls = [l for l in lst.splitlines() if l.startswith(".class")]
    raws = [l for l in lst.splitlines() if l.startswith("raw ")]
    print(f"undecoded word classes: {rep['raw']} instructions kept verbatim "
          f"({sorted(set(cls))}); {len(raws)} raw bodies")
    for l in raws[:3]:
        print("   ", l.split(";")[0].strip())
    return 0


def compile_insts(insts, src: Path):
    if not src.exists():
        print(f"{src}: no kernel source (rung 3 authoring is blocked by the walls "
              f"of --walls); nothing to compile")
        return []
    out = []
    for i in insts:
        spec = spec_for(i, src)
        try:
            words, insns, crc = build_dsp.compile_spec(spec)
        except RuntimeError as e:
            print(f"  inst {i}: s1cc wall -> {e}")
            out.append(None)
            continue
        p = OUTDIR / f"seg{SEG0 + i}.words"
        build_dsp.write_words(p, words)
        print(f"  inst {i}: {insns} VLIW insns, {len(words)} words, crc=0x{crc:08X} -> {p.relative_to(ROOT)}")
        out.append(p)
    return out


def accept(insts, src: Path) -> int:
    paths = compile_insts(insts, src)
    if not paths:
        return 1
    rc = 0
    for i, p in zip(insts, paths):
        if p is None:
            rc = 1
            continue
        seg = SEG0 + i
        r = subprocess.run([sys.executable, str(HERE / "lift_verify.py"),
                            "--words", str(p), "--segs", str(seg)], cwd=ROOT)
        rc |= r.returncode
        subprocess.run([sys.executable, str(HERE / "lift_verify.py"), "--remove", str(seg)], cwd=ROOT)
    return rc


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", type=Path, default=ROOT / "dsp" / "gtr_amp_sim.rs")
    ap.add_argument("--inst", type=int)
    ap.add_argument("--accept", action="store_true")
    ap.add_argument("--walls", action="store_true")
    ap.add_argument("--remove", action="store_true")
    a = ap.parse_args()
    if a.walls:
        sys.exit(walls())
    insts = range(NSEG) if a.accept else ([a.inst] if a.inst is not None else [0])
    if a.remove:
        for i in insts:
            subprocess.run([sys.executable, str(HERE / "lift_verify.py"),
                            "--remove", str(SEG0 + i)], cwd=ROOT)
        return
    if a.accept:
        sys.exit(accept(list(insts), a.src))
    compile_insts(list(insts), a.src)


if __name__ == "__main__":
    main()
