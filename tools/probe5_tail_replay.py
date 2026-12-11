#!/usr/bin/env python3
"""PROBES v5 per-N tail law: replay against the probe2c corpus (FIT-5).

The v5-6 law (measured, docs/kernels/probe5_lawfit.json): a window
readback's tail (words 4..7) carries the E-stream value at a DEPTH that
depends on the store count N: N=1 -> E[-2], N=2 -> E[-1], N=3 -> E[-1],
N=4 -> E[-2], N=5 -> E[-3]. LAW-S (FIT-4) is the single-depth
E[-2] family; the v5-6 record shows the depth is not constant
(N=2,3 = E[-1] is unambiguous: the three sentinels are distinct
values), so the replay must scan the per-k family.

Method (probe4_shadow_fit.replay2c schema): agenda2 rebuild +
probe2c_journal rows, window regions 0x0780-0x079F + 0x0400-0x041F,
event stream = window writes (grid-load groups included, per FIT-4's
event_stream). For each fixed depth k, patch words 4..7 =
quant(E[-k]) and count IEEE/RAW word diffs. Baseline = model as-is
(BENCH pinned: 16,312 IEEE). N here = len(E) (the stream the law
indexes). v5-6's E excludes grid LOADs; this stream includes them —
recorded as the stream-scope difference; the scan is over k, so the
LOAD question rides along in the per-k census.

Output: docs/kernels/probe5_tail_replay.json + stdout summary.
"""
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe4_shadow_fit as S  # noqa: E402
import probe_campaign as PC  # noqa: E402

OUT = ROOT / "docs" / "kernels" / "probe5_tail_replay.json"
KS = (1, 2, 3, 4)


def main():
    ag = PC.agenda2()
    journal = ROOT / "docs" / "kernels" / "probe2c_journal.jsonl"
    by_id = {}
    for line in journal.read_text().splitlines():
        rec = json.loads(line)
        if rec.get("status") == "done" and "out" in rec:
            by_id[rec["id"]] = rec
    dspref = PC.ref_model()
    seed_grid = PC.seeds()
    cache = Path("/tmp/opencode/fit/probe2c_streams.json")
    stream_cache = json.loads(cache.read_text()) if cache.exists() else {}
    dirty = not cache.exists()

    base = {"ieee": 0, "raw": 0}
    law = {k: {"ieee": 0, "raw": 0} for k in KS}
    rows = applied = 0
    base_full = {k: 0 for k in KS}
    base_full_rows = 0
    per_bat_base = defaultdict(int)
    per_bat = {k: defaultdict(int) for k in KS}
    ndist = Counter()
    for p in ag:
        rec = by_id.get(p["id"])
        if not rec:
            continue
        exp = p["expected"]
        if not exp:
            continue
        obs = [w[0] for w in rec["out"]]
        obsr = [w[1] for w in rec["out"]]
        n = min(len(obs), len(exp))
        exp = [e if isinstance(e, int) else None for e in exp[:n]]
        bi = sum(1 for q in range(n) if exp[q] is not None and obs[q] != exp[q])
        br = sum(1 for q in range(n)
                 if exp[q] is not None and obsr[q] != PC.raw_encode(exp[q]))
        base["ieee"] += bi
        base["raw"] += br
        rows += 1
        base_full_rows += 1 if bi == 0 else 0
        per_bat_base[str(p.get("battery", "?"))] += bi
        skey = p["id"]
        if skey in stream_cache:
            evs = stream_cache[skey]
        else:
            evs = S.event_stream(p["words"], seed_grid[p["seed"]], S.WIN2)
            stream_cache[skey] = evs
        ro = p["read_off"]
        winrow = any(lo <= ro <= hi for lo, hi in S.WIN2)
        if winrow and evs:
            applied += 1
            ndist[min(len(evs), 9)] += 1
        for k in KS:
            lexp = list(exp)
            if winrow and len(evs) >= k:
                V = dspref.quant(evs[-k])
                vw = PC.f32_to_u32(V)
                for q in range(4, min(n, 8)):
                    lexp[q] = vw
            li = sum(1 for q in range(n)
                     if lexp[q] is not None and obs[q] != lexp[q])
            lr = sum(1 for q in range(n)
                     if lexp[q] is not None and obsr[q] != PC.raw_encode(lexp[q]))
            law[k]["ieee"] += li
            law[k]["raw"] += lr
            base_full[k] += 1 if li == 0 else 0
            per_bat[k][str(p.get("battery", "?"))] += li
    if dirty:
        cache.parent.mkdir(parents=True, exist_ok=True)
        cache.write_text(json.dumps(stream_cache))

    res = {
        "method": "probe2c replay (agenda2 rebuild + journal), window "
                  "regions 0x0780-0x079F+0x0400-0x041F; tail words 4..7 = "
                  "quant(E[-k]), k in 1..4; stream = FIT-4 event_stream "
                  "(window writes incl. grid-load groups). v5-6 per-N: "
                  "N=1->E[-2], N=2/3->E[-1], N=4->E[-2], N=5->E[-3].",
        "rows_scored": rows,
        "baseline_ieee": base["ieee"],
        "baseline_raw": base["raw"],
        "baseline_full_rows": base_full_rows,
        "law_rows_applied": applied,
        "stream_len_dist_capped9": {str(k): v for k, v in sorted(ndist.items())},
        "per_k": {str(k): {"ieee": law[k]["ieee"], "raw": law[k]["raw"],
                           "full_rows": base_full[k],
                           "delta_ieee": law[k]["ieee"] - base["ieee"]}
                  for k in KS},
        "per_battery_baseline_ieee": dict(per_bat_base),
        "per_battery_best_k": None,
    }
    best = min(KS, key=lambda k: law[k]["ieee"])
    res["best_k"] = best
    res["per_battery_best_k"] = dict(per_bat[best])
    (OUT).write_text(json.dumps(res, indent=1) + "\n")
    print(f"rows {rows} baseline IEEE {base['ieee']} RAW {base['raw']} "
          f"(BENCH pinned 16,312)")
    for k in KS:
        print(f"  k={k}: IEEE {law[k]['ieee']} "
              f"(delta {law[k]['ieee']-base['ieee']:+d}) "
              f"RAW {law[k]['raw']} full_rows {base_full[k]}")
    print(f"law applied on {applied} rows; best k={best}; wrote {OUT}")


if __name__ == "__main__":
    main()
