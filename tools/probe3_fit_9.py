#!/usr/bin/env python3
"""probe3 battery #9 fit: B1 f1 r0 side-write (FIT session 2026-12-10).

Pre-registered (probes_v3_design s2 #9): B1 unit classes with the f1
pattern word at unit slot k; sentinels r1=1.3, r3=-2.7 (fewer sentinels
when the shape exceeds the 32-word cap); register + dump-window readback.
MODEL baseline: "r3 = r3 + r1 (unit A); r0 NOT written". RECORDED device
B-law (b_law_control 0x450, b_law_device = |r3| + r1 = 3.9990234375):
the device side-writes r0.

Fit law per (class, slot, shape): classify every readback position
against
  seed      the seed word at that position
  model     the core model's predicted word
  b-law     |r3| + r1 (the recorded r0 side-write value; r3/r1 = the
            sentinel values that shape loads)
  r3+r1     the unit-A write value (model has it; the device may not)
  r1 / r3   sentinel identities
and report 12/12 uniformity per set (cure-window sidecar rows excluded).
"""
import json
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe3_fit_base as F  # noqa: E402

OUT = Path("/tmp/opencode/fit/probe3_b9_fit.json")


def u32(v):
    return struct.unpack("<I", struct.pack("<f", v))[0]


def main():
    sets = F.sets("9", clean=True)
    law = {}
    for key, rs in sorted(sets.items()):
        parts = key.split("/")
        cls, slot = parts[1], parts[2]
        lane = parts[3]
        pos_c = defaultdict(Counter)
        for r in rs:
            seedw = [u32(v) for v in r["seed_obs"]]
            exp = r["expected"]["ieee"]
            o = r["obs"]
            # sentinel identities for THIS shape: read from meta pins
            pinsent = (r["meta"].get("pins") or {}).get("sentinels", {})
            cands = {}
            for name, v in pinsent.items():          # r1/r3 values
                cands["sent:" + name] = u32(v)
            r1 = pinsent.get("r1", seedw[1])
            r3 = pinsent.get("r3", seedw[3])
            cands["b-law |r3|+r1"] = u32(abs(r3) + r1)
            cands["r3+r1"] = u32(r3 + r1)
            for p in range(8):
                tags = [n for n, v in cands.items() if o[p] == v]
                if o[p] == seedw[p]:
                    tags.append("seed")
                if o[p] == exp[p]:
                    tags.append("model")
                pos_c[p]["+".join(sorted(tags)) if tags
                          else "other:%08x" % o[p]] += 1
        law[key] = {"cls": cls, "slot": slot, "lane": lane,
                    "n": len(rs),
                    "pos": {p: dict(c.most_common(4)) for p, c in pos_c.items()}}
    OUT.write_text(json.dumps(law, indent=1))
    # aggregate: which (cls,slot) show the b-law at a device r0 position 12/12?
    print("sets:", len(sets))
    for key, ent in sorted(law.items()):
        p0 = ent["pos"]["0"] if "0" in ent["pos"] else ent["pos"][0]
        blaw = sum(v for k, v in p0.items() if "b-law" in k)
        if blaw:
            print(f"  {key:<28} n={ent['n']:<3} pos0 b-law x{blaw} "
                  f"({dict(p0)})")
    print("report ->", OUT)


if __name__ == "__main__":
    main()
