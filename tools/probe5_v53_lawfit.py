#!/usr/bin/env python3
"""v5-3 writability-law fit (FIT session 5 flagship, 2026-12-11) — NEW tool.

Scores battery 3 against the FROZEN design §2.3 expectations and fits the
E-bank writability law as WORDS + stability statistics (lens law); numeric
reading only where the grid match earns it (LAW-4 class: the RAW word equals
the blessed model's grid encoding — the quant path is the earned numeric
claim, nothing else).

Observables (agenda shape): every battery-3 `bank` row reads the E930-37
window (read_off 0xE930, 8 words): group A = E930-33 (the store-cell
position), group B = E934-37 (the +4 position). `regs` rows read the
register window (0x10, 8 words, RAW words — lens lane, stability only).

Two boots, 24 seed-blocks (12 + 12):
  - the LATCHING boot: probe5_campaign_report.json per-set `raw` entries
    (seed, obs, obs_raw in seed order) — the boot where the E-band latch
    armed (cure cycles; §2 expectations were frozen against this boot);
  - the NON-LATCHING boot: the journal via probe5_fit_base (tail-live 72,
    peek 0, BENCH trip-5).

Classification per row (word-level, no model claim needed for zero/echo):
  zero    — group words all 0x00000000 (IEEE 0.0 + RAW 0)
  grid    — group words equal the blessed model prediction IEEE+RAW
            (store landed, value = quant grid word: numeric EARNED)
  echo    — group B equals the model prediction of the seed grid word
            (same law, store-visible at +4)
  other   — word census reported

Fitted law candidates (never patched; 12/12 per boot, boot NAMED;
cross-boot invariance scored as a separate claim):
  W1  S0/S1: E930-37 fully write-invisible (A+B zero), every src/thru form.
  W2  S2 src-forms: store lands at the +4 group (B grid) — landing rate.
  W3  S2 thru form (Thru's `0a02 8e93`, rung 3c target): store lands at A
      — the seed landing-set; cross-boot census (same seeds? complement?).
  W4  lane-5 (register RAW word 5): 0xc02cc000 census per boot; the seed-
      echo -Q16(seed[4]) law; the cure-cycle residue (this boot: 0/180).
  W5  mirror (E930-37 window == bank-7 0xA000-07 mirror law): scored.
"""
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe5_fit_base as FB  # noqa: E402

REPORT = ROOT / "docs" / "kernels" / "probe5_campaign_report.json"
OUT = ROOT / "docs" / "kernels" / "probe5_v53_lawfit.json"


def w(x):
    return f"{int(x) & 0xFFFFFFFF:08x}"


def seeds12():
    import probe_campaign as PC
    return PC.seeds()


def latch_boot():
    """report per-set per-seed rows (latching boot), keys 'form/win/phase'."""
    j = json.loads(REPORT.read_text())
    out = {}
    for key, d in j["v5_verdicts"]["3"].items():
        k = key.split("/", 1)[1]
        for i, e in enumerate(d["raw"]):
            e["_seed"] = i
        out[k] = d["raw"]
    return out


def this_boot():
    """fit-base rows keyed (set, seed); set = id minus v5/ prefix and seed."""
    out = {}
    for r in FB.rows(3, clean=True):
        key = "/".join(r["id"].split("/")[2:-1])
        out.setdefault(key, {})[r["seed"]] = r
    return out


def expected_for(key, s):
    rid = f"v5/3/{key}/s{s}"
    for p in FB._agenda_rows():
        if p["id"] == rid:
            return p["expected"]
    raise KeyError(rid)


def group_class(obs_ieee, obs_raw, exp, lo, hi):
    """classify words[lo:hi]: zero / grid (model IEEE+RAW) / ieee / other."""
    oi, orw = obs_ieee[lo:hi], obs_raw[lo:hi]
    ei, er = exp["ieee"][lo:hi], exp["raw"][lo:hi]
    if all(x == 0.0 for x in oi) and all(x == 0 for x in orw):
        return "zero"
    if oi == ei and orw == er:
        return "grid"
    if oi == ei:
        return "ieee-only"
    return "other:" + ",".join(w(x) for x in orw)


def fit_window_rows():
    tb, lb = this_boot(), latch_boot()
    fits = defaultdict(dict)          # key -> "nb/sN" | "lb/sN" -> classes
    for key, rows in tb.items():
        if "/bank/" not in key:
            key2 = key
        for s, r in rows.items():
            if r["read_off"] != 0xE930:
                continue
            a = group_class(r["obs"], r["obs_raw"], r["expected"], 0, 4)
            b = group_class(r["obs"], r["obs_raw"], r["expected"], 4, 8)
            fits[key][f"nb/s{s}"] = {"A": a, "B": b}
    for key, entries in lb.items():
        if "/regs/" in key:
            continue
        for e in entries:
            s = e["_seed"]
            exp = expected_for(key, s)
            a = group_class(e["obs"], e["obs_raw"], exp, 0, 4)
            b = group_class(e["obs"], e["obs_raw"], exp, 4, 8)
            fits[key][f"lb/s{s}"] = {"A": a, "B": b}
    return fits, tb, lb


def w1_w2_w3(fits):
    laws = {}
    for key, per in sorted(fits.items()):
        form, win, phase = key.split("/")
        cA = Counter(v["A"] for v in per.values())
        cB = Counter(v["B"] for v in per.values())
        nbA = Counter(v["A"] for k, v in per.items() if k.startswith("nb"))
        nbB = Counter(v["B"] for k, v in per.items() if k.startswith("nb"))
        lbA = Counter(v["A"] for k, v in per.items() if k.startswith("lb"))
        lbB = Counter(v["B"] for k, v in per.items() if k.startswith("lb"))
        entry = {"groupA_nb": dict(nbA), "groupB_nb": dict(nbB),
                 "groupA_lb": dict(lbA), "groupB_lb": dict(lbB)}
        # landing sets per boot (grid = landed)
        for boot in ("nb", "lb"):
            land = {k.split("/")[1][1:] for k, v in per.items()
                    if k.startswith(boot) and
                    (v["A"].startswith("grid") or v["B"].startswith("grid")
                     or v["B"].startswith("ieee"))}
            entry[f"land_{boot}"] = sorted(land, key=int)
        if phase in ("S0", "S1"):
            entry["invisible_24"] = all(
                v["A"] == "zero" and v["B"] == "zero" for v in per.values())
        laws[key] = entry
    # W3 cross-boot census (thru form, store-cell landing at A)
    census = {}
    for key in laws:
        if not key.endswith("/bank/S2"):
            continue
        e = laws[key]
        sn, sl = set(e["land_nb"]), set(e["land_lb"])
        census[key] = {"both": sorted(sn & sl, key=int),
                       "nb_only": sorted(sn - sl, key=int),
                       "lb_only": sorted(sl - sn, key=int),
                       "neither": sorted(set(map(str, range(12))) - sn - sl,
                                         key=int)}
    return laws, census


def w4_lane5(tb, lb):
    seeds = seeds12()
    res = {"nb": Counter(), "lb": Counter(), "exceptions": []}
    for key, rows in tb.items():
        if "/regs/" not in key:
            continue
        for s, r in rows.items():
            raw5 = r["obs_raw"][5]
            res["nb"][w(raw5)] += 1
            if w(raw5) == "c02cc000":
                res["exceptions"].append({"boot": "nb", "set": key, "seed": s,
                                          "slot_values": seeds[s]})
    for key, entries in lb.items():
        if "/regs/" not in key:
            continue
        for e in entries:
            raw5 = e["obs_raw"][5]
            res["lb"][w(raw5)] += 1
            if w(raw5) == "c02cc000":
                res["exceptions"].append({"boot": "lb", "set": key,
                                          "seed": e["_seed"],
                                          "slot_values": seeds[e["_seed"]]})
    # seed-echo law: lane-5 RAW word vs model prediction (model raw[5])
    for boot, rows_iter in (("nb", [(k, s, r["obs_raw"][5])
                                    for k, rr in tb.items() if k.endswith("/regs")
                                    for s, r in rr.items()]),
                            ("lb", [(k, e["_seed"], e["obs_raw"][5])
                                    for k, ee in lb.items() if k.endswith("/regs")
                                    for e in ee])):
        c = Counter()
        for key, s, raw5 in rows_iter:
            exp = expected_for(key, s)
            c["model-raw-match" if raw5 == exp["raw"][5] else "differ"] += 1
        res[boot + "_vs_model"] = dict(c)
    return res


def w5_mirror(tb, lb):
    """E930-37 == bank-7 mirror: the bank window read vs the bank-lane
    readouts of the SAME row (the §2 mirror law: 0x8E93 == 0xA000):
    battery 3 reads the E window; the mirror comparison available per row
    is A group (E930-33) vs B group (E934-37) equality (the 4+4 word law
    of probe4's TAIL mirror): equal when both zero (vacuous) / equal non-
    zero (mirror LIVE) / differ."""
    res = Counter()
    for key, rows in tb.items():
        if "/bank/" not in key:
            continue
        for s, r in rows.items():
            a, b = r["obs_raw"][0:4], r["obs_raw"][4:8]
            if a == b:
                res["nb_equal_nonzero" if any(a) else "nb_equal_zero"] += 1
            else:
                res["nb_differ"] += 1
    for key, entries in lb.items():
        if "/bank/" not in key:
            continue
        for e in entries:
            a, b = e["obs_raw"][0:4], e["obs_raw"][4:8]
            if a == b:
                res["lb_equal_nonzero" if any(a) else "lb_equal_zero"] += 1
            else:
                res["lb_differ"] += 1
    return res


def main():
    fits, tb, lb = fit_window_rows()
    laws, census = w1_w2_w3(fits)
    lane5 = w4_lane5(tb, lb)
    mirror = w5_mirror(tb, lb)

    # §2.3 frozen expectations scorecard
    score = {}
    s0s1 = [v for k, v in laws.items() if k.endswith(("/bank/S0", "/bank/S1"))]
    score["W1_s0s1_invisible"] = {
        "expect": "bank lane writes invisible in S0/S1 (96/96 drop)",
        "measured_all_zero_24seeds": [v.get("invisible_24") for v in s0s1],
        "sets": len(s0s1)}
    s2src = {k: v for k, v in laws.items()
             if k.endswith("/bank/S2") and not k.startswith("thru")}
    s2thru = {k: v for k, v in laws.items() if k.startswith("thru")
              and k.endswith("/bank/S2")}
    score["W2_s2_src"] = {
        "expect": "S2 bank lane 8/12 seeds land (seed-dependent drop set)",
        "measured_nb_land_rates": Counter(len(v["land_nb"]) for v in s2src.values()),
        "measured_lb_land_rates": Counter(len(v["land_lb"]) for v in s2src.values())}
    score["W3_s2_thru_landing"] = {
        "expect": "Thru store 0a02 8e93 visible at S2 (rung 3c target)",
        "nb_land": s2thru.get("thru_8e93/bank/S2", {}).get("land_nb"),
        "lb_land": s2thru.get("thru_8e93/bank/S2", {}).get("land_lb"),
        "census": census.get("thru_8e93/bank/S2")}
    score["W4_lane5"] = {
        "expect": "lane-5 = -Q16(seed[4]) echo; 0xc02cc000 residue",
        "nb_top": lane5["nb"].most_common(6), "lb_top": lane5["lb"].most_common(6),
        "nb_model": lane5["nb_vs_model"], "lb_model": lane5["lb_vs_model"]}
    score["W5_mirror"] = {
        "expect": "E930-37 == mirror (pre-registered §2.3)",
        "measured": dict(mirror)}

    rec = {"tool": "tools/probe5_v53_lawfit.py", "date": "2026-12-11",
           "session": "FIT-5",
           "law_matrix": laws, "w3_cross_boot_census": census,
           "lane5": lane5, "mirror": dict(mirror), "scorecard": score}
    OUT.write_text(json.dumps(rec, indent=1, default=str))
    print(json.dumps(rec, indent=1, default=str)[:9000])
    print(f"\nwrote {OUT}")


if __name__ == "__main__":
    main()
