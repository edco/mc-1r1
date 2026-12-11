#!/usr/bin/env python3
"""G9.5 unit-form-gap campaign — B-unit family extensions into isa.json.

The tail taxonomy (tools/tail_taxonomy.py) put 1,021 raw lines on
"body word (B) has no mnemonic". The probe (2026-12-12) decomposed it
against `dspcore.h b_op()` — every extension below is what the core
does; all generated variants enter at `inferred` (model-consistency,
rig evidence exists only for the declared even-nibble / register-Y /
mode-swept cases; probes queued):

 1. ODD-NIBBLE TWINS (`m1`): `k1 = b & 0xE` — nibble bit 0 is inert, so
    every family pinned at an even b11_8 runs identically at +1
    (nibbles 1, 9, 11, 13: 692 words). Families whose `when` already
    pairs the nibbles (min/max/…, absadd, subabs) get no twin.
 2. IMMEDIATE-MODE OPS (`mi`, `m1i`): `Y = mode ? immY : regs…` with no
    guard on the bitwise, abs, min/max and CMP families — mode >= 1 is
    an immediate operand (the operand_mode law, spec 5.2). Not the
    shl/shr/shrn/frexp families (there `mode` is the selector).
 3. DIVSEED N = rY (`divseedr`): core `N = (y & 8) ? R : regs[2*mode]`:
    the declared variant is the Y < 8 case; Y bit 3 takes N from rY.
 4. X-IGNORED ABS-Y (`absyf`, `absy1f`): `v = fabs(Y)` never reads X;
    the base form requires X == 0, the twin names X as a plain operand.

    python3 tools/gen_b_twins.py            # report
    python3 tools/gen_b_twins.py --write
"""
import copy
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
QUARANTINE = {
    "campaign": "2026-12-12 raw-tail closure campaigns",
    "evidence": "model-consistency / template extension; no rig probe "
                "of this claim",
    "audit": "quarantined 2026-12-12 after the fidelity-vs-understanding "
             "review: transcription only; ground-truth consumers load "
             "with Table.load(quarantine='off'); probes-v6 + "
             "distributional-context test pending",
}

ISA = os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm", "isa.json")

MODEL = "dspcore.h b_op(): "
TWIN_DOC = MODEL + "k1 = b & 0xE — nibble bit 0 is inert, the family runs " \
    "at the odd nibble. Model-consistency (the even nibble is measured); " \
    "enters at `inferred`."
IMM_DOC = MODEL + "Y = mode ? immY : regs — this family takes an immediate " \
    "with no guard. Model-consistency; enters at `inferred`."
DIVSEED_DOC = MODEL + "divseed: N = (y & 8) ? R : regs[2*mode] — the " \
    "declared variant is the Y < 8 case; Y bit 3 takes N from rY (core " \
    "comment 2026-10-29 raw_e10_*). Model-consistency; `inferred`."
XFREE_DOC = MODEL + "absy: v = fabs(Y) never reads X — X is inert bits. " \
    "Model-consistency; `inferred`."

BITWISE = {"and", "andn", "or", "orn", "xor", "xnor"}
IMM_CAPABLE = BITWISE | {"absadd", "subabs", "min", "max", "minn", "maxn",
                         "absx", "absy", "cmp"}
TWINNABLE = BITWISE | {"shl", "shr", "shrn", "frexp"}     # pinned evens
# operands the core never reads for these families (inert bits)
FREE_OP = {"absx": "Y", "absy": "X", "divseed": "X"}
GENERATED_SUFFIX = ("1", "i", "1i", "f", "1f")


def variant(v, suffix, when_extra, fields_extra=None, doc=MODEL, result=""):
    fields_extra = fields_extra or {}
    t = copy.deepcopy(v)
    t["mnemonic"] = v["mnemonic"] + suffix
    t["status"] = "inferred"
    t["quarantine"] = dict(QUARANTINE)
    t["when"] = dict(v.get("when", {}))
    for k, val in when_extra.items():
        t["when"][k] = val
    t["fields"] = dict(v.get("fields", {}))
    for k, spec in fields_extra.items():
        t["fields"][k] = spec
    if result:
        t["result"] = v.get("result", "") + result
    t["evidence"] = list(v.get("evidence", [])) + \
        [{"kind": "model-consistency", "tag": doc}]
    return t


def main():
    write = "--write" in sys.argv
    isa = json.load(open(ISA))
    form = next(f for f in isa["instructions"] if f.get("name") == "alu_b")
    names_all = {v["mnemonic"] for v in form["variants"]}
    gens = {v["mnemonic"] for v in form["variants"]
            if v["mnemonic"] == "divseedr"
            or (v["mnemonic"].endswith(GENERATED_SUFFIX)
                and v["mnemonic"][:-1] in names_all)}
    base = [v for v in form["variants"] if v["mnemonic"] not in gens]
    base_names = {v["mnemonic"] for v in base}
    out, added = [], []
    # bnoop: core b_op `d >= 8 && b == 0xF` dispatch acts only on b76 in
    # {0, 1} (sfu / f4..f7); b76 = 2/3 returns without writing — inert.
    # Model-consistency (dspcore.h b_op, 2026-12-12); enters at `inferred`.
    tmpl = next(x for x in base if x["mnemonic"] == "absx")
    for e in (2, 3):
        t = copy.deepcopy(tmpl)
        t["mnemonic"] = "bnoop%d" % e
        t["status"] = "inferred"
        t["quarantine"] = dict(QUARANTINE)
        t["when"] = {"D": {"ge": 8}, "b11_8": 15, "e_family": e}
        t["fields"] = {"D": {"from": "D"}, "X": {"from": "X"},
                       "mode": {"from": "mode"}, "Y": {"from": "Y"},
                       "b11_8": {"from": "b11_8"},
                       "e_family": {"from": "e_family"}}
        t["shows"] = list(tmpl.get("shows", []))
        t["result"] = "nothing: the b76 dispatch returns (inert word)"
        t["evidence"] = [{"kind": "model-consistency",
                          "tag": "dspcore.h b_op: d >= 8 && b == 0xF "
                                 "dispatches b76 = 0 (sfu) and 1 (f4..f7); "
                                 "b76 = %d returns without writing. "
                                 "Model-consistency; `inferred`." % e}]
        out.append(t); added.append("bnoop%d" % e)
    for v in base:
        out.append(v)
        m, w = v["mnemonic"], v.get("when", {})
        fam_srcs = {m: [v]}
        if m == "divseed":
            t = variant(v, "", {"Y": {"ge": 8}}, doc=DIVSEED_DOC,
                        result=" with N = rY (Y bit 3 set)")
            t["mnemonic"] = "divseedr"
            out.append(t); added.append("divseedr")
            fam_srcs[m].append(t)
            for src in fam_srcs[m]:
                t = variant(src, "f", {},
                            {"X": {"from": "X",
                                   "$doc": "inert: the core never reads X "
                                           "(N comes from mode/rY); the bits "
                                           "ride verbatim"}},
                            doc=XFREE_DOC, result=" (X inert)")
                t["shows"] = sorted(set(t.get("shows", [])) | {"X"})
                out.append(t); added.append(src["mnemonic"] + "f")
            continue
        twin = (isinstance(w.get("b11_8"), int) and w["b11_8"] != 14
                and m in TWINNABLE)
        if twin:
            t = variant(v, "1", {"b11_8": w["b11_8"] + 1}, doc=TWIN_DOC)
            out.append(t); added.append(m + "1")
            fam_srcs[m].append(t)
        if m in IMM_CAPABLE and w.get("mode") == 0:
            t = variant(v, "i", {"mode": {"ge": 1}},
                        {"mode": {"operand_mode": "Y"}},
                        doc=IMM_DOC, result=" (immediate Y)")
            out.append(t); added.append(m + "i")
            fam_srcs[m].append(t)
            if twin:
                t = variant(out[-2], "i", {"mode": {"ge": 1}},
                            {"mode": {"operand_mode": "Y"}},
                            doc=IMM_DOC, result=" (immediate Y)")
                out.append(t); added.append(m + "1i")
                fam_srcs[m].append(t)
        if m in FREE_OP:
            op = FREE_OP[m]
            for src in fam_srcs[m]:
                t = variant(src, "f", {},
                            {op: {"from": op,
                                  "$doc": "inert: %s never reads %s; the "
                                          "bits ride verbatim" % (m, op)}},
                            doc=XFREE_DOC, result=" (%s inert)" % op)
                t["shows"] = sorted(set(t.get("shows", [])) | {op})
                out.append(t); added.append(src["mnemonic"] + "f")
    names = [v["mnemonic"] for v in out]
    assert len(names) == len(set(names)), "mnemonic collision"
    form["variants"] = out
    print("B variants: base %d, generated %d -> %d" %
          (len(base), len(added), len(out)))
    print(" ", " ".join(sorted(added)))
    if write:
        json.dump(isa, open(ISA, "w"), indent=1, ensure_ascii=False)
        print("wrote", ISA)
    else:
        print("(dry run; --write to apply)")


if __name__ == "__main__":
    main()
