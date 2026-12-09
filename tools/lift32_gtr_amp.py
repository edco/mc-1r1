#!/usr/bin/env python3
"""Lift-ladder Rung 3 driver: the type-32 (Guitar Amp Simulator) kernel, compiled
per instance through the real pipeline, replayed against the 19 family goldens.

    python3 tools/lift32_gtr_amp.py --walls                 # construct/wall inventory (no compile)
    python3 tools/lift32_gtr_amp.py --rawcells              # state-window cells: names and words to carry
    python3 tools/lift32_gtr_amp.py --smoke                 # glue selftest (window law on a listing)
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
per window, the scale s1cc's state-representation law (sdk/s1cc/src/lower.cpp, `p2ceil(max|range|)`)
would pick from the golden's recorded range: the state-window cells are legal RAW cells now
(s1cc `--raw-state`, rung 3b, reveng §7.1: scale 1, bare transfers), so only the param-window and
bank-1 cells keep their scale-law walls. `--rawcells` lists the state-window cells with the
`S<k>` names a kernel must give them and the values it must carry bit-exact.
"""
import argparse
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
        inst=inst, max_ops=4, max_xfer=6, bad_forms=False, fold_branches=False,
        raw_states=("S",), **LAW,  # every named window scalar (S<k>) is a RAW cell: rung 3b
    )


def window_of(col: str) -> str | None:
    """golden column -> the lift32 window its address belongs to (instance 0)."""
    a = int(col[1:], 16)
    if 0x0080 <= a <= 0x0093:
        return "state"
    if 0xC1F4 <= a <= 0xC207:
        return "param"
    if 0x2030 <= a <= 0x2033:
        return "bank-1"
    return None


def cell_ranges(seg: int = SEG0) -> dict[str, float]:
    """max |value| per recorded data cell of the golden (seed + all samples)."""
    rows = (GOLDEN / f"seg{seg:04d}.csv").read_text().splitlines()
    cols = rows[0].split(",")
    m: dict[str, float] = {c: 0.0 for c in cols[1:] if c[0] in "so"}   # every cell counts, zeros too
    for line in rows[1:]:
        for c, x in zip(cols[1:], line.split(",")[1:]):
            if c in m:
                v = abs(float(x))
                if v > m[c]:
                    m[c] = v
    return m


def walls() -> int:
    """The construct inventory that decides rung 3's reach: window-cell scales (the raw-cell
    law per window), the vendor word classes the disassembler keeps verbatim, and the gate
    structure the stream carries."""
    rng = cell_ranges()
    per: dict[str, list[str]] = {"state": [], "param": [], "bank-1": []}
    other = []
    for c in rng:
        w = window_of(c)
        (per[w] if w else other).append(c)
    print(f"window census of golden seg{SEG0} (instance 0, recorded cells):")
    for w, cols in per.items():
        over = [c for c in cols if rng[c] > 1.0]
        mx = max((rng[c] for c in cols), default=0.0)
        raw_law = w in ("state", "bank-1")     # statics of the kernel: the raw-cell law (3b)
        verdict = (f"{len(over)} scale walls: the cell is read raw and s1cc scales it "
                   f"(p2ceil > 1): the param window law (3c)" if not raw_law else
                   ("0 scale walls: s1cc --raw-state (rung 3b): scale 1, bare transfers, "
                    "the |v| >= 512 band round-trips" if over else
                    "0 scale walls: every cell sits at scale 1 as it is"))
        print(f"  {w:7s} window: {len(cols):3d} cells, {len(over):3d} with max|v| > 1, max {mx:.6f}")
        print(f"          {verdict}")
    print(f"  data cells outside the windows: {len(other)} (program memory, not window law)")
    for c in sorted(per["state"], key=lambda c: -rng[c])[:4]:
        print(f"    state {c}: max|v| = {rng[c]:.17g}")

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


def rawcells(seg: int = SEG0) -> int:
    """What a GtrAmp kernel must name and carry: every recorded cell of the state window,
    as the `S<offset>` scalar the lift law maps it to, with the largest grid word seen."""
    rng = cell_ranges(seg)
    cells = sorted((int(c[1:], 16) for c in rng if window_of(c) == "state"))
    print(f"state window of seg{seg:04d}: {len(cells)} recorded cells (kernel statics, s1cc --raw-state):")
    mx = 0.0
    for a in cells:
        col = f"s{a:04x}" if f"s{a:04x}" in rng else f"o{a:04x}"
        v = rng[col]
        mx = max(mx, v)
        print(f"    S{a - 0x0080} (0x{a:04x}): max|v| = {v:.17g}")
    print(f"largest word: {mx:.17g} (RAW band: the |v| >= 512 words are not quantized; "
          f"a scaled cell could not carry them)")
    return 0


SMOKE_SRC = """//! Rung 3 glue selftest (generated by tools/lift32_gtr_amp.py --smoke; not shipped).
//! Named state scalars in the scale-1.0 band, param cell, input/output cells: the
//! per-instance window law is checked on the compiled listing.
#![no_std]
#![crate_type = "lib"]

extern "C" {
    static s1_param_desc_dpc: u8;
    fn s1_wrap(x: f32) -> f32;
    fn s1_param_get(desc: *const u8, idx: i32) -> f32;
}

#[inline(always)]
fn dpc(slot: i32) -> f32 {
    unsafe { s1_param_get(&s1_param_desc_dpc, slot) }
}

static mut S0: f32 = 0.0;
static mut S7: f32 = 0.0;
static mut MI0: f32 = 0.0;
static mut MI1: f32 = 0.0;
static mut MO0: f32 = 0.0;

#[no_mangle]
pub unsafe extern "C" fn s1_dsp_a() -> f32 {
    let p = dpc(1);
    let a = s1_wrap(MI0 + MI1);
    let m = s1_wrap(S0 * p);
    if m < S7 {
        S0 = m;
    } else {
        S0 = s1_wrap(m + a);
    }
    S7 = s1_wrap(S7 + 0.25);
    MO0 = s1_wrap(S0 + S7);
    MO0
}
"""


def smoke(inst: int = 3) -> int:
    """Compile the selftest kernel for one instance and check the window law on the
    scheduled listing: param cell, named state cells and the output cell."""
    OUTDIR.mkdir(parents=True, exist_ok=True)
    src = OUTDIR / "lift32_glue_smoke.rs"
    src.write_text(SMOKE_SRC)
    spec = spec_for(inst, src)
    words, insns, _crc = build_dsp.compile_spec(spec)
    sched = (build_dsp.BUILD_ROOT / spec.name / f"{spec.name}.sched.s").read_text()
    want = {
        "param": f"{LAW['param_base'] + LAW['param_stride'] * inst + 1:04x}",
        "state S0": f"{LAW['state_base'] + LAW['state_stride'] * inst:04x}",
        "state S7": f"{LAW['state_base'] + LAW['state_stride'] * inst + 7:04x}",
    }
    bad = [k for k, a in want.items() if f"[{a}]" not in sched]
    # the bank-1 input law is a mapping-level law (read-only statics can be folded
    # away by -O, so the listing does not always show them): check the function.
    cells = {
        "MI0": LAW["misc_base"] + LAW["misc_stride"] * inst,
        "MI1": LAW["misc_base"] + LAW["misc_stride"] * inst + 1,
        "MO0": LAW["misc_base"] + LAW["misc_stride"] * inst + 2,
        "MO1": LAW["misc_base"] + LAW["misc_stride"] * inst + 3,
    }
    for name, addr in cells.items():
        got = build_dsp.lift_window_addr(name, 0, spec)
        if got != addr:
            bad.append(f"{name} mapped to {got:#06x}, want {addr:#06x}")
    if f"[{cells['MO0']:04x}]" not in sched:
        bad.append(f"output cell {cells['MO0']:04x} missing in scheduled listing")
    build_dsp.write_words(OUTDIR / f"smoke{inst}.words", words)
    print(f"glue smoke inst {inst}: {insns} insns, {len(words)} words; "
          f"window cells {', '.join(f'{k}={v}' for k, v in want.items())}, "
          f"bank-1 {', '.join(f'{k}={a:04x}' for k, a in cells.items())}")
    if bad:
        print(f"  MISSING in scheduled listing: {bad}")
        return 1
    print("GLUE SELFTEST: PASS")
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
    ap.add_argument("--rawcells", action="store_true")
    ap.add_argument("--smoke", action="store_true")
    ap.add_argument("--remove", action="store_true")
    a = ap.parse_args()
    if a.walls:
        sys.exit(walls())
    if a.rawcells:
        sys.exit(rawcells())
    if a.smoke:
        sys.exit(smoke(a.inst if a.inst is not None else 3))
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
