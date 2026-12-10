#!/usr/bin/env python3
"""probe3 fit base (FIT session 2026-12-10) — NEW tool.

Shared loader for every probe3 battery fit. Joins, per agenda row:
  - the deterministic agenda3() rebuild (words, read spec, model prediction
    `expected` from simulate3 = the reference core, meta = the frozen
    pre-registered expectation), cached in /tmp/opencode/fit/agenda3_rows.json;
  - the journal observation (the #rerun record wins over a voided original;
    BENCH trip-3 rule (c));
  - the cure-window sidecar caveats (tools/probe3_cure_windows.py — the
    journal itself is NEVER edited): `cured-window`, `voided-zero-read`,
    `poison-terminus`, `seed6_post_cure`.

Verdict law (identical to probe_campaign.report3): match = IEEE and RAW word
equality; match-ieee = IEEE only; model-refused = the core abstains.

Fits use `rows(battery, clean=True)`: the clean corpus excludes caveat rows
(cured-window / voided / terminus). Cross-checks use `clean=False`.
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe_campaign as PC  # noqa: E402

SIDECAR = ROOT / "docs" / "kernels" / "probe3_cure_windows.json"
CACHE = Path("/tmp/opencode/fit/agenda3_rows.json")

_bbase = None


def _agenda_rows():
    if CACHE.exists():
        return json.loads(CACHE.read_text())
    rows = []
    for p in PC.agenda3():
        rows.append({"id": p["id"], "battery": p["battery"], "seed": p["seed"],
                     "words": p["words"], "read_off": p["read_off"],
                     "read_words": p["read_words"],
                     "expected": p["expected"], "meta": p["meta"],
                     "terminus": p.get("terminus", False)})
    CACHE.parent.mkdir(parents=True, exist_ok=True)
    CACHE.write_text(json.dumps(rows))
    return rows


def base():
    """the joined fit base: agenda3 rebuild + journal obs + caveats."""
    global _bbase
    if _bbase is not None:
        return _bbase
    side = json.loads(SIDECAR.read_text())
    caveats = side["rows"]
    reruns = side["reruns"]

    lines = [json.loads(l) for l in
             (ROOT / "docs" / "kernels" / "probe3_journal.jsonl")
             .read_text().splitlines() if l.strip()]
    by_id = {}
    for rec in lines:
        if rec["status"] == "done" and "out" in rec:
            by_id[rec["id"]] = rec          # append-only: later = rerun

    out = []
    for p in _agenda_rows():
        rid = p["id"]
        rec, data_id = None, rid
        if rid in reruns and reruns[rid] in by_id:
            data_id = reruns[rid]           # voided original -> rerun data
            rec = by_id[data_id]
        elif rid in by_id:
            rec = by_id[rid]
        cav = dict(caveats.get(rid, {}))
        if data_id != rid:
            cav.update(caveats.get(data_id, {}))
        entry = dict(p)
        entry["data_id"] = data_id
        entry["caveat"] = cav.get("caveat")
        entry["seed6_post_cure"] = bool(cav.get("seed6_post_cure"))
        if rec:
            entry["obs"] = [w[0] for w in rec["out"]]
            entry["obs_raw"] = [w[1] for w in rec["out"]]
            entry["seed_obs"] = rec.get("seed")
        else:
            entry["obs"] = entry["obs_raw"] = None
        out.append(entry)
    _bbase = out
    return out


def verdict(row):
    if row["obs"] is None:
        return "missing"
    exp = row["expected"]
    if exp.get("refused"):
        return "model-refused"
    n = len(row["obs"])
    if row["obs"] == exp["ieee"][:n] and row["obs_raw"] == exp["raw"][:n]:
        return "match"
    if row["obs"] == exp["ieee"][:n]:
        return "match-ieee"
    return "mismatch"


def rows(battery=None, clean=True):
    out = []
    for r in base():
        if battery is not None and r["battery"] != battery:
            continue
        if clean and (r["caveat"] in ("cured-window", "voided-zero-read",
                                      "poison-terminus")):
            continue
        out.append(r)
    return out


def sets(battery=None, clean=True):
    """group rows into probe sets (id minus the /sN seed segment, which
    sits last in most batteries and mid-id in #1's read variants)."""
    import re
    from collections import defaultdict
    g = defaultdict(list)
    for r in rows(battery, clean):
        g["/".join(s for s in r["id"].split("/")[1:]
                   if not re.fullmatch(r"s\d+", s))].append(r)
    return g


def summarize(battery):
    from collections import Counter
    c = Counter(verdict(r) for r in rows(battery, clean=True))
    ca = Counter(verdict(r) for r in rows(battery, clean=False))
    cav = Counter(r["caveat"] for r in rows(battery, clean=False))
    return {"battery": battery, "clean_verdicts": dict(c),
            "all_verdicts": dict(ca), "caveats": dict(cav)}


if __name__ == "__main__":
    b = base()
    print(f"fit base: {len(b)} agenda rows")
    for bat in sorted({r["battery"] for r in b}, key=str):
        print(json.dumps(summarize(bat)))
