#!/usr/bin/env python3
"""Static gate for a `bmc_edsl` e2e artifact (Playbook Rung 1).

Checks a compiled kernel artifact (the trio `NAME.asm.json` + `NAME.sched.json`
+ `NAME.bundle.json`) with `isa.Table.load(quarantine="off")`:

  * disassembles the emitted words and fails on any `raw` line;
  * fails on any `inferred` / `fitted` unit status (only `exact` + `measured`
    are certified, Hard Rule 4: no `quarantine` bypass);
  * re-assembles the listing with `asm.Assembler(table, quarantine="off")` and
    fails on any word that does not round-trip;
  * prints halfwords, VLIW cycles, ops, peak live (initial -> final), poked
    relocations, and the unit-status census.

Usage:
    python3 tools/e2e_artifact_check.py target/e2e/k1458_fx.asm.json
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
ASM = ROOT.parent / "roland-plugout-reveng" / "asm"
sys.path.insert(0, str(ASM))

import asm as dsp_asm  # noqa: E402
import disasm  # noqa: E402
import isa as dsp_isa  # noqa: E402

CERTIFIED = ("exact", "measured")


def sibling(artifact: Path, suffix: str) -> Path:
    return artifact.with_name(artifact.name.replace(".asm.json", suffix))


def main() -> int:
    ap = argparse.ArgumentParser(description="Rung 1 static gate for an e2e artifact")
    ap.add_argument("artifact", help="PATH/NAME.asm.json produced by sched/emit_asm.py")
    args = ap.parse_args()

    artifact = Path(args.artifact)
    doc = json.loads(artifact.read_text(encoding="utf-8"))
    words = [int(w) & 0xFFFF for w in doc["words"]]

    table = dsp_isa.Table.load(quarantine="off")
    listing, rep = disasm.program(words, table, artifact.stem)

    failures: list[str] = []
    if rep["raw"]:
        failures.append(f"{rep['raw']} raw line(s) in the disassembly")
    if rep.get("reassembly"):
        failures.append(f"{rep['reassembly']} line(s) failed re-assembly in the disassembler")
    statuses = rep.get("unit_statuses", {})
    uncert = {k: v for k, v in statuses.items() if k not in CERTIFIED}
    if uncert:
        failures.append(f"uncertified unit statuses: {uncert}")

    # Independent round-trip: listing -> Assembler(table, no inferred) -> words.
    res = dsp_asm.Assembler(table, allow_inferred=False).assemble(listing)
    if not res.ok:
        failures.append(f"assembler rejected its own listing: {res.errors[:3]}")
    elif list(int(w) & 0xFFFF for w in res.words) != words:
        failures.append("round-trip words differ from the emitted words")

    sched: dict = {}
    sched_path = sibling(artifact, ".sched.json")
    if sched_path.exists():
        sched = json.loads(sched_path.read_text(encoding="utf-8"))
    bundle: dict = {}
    bundle_path = sibling(artifact, ".bundle.json")
    if bundle_path.exists():
        bundle = json.loads(bundle_path.read_text(encoding="utf-8"))

    cycles = [b.get("cycles") for b in sched.get("blocks", [])]
    ops = sum(len(b.get("insts", [])) for b in bundle.get("blocks", []))
    spills = [
        (r["initial_peak_live"], r["final_peak_live"], len(r["events"]))
        for r in bundle.get("spill_reports", [])
    ]
    relocs = doc.get("poked_relocations", [])

    print(f"artifact        : {artifact}")
    print(f"halfwords       : {len(words)}")
    print(f"VLIW cycles     : {sum(c for c in cycles if c)} ({cycles})")
    print(f"IR ops          : {ops}")
    print(f"instructions    : {rep['instructions']} decoded {rep['decoded']}")
    print(f"raw lines       : {rep['raw']}")
    print(f"line statuses   : {rep['statuses']}")
    print(f"unit statuses   : {statuses}")
    print(f"peak live       : " + (", ".join(f"{a} -> {b} ({n} events)" for a, b, n in spills) or "n/a"))
    print(f"poked relocs    : {len(relocs)}")

    for f in failures:
        print(f"FAIL: {f}")
    print("RESULT          : " + ("PASS" if not failures else "FAIL"))
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
