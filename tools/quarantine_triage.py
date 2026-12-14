#!/usr/bin/env python3
"""Quarantine triage (P8-KC1 Track 2): classify every quarantined ISA
variant by PROBEABILITY, offline-only (mac-family probes are frozen at the
recorded evidence; this tool runs ZERO bench).

Three classes (NEXT-OP-10 / Track 2):
  (a) word-identity collision — the quarantined variant's `when` field set
      overlaps a PROMOTED (quarantine-off) variant of the same class: a
      single raw word decodes to both, so the quarantined form has no clean
      probe surface (frexp1/absxi class).  Blocked; recorded.
  (b) family-INDEPENDENT dest-geometry evidence available — the Track-0
      pattern: an alu_b D>=8 twin whose alias dest-geometry law was measured
      family-independently (dest field bits 14-12, bit 15 = opcode, alias
      text r(D&7), writes visible at the alias cell).  Shipping a (b) entry
      means un-quarantine at INFERRED + full promote-gate + golden A/B.
  (c) needs-bench — the law/dest question needs a probe this iteration does
      not run (mac family frozen; nop/tnop are model-consistency template
      extensions with no rig dest-geometry evidence).  Triage offline only.

    python3 tools/quarantine_triage.py [--json P]
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
OUT = os.path.join(ROOT, "docs", "kernels", "quarantine_triage.json")


def selset(v):
    """Selector (word-selecting) fields = the `when` constraints EXCLUDING the
    D destination-geometry field.  Two forms with the same selector set that
    differ only in D are dest-aliases of one another."""
    return {k: c for k, c in (v.when or {}).items() if k != "D"}


def field_overlap(a, b):
    """True if two field-constraint sets can select the SAME word (every
    shared field name has intersecting value ranges)."""
    if not a or not b:
        return False
    shared = set(a) & set(b)
    if not shared:
        return False
    for k in shared:
        sa, sb = _span(a[k]), _span(b[k])
        if sa is None or sb is None:
            continue
        if sa.isdisjoint(sb):
            return False
    return True


def selector_equal(a, b):
    """Two selector sets select the identical field pattern (a promoted base
    and its D>=8 dest-alias twin have equal selectors)."""
    return a == b


def _span(c):
    """Integer span for a constraint: {ge}, {lt}, {in}, scalar, set."""
    if isinstance(c, dict):
        lo = c.get("ge", 0)
        hi = c.get("lt", 1 << 30)
        if "in" in c:
            return set(c["in"])
        return {v for v in range(lo, hi)} if hi - lo < 1 << 16 else None
    if isinstance(c, int):
        return {c}
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", default=OUT)
    a = ap.parse_args()
    sys.path.insert(0, os.path.join(RPR, "asm"))
    import isa
    t_on = isa.Table.load(quarantine="on")
    t_off = isa.Table.load(quarantine="off")
    promoted = list(t_off.mnemonics.values())

    rows = {}
    classes = {"a": [], "b": [], "c": []}
    for name, v in t_on.mnemonics.items():
        if not v.quarantined:
            continue
        sel_v = selset(v)
        # promoted forms of the SAME word class, split by selector relationship.
        # (a) selector fields overlap a promoted form WITHOUT an exact selector
        #     twin: the quarantined word is a strict sub-slice of an unrelated
        #     promoted op's word space on non-dest fields -> no clean probe form
        #     (frexp1/absxi vs absadd/xor1i).  Permanently blocked; recorded.
        # dest-alias twin: promoted form with EQUAL selector, separation is D.
        collide = sorted(p.mnemonic for p in promoted
                         if p.form.name == v.form.name
                         and field_overlap(sel_v, selset(p))
                         and not selector_equal(sel_v, selset(p)))
        alias_twin = sorted(p.mnemonic for p in promoted
                            if p.form.name == v.form.name
                            and selector_equal(sel_v, selset(p)))
        is_d8 = (isinstance((v.when or {}).get("D"), dict)
                 and (v.when or {}).get("D", {}).get("ge") == 8)
        has_silicon_dest = any(e.get("kind") == "silicon"
                               and "dest" in e.get("tag", "").lower()
                               for e in (v.evidence or []))

        if collide and v.form.name == "alu_b":
            cls, why = "a", ("word-identity collision on non-dest selector fields "
                             "with promoted %s - no clean dest-geometry probe form "
                             "(frexp1/absxi class; permanently blocked, recorded)" % collide)
        elif v.form.name == "alu_b" and is_d8 and alias_twin and has_silicon_dest:
            cls, why = "b", ("alu_b D>=8 dest-alias twin of promoted %s with "
                             "family-INDEPENDENT dest-geometry evidence (Track-0)"
                             % alias_twin)
        elif v.form.name == "mac":
            cls, why = "c", ("mac D>=8 dest-alias twin of promoted %s; mac family "
                             "FROZEN at recorded evidence - dest-geometry probeable "
                             "in principle, offline triage only, NOT benched"
                             % (alias_twin or collide or ["<no-op>"]))
        else:
            cls, why = "c", ("non-mac template extension (form=%s); no rig dest-geometry; "
                             "needs a probe this iteration does not run" % v.form.name)
        classes[cls].append(name)
        rows[name] = {"form": v.form.name, "status": v.status,
                      "class": cls, "why": why,
                      "collides_with": collide, "dest_alias_twin": alias_twin}

    doc = {
        "isa_sha": json.load(open(os.path.join(ROOT, "docs", "kernels",
                                                "kernel_stats.json")))["isa_sha"],
        "n_quarantined": len(rows),
        "class_a_word_identity": classes["a"],
        "class_b_dest_geometry": classes["b"],
        "class_c_needs_bench": classes["c"],
        "counts": {k: len(v) for k, v in classes.items()},
        "promotions_shipped": 0,
        "quarantine_after": len(rows),
        "detail": rows,
    }
    json.dump(doc, open(a.json, "w"), indent=1)

    print("=== Quarantine triage (isa_sha=%s) ===" % doc["isa_sha"])
    print("quarantined: %d  |  (a) %d  (b) %d  (c) %d" %
          (doc["n_quarantined"], len(classes["a"]), len(classes["b"]),
           len(classes["c"])))
    print("(a) word-identity (blocked):", classes["a"])
    print("(b) family-independent dest-geometry (shippable):", classes["b"] or "none")
    print("(c) needs-bench (offline triage, mac frozen):", classes["c"])
    print("promotions shipped: 0  |  quarantine after: %d" % doc["quarantine_after"])
    print("->", a.json)


if __name__ == "__main__":
    main()
