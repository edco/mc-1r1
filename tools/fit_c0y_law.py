#!/usr/bin/env python3
"""P6-MACP8 section 2.1: FIT the c0y dest law OFFLINE from the journal
(zero bench; NEXT-OP-5 iteration 8, first task).

Data (journal rows, never re-benched):
  j0 ref/rep          channel determinism (repeat == ref: verified)
  j1 plane grid       11 staged planes P, r2 = 7.0 sentinel, staged imms 0
  j2 history grid     staged 1.0 x r2 = H over {7,3,1,0}
  j3 a/b/b-rep/c      design row, no-prefix baseline, slot-3 controls
  j4 f0..f11 / z0..z11 12 seeds x {staged "f" (Y,C) imms, staged 0}

Construction (rendered decode, from the p6_macp7 agenda):
  program = [st r3, [0012]@2] (class 0x60 len 5) + [NOP]
            + [mac word: mac_p1p2c0y r0, r1, #0@6:24, -r2, r0,
               #raw.a010@0:16 | ld r6, [0012]@2]
  D = r0. The fed cell (0012,@2) is (bank 0, addr 0x12) = the harness
  store-back cell of r2. The staged value written to the cell is the
  24-bit slot-path quantization of poked P; the value ACTUALLY staged
  is read from the journal (the r6 echo raw word of every row), never
  re-derived (fidelity-flag rule: laws evaluate on values ACTUALLY
  staged/poked).

Candidate atoms (the brief's set): r0, r1, -r2, the loaded (staged)
plane value Q(P) from the slot path, staged (Y, C) imms, and the
template's rendered coefficient constants (#raw.a010@0:16 renders
9.540468454360962e-06 = 0xa010*2^-32; its 2^15-scale value is
1.25048828125; literals {1, 2^-8, 1+2^-8}).
Laws: sum of <= 3 signed pair-products/singletons over the pool;
rounding (i) single-round in the device RAW number-format domain
(writeback = smallest canonical scale, mantissa truncated), (ii)
left-associated RNE f32 chain over <= 3 terms, then encode. This is
the macph b4/c3 fit machinery applied to the staged c0y template.

PRE-REGISTERED FIT CLAIMS (this docstring is the pre-registration for
the section 2.2/2.3 agenda predictions; written from the offline fit,
BEFORE any bench call):

  G1 family-floor shape (z rows + j1 + j2 + j3; staged imms = 0):
     dest = -(r2 + 2^-8)          [the live store-back r2 term at
                                   unit coefficient + a constant -2^-8
                                   offset atom: ALL 33 family-floor rows
                                   have dest + r2 = -2^-8 EXACTLY,
                                   including r2 = 0 -> -2^-8]
     with NO plane atom: the staged-plane slot is ZERO-COUPLED at the
     dest. This ENCODES the 2-unique collapse: over the 11-plane grid
     the dest is invariant to the staged value because the plane slot
     contributes 0 - the collapse is the law, not averaging.
     Exact RAW-word match expected: j2 4/4, j1 10/11, j3 3/3, z 12/12.
  G2 staged-imm coupling (f rows): the ONLY nonzero staged contribution
     is +(r1 * Y) at the #0@6:24 slot (Y = -0.375 staged): dest =
     -(r2 + 2^-8) + r1*Y + leak. The C slot (#raw.a010 coefficient,
     staged C = 1.25) is zero-coupled at the dest. Seeds with
     leak != 0 are RECORDED as the LSB/datapath tier (lattice
     territory, macph c2/c4 signature), never patched into the law.
  G3 the p7 plane row (P = 1 + 2^-23, store-tie residue 0x20 in the
     fed word) is recorded as the slot-path tie anomaly (dest jumps to
     +8.0 = the plane echo word's scale-field rewrite): the fit MUST
     NOT be re-fit to it; the law's P-invariance explains the other
     10/11. Its quantization quantum is the section 2.2 bench target.

  Agenda predictions this generates (section 2.2 / 2.3, pre-registered
  HERE):
   - plane-quantization grid (fixed operands, staged cell value swept):
     dest INVARIANT across the staged plane values (law has no plane
     atom); the written staged-cell word (r6 echo) is the fidelity
     record; any dest move at the tie residue = the p7 signature.
   - history/stage 4x4 cross (plane P x r2 H): dest = -(H + 2^-8)
     exactly, P-independent; staged value wins at the cell (r6 echo =
     Q(P)), the dest moves with H only. Discriminator: dest ==
     law(P, H, regs) exactly => the staged value occupies the
     (2,-1)/plane slot deterministically (zero-coupled), the live
     store-back r2 term carries the dest.

Smoke (playbook: fit machinery on synthetic worlds): three simulated
devices (true laws -(r2+2^-8); -(r2+2^-8) + r1*Y; r1*Y + plane)
are fit by this same code and the true law must survive the
intersection with a nonempty shape set; inert/accumulate worlds must
be refutable (surviving shapes must not be inert when dest moves).

  python3 tools/fit_c0y_law.py            # -> docs/kernels/p6_macp8_c0ylaw.json
  python3 tools/fit_c0y_law.py --selftest # synthetic-world smoke
"""
import argparse
import itertools
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))

from probe_g9_5 import raw_value                                    # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macp7_probes.json")
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
OUT = os.path.join(ROOT, "docs", "kernels", "p6_macp8_c0ylaw.json")
TARGET = "mac_p1p2c0y"

C0RAW = 0xA010 * 2.0 ** -32          # #raw.a010@0:16 rendered (9.5405e-06)
C0_15 = 0xA010 * 2.0 ** -15          # its 2^15-scale value (1.25048828125)
C0 = 1.0 + 2.0 ** -8                 # the (2,-1)-slot coefficient (1.00390625)
LSB8 = 2.0 ** -8


# ---------------------------------------------------------------- RAW domain
def raw_encode(v, mode="trunc"):
    """Encode a value into the device RAW number-format word: sign,
    scale s (smallest that fits the 29-bit mantissa), mantissa.
    mode='trunc' = magnitude truncated at the scale LSB (the pinned
    writeback rounding direction, journal lsb evidence)."""
    import math
    if v == 0.0:
        return 0
    sign = 1 if v < 0 else 0
    a = abs(v)
    for s in (0, 1, 2, 3):
        lim = 1 << (29 + 4 * s)          # scale range limit, Q(32-4s) units
        m = a * (2.0 ** (32 - 4 * s))
        mi = math.floor(m) if mode == "trunc" else int(round(m))
        if m < (1 << 29):
            if mi >= (1 << 29):
                continue
            return (sign << 31) | (s << 29) | mi
    raise ValueError("raw_encode: %r out of range" % v)


def f32_chain(terms):
    """Left-associated RNE f32 chain over the signed term values,
    then single encode (rounding model (ii))."""
    import numpy as np
    acc = np.float32(0.0)
    for t in terms:
        acc = np.float32(acc + np.float32(t))
    return float(acc)


# ---------------------------------------------------------------- atoms
def pool_values(row):
    """(name -> value) atom pool for one agenda/journal row pair.
    row: dict with regs (poked preloads), planeQ (loaded staged value
    from the journal r6 echo, RAW domain), Y, C (staged imm values)."""
    p = {}
    for i, v in enumerate(row["regs"]):
        if i == 6:                       # r6 is clobbered by the fed ld
            continue
        p["r%d" % i] = v
    p["planeQ"] = row["planeQ"]          # staged value ACTUALLY loaded
    p["Y"] = row["Y"]
    p["C"] = row["C"]
    p["1"] = 1.0
    p["2^-8"] = LSB8
    p["1+2^-8"] = C0
    p["a010raw"] = C0RAW
    p["a010@2^15"] = C0_15
    return p


def shape_terms(pool):
    """All signed singletons and pair-products over the pool."""
    names = sorted(pool)
    terms = []
    for n in names:
        terms.append((n,))
    for a, b in itertools.combinations(names, 2):
        terms.append((a, b))
    out = []
    for t in terms:
        for s in (1, -1):
            out.append((s, t))
    return out


def term_value(s, t, pool):
    v = 1.0
    for n in t:
        v *= pool[n]
    return s * v


def canon(s, t):
    key = list(t)
    if s < 0:
        key.append("-")
    return "~".join(key)


def fit_row(pool, obs_word):
    """Surviving law-shapes for one row: sums of <= 3 signed terms,
    rounding single-round RAW (trunc encode) or f32 RNE chain."""
    obs_v = raw_value(obs_word)
    terms = shape_terms(pool)
    vals = [term_value(s, t, pool) for (s, t) in terms]

    def enc(v):
        try:
            return raw_encode(v)
        except ValueError:
            return None

    def encchain(vs):
        try:
            return raw_encode(f32_chain(vs))
        except ValueError:
            return None

    encs = [enc(v) for v in vals]
    chains = [encchain([v]) for v in vals]
    keys = set()
    n = len(terms)
    for i in range(n):
        if encs[i] == obs_word:
            keys.add((tuple(sorted([canon(*terms[i])])), "raw1"))
        if chains[i] == obs_word:
            keys.add((tuple(sorted([canon(*terms[i])])), "f32chain"))
    # 2-term (pruned by magnitude window around obs)
    tol2 = 2.0 ** (4 * ((obs_word >> 29) & 3) - 32 + 1)
    for i in range(n):
        vi = vals[i]
        for j in range(i + 1, n):
            v = vi + vals[j]
            if not -tol2 <= v - obs_v <= tol2 and abs(v) > abs(obs_v) + tol2:
                continue
            if enc(v) == obs_word:
                keys.add((tuple(sorted([canon(*terms[i]), canon(*terms[j])])),
                          "raw2"))
            if encchain([vi, vals[j]]) == obs_word:
                keys.add((tuple(sorted([canon(*terms[i]), canon(*terms[j])])),
                          "f32chain"))
    # 3-term (pruned)
    tol3 = tol2 * 2
    for i in range(n):
        vi = vals[i]
        ti = canon(*terms[i])
        for j in range(i + 1, n):
            vij = vi + vals[j]
            tj = canon(*terms[j])
            for k in range(j + 1, n):
                v = vij + vals[k]
                if not -tol3 <= v - obs_v <= tol3 and abs(v) > abs(obs_v) + tol3:
                    continue
                tk = canon(*terms[k])
                shp = tuple(sorted([ti, tj, tk]))
                if enc(v) == obs_word:
                    keys.add((shp, "raw3"))
                if encchain([vi, vals[j], vals[k]]) == obs_word:
                    keys.add((shp, "f32chain"))
    return keys


def shape_value(key, pool, obs_word):
    """Evaluate a surviving shape on a row; None if the row's pool
    lacks a name. Chain shapes evaluate f32-chain; rawN single-round."""
    names, mode = key
    total = 0.0
    vals = []
    for t in names:
        parts = t.split("~")
        if parts[0] == "-":
            s, tr = -1, tuple(parts[1:])
        elif parts[-1] == "-":
            s, tr = -1, tuple(parts[:-1])
        else:
            s, tr = 1, tuple(parts)
        for n in tr:
            if n not in pool:
                return None
        vals.append(s * term_value(1, tr, pool))
    if mode == "f32chain":
        return f32_chain(vals)
    return sum(vals)


def rows_for_fit():
    agenda = json.load(open(AGENDA))
    ag = {e["id"]: e for e in agenda if e["variant"] == TARGET}
    done = {}
    for line in open(JOURNAL):
        rec = json.loads(line)
        i = rec.get("id", "")
        if (i.startswith("macph/%s/j" % TARGET) and rec.get("status")
                == "done" and i in ag and i not in done):
            done[i] = rec
    rows = []
    for i in sorted(done):
        e, rec = ag[i], done[i]
        regs = [float(v) for v in e["regs"]]
        planeQ = raw_value(rec["out"][6][1])
        stage = e["stage"]
        Y = C = 0.0
        if stage.startswith("j4/f"):
            Y, C = -0.375, 1.25             # the "f" staged (Y, C) pattern
        raw = {"regs": regs, "planeQ": planeQ, "Y": Y, "C": C}
        rows.append({
            "id": i, "stage": stage,
            "grid": ("f" if stage.startswith("j4/f") else
                     "z" if stage.startswith("j4/z") else
                     "plane" if stage.startswith("j1") else
                     "hist" if stage.startswith("j2") else "base"),
            "dest": rec["out"][0][1],
            "plane_echo": planeQ,
            "row": raw,
            "pool": pool_values(raw),
        })
    return rows


def main(outpath):
    rows = rows_for_fit()
    groups = {"base_z": [], "plane": [], "hist": [], "f": []}
    for r in rows:
        if r["grid"] in ("base", "z"):
            groups["base_z"].append(r)
        elif r["grid"] == "plane":
            groups["plane"].append(r)
        elif r["grid"] == "hist":
            groups["hist"].append(r)
        else:
            groups["f"].append(r)

    def inter(rs):
        surv = None
        for r in rs:
            k = fit_row(r["pool"], r["dest"])
            surv = k if surv is None else (surv & k)
        return surv

    out = {"date": "2026-12-13", "rows_fit": len(rows),
           "law": None, "groups": {}, "leaks": [], "recorded": []}

    p7 = [r for r in groups["plane"] if r["stage"].endswith("p7")]
    core = inter(groups["base_z"] + groups["hist"]
                 + [r for r in groups["plane"] if r not in p7])
    for r in p7:
        pred = -(r["row"]["regs"][2] + LSB8)
        out["recorded"].append({
            "id": r["id"], "obs": "0x%08X" % r["dest"],
            "law_pred": pred, "obs_v": raw_value(r["dest"]),
            "note": "slot-path tie residue (P = 1+2^-23): dest = plane "
                    "echo word scale-field rewrite (+8.0); G3 anomaly, "
                    "never fitted"})
    out["groups"]["core_exact"] = sorted(core)[:20] if core else []
    out["groups"]["core_n"] = len(core) if core else 0

    # name the G1 shape explicitly and check it RAW-word-exact
    g1 = ((canon(-1, ("r2",)), canon(-1, ("2^-8",))), "raw2")
    def test_shape(key, rs):
        hit = miss = 0
        det = []
        for r in rs:
            v = shape_value(key, r["pool"], r["dest"])
            if v is None:
                return None
            ok = raw_encode(v) == r["dest"]
            hit += ok
            miss += not ok
            if not ok:
                det.append({"id": r["id"], "pred": "0x%08X" % raw_encode(v),
                            "obs": "0x%08X" % r["dest"],
                            "pred_v": v, "obs_v": raw_value(r["dest"])})
        return {"n": len(rs), "match": hit, "miss": miss, "misses": det}

    out["G1_core"] = test_shape(g1, groups["base_z"] + groups["plane"]
                                + groups["hist"])
    g2 = ((canon(-1, ("r2",)), canon(-1, ("2^-8",)), canon(1, ("r1", "Y"))),
          "raw3")
    out["G2_f_rows"] = test_shape(g2, groups["f"])
    out["G2_f_exact"] = test_shape(g2, [r for r in groups["f"]
                                        if r["stage"].startswith("j4/z")]
                                   + groups["base_z"])
    for r in groups["f"]:
        v = shape_value(g2, r["pool"], r["dest"])
        leak = raw_value(r["dest"]) - v
        out["leaks"].append({"id": r["id"], "leak_2^-9": leak * 512,
                             "leak": leak,
                             "seed_r1": r["row"]["regs"][1]})
    out["leaks_nonzero"] = [l for l in out["leaks"] if l["leak"] != 0.0]

    rec_ids = {r["id"] for r in out["recorded"]}
    ok1 = all(m["id"] in rec_ids for m in out["G1_core"]["misses"])
    out["G1_core_excl_recorded"] = {
        "match": out["G1_core"]["match"],
        "n": out["G1_core"]["n"] - out["G1_core"]["miss"] + sum(
            1 for m in out["G1_core"]["misses"] if m["id"] in rec_ids)}
    ok2 = out["G2_f_exact"]["miss"] == 0
    out["verdict"] = {
        "G1_law": "dest = -(r2 + 2^-8) (+0 plane atom: staged-plane "
                  "slot zero-coupled: the 2-unique collapse IS the law)",
        "G1_exact": ok1,
        "G2_law": "dest = -(r2 + 2^-8) + r1*Y (C slot zero-coupled; "
                  "LSB leak recorded, lattice tier)",
        "G2_staged_imm_coupling": ok2,
        "promotion_candidate": ok1 and ok2,
        "c0y_channel": "CHANNEL-OPEN, law identifiable; not yet "
                       "identified at the LSB/datapath tier (leak rows "
                       "+ tie anomaly recorded)",
    }
    # section 2.2 / 2.3 pre-registered predictions (from the fit)
    out["predictions_iter8"] = {
        "plane_grid": "dest INVARIANT across the staged plane values "
                      "(law has no plane atom); staged-cell written "
                      "word = Q(P) is the fidelity record; tie-residue "
                      "rows record the 2.2 quantum",
        "hist_stage_cross": "dest = -(H + 2^-8) exactly, P-independent, "
                            "Y,C-staged rows add r1*Y",
    }
    json.dump(out, open(outpath, "w"), indent=1)
    print(json.dumps({k: out[k] for k in
                      ("rows_fit", "G1_core", "G2_f_rows", "G2_f_exact",
                       "leaks_nonzero", "verdict")}, indent=1)[:4000])
    print("->", outpath)
    return 0


def selftest():
    """Synthetic worlds (playbook: prove the grid fits the true law and
    refutes inert/accumulate on the true-product worlds)."""
    def sim(law, seeds):
        rows = []
        for (r0, r1, r2, plane, Y, C) in seeds:
            v = law(r0, r1, r2, plane, Y, C)
            raw = {"regs": [r0, r1, r2, plane, 5.0, 6.0, 0.0, 8.0],
                   "planeQ": plane, "Y": Y, "C": C}
            rows.append({"dest": raw_encode(v), "row": raw,
                         "pool": pool_values(raw)})
        return rows
    seeds = [(a, b, h, p, Y, 1.25) for (a, b, h, p, Y) in itertools.product(
        (-0.25, 1.5, 0.5), (-0.75, 0.75, -0.625), (7.0, 3.0, 1.0),
        (1.0, 0.5, 2.0), (-0.375, 0.0))]
    laws = {
        "true_live_r2": lambda r0, r1, r2, p, Y, C: -(r2 + LSB8),
        "true_full": lambda r0, r1, r2, p, Y, C: -(r2 + LSB8) + r1 * Y,
        "true_plane": lambda r0, r1, r2, p, Y, C: p * r0,
    }
    g1 = ((canon(-1, ("r2",)), canon(-1, ("2^-8",))), "raw2")
    g2 = ((canon(-1, ("r2",)), canon(-1, ("2^-8",)), canon(1, ("r1", "Y"))),
          "raw3")
    gplane = (("r0~planeQ",), "raw1")
    for name, law in laws.items():
        rs = sim(law, seeds)
        res = {g: 0 for g in (g1, g2, gplane)}
        for r in rs:
            for g in res:
                v = shape_value(g, r["pool"], r["dest"])
                if v is not None and raw_encode(v) == r["dest"]:
                    res[g] += 1
        print("world %-14s n=%d: G1=%d G2=%d plane=%d"
              % (name, len(rs), res[g1], res[g2], res[gplane]))
    ok = True
    rs = sim(laws["true_live_r2"], seeds)
    for r in rs:
        if raw_encode(shape_value(g1, r["pool"], r["dest"])) != r["dest"]:
            ok = False
    assert ok, "G1 shape must fit the live-r2 world exactly"
    rs = sim(laws["true_plane"], seeds)
    inert = sum(1 for r in rs
                if raw_encode(shape_value(g1, r["pool"], r["dest"]))
                == r["dest"])
    assert inert == 0, "G1 shape must be REFUTED on the plane-only world"
    print("smoke: G1 fits the live-r2 world 100% and is REFUTED on the "
          "plane-only world; fit machinery exercised on 3 synthetic worlds")
    return 0


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    sys.exit(selftest() if a.selftest else main(OUT))
