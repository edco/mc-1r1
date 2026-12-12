#!/usr/bin/env python3
"""solver probe CSV -> macph bench agenda (construction tier).

The solver (dsp-profile-solver -o) speaks numeric format words in the
bridge column convention: op0 = r5 preload, op1 = C immediate,
op2 = hidden-plane preload, op3 = Y immediate, expected_dest blank.
This builder turns each probe into a generator-form agenda entry:

  * preload values (op0/op2) are POKED f32 values - any f32-exact
    value is free (register cells canonicalize on entry);
  * immediate values (op3/op1) are STAGED through the macph
    construction template - staging adjudicates stageability with the
    standing machinery: renders nonzero (staged_ok), co-unit text
    invariance and disasm round-trip (check_point). Probes whose
    imm renders zero are reported UNBUILDABLE (below this template's
    imm grid) with the reason recorded.

Agenda entries follow the b4 preload convention: canon_regs[1] <-
op0 value, canon_regs[2] <- op2 value, D <- 7.0. Analysis reuses the
bridge's law_two machinery unchanged.
"""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen_probe_macph as g
import isa
from probe_g9_5 import raw_value

VARIANT = "mac_p1p2wp2c3r"


def parse_solver_csv(path):
    probes = []
    name = why = None
    for line in open(path):
        line = line.strip()
        if line.startswith("# Probe"):
            name = line.split(":", 1)[1].split("|")[0].strip()
            why = None
        elif line.startswith("# Why:"):
            why = line.split("Why:", 1)[1].strip()
        elif line.startswith("mac_") or line.startswith("ymac"):
            cols = line.split(",")
            probes.append((name, why, cols[0],
                           [int(x, 16) for x in cols[1:5]]))
    return probes


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else "traces/next_probes_joint.csv"
    out = (sys.argv[2] if len(sys.argv) > 2
           else "docs/kernels/p6_macph_solver_probes.json")
    table = isa.Table.load(quarantine="off")
    tpls, fails = g.templates(table, want=[VARIANT])
    if VARIANT not in tpls:
        raise SystemExit("template construction failed: %s" % fails)
    t = tpls[VARIANT]
    agenda, report = [], []
    for name, why, op, w in parse_solver_csv(src):
        if op.replace("mac_p1p2", "") != VARIANT.replace("mac_p1p2", ""):
            report.append((name, "SKIPPED: opcode %s has no template here" % op))
            continue
        w5, wC, wh, wY = w
        v5, vC, vh, vY = (raw_value(x) for x in (w5, wC, wh, wY))
        imms = [vY, vC] + [g.IMM_W] * (len(t.imms) - 2)
        label = "solv/%s" % name
        words = t.words_with(imms)
        try:
            txt = t.check_point(label, words)
        except SystemExit as exc:
            report.append((name, "UNBUILDABLE: %s" % exc))
            continue
        if not t.staged_ok(imms, words):
            report.append((name, "UNBUILDABLE: staged imm renders zero "
                           "(value below this template's imm grid)"))
            continue
        e = g._ent(t, label, 0, words, txt)
        # PRELOAD MAPPING (template-specific, b4 convention): the
        # operand register is ops[0].reg (= canon_regs[2] here, NOT
        # canon_regs[1]); the hidden-plane cell is canon_regs[1][0].
        # Cells are poked as f32 - LSB-grid probe values below f32
        # precision quantize on entry (flagged, never silently).
        def poke(v):
            return struct.unpack("<f", struct.pack("<f", v))[0]
        r_op, r_hid = e["ops"][0]["reg"], t.canon_regs[1][0]
        if r_hid == r_op:
            report.append((name, "UNBUILDABLE: no distinct cell for the "
                           "hidden-plane operand"))
            continue
        operand_regs = {r_op, r_hid}
        pre = [0.0] * 8
        pre[r_op] = poke(v5)
        pre[r_hid] = poke(vh)
        # b4 convention seeds D=7.0, but the operand register IS D for
        # this template (in-place accumulator): the probe's operand
        # value wins; seeding D would silently overwrite it.
        if e["D"] not in operand_regs:
            pre[e["D"]] = 7.0
        e["regs"] = pre
        rendered = (vY == e["imms"][0], vC == e["imms"][1])
        poked = (poke(v5) == v5, poke(vh) == vh)
        e["solver_probe"] = {"name": name, "why": why,
                             "solver_words": [w5, wC, wh, wY],
                             "operand_reg": r_op, "hidden_reg": r_hid,
                             "rendered_exact": all(rendered),
                             "poked_exact": all(poked)}
        agenda.append(e)
        notes = []
        if not all(rendered):
            notes.append("Y/C render off the requested grid")
        if not all(poked):
            notes.append("preload quantizes to f32 poke precision")
        report.append((name, "built" + (" (%s: predictions apply to the "
                       "values ACTUALLY staged/poked)" % "; ".join(notes)
                       if notes else "")))
    json.dump(agenda, open(out, "w"), indent=1)
    print("%d/%d probes built -> %s" % (len(agenda), len(report), out))
    for n, r in report:
        print("  %-28s %s" % (n, r))


if __name__ == "__main__":
    main()
