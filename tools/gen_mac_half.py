#!/usr/bin/env python3
"""G9.5 out[]-dest campaign — generate MAC half-variants (D >= 8) into isa.json.

The tail taxonomy (tools/tail_taxonomy.py) names 456 raw lines of one cause:
the MAC destination word carries D >= 8 and the grammar has no syntax for it
(`register-out-of-range r8..r15` — disasm prints r9, parse_register caps at 7).

The model is documented EXACT (docs/vol2_dsp_core_isa/core_architecture.md
5.4): `D >= 8: r(D-8) <- result / 2, only with P2 (op1 >= 4); with op1 2/3 and
D >= 8 nothing is written` — the /2 sweep is "exact (20 forms x 1536 cases)
[2026-10-29]" and the register-coefficient forms say "also D >= 8 = /2: exact
[measured 2026-10-28]". The core (emu/dspcore.h mac): `out[d & 7] = r` with
half=True for d >= 8, guarded `d >= 8 && op1 < 4` -> nothing written.

So every mac variant whose `when` fixes op1 with bit 2 set (the P2 term) gains
a half-variant: mnemonic + "h", `when` + {"D": {"ge": 8}}, operand D encoded
with {"from": "D", "add": 8} (the sum8/min convention, spec 6.1/6.3), status
mirrored from the base (the /2 sweep is documented exact; a line's honesty
floor rides its class). Variants with op1 in {2,3} gain NOTHING: documented
inert (core returns, no write) — the listing stays raw there, as it must.

Half-variants are placed immediately BEFORE their base in the form's variant
list (the codec takes the first `when` match; the base also matches D >= 8).

Idempotent: existing half-variants are refreshed in place.

    python3 tools/gen_mac_half.py          # report
    python3 tools/gen_mac_half.py --write  # write asm/isa.json
"""
import copy
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ISA = os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm", "isa.json")

DOC = ("core_architecture.md 5.4: D >= 8 -> r(D-8) = result/2, only with P2 "
       "(op1 >= 4): exact (20 forms x 1536 cases, 2026-10-29); register-"
       "coefficient forms: also D >= 8 = /2 exact (measured 2026-10-28). "
       "Core dspcore.h mac(): out[d & 7], half for d >= 8, guarded op1 < 4.")


def base_has_p2(v):
    w = v.get("when", {})
    op1 = w.get("op1")
    if isinstance(op1, int):
        return op1 & 4 and not op1 & 8
    return False


def half_variant(v):
    h = copy.deepcopy(v)
    h["mnemonic"] = v["mnemonic"] + "h"
    h["when"] = dict(v.get("when", {}))
    h["when"]["D"] = {"ge": 8}
    h["fields"] = dict(v.get("fields", {}))
    h["fields"]["D"] = {"from": "D", "add": 8,
                       "$doc": "spec 5.4: D = 8 + d, result/2 (product bus)"}
    h["result"] = "%s; D >= 8: r(D-8) <- result / 2" % v.get("result", "")
    h["quarantine"] = {
        "campaign": "2026-12-12 raw-tail closure campaigns",
        "evidence": "documented exact /2 sweep (2026-10-29) of the "
                    "D >= 8 law; the variant itself unprobed",
        "audit": "quarantined 2026-12-12: transcription only; "
                 "ground-truth consumers load with "
                 "Table.load(quarantine='off')",
    }
    h["evidence"] = list(v.get("evidence", [])) + [{"kind": "documented",
                                                    "tag": DOC}]
    return h


def main():
    write = "--write" in sys.argv
    isa = json.load(open(ISA))
    form = next(f for f in isa["instructions"] if f.get("name") == "mac")
    variants = form["variants"]
    # drop existing half-variants (regeneration is the maintenance path):
    # a half's name is base+"h", and the base is present in the list
    names = {v["mnemonic"] for v in variants}
    base = [v for v in variants
            if not (v["mnemonic"].startswith("mac_")
                    and v["mnemonic"].endswith("h")
                    and v["mnemonic"][:-1] in names)]
    out, n = [], 0
    for v in base:
        if v["mnemonic"].startswith("mac_") and base_has_p2(v):
            out.append(half_variant(v))   # before base: codec takes first match
            n += 1
        out.append(v)
    report = {"forms": 1, "base_variants": len(base), "half_added": n,
              "mnemonics": [v["mnemonic"] for v in out
                            if v["mnemonic"].endswith("h")]}
    print("half-variants:", n, "of", len(base), "mac variants")
    print(" ", " ".join(report["mnemonics"][:8]), "...")
    names = [v["mnemonic"] for v in out]
    assert len(names) == len(set(names)), "mnemonic collision"
    form["variants"] = out
    if write:
        json.dump(isa, open(ISA, "w"), indent=1, ensure_ascii=False)
        print("wrote", ISA)
    else:
        print("(dry run; --write to apply)")


if __name__ == "__main__":
    main()
