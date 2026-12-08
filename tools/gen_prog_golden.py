#!/usr/bin/env python3
"""Program-level golden vectors for mc-1r1/dsp-model (G9.3 kernel ports).

Runs a vendor kernel program (KPROG_NNN, sdram1.bin) on the device-verified
C core (dspref.Machine: flat memory, program runs + end_sample), seeds every
data address the program reads-but-never-writes with RAW-grid values, drives
the audio windows (0x2000..0x2400) with an impulse + grid noise, and records
the full written state per sample. Row 0 is the seed state (t=-1: inputs,
outputs, registers, flags, hidden), rows 1.. are samples 0..N-1.

Values stay on the RAW grid (inputs grid, outputs are quantized registers),
so a bit-exact rational model can replay the stream.

    python3 gen_prog_golden.py KNUM OUTDIR [NSAMPLES]
"""
import sys, os, json, array, random, re

RPR = "/home/ecoffey/dev/reverse-engineering/mc101/roland-plugout-reveng"
EMU = RPR + "/examples/from_scratch"
sys.path.insert(0, EMU + "/emu")
sys.path.insert(0, EMU + "/re")
sys.path.insert(0, RPR + "/asm")
import dspref, disasm, isa, dspnum, chain, dspcomp

TABLE = isa.Table.load()
SDRAM = "/home/ecoffey/dev/reverse-engineering/mc101/mc-101-re/vendor/mc101_sys_v182/extracts/RPG69_C1A/sdram1.bin"
PROGRAMS = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                        "dsp-model", "kernels", "programs.json")


def program_insns(knum):
    """the instruction stream of KPROG_KNUM inside its catalog window:
    header word & 0x1F = instruction length; stop at a length-0 header (data
    tail) or when the next instruction would extend past the window (the
    stream chains into the neighbouring program's words - a shared tail,
    probe-bound; the rig runs the clean window)."""
    raw = open(SDRAM, "rb").read()
    IMG, VMA = 0x20, 0x61000000
    n4 = (len(raw) - IMG) & ~3
    sw = array.array("H", bytes(b for k in range(IMG, IMG+n4, 4) for b in (raw[k+2:k+4] + raw[k:k+2])))
    progs = sorted(json.load(open(PROGRAMS)), key=lambda p: p["start"])
    p = progs[knum-1]
    hw = list(sw[(p["start"]-VMA)//2 : (p["start"]-VMA)//2 + p["words"]])
    ins, i = [], 0
    while i < len(hw):
        n = hw[i] & 0x1F
        if n == 0 or i + n > len(hw):
            break
        ins.append(hw[i:i+n])
        i += n
    return ins


def main(knum, outdir, nsamp):
    ins = program_insns(knum)
    P = chain.Program([w for x in ins for w in x], f"K{knum:03d}", strict=False)
    # the oracle is the C core's decoder (dspcomp): undecodable there = the
    # rig cannot run it; the asm table (disasm) is listing-only, and may
    # lack classes the core decodes (warning, not gate)
    pl = dspcomp.decode_program(P)
    und = [k for k, d in enumerate(pl) if d is None]
    if und:
        raise SystemExit(f"K{knum:03d}: undecodable by the core at insns {und}: rig cannot run it")
    txt, rep = disasm.program([w for x in ins for w in x], TABLE, "k")
    if rep["raw"]:
        print(f"k{knum:03d}: note: asm table lacks {rep['raw']} class(es) the core decodes", file=sys.stderr)
    rd, wr = set(), set()
    for line in txt.splitlines():
        for m in re.finditer(r"\b(ld|st)\s+r\d, \[([0-9a-f]{4})\]", line):
            (rd if m.group(1) == "ld" else wr).add(int(m.group(2), 16))
    seed = sorted(a for a in rd if a not in wr)
    outs = sorted(wr)
    m = dspref.Machine()
    pid = m.add(ins)
    m.set_state(regs=[0.0]*8)
    r = random.Random(20261208)

    def grid():
        s = r.choice([0, 0, 1, 1, 2])
        w = (s << 29) | (r.randrange(1 << 24) << 5)
        return dspnum.decode(w | (1 << 31) if r.random() < 0.5 else w)

    for a in seed:
        m.mem[a] = grid()
    audio = sorted(a for a in seed if 0x2000 <= a < 0x2400)
    cols = ["t"] + ["i%04x" % a for a in audio] + \
           ["s%04x" % a for a in seed if a not in audio] + \
           ["o%04x" % a for a in outs] + \
           ["r%d" % k for k in range(8)] + ["flags", "h4", "h5", "h6", "h7"]

    def row(t):
        st = m.state()
        vals = [t] + [m.mem.get(a, 0.0) for a in audio] + \
               [m.mem.get(a, 0.0) for a in seed if a not in audio] + \
               [m.mem.get(a, 0.0) for a in outs] + \
               list(st[0]) + [sum((1 << i) for i, c in enumerate(st[1]) if c == '1')] + \
               [st[3][k] for k in (4, 5, 6, 7)]
        return vals

    rows = [row(-1)]
    for t in range(nsamp):
        for a in audio:
            m.mem[a] = 1.0 if t == 0 else grid()
        m.run_program(pid)
        m.end_sample()
        rows.append(row(t))
    with open(f"{outdir}/k{knum:03d}.csv", "w") as f:
        f.write(",".join(cols) + "\n")
        for rowv in rows:
            f.write(",".join([str(rowv[0])] + ["%.17g" % v for v in rowv[1:]]))
            f.write("\n")
    print(f"k{knum:03d}.csv: {nsamp} samples; audio={audio} outs={len(outs)} seeds={len(seed)}")


if __name__ == "__main__":
    main(int(sys.argv[1]), sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 256)
