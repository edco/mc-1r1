#!/usr/bin/env python3
"""Program-level golden vectors for mc-1r1/dsp-model (G9.3 kernel ports).

Runs a vendor kernel segment (loader SEG_NNNN, sdram1.bin) on the device-verified
C core (dspref.Machine: flat memory, program runs + end_sample), seeds every
data address the program reads-but-never-writes with RAW-grid values, drives
the audio windows (0x2000..0x2400) with an impulse + grid noise, and records
the full written state per sample. Row 0 is the seed state (t=-1: inputs,
outputs, registers, flags, hidden), rows 1.. are samples 0..N-1.

Values stay on the RAW grid (inputs grid, outputs are quantized registers),
so a bit-exact rational model can replay the stream.

    python3 gen_prog_golden.py SEG OUTDIR [NSAMPLES]
"""
import sys, os, json, array, random, re

_WS = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RPR = os.path.join(_WS, "roland-plugout-reveng")
EMU = RPR + "/examples/from_scratch"
sys.path.insert(0, EMU + "/emu")
sys.path.insert(0, EMU + "/re")
sys.path.insert(0, RPR + "/asm")
import dspref, disasm, isa, dspnum, chain, dspcomp

# Ground-truth consumer (2026-12-12 goal refinement: understanding, not
# round-trip): quarantined variants are EXCLUDED. The model runs recorded
# in dsp-model/golden may only see the grammar standing on evidence; a
# campaign claim can never feed the harness (decoded slot references,
# monitoring sets, seeds) that produces the goldens.
TABLE = isa.Table.load(quarantine="off")
SDRAM = os.environ.get(
    "MC101_SDRAM1",
    os.path.join(_WS, "mc-101-re/vendor/mc101_sys_v182/extracts/RPG69_C1A/sdram1.bin"),
)
PROGRAMS = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                        "dsp-model", "kernels", "programs.json")


_SDRAM_SW = None
_PROGS_BY_ID = None


def _load_sdram_and_progs():
    global _SDRAM_SW, _PROGS_BY_ID
    if _SDRAM_SW is None:
        raw = open(SDRAM, "rb").read()
        IMG = 0x20
        n4 = (len(raw) - IMG) & ~3
        sw = array.array("H")
        sw.frombytes(raw[IMG:IMG + n4])
        sw[0::2], sw[1::2] = sw[1::2], sw[0::2]
        _SDRAM_SW = sw
    if _PROGS_BY_ID is None:
        _PROGS_BY_ID = {p["id"]: p for p in json.load(open(PROGRAMS))}
    return _SDRAM_SW, _PROGS_BY_ID


def program_insns(seg_id):
    """the instruction stream of loader segment SEG_<seg_id> (ProgListEnt):
    header word & 0x1F = instruction length; stop at a length-0 header
    (NOP pad / data tail) or at the segment end (the table size bound).
    The size-bound walk is the loader law; whether the core executes past
    a segment's end into adjacent program RAM (span-walk) is probe-bound
    (G8.3). The retired 301-window KPROG_NNN numbering indexed this list
    by position and is superseded (2026-12-09 re-index)."""
    VMA = 0x61000000
    sw, progs = _load_sdram_and_progs()
    p = progs.get(seg_id)
    if p is None:
        raise StopIteration(seg_id)
    start_hw = (p["start"] - VMA) // 2
    hw = sw[start_hw:start_hw + p["words"]].tolist()
    ins, i = [], 0
    while i < len(hw):
        if hw[i] == 0x001F:
            # 0x001F is a 1-word barrier/special opcode, not a 31-word class-0
            # instruction (walking it as len=31 desynchronizes seg0001..4/25/28/42).
            ins.append([hw[i]])
            i += 1
            continue
        n = hw[i] & 0x1F
        if n == 0 or i + n > len(hw):
            break
        ins.append(hw[i:i + n])
        i += n
    return ins


def program_insns_stub0(seg):
    """Audio program of segment SEG: the loader-walk insns UP TO the
    first 0x001F dispatch barrier. Iter-14 Track 3: the 0x001F word is a
    sub-program delimiter (loader law); the post-barrier blocks are
    separately dispatched housekeeping microcode (structural_segs.json
    records the dispatch boundary and adjudicates every stub on the
    core). The core walk (dspdis) desyncs on the concatenated stream
    (31-word header at the barrier), so dispatch-delimited segments are
    ported as their audio program (stub 0) + recorded boundaries."""
    ins = program_insns(seg)
    out = []
    for iw in ins:
        if iw[0] == 0x001F:
            break
        out.append(iw)
    return out


def main(seg, outdir, nsamp, ins=None, csv_suffix=""):
    if ins is None:
        ins = program_insns(seg)
    P = chain.Program([w for x in ins for w in x],
                      f"SEG{seg}{csv_suffix}", strict=False)
    # the oracle is the C core's decoder (dspcomp): undecodable there = the
    # rig cannot run it; the asm table (disasm) is listing-only, and may
    # lack classes the core decodes (warning, not gate)
    pl = dspcomp.decode_program(P)
    und = [k for k, d in enumerate(pl) if d is None]
    if und:
        raise SystemExit(f"SEG{seg}{csv_suffix}: undecodable by the core at insns {und}: rig cannot run it")
    txt, rep = disasm.program([w for x in ins for w in x], TABLE, "k")
    if rep["raw"]:
        print(f"seg{seg:04d}: note: asm table lacks {rep['raw']} class(es) the core decodes", file=sys.stderr)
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
    with open(f"{outdir}/seg{seg:04d}{csv_suffix}.csv", "w") as f:
        f.write(",".join(cols) + "\n")
        for rowv in rows:
            f.write(",".join([str(rowv[0])] + ["%.17g" % v for v in rowv[1:]]))
            f.write("\n")
    print(f"seg{seg:04d}.csv: {nsamp} samples; audio={audio} outs={len(outs)} seeds={len(seed)}")


if __name__ == "__main__":
    # Canonical committed goldens (dsp-model/golden/seg*.csv) use 64 samples
    # (66 lines = header + seed row t=-1 + 64 sample rows t=0..63).
    main(int(sys.argv[1]), sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 64)
