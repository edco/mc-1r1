#!/usr/bin/env python3
"""Journal rows -> dsp-profile-solver trace CSV (the lattice bridge).

Free device data: every macph probe in probe_journal.jsonl is an
(inputs, word, exact RAW output) tuple. This bridge emits the solver's
CSV format:

    opcode,op0,op1,op2,op3,expected_dest[,round]
      mac_p1p2wp2c3[r]: op0=r5, op1=C-imm, op2=r6, op3=Y-imm

Operand word convention (VERIFIED by the P6-MACPH fit itself): probe
preload cells carry the f32 bit pattern of the value, and the device
fits lawwise in the RAW number-format view of those cells (SURVEY-1
17: "register file stores the ISA number format"). We therefore emit
struct-bits(value) for registers/immediates and the journal's RAW read
word as expected_dest - the same pair (raw_value(out), law) that made
the macph measured gate pass.

The `round` column is set from the variant's r-suffix (r => true).
NOTE: "r-suffix means round" is an ISA-semantic HYPOTHESIS (a
refutation target for the matrix's row-2 probes), not a fact.

    python3 tools/journal_to_vectors.py [--variant V] [--stages b1,b2,b4]
                                        [-o traces/FILE.csv]
"""
import argparse
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__))), os.pardir, "roland-plugout-reveng", "asm"))
from probe_g9_5 import raw_value
import isa

ISA = isa.Table.load(quarantine="off")


def raw(v):
    """ISA number-format word for a value (canonical); clamps into
    range for the |v| >= 512 saturation probes (word is saturated)."""
    try:
        return ISA.raw_encode(v)
    except ValueError:
        import struct
        # saturation probes: encode the clamped magnitude, keep sign
        w = ISA.raw_encode(min(abs(v), 511.999) * (1 if v >= 0 else -1))
        return w


def f3(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
AGENDA_PAT = os.path.join(ROOT, "docs", "kernels", "p6_macph*_probes.json")

# opcode render name: variant + explicit round column
OP = "mac_p1p2wp2c3"


def f32bits(v):
    return struct.unpack("<I", struct.pack("<f", v))[0]


def load_agenda(patterns):
    import glob
    out = {}
    for pat in patterns:
        for path in glob.glob(pat):
            d = json.load(open(path))
            probes = d if isinstance(d, list) else list(d.values())
            for p in probes:
                out[p["id"]] = p
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--journal", default=JOURNAL)
    ap.add_argument("--agendas", nargs="*", default=[AGENDA_PAT])
    ap.add_argument("--variant", default="mac_p1p2wp2c3r")
    ap.add_argument("--stages", default="b1,b2,b3,b4",
                    help="comma list; stage ids prefix-match")
    ap.add_argument("-o", "--out", default=None)
    a = ap.parse_args()

    stages = tuple(s.strip() for s in a.stages.split(","))
    agenda = load_agenda(a.agendas)
    done = {}
    for line in open(a.journal):
        try:
            rec = json.loads(line)
        except json.JSONDecodeError:
            continue
        rid = rec.get("id", "")
        if rid in agenda and rid not in done and "out" in rec:
            done[rid] = rec

    rows = []
    stats = {"unique": 0, "ambiguous": 0, "skipped_law_fail": 0}
    for rid, rec in sorted(done.items()):
        m = agenda[rid]
        if m.get("variant") != a.variant:
            continue
        if not m["stage"].startswith(stages):
            continue
        regs = m["regs"] if "regs" in m else rec.get("seed")
        imms = m.get("imms")
        ops = m.get("ops") or []
        if not regs or not imms or len(ops) < 2:
            continue
        # OPERAND MAPPING (generator law_two, gen_probe_macph:
        # `imms = [Y, C]`; measured law dest = r5*C + rH*(1-Y) where
        # r5 = ops[0].reg and rH = the HIDDEN-plane operand (carrier =
        # T-word coefficient nibble; SURVEY-1 20). The hidden register
        # is NOT identifiable from base probes alone (binding is the
        # SET {h..}), so we recover its VALUE per probe by solving the
        # law equation over the 8 preload registers:
        #   unique  -> emit vector with rH substituted (solver-clean)
        #   ambiguous (coincident preload values) -> emit with any cand
        #   none (law's f32-chain != device at LSB: rounding evidence)
        #   -> SKIPPED from solver input, counted in the summary.
        r5 = ops[0]["reg"]
        Y, C = imms[0], imms[1]
        D = m["D"]
        dest = raw_value(rec["out"][D][1])
        cands = [r for r in range(8)
                 if abs(f3(f3(regs[r5]*C) + f3(regs[r]*(1-Y))) - dest) < 1e-9]
        if not cands:
            stats["skipped_law_fail"] += 1
            continue
        stats["unique" if len(cands) == 1 else "ambiguous"] += 1
        rh = cands[0]
        # WORD DOMAIN (VERIFIED by scan pairs, 2026-12-13): cells are
        # poked as IEEE bit patterns, and raw_value(f32bits(v)) != v
        # (f32 patterns are NOT value-preserving format words) - yet
        # CANONICAL format words raw_encode(v) match the device dests
        # (706,440 profiles) while IEEE-bit-pattern operands match
        # ZERO: the datapath sees the CANONICAL word of the poked
        # value (input words canonicalize in the register cells).
        # Emit raw_encode(value); dest = device word verbatim (the
        # 54 explained dests are canonical; floor-retained writeback
        # stays an open axis for OTHER data, see solver --value-eq).
        dev_word = rec["out"][D][1]      # device RAW word, verbatim
        rows.append("%s,0x%08X,0x%08X,0x%08X,0x%08X,0x%08X,%s" % (
            OP + ("r" if a.variant.endswith("r") else ""),
            raw(regs[r5]), raw(C), raw(regs[rh]), raw(Y),
            dev_word, "true" if a.variant.endswith("r") else "false"))

    hdr = ("# mc-1r1 journal bridge: %s stage(s) %s from %s\n"
           "# round column = r-suffix HYPOTHESIS (matrix row-2 test target)\n"
           "opcode,op0,op1,op2,op3,expected_dest,round\n"
           % (a.variant, stages, os.path.basename(a.journal)))
    text = hdr + "\n".join(rows) + "\n"
    if a.out:
        os.makedirs(os.path.dirname(a.out) or ".", exist_ok=True)
        open(a.out, "w").write(text)
        print("wrote %d vectors -> %s  %s" % (len(rows), a.out, stats))
    else:
        sys.stdout.write(text)


if __name__ == "__main__":
    main()
