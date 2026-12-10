#!/usr/bin/env python3
"""probe4 fit base (FIT session 4, 2026-12-11) — NEW tool.

Shared loader for every probe4 battery fit (pattern: tools/probe3_fit_base.py).
Joins, per agenda row:
  - the deterministic agenda4() rebuild (words, read spec, model prediction
    `expected` from simulate4 = the reference core, meta = the frozen
    pre-registered expectation), cached in /tmp/opencode/fit/agenda4_rows.json;
  - the journal observation (append-only; no #rerun records in v4 — zero
    skips, zero voided-rerun rows, BENCH trip-4);
  - the cure-window sidecar caveats (tools/probe4_cure_windows.py — the
    journal itself is NEVER edited): `voided-zero-read`, `poison-terminus`,
    `post-cure-crosscheck`, plus the advisory flags `benign_zero_read`
    (keep in corpus) and `tail_live` (non-latching boot: normal verdicts).

Verdict law (identical to probe_campaign.report4): match = IEEE and RAW
word equality; match-ieee = IEEE only; model-refused = the core abstains.

Fits use `rows(battery, clean=True)`: the clean corpus EXCLUDES the VOID
rows (voided-zero-read) and the terminus (poison-terminus) — the trip-4
law narrows the cured-window exclusion to the [trigger -> gate] interval,
whose only agenda rows are the triggers themselves. `post-cure-crosscheck`
rows STAY in the clean corpus (the gate is readback-verified, seed pokes
re-issued post-gate) and must be cross-checked per rule (a): the helper
`crosscheck_note()` reports them per battery.
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe_campaign as PC  # noqa: E402

SIDECAR = ROOT / "docs" / "kernels" / "probe4_cure_windows.json"
CACHE = Path("/tmp/opencode/fit/agenda4_rows.json")

_bbase = None


def _agenda_rows():
    if CACHE.exists():
        return json.loads(CACHE.read_text())
    rows = []
    for p in PC.agenda4():
        rows.append({"id": p["id"], "battery": p["battery"], "seed": p["seed"],
                     "words": p["words"], "read_off": p["read_off"],
                     "read_words": p["read_words"],
                     "expected": p["expected"], "meta": p["meta"],
                     "terminus": p.get("terminus", False)})
    CACHE.parent.mkdir(parents=True, exist_ok=True)
    CACHE.write_text(json.dumps(rows))
    return rows


def base():
    """the joined fit base: agenda4 rebuild + journal obs + caveats."""
    global _bbase
    if _bbase is not None:
        return _bbase
    side = json.loads(SIDECAR.read_text())
    caveats = side["rows"]

    lines = [json.loads(l) for l in
             (ROOT / "docs" / "kernels" / "probe4_journal.jsonl")
             .read_text().splitlines() if l.strip()]
    by_id = {}
    for rec in lines:
        if rec["status"] == "done" and "out" in rec:
            by_id[rec["id"]] = rec          # append-only law (no reruns v4)

    out = []
    for p in _agenda_rows():
        rid = p["id"]
        rec = by_id.get(rid)
        cav = dict(caveats.get(rid, {}))
        entry = dict(p)
        entry["caveat"] = cav.get("caveat")
        entry["benign_zero_read"] = bool(cav.get("benign_zero_read"))
        entry["tail_live"] = bool(cav.get("tail_live"))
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
        if battery is not None and str(r["battery"]) != str(battery):
            continue
        if clean and r["caveat"] in ("voided-zero-read", "poison-terminus"):
            continue
        out.append(r)
    return out


def sets(battery=None, clean=True):
    """group rows into probe sets (the report4 key law: id minus the v4
    prefix and the /sN seed segment)."""
    from collections import defaultdict
    g = defaultdict(list)
    for r in rows(battery, clean):
        g["/".join(r["id"].split("/")[1:-1])].append(r)
    return g


def crosscheck_note(battery):
    """rule (a): rows in the clean corpus carrying post-cure crosscheck."""
    return [r["id"] for r in rows(battery, clean=True)
            if r["caveat"] == "post-cure-crosscheck"]


def summarize(battery):
    from collections import Counter
    c = Counter(verdict(r) for r in rows(battery, clean=True))
    ca = Counter(verdict(r) for r in rows(battery, clean=False))
    cav = Counter(str(r["caveat"]) for r in rows(battery, clean=False))
    return {"battery": battery, "clean_verdicts": dict(c),
            "all_verdicts": dict(ca), "caveats": dict(cav),
            "post_cure_crosscheck": crosscheck_note(battery)}


if __name__ == "__main__":
    b = base()
    print(f"fit base: {len(b)} agenda rows")
    for bat in sorted({r["battery"] for r in b}, key=str):
        print(json.dumps(summarize(bat)))
