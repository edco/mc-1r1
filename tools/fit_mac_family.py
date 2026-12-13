#!/usr/bin/env python3
"""P6 Track 2 (NEXT-OP-6 2.1): OFFLINE re-fit of the 8 inferred `mac`
families (zero bench) from probe_journal.jsonl x the p6 agendas.

M1 lesson applied: immediates ride the agenda's decoded RAW values
(extract_slot_imms path, `<< (32 - width)` MSB alignment) and the laws
evaluate on the values ACTUALLY staged/poked (fidelity law). The
ISA-DOCUMENTED equation is tested FIRST: rD = sX*rX*immY + sK*rK*immC
(operand registers after the rendered destination), both roundings
(single-round f64 sum; left-associated RNE f32 chain), plus the
rendered extra-op variants.

Fit = the macph cell/intersection machinery (gen_probe_macph, imported,
NOT re-implemented): cells = probes sharing the constructed words;
measured tier = intersection over BASE stages (a0, b1, b2, b3); exact
tier adds EXTRA stages (b4, c3, r1, ...); FIELD stages (a1..a4, b7, c1)
are binding points (hidden-plane identification), and ALL-ONES points
are recorded carve-outs, never gated. Degenerate partition (no nonzero
immediate evidence) is recorded, gate NOT asserted (macp honesty rule).

Per-family bailout cap (NEXT-OP-6 discipline 3): this file is the ONE
offline re-fit; a family that does not fit bit-exact gets its fork
recorded here and the batch moves on (1 silicon grid max, in the
window agenda).

    python3 tools/fit_mac_family.py [--out docs/kernels/p6_track2_fit.json]
"""
import argparse
import collections
import glob
import json
import os
import re
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import gen_probe_macph as MG                                   # noqa: E402
import gen_probe_macp7 as G                                    # noqa: E402
from probe_lib.numfmt import extract_slot_imms                 # noqa: E402

AGENDAS = sorted(glob.glob(os.path.join(ROOT, "docs", "kernels",
                                        "p6_macp*_probes.json")))
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
COHORT = os.path.join(ROOT, "docs", "kernels", "softop_cohort.json")
ALLONES = 0xFFFFFFFF
BASE_STAGES = MG.BASE_STAGES + ("m1", "m2", "m3")   # a0 b1 b2 b3 (+macp2)
EXTRA_STAGES = tuple(MG.EXTRA_STAGES) + ("c2", "c3", "c4", "r1", "m5")
FIELD_STAGES = MG.FIELD_STAGES                  # a1..a4 b7 c1


def load_rows():
    """family -> [(agenda_meta, journal_rec)] seed rows; reps counted"""
    ag = {}
    for p in AGENDAS:
        try:
            for e in json.load(open(p)):
                if isinstance(e, dict) and e.get("id"):
                    ag[e["id"]] = e
        except (ValueError, OSError):
            continue
    rows = collections.defaultdict(list)
    reps = collections.Counter()
    for line in open(JOURNAL):
        rec = json.loads(line)
        rid = rec.get("id", "")
        if rec.get("status") != "done" or not (
                rid.startswith("macph/") or rid.startswith("macp2/")):
            continue
        m = ag.get(rid)
        if not m or "ops" not in m:
            continue
        fam = rid.split("/")[1]
        if "/rep" in rid:
            reps[fam] += 1
            continue
        rows[fam].append((m, rec))
    return rows, reps


def doc_equations(m, seed):
    """isa.json documented shapes as (pred64, pred32) pairs. ops[0] is
    the rendered destination; products pair (ops[i], imm[i-1])."""
    ops = [(o["reg"], o["sign"]) for o in m["ops"]]
    imms = [np.float32(v) for v in m["imms"]]
    s = [np.float32(sg) * np.float32(seed[r & 7]) for r, sg in ops]
    out = {}
    for off in (1, 0):
        if len(ops) >= off + 2 and len(imms) >= 2:
            t0 = s[off] * imms[0]
            t1 = s[off + 1] * imms[1]
            out["doc2@%d" % off] = (float(np.float64(t0) + np.float64(t1)),
                                    float(np.float32(t0 + t1)))
    if len(ops) >= 3 and len(imms) >= 2:
        t0, t1, t2 = s[1] * imms[0], s[2] * imms[1], s[3 - 1]
        out["doc3"] = (float(np.float64(t0) + np.float64(t1) + float(t2)),
                       float(np.float32(np.float32(t0 + t1) + t2)))
    return out


def extended_atoms(m, rec):
    """macph atoms + the RAW slot-immediate atoms (M1 law: the staged
    imm rides its RAW word value - decode_raw_imm/extract_slot_imms,
    `<< (32 - width)` MSB alignment - the f32-rendered atom loses the
    LSB-grid staged patterns)."""
    seed = m.get("regs") or rec["seed"]
    ops = [(o["reg"], o["sign"]) for o in m["ops"]]
    names, vals = MG.atoms_of(ops, m["imms"], seed, m["D"],
                              set(m.get("clobbers", [])))
    # RAW slot-immediate candidates: the staged imm values ride RAW 32-bit
    # words in the array region (the agenda's rendered imms are their
    # f32-rounded decode); the RAW atoms give the LSB-grid staged
    # patterns their exact domain (M1 lesson).
    seen, rimms = set(), []
    for w in m["words"][m.get("read_off", 0x10):]:
        v = G.raw_value(w)
        if w and v not in seen:
            seen.add(v)
            rimms.append(v)
    if not rimms:
        return names, vals, None
    idx = {n: k for k, n in enumerate(names)}
    val_of = {}

    def add(name, val):
        if name not in names:
            names.append(name)
            vals = np.append(vals, np.float32(val))
            idx[name] = len(names) - 1
        return idx[name]

    def bare(name):
        if name in ("seedD",):
            return np.float32(seed[m["D"] & 7])
        mg = re.fullmatch(r"(-?)r(\d+)", name)
        if mg:
            sg = -1 if mg.group(1) else 1
            return np.float32(sg) * np.float32(seed[int(mg.group(2)) & 7])
        mg = re.fullmatch(r"h(\d+)", name)
        if mg:
            return np.float32(seed[int(mg.group(1)) & 7])
        mg = re.fullmatch(r"imm(\d+)", name)
        if mg:
            return np.float32(m["imms"][int(mg.group(1))])
        return None

    for i, v in enumerate(rimms):
        add("rimm%d" % i, v)
        val_of["rimm%d" % i] = np.float32(v)
    for name in list(names):
        val_of.setdefault(name, bare(name))
    for i, v in enumerate(rimms):
        for name in list(names):
            if name.startswith(("rimm", "imm")) or val_of.get(name) is None:
                continue
            nm = "%s*rimm%d" % (name, i)
            add(nm, val_of[name] * np.float32(v))
    for i in range(len(rimms)):
        for j in range(i + 1, len(rimms)):
            add("rimm%d*rimm%d" % (i, j),
                np.float32(rimms[i]) * np.float32(rimms[j]))
    return names, vals, tuple(names)


def trunc24(x):
    """the measured writeback law (device RAW number-format, lattice
    TruncateTowardZero LOCKED 2026-12-14): encode at the SMALLEST
    canonical scale, mantissa truncated toward zero at 24 significant
    bits (value = sign * m * 2^e, 2^23 <= |m| < 2^24)."""
    import math
    if x == 0.0:
        return 0.0
    e = math.floor(math.log2(abs(x))) - 23
    q = 2.0 ** e
    return float(math.trunc(x / q) * q)


def fit_probe_trunc(fitter, vals, obs_bits):
    """shapes whose single-round f64 sum, RAW-truncated (trunc24),
    equals the observed device value (bit-exact: the truncation is
    computed on the exact f64 sum, compared bit-exactly). Complement
    searches use EXACT pair sums; the total's truncation is evaluated
    on the exact total."""
    obs = G.raw_value(obs_bits)
    keys = set()
    sv = np.array([s * float(vals[i]) for (s, i) in fitter.pool])
    hit = np.flatnonzero(np.array([trunc24(v) for v in sv]) == obs)
    for k in hit:
        (s, i) = fitter.pool[k]
        keys.add((((s, fitter.names[i]),), "trunc24"))
    sums = sv[fitter.A] + sv[fitter.B]
    hit = np.flatnonzero(np.array([trunc24(v) for v in sums]) == obs)
    for k in hit:
        keys.add((fitter._key(fitter.pairs[k]), "trunc24"))
    # 3-term: pair + single, trunc of the exact f64 sum
    sd = collections.defaultdict(list)
    for k, v in enumerate(sv):
        sd[v].append(fitter.pool[k])
    pdict = collections.defaultdict(list)
    for v, K in zip(sums, fitter.pairs):
        pdict[v].append(K)
    for pA, lawsA in pdict.items():
        comp = sd.get(obs - pA)
        if not comp:
            continue
        for (s, i) in comp:
            for LA in lawsA:
                if i in {j for (_s, j) in LA}:
                    continue
                keys.add((fitter._key(tuple(LA) + ((s, i),)), "trunc24"))
    # 4-term: pair + pair, exact complement
    for pA, lawsA in pdict.items():
        lawsB = pdict.get(obs - pA)
        if not lawsB:
            continue
        for LA in lawsA:
            ia = {i for (_s, i) in LA}
            for LB in lawsB:
                if len(ia | {i for (_s, i) in LB}) < 4:
                    continue
                keys.add((fitter._key(tuple(LA) + tuple(LB)), "trunc24"))
    return keys


def probe_alive_raw(m, rec, fitters):
    """cell law-shape set with the RAW-imm atom pool (extension of
    MG.probe_alive; same canon/refutation rules) + the trunc24
    writeback-rounding model"""
    names, vals, key = extended_atoms(m, rec)
    if key is None:
        ks = MG.probe_alive(m, rec, fitters)
    else:
        if key not in fitters:
            fitters[key] = MG.Fitter(names)
        gi, gr = rec["out"][m["D"]]
        obs32 = np.float32(struct.unpack("<f", struct.pack("<I", gi))[0])
        obs64 = float(G.raw_value(gr))
        ks = {MG.canon_key(k, names, vals)
              for k in fitters[key].fit_probe(vals, np.float64(obs64),
                                              obs32)}
        ks |= fit_probe_trunc(fitters[key], vals, gi)
    return ks


def fit_family(fam, probes, fitters):
    cells = collections.defaultdict(list)
    for m, rec in probes:
        cells[m["id"].rsplit("/seed", 1)[0]].append((m, rec))
    cell_alive = {}
    doc_hits = collections.Counter()
    doc_n = 0
    n_ones = 0
    for cid, prs in cells.items():
        alive = None
        for m, rec in prs:
            gi, gr = rec["out"][m["D"]]
            if gi == ALLONES:
                n_ones += 1
                continue
            seed = m.get("regs") or rec["seed"]
            o32 = np.float32(struct.unpack("<f", struct.pack("<I", gi))[0])
            o64 = float(G.raw_value(gr))
            doc_n += 1
            for k, (p64, p32) in doc_equations(m, seed).items():
                if p64 == o64 or p32 == o32:
                    doc_hits[k] += 1
            ks = probe_alive_raw(m, rec, fitters)
            alive = ks if alive is None else (alive & ks)
        cell_alive[cid] = alive
    st = {cid: cells[cid][0][0]["stage"].split("/")[0] for cid in cells}
    base = [c for c in cells if st[c] in BASE_STAGES]
    extras = [c for c in cells if st[c] in EXTRA_STAGES]
    fields = [c for c in cells if st[c] in FIELD_STAGES]
    other = [c for c in cells
             if c not in base and c not in extras and c not in fields]
    meas = (set.intersection(*[cell_alive[c] for c in base])
            if base else set())
    exact = meas & set.intersection(*[cell_alive[c] for c in extras]) \
        if extras and meas else meas
    inert = {k for k in meas if MG.uses_seedd(k)}
    imm_evidence = any(m["imms"] for prs in cells.values() for m, _ in prs)
    return {
        "family": fam, "rows": len(probes), "cells": len(cells),
        "stages": dict(collections.Counter(st.values())),
        "all_ones_recorded": n_ones,
        "doc_equation_hits": dict(doc_hits),
        "doc_rate": {k: "%d/%d" % (v, doc_n) for k, v in sorted(doc_hits.items())},
        "measured_alive": len(meas),
        "measured_shapes": sorted(MG.shape_str(k) for k in meas)[:4],
        "exact_alive": len(exact),
        "exact_shapes": sorted(MG.shape_str(k) for k in exact)[:4],
        "accumulate_refutation": ("vacuous: D rendered"
                                  if any((o["reg"] & 7) == m["D"]
                                         for prs in cells.values()
                                         for m, _ in prs for o in m["ops"])
                                  else ("refuted" if not inert
                                        else "NOT refuted: seedD survives")),
        "immediate_evidence": imm_evidence,
        "field_cells": len(fields),
        "unclassified_stages": sorted({st[c] for c in other}),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(ROOT, "docs", "kernels",
                                                  "p6_track2_fit.json"))
    a = ap.parse_args()
    cohort = json.load(open(COHORT))
    fams = [k for k, v in cohort["families"].items()
            if isinstance(v, dict) and v.get("status") == "inferred"]
    fams.sort(key=lambda f: -cohort["families"][f]["ops"])
    rows, reps = load_rows()
    fitters = {}
    out = {"isa_sha": cohort["isa_sha"], "families": [],
           "method": "offline re-fit (zero bench): documented equation "
                     "first; macph cell/intersection machinery (BASE "
                     "measured, EXTRA exact, FIELD binding, ALL-ONES "
                     "recorded; degenerate partition gate not asserted)"}
    for fam in fams:
        v = fit_family(fam, rows.get(fam, []), fitters)
        v["ops"] = cohort["families"][fam]["ops"]
        v["reps_seen"] = reps.get(fam, 0)
        out["families"].append(v)
        print("%-16s ops=%-5d rows=%-4d cells=%-4d doc=%-34s meas=%-2d "
              "exact=%-2d %s" % (fam, v["ops"], v["rows"], v["cells"],
                                 json.dumps(v["doc_rate"]),
                                 v["measured_alive"], v["exact_alive"],
                                 v["measured_shapes"][:1]))
    json.dump(out, open(a.out, "w"), indent=1)
    print("->", a.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
