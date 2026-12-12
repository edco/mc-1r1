#!/usr/bin/env python3
"""Journal rows -> MULTI-OPCODE trace CSV (the lattice joint bridge).

journal_to_vectors.py bridges ONE opcode family (mac_p1p2wp2c3[r]) to
the solver. The solver's search space is a SiliconProfile: axes that
are HARDWARE-GLOBAL (accumulator model, quantization, rounding mode,
multiplier port widths) are SHARED between opcodes, so vectors from a
second opcode constrain them jointly - a profile that explains the
mac family AND the macnull family is a far tighter class than one that
explains either alone. Free offline work: zero bench.

Families wired (each row validated against its family's VERIFIED law;
law-failing rows are SKIPPED and counted - the K=7 special mode of
macnull, LSB-rounding rows the f32 chain cannot express, etc.):

  mac_p1p2wp2c3[r]   dest = r5*C + rH*(1-Y)   (P6-MACPH, measured)
                     op0=r5 op1=C op2=rH op3=Y
  mac_p1wc3r         dest = rX*Y + rK*C       (P6-MACNULL, measured:
                     the two_product law, 12/12 every stage incl. the
                     m4 LSB grid) - the solver's `mac_dual` shape.
                     op0=rX op1=Y op2=rK op3=C
                     The round column rides the r-suffix HYPOTHESIS
                     (the matrix row-2 question), never a fact.

    python3 tools/joint_bridge.py [-o traces/FILE.csv]

Word domain: CANONICAL format words raw_encode(value) for the operands
(the VERIFIED input-canonicalization finding, journal_to_vectors),
dest = the device RAW word verbatim.
"""
import argparse
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
from probe_g9_5 import raw_value                      # noqa: E402
from gen_probe_macp2 import f32                       # noqa: E402
import isa                                            # noqa: E402

ISA = isa.Table.load(quarantine="off")

JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
AGENDAS = [os.path.join(ROOT, "docs", "kernels", "p6_macph*_probes.json"),
           os.path.join(ROOT, "docs", "kernels", "p6_macnull_*probes.json")]


def raw(v):
    """CANONICAL ISA number-format word for a value (the VERIFIED word
    domain: the device sees the canonical word of a poked value; IEEE
    bit patterns match ZERO profiles - journal_to_vectors' finding).
    Saturating probes clamp into range (the word is saturated)."""
    try:
        return ISA.raw_encode(v)
    except ValueError:
        return ISA.raw_encode(min(abs(v), 511.999) * (1 if v >= 0 else -1))


def load_agendas(patterns):
    import glob
    out = {}
    for pat in patterns:
        for path in glob.glob(pat):
            d = json.load(open(path))
            probes = d if isinstance(d, list) else list(d.values())
            for p in probes:
                out[p["id"]] = p
    return out


def f3(v):
    return struct.unpack("<f", struct.pack("<f", float(v)))[0]


def macph_row(m, rec):
    """mac_p1p2wp2c3[r]: dest = r5*C + rH*(1-Y), rH solved per probe."""
    regs = m["regs"] if "regs" in m else rec.get("seed")
    imms, ops = m.get("imms"), m.get("ops") or []
    if not regs or not imms or len(ops) < 2:
        return None
    r5, Y, C, D = ops[0]["reg"], imms[0], imms[1], m["D"]
    dest = raw_value(rec["out"][D][1])
    cands = [r for r in range(8)
             if abs(f3(f3(regs[r5] * C) + f3(regs[r] * (1 - Y))) - dest)
             < 1e-9]
    if not cands:
        return None
    v = m["variant"]
    return ("mac_p1p2wp2c3" + ("r" if v.endswith("r") else ""),
            [raw(regs[r5]), raw(C), raw(regs[cands[0]]), raw(Y)],
            rec["out"][D][1], v.endswith("r"))


def macnull_row(m, rec):
    """mac_p1wc3r: dest = rX*Y + rK*C (the measured two_product law)."""
    regs = rec.get("seed")
    if not isinstance(regs, list):
        regs = m.get("seed") if isinstance(m.get("seed"), list) else None
    D, X, K, Y, C = m["D"], m["X"], m["K"], m["Y"], m["C"]
    if not regs:
        return None
    dest = raw_value(rec["out"][D][1])
    chain = f3(f3(regs[X] * Y) + f3(regs[K] * C))
    single = f3(regs[X] * Y + regs[K] * C)
    if not (abs(chain - dest) < 1e-9 or abs(single - dest) < 1e-9):
        return None                 # K=7 special mode / representation
    return ("mac_dualr",
            [raw(regs[X]), raw(Y), raw(regs[K]), raw(C)],
            rec["out"][D][1], True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--journal", default=JOURNAL)
    ap.add_argument("--agendas", nargs="*", default=AGENDAS)
    ap.add_argument("-o", "--out", default=None)
    a = ap.parse_args()
    agenda = load_agendas(a.agendas)
    done = {}
    for line in open(a.journal):
        try:
            rec = json.loads(line)
        except json.JSONDecodeError:
            continue
        rid = rec.get("id", "")
        if rid in agenda and rid not in done and "out" in rec:
            done[rid] = rec
    rows, stats = [], {"macph": 0, "macnull": 0, "skipped_law_fail": 0}
    for rid, rec in sorted(done.items()):
        m = agenda[rid]
        row = None
        if rid.startswith("macph/") and m.get("variant") == "mac_p1p2wp2c3r":
            row, fam = macph_row(m, rec), "macph"
        elif rid.startswith("macnull/"):
            row, fam = macnull_row(m, rec), "macnull"
        else:
            continue
        if row is None:
            stats["skipped_law_fail"] += 1
            continue
        op, ops, dest, rnd = row
        rows.append("%s,0x%08X,0x%08X,0x%08X,0x%08X,0x%08X,%s"
                    % (op, ops[0], ops[1], ops[2], ops[3], dest,
                       "true" if rnd else "false"))
        stats[fam] += 1
    hdr = ("# mc-1r1 JOINT bridge: multiple opcodes, one profile search "
           "(hardware-global axes constrained jointly)\n"
           "# round column = r-suffix HYPOTHESIS (matrix row-2 target)\n"
           "opcode,op0,op1,op2,op3,expected_dest,round\n")
    text = hdr + "\n".join(rows) + "\n"
    if a.out:
        os.makedirs(os.path.dirname(a.out) or ".", exist_ok=True)
        open(a.out, "w").write(text)
        print("wrote %d vectors -> %s  %s" % (len(rows), a.out, stats))
    else:
        sys.stdout.write(text)
    print("stats:", stats)


if __name__ == "__main__":
    main()
