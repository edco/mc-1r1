#!/usr/bin/env python3
"""Lift-ladder Rung 1: vendor-reschedule experiment for family 32 (Guitar Amp Simulator).

Feeds each segment's TRUE vendor word stream through the offline scheduler pipeline

    words -> disasm -> dspsched.schedule (cond / setflags units: the flag law of dsp-model/src/program.rs exec)
          -> asm -> new words

and replays each segment's golden (64 samples) bit-exact on the reference model through the lift rig
(`lift_verify --words ... --segs SEG`). The rescheduled programs differ from the vendor streams (packing,
instruction order); the goldens pin that the scheduler's laws (registers, memory, condition groups, the
setflags window's two-instruction latency, co-location compounds) preserve the program's semantics exactly.

Requires the reveng assembler tree (ROLAND_REVENV, default ../roland-plugout-reveng).

    python3 tools/lift32_resched.py [--segs 1054,1055] [--no-cargo]
"""
import argparse
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
from gen_prog_golden import program_insns  # noqa: E402

REVENV = Path(os.environ.get("ROLAND_REVENV", str(ROOT.parent / "roland-plugout-reveng")))
sys.path.insert(0, str(REVENV / "asm"))
import isa                                            # noqa: E402
import dspresched                                     # noqa: E402

SEGMENTS = list(range(1054, 1073))
OUTDIR = ROOT / "build" / "lift32-resched"


def vendor_words(seg):
    return [w for x in program_insns(seg) for w in x]


def reschedule_all(segs, table, outdir):
    """words -> rescheduled words (files); returns {seg: report}, raises on the first failure"""
    outdir.mkdir(parents=True, exist_ok=True)
    reports = {}
    for seg in segs:
        words, rep = dspresched.reschedule(vendor_words(seg), table)
        (outdir / f"seg{seg:04d}.words").write_text(" ".join("%04x" % w for w in words) + "\n")
        reports[seg] = rep
    return reports


def replay(segs):
    """each rescheduled stream must replay its own golden bit-exact"""
    fails = []
    for seg in segs:
        f = OUTDIR / f"seg{seg:04d}.words"
        p = subprocess.run([sys.executable, str(HERE / "lift_verify.py"),
                            "--words", str(f), "--segs", str(seg)],
                           capture_output=True, text=True)
        ok = p.returncode == 0 and "1 passed; 0 failed" in p.stdout + p.stderr
        print(f"seg{seg:04d}: {'PASS' if ok else 'FAIL'}")
        if not ok:
            fails.append(seg)
            print((p.stdout + p.stderr)[-500:])
        subprocess.run([sys.executable, str(HERE / "lift_verify.py"),
                        "--remove", str(seg)], capture_output=True)
    return fails


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--segs", help="comma list (default: the whole family)")
    ap.add_argument("--no-cargo", action="store_true",
                    help="reschedule all segments (structure report), no rig replay")
    a = ap.parse_args()
    segs = [int(x) for x in a.segs.split(",")] if a.segs else SEGMENTS
    table = isa.Table.load()
    reports = reschedule_all(segs, table, OUTDIR)
    print(f"reschedule: {len(reports)}/{len(segs)} programs scheduled "
          f"({sum(r['instructions'] for r in reports.values())} instructions total)")
    for seg, rep in sorted(reports.items()):
        print(f"  seg{seg:04d}: {rep['instructions']} insns, {rep['words']} words, "
              f"{rep['raw']} raw barriers, {rep['free_bits_dropped']} .free dropped")
    if a.no_cargo:
        return
    fails = replay(segs)
    print(f"rig replay: {len(segs) - len(fails)}/{len(segs)} rescheduled programs bit-exact")
    sys.exit(0 if not fails else 1)


if __name__ == "__main__":
    main()
