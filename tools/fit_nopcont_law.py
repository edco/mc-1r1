#!/usr/bin/env python3
"""P6-NOP-CONT law fit (offline, 12-seed protocol; 2026-12-12).

Law under test (proposed): a program stream is walked to the segment size
bound under one length law:
  * header `w & 0x1F` = n words (generic law, as today),
  * header word `0x001F` (n=31) is the 1-word barrier unit (the law
    documented in KERNELS.md line 10; `program_insns` does not implement
    it, and the C core REFUSES the 31-word reading),
  * header `0x0000` (n=0) is a 1-word NOP unit; the walk CONTINUES
    (the current golden law STOPS, truncating 21,093 catalog words).

Fit = per segment, per seed 0..11: build the stream under each law
(current golden walk vs NOP-CONT), run it on the device-verified C core
(dspref.Machine: the same rig-decodability oracle gen_prog_golden uses),
seed read-not-written addresses with the standard RAW grid, drive the
audio windows, and require: run raises no refusal, all recorded outputs
and registers stay finite. 12/12 on every segment promotes; a refutation
is RECORDED, never patched.

    python3 tools/fit_nopcont_law.py > docs/kernels/nopcont_lawfit.json
"""
import json, array, sys, re, random, math, os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = "/home/ecoffey/dev/reverse-engineering/mc101/roland-plugout-reveng"
sys.path.insert(0, RPR + "/examples/from_scratch/emu")
sys.path.insert(0, RPR + "/examples/from_scratch/re")
sys.path.insert(0, RPR + "/asm")
import dspref, disasm, isa, dspnum  # noqa: E402

TABLE = isa.Table.load()
SDRAM = os.path.join(RPR, "..", "mc-101-re", "vendor", "mc101_sys_v182",
                     "extracts", "RPG69_C1A", "sdram1.bin")
PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")
NSEED = 12
NSAMP = 256


def seg_words(sid, sw, progs):
    p = progs[sid]
    return list(sw[(p["start"] - 0x61000000) // 2:
                   (p["start"] - 0x61000000) // 2 + p["words"]])


def load_words():
    raw = open(SDRAM, "rb").read()
    IMG, VMA = 0x20, 0x61000000
    n4 = (len(raw) - IMG) & ~3
    sw = array.array("H", bytes(b for k in range(IMG, IMG + n4, 4)
                                for b in (raw[k + 2:k + 4] + raw[k:k + 2])))
    progs = {p["id"]: p for p in json.load(open(PROGRAMS))}
    return sw, progs


def walk_current(hw):
    """the current golden law: stop at a length-0 header (gen_prog_golden)."""
    ins, i = [], 0
    while i < len(hw):
        n = hw[i] & 0x1F
        if n == 0 or i + n > len(hw):
            break
        ins.append(hw[i:i + n])
        i += n
    return ins


def walk_nopcont(hw):
    """NOP-CONT law: 0x001F = 1-word barrier unit; len-0 header = 1-word
    NOP; walk to the segment size bound."""
    ins, i = [], 0
    while i < len(hw):
        n = hw[i] & 0x1F
        if n == 0:
            ins.append(hw[i:i + 1])
            i += 1
        elif hw[i] == 0x001F:
            ins.append(hw[i:i + 1])
            i += 1
        elif i + n > len(hw):
            break  # partial final unit = not an instruction (exact-tile law)
        else:
            ins.append(hw[i:i + n])
            i += n
    return ins


def rdwr(ins):
    flat = [w for x in ins for w in x]
    txt, _ = disasm.program(flat, TABLE, "k")
    rd, wr = set(), set()
    for line in txt.splitlines():
        for m in re.finditer(r"\b(ld|st)\s+r\d, \[([0-9a-f]{4})\]", line):
            (rd if m.group(1) == "ld" else wr).add(int(m.group(2), 16))
    return rd, wr


def run12(hw):
    ins = walk_nopcont(hw)
    rd, wr = rdwr(ins)
    seed = sorted(a for a in rd if a not in wr)
    outs = sorted(wr)
    ok = fin = 0
    errs = []
    for seedn in range(NSEED):
        m = dspref.Machine()
        try:
            pid = m.add(ins)
            m.set_state(regs=[0.0] * 8)
            r = random.Random(20261208 + seedn)

            def grid():
                s = r.choice([0, 0, 1, 1, 2])
                w = (s << 29) | (r.randrange(1 << 24) << 5)
                return dspnum.decode(w | (1 << 31) if r.random() < 0.5 else w)

            for a in seed:
                m.mem[a] = grid()
            audio = sorted(a for a in seed if 0x2000 <= a < 0x2400)
            vals = []
            for t in range(NSAMP):
                for a in audio:
                    m.mem[a] = 1.0 if t == 0 else grid()
                m.run_program(pid)
                m.end_sample()
                vals += [m.mem.get(a, 0.0) for a in outs] + list(m.state()[0])
            ok += 1
            if all(math.isfinite(v) for v in vals):
                fin += 1
        except Exception as e:
            errs.append(f"seed{seedn}: {str(e)[:70]}")
    return dict(insns=len(ins), seed_addrs=len(seed), outs=len(outs),
                runs_ok=f"{ok}/{NSEED}", finite=f"{fin}/{NSEED}", errors=errs[:4])


def main():
    sw, progs = load_words()
    segs, tails = [], {}
    for sid, p in progs.items():
        hw = seg_words(sid, sw, progs)
        ins = walk_current(hw)
        consumed = sum(len(x) for x in ins)
        if consumed < p["words"]:
            tails[sid] = p["words"] - consumed
    out = {"law": "NOP-CONT (0x0000=1-word NOP continue, 0x001F=1-word barrier, walk to size bound)",
           "protocol": f"12 seeds x {NSAMP} samples on dspref.Machine (rig-decodability oracle)",
           "tail_words_total": sum(tails.values()),
           "segments": {}}
    verdict_ok = True
    for sid in sorted(tails):
        hw = seg_words(sid, sw, progs)
        cur = walk_current(hw)
        # current-law core fit: does the core accept the stream the golden
        # law produces? (SEG 1/2/3: it refuses at the 31-word 0x001F unit)
        cur_refused = None
        try:
            m = dspref.Machine()
            pid = m.add(cur)
            m.run_program(pid)
            m.end_sample()
            cur_refused = False
        except Exception:
            cur_refused = True
        fit = run12(hw)
        fit["current_law_core_refused"] = cur_refused
        fit["tail_words"] = tails[sid]
        out["segments"][str(sid)] = fit
        if not (fit["runs_ok"] == f"{NSEED}/{NSEED}" and fit["finite"] == f"{NSEED}/{NSEED}"):
            verdict_ok = False
    out["verdict"] = ("12/12 on all tail segments" if verdict_ok
                      else "REFUTED on at least one segment (see errors)")
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
