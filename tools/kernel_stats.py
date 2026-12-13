#!/usr/bin/env python3
"""Per-kernel (segment) stats: ops length + status tallies. Fast + cached.

    python3 tools/kernel_stats.py [--jobs N] [--quarantine on|off]
                                  [--json PATH] [--no-cache]

For every segment in programs.json: word count, instruction count, the
LISTED-OPS length (decoded units, i.e. what a port kernel emits as Op
entries; raw lines list zero ops), and the honesty tallies (exact /
measured / inferred / raw / tail-words), taken from disasm's own report
(`rep["statuses"]`) — the same numbers the census aggregates, per kernel.

Speed: segments are independent, so the decode is sharded over
--jobs processes (default: all cpus); results are cached keyed by the
isa.json content hash, so re-runs after unrelated edits are instant.
"""
import concurrent.futures
import hashlib
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
CACHE = os.path.join(ROOT, "docs", "kernels", "kernel_stats.json")
STATS_VER = 2                 # v2: the word-level unit_statuses hook
ARGS = {}                      # per-process config (set by initializer)


def _init(isa_hash, quarantine):
    sys.path.insert(0, os.path.join(RPR, "asm"))
    sys.path.insert(0, HERE)
    import isa, disasm                     # noqa: F401,E402
    ARGS["disasm"] = disasm
    ARGS["isa_hash"] = isa_hash
    ARGS["table"] = isa.Table.load(quarantine=quarantine)
    from gen_prog_golden import program_insns
    ARGS["program_insns"] = program_insns


def _stats(seg):
    disasm, table = ARGS["disasm"], ARGS["table"]
    ins = list(ARGS["program_insns"](seg))
    words = [w for x in ins for w in x]
    text, rep = disasm.program(words, table, f"SEG{seg}")
    tallies = dict(ARGS["Counter"](rep.get("statuses", [])).items()) \
        if "Counter" in ARGS else None
    n_ops = n_raw = n_words_tail = 0
    for l in text.splitlines():
        t = l.strip()
        if t.startswith(".words "):
            n_words_tail += len(t.split()) - 1
        elif t.startswith("raw "):
            n_raw += 1
        elif t.startswith((";", ".class", ".free", ".slot")) or not t:
            continue
        else:
            n_ops += len(t.split(" ; ")[0].split(" | "))
    import collections
    return {"seg": seg, "words": len(words), "insns": len(ins),
            "ops": n_ops,
            "statuses": dict(collections.Counter(rep.get("statuses", []))),
            "unit_statuses": dict(rep.get("unit_statuses", {})),
            "raw_lines": n_raw, "tail_words": n_words_tail}


def main():
    import argparse
    import collections
    ap = argparse.ArgumentParser()
    ap.add_argument("--jobs", type=int, default=os.cpu_count())
    ap.add_argument("--quarantine", choices=("on", "off"), default="on")
    ap.add_argument("--json", default=CACHE)
    ap.add_argument("--no-cache", action="store_true")
    a = ap.parse_args()
    isa_hash = hashlib.sha256(open(os.path.join(RPR, "asm", "isa.json"),
                                   "rb").read()).hexdigest()[:16]
    cached = {}
    if not a.no_cache and os.path.exists(a.json):
        d = json.load(open(a.json))
        # the cache is versioned by the isa hash, the stats schema, AND the
        # quarantine mode: switching --quarantine on <-> off must never reuse
        # cached rows from the opposite view.
        if (d.get("isa_sha") == isa_hash
                and d.get("stats_ver") == STATS_VER
                and d.get("quarantine") == a.quarantine):
            cached = {r["seg"]: r for r in d["segments"]}
    segs = [p["id"] for p in
            json.load(open(os.path.join(ROOT, "dsp-model", "kernels",
                                        "programs.json")))]
    todo = [s for s in segs if s not in cached]
    rows = list(cached.values())
    if todo:
        with concurrent.futures.ProcessPoolExecutor(
                max_workers=a.jobs, initializer=_init,
                initargs=(isa_hash, a.quarantine)) as ex:
            for r in ex.map(_stats, todo, chunksize=8):
                rows.append(r)
    rows.sort(key=lambda r: r["seg"])
    total = collections.Counter()
    wtotal = collections.Counter()
    for r in rows:
        total.update(r["statuses"])
        wtotal.update(r.get("unit_statuses", {}))
        total["ops"] += r["ops"]
        total["words"] += r["words"]
        total["insns"] += r["insns"]
        total["tail_words"] += r["tail_words"]
    doc = {"isa_sha": isa_hash, "quarantine": a.quarantine,
           "stats_ver": STATS_VER,
           "n_segments": len(rows), "totals": dict(total),
           "totals_words": dict(wtotal),
           "segments": rows}
    json.dump(doc, open(a.json, "w"), indent=1)
    print("segments:", len(rows), "(%d decoded, %d cached) | ops total: %d"
          % (len(todo), len(rows) - len(todo), total["ops"]))
    print("statuses (INSTRUCTION floors):",
          {k: total[k] for k in
           ("exact", "measured", "inferred", "raw") if k in total},
          "| tail words:", total["tail_words"])
    print("statuses (WORD level, per decoded unit; promotions propagate "
          "here):", {k: wtotal[k] for k in
                     ("exact", "measured", "inferred", "raw") if k in wtotal})
    print("->", a.json)
    # quick readable head
    print("seg  words insns  ops  exact meas infer raw  tail")
    for r in rows[:8]:
        s = r["statuses"]
        print("%4d %5d %5d %5d %5d %4d %5d %3d %5d"
              % (r["seg"], r["words"], r["insns"], r["ops"],
                 s.get("exact", 0), s.get("measured", 0),
                 s.get("inferred", 0), s.get("raw", 0), r["tail_words"]))


if __name__ == "__main__":
    main()
