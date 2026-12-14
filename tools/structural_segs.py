#!/usr/bin/env python3
"""Structural decode-gap walk for the 7 P8-KC1 structural rejects
(iteration 14, Track 3; offline, ZERO bench).

P8-KC1 found 7 of 1567 loader segments that the device-verified C core
cannot run (segs 1,2,3,4,25,28,42): `length 0 at word N` (the core's
dspdis walk desynchronizes) or `undecodable by the core at insns [k]`.

The two walks disagree exactly at the `0x001F` barrier:
  * loader size-bounded walk (tools/gen_prog_golden.program_insns):
    `0x001F` = 1-word barrier (the standing lesson: a sub-program
    delimiter, not EOF, not a 31-word class-0 insn);
  * core walk (re/dspdis.instructions via chain.Program): header length
    nibble `w & 0x1F` = 31 -> reads a 31-word class-0 insn at the
    barrier -> desync -> length-0 ValueError far downstream.

This tool records the DISPATCH BOUNDARY for each segment (the 0x001F
word positions and the sub-program ranges between them, terminated by a
length-0 header / end of segment), then adjudicates each stub on the
core: chain.Program(stub) + dspcomp.decode_program (undecodable insns)
and a dspref.Machine dry run (add + run). A segment whose EVERY stub
is core-decodable + core-runnable is STUB-REPLAYABLE: its goldens and
kernel replay exist per dispatch slice, and it can join the replayable
set behind a stub-sequence golden format (integration is the
NEXT-OP-12 seed; any golden regen uses the 64-sample protocol with A/B
attribution).

    python3 tools/structural_segs.py [--json P]

Zero isa.json touches; zero bench.
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
EMU = os.path.join(RPR, "examples", "from_scratch")
OUT = os.path.join(ROOT, "docs", "kernels", "structural_segs.json")
SEGS = (1, 2, 3, 4, 25, 28, 42)

sys.path.insert(0, os.path.join(EMU, "emu"))
sys.path.insert(0, os.path.join(EMU, "re"))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(RPR, "asm"))
import chain          # noqa: E402
import dspcomp        # noqa: E402
import dspref         # noqa: E402
from gen_prog_golden import program_insns, _load_sdram_and_progs  # noqa: E402


def seg_words(seg):
    VMA = 0x61000000
    sw, progs = _load_sdram_and_progs()
    p = progs[seg]
    start_hw = (p["start"] - VMA) // 2
    return sw[start_hw:start_hw + p["words"]].tolist()


def stub_split(words):
    """Loader-law walk with the 0x001F delimiter: sub-programs between
    barriers. Returns (stubs, boundaries): stubs = [(start, words)],
    boundaries = word indices of the 0x001F dispatch delimiters."""
    stubs, bounds = [], []
    start, i = 0, 0
    n = len(words)

    def flush(end):
        if end > start:
            stubs.append((start, words[start:end]))

    while i < n:
        w = words[i]
        if w == 0x001F:
            flush(i)              # barrier closes the dispatch slice; the
            bounds.append(i)      # barrier word itself is loader dispatch
            i += 1                # microcode, never core-decoded
            start = i
            continue
        ln = w & 0x1F
        if ln == 0:
            flush(i)              # length-0 header ends the dispatch slice
            return stubs, bounds
        if i + ln > n:
            flush(n)
            return stubs, bounds
        i += ln
    flush(n)
    return stubs, bounds


def core_adjudicate(stub_words):
    """chain.Program + dspcomp.decode_program + dspref.Machine dry run."""
    try:
        P = chain.Program(stub_words, strict=False)
    except Exception as exc:
        return {"decodable": False, "runnable": False,
                "reason": "chain.Program: %s" % str(exc)[:60]}
    pl = dspcomp.decode_program(P)
    und = [k for k, d in enumerate(pl) if d is None]
    if und:
        return {"decodable": False, "runnable": False,
                "reason": "undecodable insns %s" % und[:4]}
    try:
        m = dspref.Machine()
        pid = m.add([list(x) for x in P.ins])
        m.set_state(regs=[0.0] * 8)
        m.run_program(pid)
        m.end_sample()
    except Exception as exc:
        return {"decodable": True, "runnable": False,
                "reason": "machine: %s" % str(exc)[:60]}
    return {"decodable": True, "runnable": True, "reason": "ok",
            "insns": len(P.ins)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", default=OUT)
    a = ap.parse_args()
    report, stub_total = {}, 0
    for seg in SEGS:
        words = seg_words(seg)
        stubs, bounds = stub_split(words)
        stub_total += len(stubs)
        rows, ok = [], True
        for start, sw in stubs:
            adj = core_adjudicate(sw)
            ok = ok and adj["decodable"] and adj["runnable"]
            rows.append({"start": start, "words": len(sw),
                         "insns": adj.get("insns"),
                         "decodable": adj["decodable"],
                         "runnable": adj["runnable"],
                         "reason": adj["reason"]})
        report["seg%04d" % seg] = {
            "words": len(words),
            "barriers": bounds,
            "n_stubs": len(stubs),
            "stub_replayable": ok,
            "stubs": rows}
    n_ok = sum(1 for r in report.values() if r["stub_replayable"])
    out = {"segs": list(SEGS), "n_segs": len(SEGS),
           "n_stubs_total": stub_total,
           "stub_replayable_segs": n_ok,
           "report": report,
           "note": "dispatch-boundary adjudication (loader 0x001F "
                   "delimiter law vs core dspdis length walk); golden/"
                   "kernel stub-sequence integration seeded to NEXT-OP-12"}
    json.dump(out, open(a.json, "w"), indent=1)
    print("structural_segs: %d segs, %d dispatch stubs, %d of %d segs "
          "stub-replayable (every stub core-decodable + runnable)"
          % (len(SEGS), stub_total, n_ok, len(SEGS)))
    for seg in SEGS:
        r = report["seg%04d" % seg]
        bad = [s for s in r["stubs"] if not (s["decodable"] and s["runnable"])]
        print("  seg%04d: %d words, %d barriers, %d stubs, %d failing stub(s)"
              " -> %s" % (seg, r["words"], len(r["barriers"]), r["n_stubs"],
                          len(bad), "STUB-REPLAYABLE" if r["stub_replayable"]
                          else "NOT: " + "; ".join(
                              "w%d %s" % (s["start"], s["reason"])
                              for s in bad[:2])))
    print("->", a.json)


if __name__ == "__main__":
    main()
