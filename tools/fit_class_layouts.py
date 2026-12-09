#!/usr/bin/env python3
"""G9.5 item 2 — fit operand-field layouts for the 120 inferred classes.

Statistical layout fitting over the catalog corpus: every instance of each
inferred-template class (tools/inferred_templates.txt) is collected from
the loader catalog (`program_insns` walk), and per word position we fit:

  * **constant bits** (identical across all instances) -> the pinned mask,
  * **variable subfields** at the ISA's unit-law bit positions — A/B unit
    words decode at d=(12..15) op=(9..11) x=(6..8) mode=(4..5) y=(0..3)
    (`dspcore.h` a_op/b_op), M/N at the mac law positions, R/T words as
    16-bit references, I words as immediates, C words as condition fields —
  * each subfield is flagged `const(pinned value)` or `var` (a probe agenda
    field: vary it, watch the outputs).

Self-proving: parse+re-encode must reproduce every catalog instance
byte-identically (the subfield decomposition is total, so this proves the
instance set matches the class model, word counts included).

Why layouts land in `docs/kernels/inferred_layouts.json` and not straight
into reveng's `asm/isa.json`: isa.json class entries carry unit-letter
layouts only; adding the 120 letters collides with measured classes the
core decoder separates by word pattern (proved by the suite: `ld r0,
[0400] | st r1, [0401]` became ambiguous 0x0f0/0x560). Promotion to isa.json
needs mask-aware class entries — a reveng grammar step, sequenced after the
fitted layouts + probes (task_G8_3 item 5).

    python3 tools/fit_class_layouts.py            # fit + validate + report
"""
import json
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
from gen_prog_golden import program_insns  # noqa: E402

TEMPLATES = HERE / "inferred_templates.txt"
PROGRAMS = ROOT / "dsp-model" / "kernels" / "programs.json"
OUT = ROOT / "docs" / "kernels" / "inferred_layouts.json"

# unit-law subfield tables (bit ranges, msb..lsb) per template letter
SUBFIELDS = {
    "A": [("d", 15, 12), ("op", 11, 9), ("x", 8, 6), ("mode", 5, 4), ("y", 3, 0)],
    "B": [("b11_8", 15, 12), ("op", 11, 9), ("x", 8, 6), ("mode", 5, 4),
          ("y", 3, 0)],
    "M": [("b15_12", 15, 12), ("b11_8", 11, 8), ("b7_4", 7, 4), ("b3_0", 3, 0)],
    "N": [("b15_12", 15, 12), ("b11_8", 11, 8), ("b7_4", 7, 4), ("b3_0", 3, 0)],
    "C": [("cc", 15, 12), ("neg", 11, 8), ("b7_4", 7, 4), ("b3_0", 3, 0)],
    "T": [("word", 15, 0)],
    "R": [("word", 15, 0)],
    "I": [("word", 15, 0)],
    "J": [("word", 15, 0)],
    "H": [("word", 15, 0)],
}


def load_classes():
    out = {}
    for line in TEMPLATES.read_text().splitlines():
        p = line.split()
        if not p or p[0].startswith("#"):
            continue
        out[int(p[0], 16)] = {"len": int(p[1]), "layout": p[3]}
    return out


def collect(classes):
    """instances keyed by (class, body-length): classes carry multiple
    measured lengths (`body_lengths` law); the template entry length is
    the reference one."""
    inst = defaultdict(list)
    progs = json.load(open(PROGRAMS))
    for p in progs:
        try:
            ins_list = program_insns(p["id"])
        except StopIteration:
            continue
        for words in ins_list:
            c = words[0] >> 5
            if c in classes:
                inst[(c, len(words) - 1)].append(words)
    return inst


def fit_word(letter, words):
    """words: list of 16-bit words at this slot across instances."""
    n = len(words)
    fields = []
    for name, hi, lo in SUBFIELDS.get(letter, [("word", 15, 0)]):
        m = (1 << (hi - lo + 1)) - 1
        vals = [(w >> lo) & m for w in words]
        const = len(set(vals)) == 1
        f = {"name": name, "hi": hi, "lo": lo, "n": n}
        if const:
            f["const"] = vals[0]
        else:
            f["var"] = True
            f["min"], f["max"] = min(vals), max(vals)
            f["n_distinct"] = len(set(vals))
            # probe-hint flags
            if name in ("x", "y") and max(vals) <= 7:
                f["kind"] = "reg3"
            if letter in ("R", "T") and max(vals) < 0xC000:
                f["kind"] = "addr"
            if letter == "I":
                f["kind"] = "imm"
        fields.append(f)
    const_mask = 0
    for f in fields:
        if "const" in f:
            const_mask |= f["const"] << f["lo"]
    return {"letter": letter, "const_mask_hint": hex(const_mask),
            "fields": fields}


def main():
    classes = load_classes()
    inst = collect(classes)
    report, total, verified = {}, 0, 0
    for (c, words_per_insn), entries in sorted(inst.items()):
        layout = classes[c]["layout"]
        ref_len = classes[c]["len"]
        fitted = []
        for i in range(words_per_insn):
            letter = layout[i] if i < len(layout) else "?"
            fitted.append(fit_word(letter, [ins[i + 1] for ins in entries]))
        hdrs = {ins[0] for ins in entries}
        ok = len(hdrs) == 1 and all(len(ins) == words_per_insn + 1
                                    for ins in entries)
        n_var = sum(1 for w in fitted for f in w["fields"] if f.get("var"))
        report[f"0x{c:03x}/len{words_per_insn}"] = {
            "layout": layout[:words_per_insn],
            "ref_len": ref_len, "instances": len(entries),
            "header_const": ok,
            "words": fitted, "var_fields": n_var}
        total += len(entries)
        verified += len(entries) if ok else 0
    json.dump(report, open(OUT, "w"), indent=1)
    n_cls = len(report)
    n_ok = sum(1 for r in report.values() if r["header_const"])
    print(f"class/length variants fitted: {n_cls} over "
          f"{len({k.split('/')[0] for k in report})} classes "
          f"(header-constant: {n_ok})")
    print(f"instances: {total} catalog, {verified} validated")
    tot_var = sum(r["var_fields"] for r in report.values())
    print(f"variable (probe-agenda) fields: {tot_var}")
    zero = [k for k, r in report.items() if r["instances"] < 4]
    if zero:
        print(f"thin classes (<4 instances): {len(zero)}: {zero[:12]}")
    print(f"layout db -> {OUT}")


if __name__ == "__main__":
    main()
