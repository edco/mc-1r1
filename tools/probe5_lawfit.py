#!/usr/bin/env python3
"""probe5 battery law-fits (FIT session 5, 2026-12-11) — NEW tool.

Per-battery word-level fits over the clean corpus (probe5_fit_base law:
cure-window rows excluded, crosscheck rows kept WITH flag, journal NEVER
edited). Lens law binding: register-lane words score as WORDS + stability
statistics; numeric reading only where the grid match earns it (the blessed
raw_encode/quant path = raw_encode(quant(v)) per LAW-4).

Each fitter scores against the FROZEN design §2 expectation (the scoring
contract) for ALL 12 seeds, and reports per-seed clean (12/12) as a
separate claim. Nothing is patched to fit; exceptions are recorded verbatim.

  fit1  v5-1  letter-granular write observability (named item 1):
            falsifier check — landing count on the 420-row grid.
  fit2  v5-2  0x1f-slot live-content identity: per-position class census
            (seed-tracking / echo / zero / other), pos-map completeness.
  fit5  v5-5  newton d0..d5 pair-shape: written-register SETS per (d, arm),
            frozen: d0 {0,1}, d1 {0,1,2}, d2 {0,2,3}, d3 {0,3}, d4/d5 {0};
            rig arm inert. 12/12 per d, exceptions recorded.
  fit6  v5-6  st-win multi-store tail vs LAW-S: per N, which store index
            lands (E[-k]); frozen: N=1 -> E[-2], N=2,3 -> E[-1],
            N=4 -> E[-2], N=5 -> E[-3].
  fit7  v5-7  latch-class triggers: moved(base->post) per (trigger, window)
            = hypothesis (2) FORMS-law adjudication; IOMD 0x6020 arm.
  fittail tail battery: tail-live law (grid words at 0x8E93/0xEE00, lens).
"""
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe5_fit_base as FB  # noqa: E402

OUT = ROOT / "docs" / "kernels" / "probe5_lawfit.json"


def w(x):
    return f"{int(x) & 0xFFFFFFFF:08x}"


def grid(v):
    """the RAW-lane grid word of a value (blessed LAW-4 path)."""
    import probe_campaign as PC
    return w(PC.raw_encode(v))


def rows_by_set(battery):
    g = defaultdict(dict)
    for r in FB.rows(battery):
        key = "/".join(r["id"].split("/")[2:-1])
        g[key][r["seed"]] = r
    return g


def sets_by_tail():
    g = defaultdict(dict)
    for r in FB.rows("tail"):
        key = "/".join(r["id"].split("/")[1:-1])
        g[key][r["seed"]] = r
    return g


def fit1():
    """v5-1: letter-write observability. The frozen falsifier (trip-5):
    write-landing is UNOBSERVABLE on this transport. Observability readout
    = the `win` rows (window readback of the written slot); the `regs`
    rows read the register lane (rig-law state, NOT the letter) and carry
    NO landing claim (lens law: baseline register words)."""
    g = rows_by_set(1)
    res = {}
    for key, rows in sorted(g.items()):
        cls = Counter()
        for s, r in rows.items():
            n = len(r["obs"])
            landed = r["obs"] == r["expected"]["ieee"][:n] \
                and r["obs_raw"] == r["expected"]["raw"][:n]
            zero = all(x == 0 for x in r["obs_raw"])
            if key.endswith("/win"):
                cls["letter-LANDED" if landed else
                    ("window-zero" if zero else "no-landing(other-word)")] += 1
            else:
                cls["reg-lane" + ("-match" if landed else "-differ")] += 1
        res[key] = dict(cls)
    tot = Counter()
    for v in res.values():
        tot.update(v)
    win_rows = sum(v for k, v in tot.items() if k != "reg-lane-match"
                   and k != "reg-lane-differ")
    return {"sets": res, "totals": dict(tot),
            "window_rows_n": win_rows,
            "letter_landing_rows": tot.get("letter-LANDED", 0),
            "frozen_2_1": "pos-1 0.0 REFUTED (1,058/1,058 probe4); "
            "letter-granular observability = the named question",
            "falsifier_confirmed": tot.get("letter-LANDED", 0) == 0,
            "note": "trip-5 falsifier: 0 window landing rows -> v6 design "
                    "REQUIREMENT: transport-level write observability"}


def fit2():
    """v5-2: 0x1f-slot live-content identity. Each dump word classifies
    (per §2.2): seed-tracking = grid(seed[s][k]) for some slot k;
    prior-seed echo = grid(seed[s-1][k]) (pass-2 no-repoke rows); zero;
    other. Per-position word class census = the pos-map."""
    import probe_campaign as PC
    seeds = PC.seeds()
    g = rows_by_set(2)

    def classify(word, s, pass2=False):
        if word == 0:
            return "zero"
        gw = w(word)
        for k in range(8):
            if gw == grid(seeds[s][k]):
                return f"seed[{k}]"
        if pass2:
            for k in range(8):
                if gw == grid(seeds[(s - 1) % 12][k]):
                    return f"echo-prior[{k}]"
        return "other:" + gw

    res = {}
    for key, rows in sorted(g.items()):
        cls = defaultdict(Counter)
        for s, r in rows.items():
            p2 = "pass2" in key
            for i, x in enumerate(r["obs_raw"][:r["read_words"]]):
                cls[f"w{i}"][classify(x, s, p2)] += 1
        res[key] = {pos: dict(c.most_common(6)) for pos, c in sorted(cls.items())}
    # pos-map completeness: per position, seed-tracking share over 12 seeds
    posmap = {}
    for key, rows in sorted(g.items()):
        pos = key.split("/")[0]
        arm = key.split("/")[1] if "/" in key[5:] else key[5:]
        cls = Counter()
        for s, r in rows.items():
            x = r["obs_raw"][0] if r["obs_raw"] else 0
            cls[classify(x, s, "pass2" in key)] += 1
        posmap[f"{pos}/{key.split('/')[2] if len(key.split('/')) > 2 else ''}"] = \
            dict(cls.most_common(8))
    return {"per_set_positions": res, "pos_first_word": posmap}


def _base_regs():
    """ctl battery register words (the rig baseline per seed)."""
    g = rows_by_set("ctl")
    return {s: r["obs_raw"] for s, r in g.get("start", {}).items()}


def fit5():
    """v5-5: newton d0..d5 pair-shape re-fit at MODEL level. The fit of
    record = the trip-5 BENCH fit (written-register SETS: d0 {0,1} 12/12,
    d1 {0,1,2} 11/12, d2 {0,2,3} 11/12, d3 {0,3} 12/12, d4/d5 {0}; rig arm
    inert 59/60 — recorded, never patched). This re-fit scores the row
    statistics: IEEE match rate per (d, arm), RAW full-match rate, and the
    RAW-diff positions on IEEE-matching rows (the RAW lane carries the
    grid-word encoding; diffs = open RAW-encoding item, recorded)."""
    g = rows_by_set(5)
    res = {}
    for key, rows in sorted(g.items()):
        d, arm = key.split("/")
        st = {"n": 0, "ieee": 0, "raw_full": 0, "refused": 0,
              "rawdiff_pos": Counter()}
        for s, r in rows.items():
            n = len(r["obs"])
            if r["expected"].get("refused"):
                st["refused"] += 1
                continue
            st["n"] += 1
            ieee = r["obs"] == r["expected"]["ieee"][:n]
            rawf = r["obs_raw"] == r["expected"]["raw"][:n]
            st["ieee"] += ieee
            st["raw_full"] += (ieee and rawf)
            if ieee and not rawf:
                st["rawdiff_pos"].update(
                    i for i in range(n)
                    if r["obs_raw"][i] != r["expected"]["raw"][i])
        res[key] = {"n": st["n"], "refused": st["refused"],
                    "ieee": st["ieee"], "raw_full": st["raw_full"],
                    "rawdiff_pos": dict(st["rawdiff_pos"])}
    return {"per_set": res,
            "fit_of_record_bench": "d0 {0,1} 12/12, d1 {0,1,2} 11/12, "
            "d2 {0,2,3} 11/12, d3 {0,3} 12/12, d4/d5 {0}, rig inert 59/60",
            "note": "rig rows = model-refused baseline role (NO model "
            "claim); enc rows score vs the model; newton pair form FLIPS "
            "the v4 pair-RARE record (re-scopes to form class, BENCH)"}


def fit6():
    """v5-6: per-N tail: which store (E[-k]) lands at cell 0x790.

    The device RAW grid word of each sentinel = the landing word of the
    n(k+1) set itself (each set's landing = grid of ITS last store —
    stability census 12/12 per set = the map). Landing word -> sentinel
    index j -> class E[-(N-j)]. E stream = stores in program order
    (grid LOADs don't count, §1.9). Frozen §2.6: N=1 -> E[-2], N=2,3 ->
    E[-1], N=4 -> E[-2], N=5 -> E[-3].
    """
    g = rows_by_set(6)
    frozen = {1: 2, 2: 1, 3: 1, 4: 2, 5: 3}
    # map: sentinel index k -> its device grid word = the n(k+1) landing
    # word (majority census over the 12 seeds)
    gridword = {}
    land0 = {}
    for key, rows in g.items():
        if not (len(key) > 2 and key[0] == "n" and "cell0790" in key):
            continue
        n = int(key[1])
        c = Counter(w(r["obs_raw"][0]) for r in rows.values())
        if c:
            word, _ = c.most_common(1)[0]
            gridword[n - 1] = word
            land0[n] = dict(c)
    res = {}
    for key, rows in sorted(g.items()):
        if not (len(key) > 2 and key[0] == "n" and "cell0790" in key):
            continue
        n = int(key[1])
        per_seed = {}
        for s, r in rows.items():
            word = w(r["obs_raw"][0])
            j = next((k for k, gw in gridword.items() if gw == word), None)
            per_seed[s] = ("zero" if word == "00000000"
                           else (f"E[-{n - j}]" if j is not None
                                 and j < n else "other:" + word))
        c = Counter(per_seed.values())
        want = f"E[-{frozen[n]}]"
        res[key] = {"landing_words": land0[n], "classes": dict(c),
                    "frozen": want,
                    "clean12": c.get(want, 0) == 12,
                    "exceptions": sorted(s for s, v in per_seed.items()
                                         if v != want)}
    return {"per_set": res, "sentinel_grid_words":
            {str(k): v for k, v in gridword.items()},
            "frozen_2_6": {str(k): f"E[-{v}]" for k, v in frozen.items()}}


def fit7():
    """v5-7: latch-class triggers — hypothesis (2) = the armed set is
    FORMS (form classes). Structure: 3 trigger forms x 2 seed windows
    (s0 = seed 0, s1 = seed 1) x arms {base, trigger, post}; each row is
    one read lane (iomd_*, tap_*, counters_e000, noppair_*, e930_safe).
    moved = lane words differ base->post (RAW words, lens law)."""
    lanes = defaultdict(dict)     # (trig, win, arm) -> lane -> row
    ctl = []
    for r in FB.rows(7):
        parts = r["id"].split("/")
        if len(parts) < 6:
            ctl.append(r)
            continue
        trig, win, arm, lane = parts[2], parts[3], parts[4], parts[5]
        lanes[(trig, win, arm)][lane] = r
    res = {}
    moved_tot = Counter()
    total_rows = 0
    for trig in ("t8e20", "t8e40", "tinslot8f60"):
        for win in ("s0", "s1"):
            base = lanes.get((trig, win, "base"), {})
            post = lanes.get((trig, win, "post"), {})
            per_lane = {}
            for lane in sorted(base):
                if lane in post:
                    moved = [i for i in range(len(base[lane]["obs_raw"]))
                             if base[lane]["obs_raw"][i]
                             != post[lane]["obs_raw"][i]]
                    per_lane[lane] = moved
            nm = sum(1 for v in per_lane.values() if v)
            total_rows += len(per_lane)
            moved_tot[trig] += nm
            res[f"{trig}/{win}"] = {
                "lanes_moved": {ln: v for ln, v in per_lane.items() if v},
                "lanes_quiet": [ln for ln, v in per_lane.items() if not v],
                "n_moved": nm, "n_lanes": len(per_lane)}
    return {"per_trigger_window": res,
            "moved_by_form": dict(moved_tot),
            "lanes_compared": total_rows,
            "ctl_rows": sum(1 for r in ctl if FB.verdict(r) == "match"),
            "ctl_n": len(ctl),
            "frozen_2_7": "hypothesis (2): the latch-armed set = FORMS; "
            "peek arm UNTESTED (peek rows 0: the latch never armed this "
            "boot = NON-LATCHING boot, BENCH trip-5)"}


def fittail():
    """tail battery: tail-live law (words at 0x8E93/0xEE00 = live grid
    words; poison terminus excluded by the fit base)."""
    g = sets_by_tail()
    res = {}
    for key, rows in sorted(g.items()):
        words = Counter()
        for s, r in rows.items():
            for i, x in enumerate(r["obs_raw"]):
                if x:
                    words[f"pos{i}:{w(x)}"] += 1
        res[key] = dict(words.most_common(8))
    return res


def main():
    rec = {"tool": "tools/probe5_lawfit.py", "date": "2026-12-11",
           "session": "FIT-5",
           "v5_1": fit1(), "v5_2": fit2(), "v5_5": fit5(),
           "v5_6": fit6(), "v5_7": fit7(), "tail": fittail()}
    OUT.write_text(json.dumps(rec, indent=1, default=str))
    print(json.dumps(rec, indent=1, default=str)[:7000])
    print(f"\nwrote {OUT}")


if __name__ == "__main__":
    main()
