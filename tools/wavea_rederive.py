#!/usr/bin/env python3
"""G9.3 item 3 — Wave-A family re-derivation on aligned segments.

The registry's type→segment candidates were heuristic (nearest param count,
biggest segment first — KERNELS.md marks the family identities HYPOTHESIS).
This pass re-derives the binding on the 1,511 bit-exact ported segments
using structural laws that hold offline:

  * **slot-copy law**: an MFX type occupies up to 5 panel slots; the loader
    catalog carries one program instance per slot, so a type's segments
    form a group of IDENTICAL structure (same instruction count and op
    histogram, same param/delay cell counts, same channel).
  * **param law**: a type's param count (`slots`, from the VERIFIED panel
    type census) equals the segment's param-cell count (`sig.param`).
  * **family law**: delay families (delay/mod/phaser/looper/pitch/chain)
    live in segments with delay cells; others must have none.

A type whose constraints select exactly ONE identical-structure group is
tagged VERIFIED-STRUCTURAL (offline, structural); multi-group matches
narrow the HYPOTHESIS list. The panel-side binding (G8.3 P1–P5) remains
the final authority for the residual types.

    python3 tools/wavea_rederive.py
"""
import json
import re
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KERNELS = ROOT / "dsp-model" / "kernels"
PROGRAMS = ROOT / "docs" / "kernels" / "programs.json"
REGISTRY = ROOT / "docs" / "kernels" / "registry.json"
OUT = ROOT / "docs" / "kernels" / "wavea_rederive.json"

DELAY_FAMILIES = {"delay", "mod", "phaser", "looper", "pitch", "chain"}
OPS = ["A", "B", "M", "Hid", "Xflag", "Ld", "St", "X28", "Xb5", "Jump",
       "Tap", "Special001F"]


def fingerprint(seg_id):
    p = KERNELS / f"seg{seg_id:04d}.rs"
    if not p.exists():
        return None
    t = p.read_text()
    f = {op: len(re.findall(rf"Op::{op}\b", t)) for op in OPS}
    f["conds"] = len(re.findall(r"Cond \{", t))
    f["insns"] = len(re.findall(r"^\s+Insn \{", t, re.M))
    sfu = newt = 0
    for w in (int(m, 16) for m in re.findall(r"Op::[AB] \{ w: 0x([0-9a-f]{4})", t)):
        if (w >> 12) & 0xF >= 8 and (w >> 8) & 0xF == 0xF and (w >> 6) & 3 == 0:
            sfu += 1                      # SFU/phase unit family (b_op:408)
        if (w >> 12) & 0xF < 8 and (w >> 9) & 7 == 0 and (w >> 6) & 7 == 2:
            newt += 1                     # newton register form (a_op:317)
    f["sfu"], f["newton"] = sfu, newt
    return f


def main():
    progs = {p["id"]: p for p in json.load(open(PROGRAMS))}
    reg = json.load(open(REGISTRY))
    feats = {}
    for pid, p in progs.items():
        f = fingerprint(pid)
        if f is None:
            continue
        sig = p["sig"]
        feats[pid] = dict(f, chan=p["chan"], words=p["words"],
                          param=sig.get("param", 0), delay=sig.get("delay", 0))
    # identical-structure groups (slot copies): key over the full fingerprint
    groups = defaultdict(list)
    for pid, f in feats.items():
        key = tuple(sorted(f.items()))
        groups[key].append(pid)
    g_of = {pid: g for g, segs in groups.items() for pid in segs}

    out, stats = {}, {"verified": 0, "narrowed": 0, "open": 0}
    sel = {}
    for t in reg["types"]:
        want_delay = t["family"] in DELAY_FAMILIES
        cands = []
        for pid, f in feats.items():
            if f["chan"] not in (4, 5):
                continue
            if (f["delay"] > 0) != want_delay:
                continue
            if f["param"] != t["slots"]:
                continue
            cands.append(pid)
        cgroups = defaultdict(list)
        for pid in cands:
            cgroups[g_of[pid]].append(pid)
        ranked = sorted(cgroups.values(),
                        key=lambda s: (-len(s), min(s)))
        sel[str(t["id"])] = (t, set(cands), ranked)
    # exclusivity law: VERIFIED-STRUCTURAL only where exactly one group
    # AND no other type selects any segment of it (types 33-36 share the
    # dyn program shape at 7p: param+structure alone cannot bind them)
    for tid, (t, cands, ranked) in sel.items():
        shared = any(cands & sel[o][1] for o in sel if o != tid)
        verified = len(ranked) == 1 and cands and not shared
        status = "VERIFIED-STRUCTURAL" if verified else (
            "narrowed" if cands else "open")
        stats["verified" if verified else
              ("narrowed" if cands else "open")] += 1
        out[tid] = {
            "name": t["name"], "family": t["family"], "slots": t["slots"],
            "status": status,
            "groups": [[int(x) for x in g] for g in ranked[:4]],
            "segments": sorted(cands),
        }
    json.dump(out, open(OUT, "w"), indent=1)
    print(f"types: verified-structural {stats['verified']}, "
          f"narrowed {stats['narrowed']}, open {stats['open']} "
          f"(of {len(reg['types'])})")
    va = [f"{k}:{v['name']}" for k, v in out.items()
          if v["status"] == "VERIFIED-STRUCTURAL"]
    print("verified:", ", ".join(va[:20]),
          ("..." if len(va) > 20 else ""))
    print(f"report -> {OUT}")


if __name__ == "__main__":
    main()
