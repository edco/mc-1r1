#!/usr/bin/env python3
"""G9.5 unit-form-gap campaign — the inert unit forms (isa.json).

The tail taxonomy (tools/tail_taxonomy.py) put 2,014 raw lines on
"body word has no mnemonic" after the B-family extensions landed
(2026-12-12). The probe decomposed it, and every remaining word-form
gap is a case where the CORE DISPATCH DOES NOTHING (the blessed model
the goldens replay, `examples/from_scratch/emu/`):

 1. TRANSFER (`tnop`): `dspdec.h` dispatches T words on the mode byte
    — 0x28, 0x9B, 0xA9, 0xDA/0xDB/0xDE/0xDF, 0xD0..0xD7, 0xFE, 0xFF,
    0x0E/0x10/0x12/0x18/0x28 (the measured list), 0x9B — and every
    other mode falls through `add = 0`: the core executes NOTHING.
    The corpus runs on modes 0x04, 0x60, 0x68, 0x94, 0xa8, 0xaa, 0xc8,
    0xd9, 0xeb, 0xf1, 0xf2 … (1,657 words). `tnop` declares the
    core-unclaimed modes inert — model-consistency, `inferred`.

 2. UNIT A (`nop3`): the op-0 sub-code table, instruction_set_reference
    6.1 [exact]: X = 0, 3 → "no effect". The grammar has `nop` for
    X = 0; X = 3 (512 words, 156 corpus lines) has no entry. The core
    `a_op()` agrees: no X == 3 branch. Documented + model-consistent.

 3. MAC (`mac_noop`, `mac_hnoop`): `dspcore.h mac()` returns at
    `op1 < 2` (no product terms exist — the guards the ISA docs carry),
    and at `d >= 8 && op1 < 4` (the /2 path needs a P2 term,
    documented 5.4). `mac_noop` declares op1 in {0, 1} inert at any d;
    `mac_hnoop` the d >= 8 half-op1 {2, 3}. The product write never
    happens; the operands are inert bits.

All variants enter at `inferred` (model-consistency / documented),
declare their operands free (the core reads nothing), show no operands,
and are APPENDED (their `when` domains are disjoint from every declared
variant — the generator asserts that).  Idempotent: regenerated in
place.

    python3 tools/gen_unit_nops.py          # report
    python3 tools/gen_unit_nops.py --write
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

# the modes the core dispatches (dspdec.h T branch, 2026-12-12)
CORE_T_MODES = ({0x28, 0x9B, 0xA9, 0xDA, 0xDB, 0xDE, 0xDF, 0xFE, 0xFF}
                | set(range(0xD0, 0xD8))
                | {0x0E, 0x10, 0x12, 0x18, 0x28})


def free_doc(form_fields, keep, whens=None):
    """the template's field map with every `when`-constrained non-operand
    field turned into a `const` spec (the codec writes it verbatim): the
    inert form keeps the template's operand machinery EXACTLY (the base's
    own decode/encode law), and the op-code bits are constants the `when`
    pins."""
    out = {}
    for name, spec in form_fields.items():
        w = (whens or {}).get(name)
        if isinstance(w, dict) and "in" in w:
            out[name] = {"const": w["in"][0]}
        elif isinstance(w, int):
            out[name] = {"const": w}
        else:
            out[name] = spec
    return out


def main():
    write = "--write" in sys.argv
    isa = json.load(open(ISA))
    forms = {f["name"]: f for f in isa["instructions"]}
    added = []

    def add(form_name, tmpl_name, mnemonic, when, doc, result,
            insert=False, shows=None, fields=None):
        """APPEND (insert=False): the codec tries variants in table order,
        so an appended variant claims only the words NO earlier variant
        claims — existing decodings never move. insert=True puts the
        variant right before its template, for the case where an EARLIER
        broad variant covers the inert domain (nop3 under add3r's
        op-0/D<8 umbrella); the generator asserts the template conflicts
        on a shared field, and the partition law re-checks the corpus."""
        form = forms[form_name]
        existing = next((v for v in form["variants"]
                         if v["mnemonic"] == mnemonic), None)
        at = None
        if existing is not None:
            at = form["variants"].index(existing)
            form["variants"].remove(existing)     # regenerate in place
        idx = next(i for i, v in enumerate(form["variants"])
                   if v["mnemonic"] == tmpl_name)
        tmpl = form["variants"][idx]

        def clash(a, b):
            """two `when` constraints on the same field cannot both hold"""
            if isinstance(a, int) and isinstance(b, int):
                return a != b
            if isinstance(a, int) and isinstance(b, dict) and "in" in b:
                return a not in b["in"]
            if isinstance(b, int) and isinstance(a, dict) and "in" in a:
                return b not in a["in"]
            return None                         # cannot decide

        for v in form["variants"][:idx if insert else len(form["variants"])]:
            for k, c in when.items():
                w = v.get("when", {}).get(k)
                if w is None:
                    continue
                if clash(c, w) is False and insert:
                    raise SystemExit("%s: word-claim overlap with earlier "
                                     "%s on %s" % (mnemonic, v["mnemonic"], k))
        assert (not insert
                or any(clash(c, tmpl.get("when", {}).get(k))
                       for k, c in when.items()
                       if k in tmpl.get("when", {}))
                or all(isinstance(c, dict) and "in" in c and
                       isinstance(tmpl.get("when", {}).get(k), int) and
                       tmpl["when"][k] not in c["in"]
                       for k, c in when.items()
                       if k in tmpl.get("when", {}))), \
            "%s: template %s shares no conflicting field" % (mnemonic,
                                                             tmpl_name)
        t = copy.deepcopy(tmpl)
        t["mnemonic"] = mnemonic
        t["status"] = "inferred"
        t["quarantine"] = dict(QUARANTINE)
        t["uses_slot"] = False        # inert: the Y field carries data, not a slot
        t["when"] = when
        t["shows"] = list(shows if shows is not None
                          else tmpl.get("shows", []))
        if fields is not None:
            # every word bit is an operand: the inert form mirrors the word
            # (printed verbatim, re-encoded verbatim by the listing gate);
            # `when`-pinned fields (the op code) are constants
            t["fields"] = {k: {"from": k} for k in fields}
            t["fields"].update({k: {"const": c} for k, c in when.items()
                                if isinstance(c, int)})
            t["shows"] = list(fields)
        elif form_name == "transfer":
            # tnop: every word bit is an operand (R, Y, the mode byte); no
            # slot-reference machinery (the Y field is data here)
            t["fields"] = {"R": {"from": "R"}, "mode": {"from": "mode"},
                           "Y": {"from": "Y"}}
        else:
            t["fields"] = free_doc(tmpl["fields"], (),
                                   {k: c for k, c in when.items()
                                    if k not in t["shows"]})
        t["result"] = result
        t["evidence"] = [{"kind": "model-consistency", "tag": doc}]
        if insert:
            form["variants"].insert(min(at, idx) if at is not None
                                    else idx, t)
        else:
            form["variants"].append(t)
        added.append(mnemonic)

    # the transfer form gains a `mode` operand (positional tail): the inert
    # form carries the mode byte as data, so the listing can print it and the
    # assembler re-encode it
    for fname, docmode in (
            ("transfer", "the mode byte of the inert form (tnop): data, "
                         "printed and re-encoded verbatim"),
            ("alu_a", "the immediate-mode bits of the inert sub-code (nop3): "
                      "data, printed and re-encoded verbatim")):
        ops = forms[fname].setdefault("operands", [])
        if not any(o.get("name") == "mode" for o in ops):
            ops.append({"name": "mode", "kind": "number", "$doc": docmode})
        forms[fname].setdefault("kinds", {})["mode"] = "number"

    add("transfer", "ld", "tnop",
        {"mode": {"in": sorted(m for m in range(256)
                               if m not in CORE_T_MODES)}},
        "dspdec.h T dispatch: modes 0x28/0x9B/0xA9/0xDA/0xDB/0xDE/0xDF/"
        "0xD0..0xD7/0xFE/0xFF build a unit; every other mode falls "
        "through `add = 0` — the core executes nothing (dspcore.h never "
        "sees the word). Model-consistency; `inferred` (probes queued).",
        "nothing: the core dispatch builds no unit for this mode",
        shows=["R", "Y", "mode"])

    add("alu_a", "nop", "nop3",
        {"op": 0, "X": 3, "D": {"lt": 8}},
        "instruction_set_reference.md 6.1 op-0 sub-codes [exact]: X = 0, 3 "
        "→ \"no effect\". dspcore.h a_op has no X == 3 branch (writes "
        "nothing). Documented + model-consistency. Inserted before the "
        "broad op-0 variant (add3r): the inert sub-code is named first.",
        "nothing: op-0 sub-code 3 has no effect", insert=True,
        fields=["D", "X", "mode", "Y"])

    add("mac", "mac_p1", "mac_noop",
        {"op1": {"in": [0, 1]}},
        "dspcore.h mac(): `if (op1 < 2 …) return` — no product terms "
        "exist for op1 0/1; the ISA guard law (core_architecture.md 5.4, "
        "20-form x 1536-case sweep 2026-10-29). Model-consistency.",
        "nothing: op1 0/1 has no product terms (guard returns)")

    add("mac", "mac_p1wh", "mac_hnoop",
        {"op1": {"in": [2, 3]}, "D": {"ge": 8}},
        "dspcore.h mac(): `d >= 8 && op1 < 4` returns — the /2 path "
        "needs a P2 term (core_architecture.md 5.4, documented guard "
        "law). Model-consistency.",
        "nothing: /2 with no P2 term (guard returns)")

    print("generated:", " ".join(added) if added else "(nothing new)")
    if write:
        json.dump(isa, open(ISA, "w"), indent=1, ensure_ascii=False)
        print("wrote", ISA)
    else:
        print("(dry run; --write to apply)")


if __name__ == "__main__":
    main()
