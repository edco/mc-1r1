#!/usr/bin/env python3
"""Quarantine (2026-12-12 fidelity-vs-understanding review): tag campaign
variants that NO generator carries, so the whole post-3AM grammar addition
is reproducible and auditable in one regeneration chain:

    python3 tools/gen_mac_half.py --write
    python3 tools/gen_b_twins.py --write
    python3 tools/gen_unit_nops.py --write
    python3 tools/quarantine_apply.py --write

A quarantined variant may transcribe words (the default listing prints it);
no ground-truth consumer may decode with it: the golden harness and any
kernel pipeline input load `isa.Table.load(quarantine="off")` (asm/isa.py).
The chain's proof: goldens regenerated quarantine-off equal the committed
goldens byte-for-byte (raw lines re-encode exactly, so words never change;
decoded slot references, and so harness monitoring, do).
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ISA = os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm", "isa.json")

# mnemonics added by hand (committed 2db59d6) that no generator regenerates
MANUAL = {
    "ldb5ds": {
        "campaign": "2026-12-12 out[]-dest campaign",
        "evidence": "dspcore.c K_XB5 direction reading (model-consistency); "
                    "probe P6-XB5-DIR queued (probes-v6 #6)",
        "audit": "quarantined 2026-12-12: transcription only; ground-truth "
                 "consumers load with Table.load(quarantine='off')",
    },
}


def main():
    write = "--write" in sys.argv
    with open(ISA, encoding="utf-8") as fh:
        isa = json.load(fh)
    tagged = []
    for f in isa["instructions"]:
        for v in f.get("variants", []):
            if v["mnemonic"] in MANUAL and "quarantine" not in v:
                if write:
                    v["quarantine"] = MANUAL[v["mnemonic"]]
                tagged.append(v["mnemonic"])
    missing = set(MANUAL) - set(tagged)
    if missing:
        raise SystemExit("not in the table: %s" % sorted(missing))
    if write:
        with open(ISA, "w", encoding="utf-8") as fh:
            json.dump(isa, fh, indent=1)
            fh.write("\n")
    print("quarantined (manual):", " ".join(sorted(tagged)),
          "|", "wrote" if write else "report only")


if __name__ == "__main__":
    main()
