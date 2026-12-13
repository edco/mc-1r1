#!/usr/bin/env python3
"""The ISA gap register (goal 2026-12-12: understanding the ISA and its
semantics; round-trip is only the hygiene gate that proves we are not
lying to ourselves).

Every gap in understanding, enumerated from artifacts (not prose):
  1. quarantined variants   — claims whose evidence is model-consistency
                              only (asm/isa.json `quarantine`); transcription
                              permitted, ground-truth consumption not
  2. unmodeled word space   — words the EVIDENCE-ONLY grammar (quarantine
                              off) gives no mnemonic to, per letter family
  3. raw-tail causes        — the evidence-grammar listing tail by cause
                              (docs/kernels/raw_tail_taxonomy.json)
  4. queued probes          — the probe ID that resolves each gap

Output: docs/kernels/isa_gaps.json (machine) and docs/kernels/ISA-GAPS.md
(the human ledger; regenerate, never hand-edit).
"""
import collections
import hashlib
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
import isa                                    # noqa: E402

OUT_JSON = os.path.join(ROOT, "docs", "kernels", "isa_gaps.json")
OUT_MD = os.path.join(ROOT, "docs", "kernels", "ISA-GAPS.md")

# probe queue (IDs of record: KERNELS-SURVEY-1 section 10)
PROBES = {
    "tnop": "P6-TNOP-MODES (17 modes in corpus use). Context evidence "
             "(tools/tnop_context.py, 2026-12-12): 0xa8 (952 uses) and "
             "12 others show register-adjacency AT or BELOW chance and "
             "boundary clustering — inert-consistent; 0x04 (32: wr/rd "
             "adjacency 8x chance), 0x20 (12: rd 100%), 0x70 (4: wr "
             "100%) are CONTENT-LIKE — inert reading refuted offline, "
             "probe FIRST (12 seeds, state diff).",
    "nop3": "P6-NOP3 (op-0 sub-code 3 inert)",
    "mac_noop": "P6-MAC-NOOP (op1 0/1 guard)",
    "mac_hnoop": "P6-MAC-NOOP (op1 2/3, D >= 8 guard)",
    "ldb5ds": "P6-XB5-DIR (probes-v6 #6: store-side direction)",
}


def main():
    isa_raw = open(os.path.join(RPR, "asm", "isa.json"), "rb").read()
    isa_sha = hashlib.sha256(isa_raw).hexdigest()[:16]
    isa_data = json.loads(isa_raw)
    quar = collections.defaultdict(list)
    for f in isa_data["instructions"]:
        for v in f.get("variants", []):
            if "quarantine" in v:
                quar[f["name"]].append(
                    {"mnemonic": v["mnemonic"],
                     "evidence": v["quarantine"]["evidence"],
                     "probe": PROBES.get(v["mnemonic"],
                                         "P6-GEN-CLAIMS (B-family twins/imm/"
                                         "inert-operand: one batched probe "
                                         "per law)")})

    off = isa.Table.load(quarantine="off")
    # 2. unmodeled word space per letter (the letter chain's forms)
    gaps_words = {}
    for letter, form_name in (("A", "alu_a"), ("B", "alu_b"),
                              ("M", "mac"), ("T", "transfer")):
        form = off.forms_by_name[form_name]
        import codec
        free = [w for w in range(1 << 16)
                       if codec.decode(form, [w, 0, 0] if letter == "M"
                                      else [w])[0] is None]
        by_field = collections.Counter()
        for w in free:
            by_field[(w >> 4) & 0xFF if letter == "T" else
                     (w >> 11) & 0x1F] += 1
        gaps_words[letter] = {"unmodeled_words": len(free),
                              "clusters": by_field.most_common(8)}

    # 3. raw-tail causes under the evidence grammar
    tax_path = os.path.join(ROOT, "docs", "kernels", "raw_tail_taxonomy.json")
    tail = {}
    if os.path.exists(tax_path):
        d = json.load(open(tax_path))
        tail = {"probed_raw_insns": d.get("n_raw"),
                "grammar": d.get("grammar", "unknown"),
                "causes": {k: v["count"]
                           for k, v in sorted(d["reasons"].items(),
                                              key=lambda kv: -kv[1]["count"])}}

    reg = {"isa_sha": isa_sha,
           "quarantined_variants": {k: v for k, v in quar.items()},
           "unmodeled_word_space_evidence_grammar": gaps_words,
           "raw_tail_evidence_grammar": tail}
    json.dump(reg, open(OUT_JSON, "w"), indent=1)

    md = ["# ISA gap register (auto-generated: tools/gap_register.py)",
          "",
          "Goal: understanding the ISA and semantics. Round-trip byte-identity",
          "is the hygiene gate. Every gap below has a probe of record; none",
          "may be closed by declaring words inert.",
          "",
          "## 1. Quarantined claims (transcription permitted, semantics under audit)",
          ""]
    for fam, vs in sorted(quar.items()):
        md.append("### family `%s` — %d variants" % (fam, len(vs)))
        for v in vs:
            md.append("- `%s`: %s → probe `%s`"
                      % (v["mnemonic"], v["evidence"], v["probe"]))
        md.append("")
    md += ["## 2. Unmodeled word space (evidence-only grammar)", "",
           "| letter | words with no mnemonic | top clusters |", "|---|---|---|"]
    for letter, g in gaps_words.items():
        top = ", ".join("%#x:%d" % (k, n) for k, n in g["clusters"][:5])
        md.append("| %s | %d | %s |" % (letter, g["unmodeled_words"], top))
    md += ["", "## 3. Raw-tail causes (evidence grammar)", ""]
    for k, n in tail.get("causes", {}).items():
        md.append("- %d — %s" % (n, k))
    md.append("")
    # Preserve append-only dated dispositions/corrections in ISA-GAPS.md:
    # split at explicit marker or first dated `## 202X-` section so
    # regenerating the tables NEVER clobbers the append-only log.
    marker = "<!-- APPEND-ONLY LOG BELOW (preserved by tools/gap_register.py) -->"
    preserved = ""
    if os.path.exists(OUT_MD):
        existing = open(OUT_MD).read()
        if marker in existing:
            preserved = existing[existing.index(marker):]
        else:
            m = re.search(r"^## 202\d-", existing, re.M)
            if m:
                preserved = marker + "\n\n" + existing[m.start():]
    header_md = "\n".join(md)
    if preserved:
        full_md = header_md.rstrip() + "\n\n" + preserved.lstrip()
    else:
        full_md = header_md.rstrip() + "\n\n" + marker + "\n"
    open(OUT_MD, "w").write(full_md)
    print("quarantined:", sum(len(v) for v in quar.values()),
          "| word gaps:",
          {k: v["unmodeled_words"] for k, v in gaps_words.items()})
    print("->", OUT_JSON)
    print("->", OUT_MD)


if __name__ == "__main__":
    main()
