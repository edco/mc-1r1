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
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
from probe_g9_5 import raw_value                      # noqa: E402
from probe_lib.numfmt import f32 as f3, raw_encode_clamped as raw  # noqa: E402
from probe_lib.journal import load_agendas            # noqa: E402

JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
AGENDAS = [os.path.join(ROOT, "docs", "kernels", "p6_macph*_probes.json"),
           os.path.join(ROOT, "docs", "kernels", "p6_macp*_probes.json"),
           os.path.join(ROOT, "docs", "kernels", "p6_macnull_*probes.json"),
           os.path.join(ROOT, "docs", "kernels", "p8_lt2_probes.json")]


def macph_row(m, rec):
    """mac_p1p2wp2c3[r]: dest = r5*C + rH*(1-Y), rH solved per probe.

    SOLVER-PROBE PATH (iter 9): agenda entries carrying "solver_probe"
    KNOW their hidden operand register (the construction tier poked it),
    so the recovery loop is bypassed and the acceptance is a lattice-
    LSB tolerance (16 * 2^-28: the finest grid LSB over the |dest|<=1
    scale band, where the f32 chain law is blind). This is a data-prep
    recovery filter, NOT a promotion gate: the promotion protocol
    applies the standard gates unchanged."""
    regs = m["regs"] if "regs" in m else rec.get("seed")
    imms, ops = m.get("imms"), m.get("ops") or []
    if not regs or not imms or len(ops) < 2:
        return None
    r5, Y, C, D = ops[0]["reg"], imms[0], imms[1], m["D"]
    dest = raw_value(rec["out"][D][1])
    if "solver_probe" in m:
        rH = m["solver_probe"].get("hidden_reg")
        if rH is None or rH >= len(regs):
            return None
        tol = 16 * 2.0 ** -28
        cands = ([rH] if abs(f3(f3(regs[r5] * C) + f3(regs[rH] * (1 - Y)))
                              - dest) < tol else [])
    else:
        tol = 1e-9
        cands = [r for r in range(8)
                 if abs(f3(f3(regs[r5] * C) + f3(regs[r] * (1 - Y))) - dest)
                 < tol]
    if not cands:
        return None
    v = m["variant"]
    return ("mac_p1p2wp2c3" + ("r" if v.endswith("r") else ""),
            [raw(regs[r5]), raw(C), raw(regs[cands[0]]), raw(Y)],
            rec["out"][D][1], v.endswith("r"))


def macnull_row(m, rec):
    """mac_p1wc3r: dest = rX*Y + rK*C (the measured two_product law).
    Custom-reg probes (m4, iter-9 tie rows) carry their preloads in the
    agenda ("regs"); the lane-A twin (mac_p1wc3, word 0x0807) is the
    round=FALSE arm - the first vectors to exercise unrounded_mode."""
    regs = m.get("regs")
    if not isinstance(regs, list):
        regs = rec.get("seed")
        if not isinstance(regs, list):
            regs = m.get("seed") if isinstance(m.get("seed"), list) else None
    D, X, K, Y, C = m["D"], m["X"], m["K"], m["Y"], m["C"]
    if not regs:
        return None
    dest = raw_value(rec["out"][D][1])
    twin = m.get("words", [None])[0] == 0x0807
    tol = 16 * 2.0 ** -28 if "solver_probe" in m else 1e-9
    chain = f3(f3(regs[X] * Y) + f3(regs[K] * C))
    single = f3(regs[X] * Y + regs[K] * C)
    # the MEASURED A-op wrap arm (mod 512, sign kept; iter-8 verdict,
    # spec 8): saturation rows land on the wrapped value, invisible to
    # the raw chain (this is data-prep recovery of the hidden operands,
    # not a promotion gate).
    amag = abs(chain) % 512.0
    wrapped = f3(amag if chain > 0 else -amag)
    if not (abs(chain - dest) < tol or abs(single - dest) < tol
            or abs(wrapped - dest) < tol):
        return None                 # K=7 special mode / representation
    return ("mac_dual" if twin else "mac_dualr",
            [raw(regs[X]), m.get("Y_raw", raw(Y)), raw(regs[K]), m.get("C_raw", raw(C))],
            rec["out"][D][1], not twin)


def aop_row(m, rec):
    """iter-9 alu_a add/sub unrounded ties: dest = A (+/-) B on the
    exact words. Lattice-LSB tolerance (the f32 chain is blind at the
    2^-30 tail); data-prep filter, not a promotion gate."""
    op, A, B, D = m.get("aop"), m.get("A"), m.get("B"), m["D"]
    if op not in ("add", "sub") or A is None or B is None:
        return None
    dest = raw_value(rec["out"][D][1])
    chain = f3(A + B) if op == "add" else f3(A - B)
    if abs(chain - dest) >= 16 * 2.0 ** -28:
        return None
    return (op, [raw(A), raw(B), 0, 0], rec["out"][D][1], False)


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
    rows, stats = [], {"macph": 0, "macnull": 0, "aop": 0,
                       "skipped_law_fail": 0}
    for rid, rec in sorted(done.items()):
        m = agenda[rid]
        row = None
        if rid.startswith("macph/") and m.get("variant") == "mac_p1p2wp2c3r":
            row, fam = macph_row(m, rec), "macph"
        elif m.get("aop"):
            # ITER-9 RECORD: the alu_a add/sub unrounded-tie rows are
            # EXCLUDED from the trace (iter-9 window): add ref row read
            # 0.0 (preload contamination, divergent repeat), and the
            # sub rows land on 0xAFFFFFFF for -1.0 - 2^-30 - the
            # signed-magnitude mantissa-borrow writeback - matching NO
            # RoundingMode arm (Trunc -> 0xB0000000, Floor ->
            # 0xB0000001). Declared lattice fork, never gated; see
            # docs/kernels/p6_macp9_verdict.json.
            stats["aop_excluded"] = stats.get("aop_excluded", 0) + 1
            continue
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
