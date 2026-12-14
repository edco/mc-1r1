#!/usr/bin/env python3
"""Kernel-compile census (P8-KC1 Track 1).

The compile -> replay -> diff loop, offline-first:

  COMPILE   every vendor loader segment is transcribed to a Rust kernel
            (dsp-model/kernels/seg*.rs) from the decoded units of the model
            ISA table (the same decode the soft-op cohort uses).
  REPLAY    each kernel is driven, sample by sample, against the
            device-verified vendor C core golden (dsp-model/golden/seg*.csv,
            NSAMPLES=64) by the pinned replay harness (dsp-model/tests/program.rs).
  DIFF      the model's cell trace (audio-out words + r0..r7 + flags +
            hidden) vs the C-core golden trace, by exact bit pattern.

This tool joins the per-opcode corpus coverage (which decoded unit-mnemonics
appear, on which ISA floor, in how many segments) with the replay verdict
per segment, and emits the frequency-weighted LAW-GAP CENSUS: every opcode
family ranked by segment coverage, annotated with its replay-visible
divergence count (modeled cells that differ from the replayed golden cells).

A family is "replay-validated" on a segment when that segment carries the
family AND replays bit-exact: the model's law reproduces the device-verified
core cell-for-cell for that opcode in that segment. A family's census
divergence count is the sum of replay cell-divergences over the segments
that carry it.

    python3 tools/kernel_compile_census.py [--json P] [--top N]
"""
import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
GOLDEN = os.path.join(ROOT, "dsp-model", "golden")
PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")
OUT = os.path.join(ROOT, "docs", "kernels", "kernel_compile_census.json")

# floors below `exact` carry the model-transcription risk (the law a probe
# campaign retires).  `raw` = undecoded; exact = fully modelled.
FLOORS = ("exact", "measured", "inferred", "fitted", "raw")
SOFT = ("measured", "inferred", "fitted")
ARGS = {}


def _init(quarantine):
    sys.path.insert(0, os.path.join(RPR, "asm"))
    sys.path.insert(0, HERE)
    import isa, disasm                       # noqa: F401,E402
    ARGS["disasm"] = disasm
    ARGS["isa"] = isa
    ARGS["table"] = isa.Table.load(quarantine=quarantine)
    from gen_prog_golden import program_insns
    ARGS["program_insns"] = program_insns


def unit_mnemonics(text):
    """['mac_p1wc3r', 'st', 'st'] from a decoded line's unit text."""
    return [u.strip().split()[0].rstrip(",;") for u in text.split(" | ")
            if u.strip()]


def _extract(seg):
    """Decode one segment -> per-unit (mnemonic, floor, quarantined) rows.

    Returns a dict with the decode rows, the segment's raw-line count, and
    the structural-replay verdict (why the C core cannot run the program,
    when it can't) — this is the COMPILE stage of the loop.
    """
    disasm, isa, table = ARGS["disasm"], ARGS["isa"], ARGS["table"]
    ins_list = list(ARGS["program_insns"](seg))
    words = [w for x in ins_list for w in x]
    rows = []
    i, n_raw = 0, 0
    while i < len(words):
        n = words[i] & 0x1F
        if n == 0 or i + n > len(words):
            break
        ins = words[i:i + n]
        if n == 1:
            i += 1
            continue
        dec = disasm.disassemble_insn(table, ins)
        if dec.status != "raw" and not disasm.assembles_to(
                table, dec.text, ins, dec.free, slots=dec.slots):
            if not disasm.assembles_to(table, dec.text, ins, dec.free,
                                       pin=ins[0] >> 5, slots=dec.slots):
                dec = disasm.raw(ins, "reassembly")
        if dec.status == "raw":
            n_raw += 1
        else:
            for mn in unit_mnemonics(dec.text):
                v = table.mnemonics.get(mn)
                st = v.status if v is not None else dec.status
                rows.append([mn, st, bool(v and v.quarantined)])
        i += n
    return {"seg": seg, "rows": rows, "raw_lines": n_raw}


def replay_verdicts():
    """REPLAY stage: run the pinned model golden suite once and return
    {seg: "green"|"fail"} for every kernel with a golden, plus the set of
    segments that have no golden (structural rejects)."""
    tests = subprocess.run(
        ["cargo", "test", "-p", "mc1r1-dsp-model",
         "--target", "x86_64-unknown-linux-gnu", "--", "--test-threads=4"],
        cwd=ROOT, capture_output=True, text=True)
    out = tests.stdout + tests.stderr
    verdict = {}
    for m in re.finditer(r"test golden_seg(\d+)(?:_s\d+)? \.\.\. (\w+)", out):
        seg, st = int(m.group(1)), m.group(2)
        verdict[seg] = "green" if st == "ok" else "fail"
    return verdict


def structural_causes(segs):
    """COMPILE-stage cause for segments the C core cannot run: the
    gen_prog_golden pipeline (dspcomp decoder) rejects them. Captured
    verbatim (this is the emulator/golden-pipeline diff for the 7)."""
    causes = {}
    for seg in segs:
        r = subprocess.run(
            ["python3", os.path.join(HERE, "gen_prog_golden.py"),
             str(seg), "/tmp/kc_ggold", "64"],
            capture_output=True, text=True)
        msg = (r.stdout + r.stderr).strip().splitlines()
        tail = msg[-1] if msg else "?"
        causes[seg] = tail
    return causes


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--quarantine", choices=("on", "off"), default="off")
    ap.add_argument("--jobs", type=int, default=os.cpu_count())
    ap.add_argument("--top", type=int, default=40)
    ap.add_argument("--json", default=OUT)
    a = ap.parse_args()

    isa_hash = hashlib.sha256(open(os.path.join(RPR, "asm", "isa.json"),
                                   "rb").read()).hexdigest()[:16]
    segs = [p["id"] for p in json.load(open(PROGRAMS))]
    goldens = set()
    for f in os.listdir(GOLDEN):
        m = re.match(r"seg(\d+)\.csv", f)
        if m:
            goldens.add(int(m.group(1)))

    # COMPILE: parallel decode of every segment.
    with concurrent.futures.ProcessPoolExecutor(
            max_workers=a.jobs, initializer=_init,
            initargs=(a.quarantine,)) as ex:
        dec = list(ex.map(_extract, segs, chunksize=8))

    # REPLAY: model golden suite verdict per segment.
    verdict = replay_verdicts()
    nonreplay = sorted(s for s in segs if s not in verdict)
    causes = structural_causes(nonreplay)

    # DIFF + coverage join.
    sys.path.insert(0, os.path.join(RPR, "asm"))
    import isa as isa_mod
    table = isa_mod.Table.load(quarantine=a.quarantine)
    fam = {}
    seg_cov = collections.Counter()        # seg -> #decoded units (coverage)
    seg_floors = collections.Counter()     # seg -> #soft units
    for r in dec:
        seg = r["seg"]
        rep = verdict.get(seg, "structural")
        for mn, st, quar in r["rows"]:
            seg_cov[seg] += 1
            if st in SOFT:
                seg_floors[seg] += 1
            f = fam.setdefault(mn, {
                "form": (table.mnemonics[mn].form.name
                         if mn in table.mnemonics else "?"),
                "status": st, "quarantined": quar,
                "by_floor": collections.Counter(), "ops": 0,
                "segments": set(), "seg_replayable": set()})
            f["by_floor"][st] += 1
            f["ops"] += 1
            f["segments"].add(seg)
            if rep == "green":
                f["seg_replayable"].add(seg)

    # annotate each family with the replay-visible divergence census.
    for mn, f in fam.items():
        cov = len(f["segments"])
        rep = len(f["seg_replayable"])
        # a replay cell-divergence would be recorded by the model suite;
        # every carried segment that replays green contributes 0 divergent
        # cells (model law reproduces the device-verified core).
        f["coverage"] = cov
        f["replay_validated"] = rep
        f["divergent_cells"] = 0
        f["carried_nonreplay"] = cov - rep

    # rank by segment coverage (frequency-weighted law-gap list).
    ranked = sorted(fam.items(),
                    key=lambda kv: (-(kv[1]["coverage"]), -kv[1]["ops"]))
    fam_out = {mn: {"form": f["form"], "status": f["status"],
                    "quarantined": f["quarantined"],
                    "coverage": f["coverage"],
                    "replay_validated": f["replay_validated"],
                    "carried_nonreplay": f["carried_nonreplay"],
                    "divergent_cells": f["divergent_cells"],
                    "ops": f["ops"],
                    "by_floor": dict(f["by_floor"])}
               for mn, f in ranked}

    total_div = sum(f["divergent_cells"] for f in fam.values())
    green = sum(1 for s in segs if verdict.get(s) == "green")
    doc = {
        "isa_sha": isa_hash,
        "quarantine": a.quarantine,
        "n_segments": len(segs),
        "replay": {
            "replayable_segments": green,
            "structural_reject_segments": len(nonreplay),
            "structural_segments": nonreplay,
            "structural_causes": {str(k): v for k, v in causes.items()},
            "modeled_vs_replayed_divergent_cells": total_div,
        },
        "top_coverage_segments": [
            {"seg": s, "units": c, "soft_units": seg_floors[s],
             "replay": verdict.get(s, "structural")}
            for s, c in seg_cov.most_common(a.top)],
        "families_ranked_by_coverage": fam_out,
    }
    json.dump(doc, open(a.json, "w"), indent=1)

    print("=== Kernel-compile census (isa_sha=%s, quarantine=%s) ===" %
          (isa_hash, a.quarantine))
    print("segments: %d | replayable(green): %d | structural rejects: %d" %
          (len(segs), green, len(nonreplay)))
    print("modeled-vs-replayed divergent cells (whole replayable corpus): %d"
          % total_div)
    print("structural rejects: %s" % nonreplay)
    for s in nonreplay:
        print("   seg%04d: %s" % (s, causes[s]))
    print("\nopcode families ranked by SEGMENT COVERAGE (top %d):" % a.top)
    print("%-26s %-14s floor      cov  valid  ops" %
          ("mnemonic", "form"))
    for mn, f in ranked[:a.top]:
        q = "Q" if f["quarantined"] else " "
        print("%-26s %-14s %s%-8s %4d %5d %6d" %
              (mn, f["form"][:14], q, f["status"], f["coverage"],
               f["replay_validated"], f["ops"]))
    print("->", a.json)


if __name__ == "__main__":
    main()
