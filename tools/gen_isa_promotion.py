#!/usr/bin/env python3
"""G9.5 item 2 — promote the 120 layout-DB classes into reveng's asm isa.json.

Input: `docs/kernels/inferred_layouts.json` (the template classes) merged
with `docs/kernels/raw_layouts.json` (the G9.5 raw-class grammar campaign
fits, `tools/fit_raw_layouts.py`, 2026-12-12).

Mechanical entry generation (regeneration is the maintenance path): every
(class, length) variant of `docs/kernels/inferred_layouts.json` becomes a
mask-aware isa.json class entry:

    "0x1b0": {"layout": "BBC", "status": "inferred",
              "body_lengths": [3],
              "pattern": {"3": [[mask, value], ...]},   # per body word, null = free
              "$doc": "..."}

The pattern is the fitted constant-bit signature (`fit_class_layouts.py`):
per word, the union of the const-field pins, strengthened with the bits that
are constant across the whole [min,max] domain of every var field (sound:
those bits are constant across all observed instances, hence across the
fitted domain). A word matches a patterned class only if
`(word & mask) == value` per word, and only at the lengths the pattern
names — this is what keeps letter collisions with measured classes apart
(the 0x0f0/0x560 law, task_G9_5).

Honesty: entries enter at `inferred` and below, never above — this is a
syntax fit (the layout DB certifies structure, not semantics; unit
semantics ride on the G8.3 probe agenda). Thin variants (<4 instances)
carry a low-confidence note.

Variants excluded as residue (a collision the mask mechanism cannot
separate, e.g. an all-variable word prefix shared with a measured class)
live in `tools/isa_promotion_residue.json` with their collision partner and
evidence; the generator drops those lengths (and whole classes whose every
length is excluded). Nothing else about the table is touched: the 139
pre-existing class entries pass through untouched.

    python3 tools/gen_isa_promotion.py            # merge into reveng asm/isa.json
    python3 tools/gen_isa_promotion.py --check    # report only
"""
import argparse
import json
import os
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
from layout import prefix_length  # noqa: E402  (the shared unit-prefix law)
import isa                        # noqa: E402  (the free-bit law: variant fields)
LAYOUTS = os.path.join(ROOT, "docs", "kernels", "inferred_layouts.json")
RAW_LAYOUTS = os.path.join(ROOT, "docs", "kernels", "raw_layouts.json")
TEMPLATES = os.path.join(HERE, "inferred_templates.txt")
RESIDUE = os.path.join(HERE, "isa_promotion_residue.json")
ISA_JSON = os.path.join(RPR, "asm", "isa.json")

THIN = 4  # variants below this instance count carry a low-confidence note


def load_templates():
    """class -> full layout string (the template's per-word unit law)"""
    out = {}
    for line in open(TEMPLATES):
        p = line.split()
        if p and not p[0].startswith("#"):
            out[int(p[0], 16)] = p[3]
    return out


def load_residue():
    if not os.path.exists(RESIDUE):
        return {}
    raw = json.load(open(RESIDUE)).get("exclude", {})
    out = {}
    for key, why in raw.items():
        cls, _, length = key.partition("/")
        out.setdefault(int(cls, 16), {})[length] = why
    return out


def interval_pin(lo, hi, width, shift):
    """(mask, value): the bits every value in [lo, hi] shares, in word coords.

    Bits above msb(lo^hi) agree between lo and hi, and every value between
    them agrees too — a sound pin from the fitter's min/max domain."""
    agree = ~((1 << (lo ^ hi).bit_length()) - 1)
    field = (1 << width) - 1
    mask = (agree & field) << shift
    return mask, (lo & agree & field) << shift


def free_bits_by_letter(table):
    """letter -> (word0, word1) masks of the bits the codec leaves free.

    The listing law (spec 14, DISCREPANCIES D3): bits a variant declares free
    have no semantic value — the `.free` directive restores them, the reschedule
    glue drops them, and the reference model masks them. A class mask may pin
    only what the encoding reproduces from operands, so the union of every
    variant's free bits (over every form that can own the letter) is removed
    from the fitted mask. A MAC's N word is its second word: the form's
    `_word: 1` free fields (op2 selectors, coefficient fields) free it."""
    out = {}
    for letter, names in table.units.items():
        m0 = m1 = 0
        for name in names:
            form = table.forms_by_name[name]
            for v in form.variants:
                for fname, src in v.fields.items():
                    if isinstance(src, dict) and src.get("free"):
                        spec = form.field_spec(fname)
                        w = ((1 << (spec["msb"] - spec["lsb"] + 1)) - 1) << spec["lsb"]
                        if spec.get("_word", 0):
                            m1 |= w
                        else:
                            m0 |= w
                if form.form == "mac":
                    m0 |= 0x0008          # bit 3 of a register Y (DISCREPANCIES D3)
        out[letter] = (m0, m1)
    mac_w1 = out.get("M", (0, 0))[1]
    out["N"] = (mac_w1, 0)                # the N word is the MAC's second word
    for letter in ("R", "I"):
        out[letter] = (0, 0)              # slot data: the line writes it verbatim
    return out


def word_pin(word, free):
    """one fitted word -> [mask, value]: pins per field (const, interval),
    minus the letter's free bits; a word with nothing pinned -> None"""
    mask = value = 0
    for f in word["fields"]:
        width = f["hi"] - f["lo"] + 1
        if "const" in f:
            mask |= ((1 << width) - 1) << f["lo"]
            value |= f["const"] << f["lo"]
        elif "min" in f and "max" in f:
            m, v = interval_pin(f["min"], f["max"], width, f["lo"])
            mask |= m
            value |= v
    mask &= ~free
    value &= mask
    if not mask:
        return None
    return [mask, value]


def build_entries(layouts, templates, residue):
    free_by = free_bits_by_letter(isa.Table.load())
    by_class = defaultdict(dict)
    for key, rec in layouts.items():
        cls_s, _, len_s = key.partition("/len")
        cls = int(cls_s, 16)
        by_class[cls][int(len_s)] = rec

    entries, thin_notes, skipped = {}, [], []
    for cls in sorted(by_class):
        layout = templates.get(cls)
        variants = by_class[cls]
        keep = {}
        for body_len, rec in sorted(variants.items()):
            why = residue.get(cls, {}).get(len_s := f"len{body_len}")
            if not why and body_len < prefix_length(layout):
                # the grammar cannot express a body shorter than the layout's
                # unit prefix (e.g. 0x6d4: template AACCAAAAC, instances len8)
                why = {"collision": "grammar: length %d is below the template "
                                    "layout's unit prefix (%d words)"
                                  % (body_len, prefix_length(layout)),
                       "evidence": "fit_class_layouts.py: fitted letters %r carry no "
                                   "slot letters at the tail" % rec["layout"]}
            if why:
                skipped.append((key_of(cls, body_len), why))
                continue
            # layout law: the fitted letters are the template's prefix
            assert rec["layout"] == layout[:len(rec["layout"])], (cls, body_len)
            keep[body_len] = [word_pin(w, free_by.get(w["letter"], free_by["I"])[0])
                              for w in rec["words"]]
            if rec["instances"] < THIN:
                thin_notes.append((key_of(cls, body_len), rec["instances"]))
        if not keep:
            continue
        doc = ("G9.5 item 2 syntax fit (2026-12-09, regenerated by "
               "mc-1r1/tools/gen_isa_promotion.py): per-word constant-bit masks fitted "
               "by mc-1r1/tools/fit_class_layouts.py over the loader catalog "
               "(docs/kernels/inferred_layouts.json); patterns pin fitted const fields "
               "plus bits constant across each fitted [min,max] domain, minus bits free "
               "in any variant of the unit form (spec 14, DISCREPANCIES D3). Templates law: "
               "re/dsp_templates.txt. Instances per length: %s. Syntax fit: unit "
               "semantics unprobed (mc-1r1/docs/kernels/g9_5_probes.json); this entry "
               "certifies nothing above inferred."
               % ", ".join("%d:%d" % (L, variants[L]["instances"]) for L in sorted(keep)))
        for L in sorted(keep):
            if variants[L]["instances"] < THIN:
                doc += (" low-confidence: length %d is a thin variant (%d instances)"
                        % (L, variants[L]["instances"]))
        entries["0x%03x" % cls] = {
            "layout": layout,
            "status": "inferred",
            "body_lengths": sorted(keep),
            "pattern": {str(L): keep[L] for L in sorted(keep)},
            "$doc": doc,
        }
    return entries, thin_notes, skipped


def key_of(cls, body_len):
    return "0x%03x/len%d" % (cls, body_len)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="report without writing")
    args = ap.parse_args()

    layouts = json.load(open(LAYOUTS))
    if os.path.exists(RAW_LAYOUTS):
        # G9.5 grammar campaign: raw-class fits (fit_raw_layouts.py); same
        # keys re-fit the mask-promoted classes at their raw lengths
        layouts.update(json.load(open(RAW_LAYOUTS)))
    templates = load_templates()
    residue = load_residue()
    entries, thin, skipped = build_entries(layouts, templates, residue)

    table = json.load(open(ISA_JSON))
    before = sum(1 for k in table["classes"] if not k.startswith("$"))
    merged = dict(table["classes"])
    added = sum(1 for k in entries if k not in merged)
    # regeneration is the maintenance path: drop entries this script generated
    # that the current inputs no longer support (residue must leave the table)
    drops = [k for k, v in merged.items()
             if k not in entries and not k.startswith("$")
             and isinstance(v, dict) and "gen_isa_promotion.py" in str(v.get("$doc", ""))]
    for k in drops:
        del merged[k]
    # regeneration must not destroy probe-earned per-length status or the
    # $probe audit record: carry those fields over from the replaced entry
    for k, ent in entries.items():
        old = merged.get(k)
        if isinstance(old, dict):
            for f in ("status_by_length", "$probe"):
                if f in old:
                    ent[f] = old[f]
    merged.update(entries)
    merged["$doc"] = table["classes"]["$doc"]
    table["classes"] = {k: v for k, v in
                        sorted(merged.items(),
                               key=lambda kv: (-1 if kv[0] == "$doc"
                                               else int(kv[0], 16)))}

    print("layout db variants: %d; promoted classes: %d (%d new, %d refreshed); "
          "promoted lengths: %d; thin: %d; residue-excluded: %d; dropped: %d; "
          "table classes: %d -> %d"
          % (len(layouts), len(entries), added, len(entries) - added,
             sum(len(e["pattern"]) for e in entries.values()), len(thin),
             len(skipped), len(drops), before,
             sum(1 for k in table["classes"] if not k.startswith("$"))))
    for key, why in skipped:
        print("  excluded %s: %s" % (key, why.get("collision", why.get("reason", ""))))
    if args.check:
        return
    with open(ISA_JSON, "w", encoding="utf-8") as fh:
        fh.write(json.dumps(table, indent=2, ensure_ascii=False) + "\n")
    print("wrote", ISA_JSON)


if __name__ == "__main__":
    main()
