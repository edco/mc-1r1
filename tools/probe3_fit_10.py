#!/usr/bin/env python3
"""probe3 battery #10 fit analysis (FIT session 2026-12-10) — NEW tool.

Scores the program-context battery against the frozen pre-registered
expectation (the layout-DB fitted layout = the model prediction) with the
recorded shadow-position law (r5/r7 = the unfitted shadow baseline, excluded
from verdicts — the bic promotion precedent: "the only per-row diffs are the
r5/r7 shadow positions").

Per probe set (232 variant forms x 12 seeds) and per readback position:
  keep        device value = seed value (the probe left the register)
  model-hit   device value = the model's predicted value
  model-miss  model predicted a write, device kept the seed
  device-extra device wrote; model predicted keep
  value-diff  both wrote, different values
Device-extra values are identified against the sentinel algebra (seed[j]
identity, the d=3/x=1/y=2 sentinel mapping, +-1, sums/products of seed
pairs) — the material for layout corrections and mask candidates.

Output: a per-set JSON table + aggregate cluster counts (stdout).
"""
import json
import struct
import sys
from collections import Counter, defaultdict
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import probe3_fit_base as F  # noqa: E402

CLEAN = [0, 1, 2, 3, 4, 6]
OUT = Path("/tmp/opencode/fit/probe3_b10_sig.json")


def f32(u):
    return struct.unpack("<f", struct.pack("<I", u & 0xFFFFFFFF))[0]


def u32(v):
    return struct.unpack("<I", struct.pack("<f", v))[0]


def seed_ident(v, seed):
    """name a device-written value against the sentinel algebra."""
    for j, s in enumerate(seed):
        if v == s:
            return f"seed[{j}]"
    fr = Fraction(v).limit_denominator(1 << 20)
    for j, s in enumerate(seed):
        if v == -s:
            return f"-seed[{j}]"
    for a in range(8):
        for b in range(8):
            if a == b:
                continue
            if v == seed[a] + seed[b]:
                return f"seed[{a}]+seed[{b}]"
            if v == seed[a] - seed[b]:
                return f"seed[{a}]-seed[{b}]"
    for c in (0.5, 2.0, -1.0, 1.0):
        for j, s in enumerate(seed):
            if v == s * c:
                return f"{c}*seed[{j}]"
    for a in range(8):
        for b in range(8):
            if v == seed[a] * seed[b]:
                return f"seed[{a}]*seed[{b}]"
    return f"f={v!r}"


def analyze():
    sets = F.sets("10", clean=True)
    per_set = {}
    sig_count = Counter()
    fam_sig = Counter()
    famof = lambda k: ("win" if k.endswith("/win") else
                       "max" if k.endswith("/max") else
                       "mac" if "/mac_" in k else
                       "bic" if "/bic_" in k else "base")
    for key, rs in sorted(sets.items()):
        fam = famof(key)
        n = len(rs)
        pos_cat = {p: Counter() for p in range(8)}
        pos_val = {p: Counter() for p in range(8)}   # per-position identities
        extras = Counter()          # device-extra value identities (clean pos)
        bcast = 0
        bcast_seeds = []            # (seed idx, broadcast value identity)
        c6 = 0
        model_sig = Counter()       # model write positions (per set)
        for r in rs:
            exp = r["expected"]
            o, oraw, seed = r["obs"], r["obs_raw"], r["seed_obs"]
            seedw = [u32(v) for v in seed]
            if all(o[p] == exp["ieee"][p] and oraw[p] == exp["raw"][p]
                   for p in CLEAN):
                c6 += 1
            if len(set(o)) == 8:
                bcast += 1
                # identify the broadcast value
                extras["BCAST:" + seed_ident(f32(o[0]), seed)] += 1
                for p in CLEAN:
                    pos_cat[p]["bcast"] += 1
                continue
            mi = 0
            for p in range(8):
                dev = o[p]
                if p in (5, 7):
                    continue
                mod = exp["ieee"][p]
                if dev == seedw[p] and mod == seedw[p]:
                    cat = "keep"
                elif dev == mod:
                    cat = "model-hit"
                elif dev == seedw[p]:
                    cat = "model-miss"
                    pos_val[p]["MODEL:" + seed_ident(f32(mod), seed)] += 1
                elif mod == seedw[p]:
                    cat = "device-extra"
                    extras[seed_ident(f32(dev), seed)] += 1
                    pos_val[p]["DEV:" + seed_ident(f32(dev), seed)] += 1
                else:
                    cat = "value-diff"
                    extras[seed_ident(f32(dev), seed)] += 1
                    pos_val[p]["DEV:" + seed_ident(f32(dev), seed)] += 1
                    pos_val[p]["MODEL:" + seed_ident(f32(mod), seed)] += 1
                pos_cat[p][cat] += 1
                if mod != seedw[p]:
                    model_sig[p] += 1
                if cat in ("keep", "model-hit"):
                    mi += 1
        cats = Counter()
        for p in CLEAN:
            cats.update(pos_cat[p])
        sig = tuple(f"{p}:{'+'.join(f'{k}{v}' for k, v in sorted(pos_cat[p].items()))}"
                    for p in CLEAN)
        tag = ("clean6-12/12" if c6 == n else
               "broadcast-battery" if bcast == n else
               "partial")
        per_set[key] = {
            "family": fam, "n": n, "c6": c6, "bcast": bcast,
            "cats": dict(cats),
            "extras_top": extras.most_common(8),
            "pos_cat": {p: dict(v) for p, v in pos_cat.items()},
            "pos_val": {p: v.most_common(6) for p, v in pos_val.items()},
            "model_writes": dict(model_sig),
            "verdict_fit": tag,
            "pins": rs[0]["meta"].get("pins", {}),
        }
        fam_sig[(fam, tag)] += 1
        sig_count[tag] += 1
    OUT.write_text(json.dumps(per_set, indent=1))
    print("sets:", len(sets), "verdict tags:", dict(sig_count))
    for f in ("base", "win", "mac", "bic", "max"):
        print(f, dict((t, c) for (ff, t), c in fam_sig.items() if ff == f))
    # top device-extra identities across the battery
    ex = Counter()
    for ent in per_set.values():
        for k, v in ent["extras_top"]:
            ex[k] += v
    print("\ntop device-extra value identities:")
    for k, v in ex.most_common(40):
        print(f"  {v:5d}  {k}")
    print("\nreport ->", OUT)


if __name__ == "__main__":
    analyze()
