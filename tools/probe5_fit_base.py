#!/usr/bin/env python3
"""probe5 fit base (FIT session 5, 2026-12-11) — NEW tool.

Shared loader for every probe5 battery fit (pattern: tools/probe4_fit_base.py,
which the trip-5 prompt keeps as the methodology reference). Joins, per agenda
row:
  - the deterministic agenda5() rebuild (words, read spec, model prediction
    `expected` from simulate4, meta = the frozen pre-registered expectation,
    meta.pins.config_state), cached in /tmp/opencode/fit/agenda5_rows.json;
  - the journal observation (append-only; v5 has ZERO `#rerun` records —
    single clean pass, BENCH trip-5; 0 skips, 0 resume boundaries);
  - the cure-window sidecar (tools/probe5_cure_windows.py, built and verify()'d
    by the bench session; the journal is NEVER edited): the exclusion set
    (cure-window flavors: VOID trigger, terminus, cure/gate/cured/decay rows,
    144 BLOCKED rows, state@ phase rows, peek@ rows — this boot peek 0 and
    cure-window-read 0) plus row-level flags: `caveat`
    (voided-zero-read / poison-terminus / post-cure-crosscheck),
    `benign_zero_read` (202: keep in corpus as-is), `tail_live` (72:
    non-latching boot — normal verdicts).

Verdict law (identical to probe_campaign.report5): match = IEEE and RAW word
equality; match-ieee = IEEE only; model-refused = the core abstains;
baseline-role rows carry NO model claim (scored on words + stability, lens
law, by the battery tools).

Reconciliation (run the tool): the counts quote the sidecar VERBATIM —
`wrote docs/kernels/probe5_cure_windows.json (286 caveated rows, exclusion
set 155)` and the sidecar fields (journal_rows 2000, done_rows 1645, benign
202, terminus 1, VOID 1, cure_window_read 0, peek 0, crosscheck 14, tail-live
72); agenda 1,789 = 1,645 runnable + 144 BLOCKED.

Fits use `rows(battery, clean=True)`: the clean corpus excludes EVERY agenda
row in the sidecar exclusion set — the 144 BLOCKED cat0/cat1 rows (never run),
the VOID trigger `v5/3/src_r4_-2.7/bank/S1/s7` and the terminus
`v5/tail/ff71/s11`: the [trigger -> gate] window contains no other agenda
rows (`reconcile()` asserts the composition; the E-band-latch window's
post-gate rows are the 14 crosscheck rows, NOT in the exclusion set). The 14
post-cure crosscheck rows STAY in the corpus WITH the flag (run4/re-poke law,
cross-checked per rule (a) — `crosscheck_note()`).
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe_campaign as PC  # noqa: E402

SIDECAR = ROOT / "docs" / "kernels" / "probe5_cure_windows.json"
JOURNAL = ROOT / "docs" / "kernels" / "probe5_journal.jsonl"
CACHE = Path("/tmp/opencode/fit/agenda5_rows.json")

_bbase = None


def _agenda_rows():
    if CACHE.exists():
        return json.loads(CACHE.read_text())
    rows = []
    for p in PC.agenda5():
        rows.append({"id": p["id"], "battery": p["battery"], "seed": p["seed"],
                     "words": p["words"], "read_off": p["read_off"],
                     "read_words": p["read_words"],
                     "expected": p["expected"], "meta": p["meta"],
                     "terminus": p.get("terminus", False),
                     "blocked": p.get("blocked"),
                     "repoke": p.get("repoke", True)})
    CACHE.parent.mkdir(parents=True, exist_ok=True)
    CACHE.write_text(json.dumps(rows))
    return rows


def sidecar():
    return json.loads(SIDECAR.read_text())


def base():
    """the joined fit base: agenda5 rebuild + journal obs + caveats."""
    global _bbase
    if _bbase is not None:
        return _bbase
    side = sidecar()
    caveats = side["rows"]
    excl = set(side["exclusion_set"])

    lines = [json.loads(l) for l in JOURNAL.read_text().splitlines()
             if l.strip()]
    by_id = {}
    for rec in lines:
        if rec["status"] == "done" and "out" in rec:
            by_id[rec["id"]] = rec          # append-only law (no reruns v5)

    out = []
    for p in _agenda_rows():
        rid = p["id"]
        rec = by_id.get(rid)
        cav = dict(caveats.get(rid, {}))
        entry = dict(p)
        entry["caveat"] = cav.get("caveat")
        entry["benign_zero_read"] = bool(caveats.get(rid, {}).get("benign_zero_read"))
        entry["tail_live"] = bool(caveats.get(rid, {}).get("tail_live"))
        entry["excluded"] = rid in excl
        if rec:
            entry["obs"] = [w[0] for w in rec["out"]]
            entry["obs_raw"] = [w[1] for w in rec["out"]]
            entry["seed_obs"] = rec.get("seed")
            entry["ts"] = rec.get("ts")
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
        if clean and r["excluded"]:
            continue
        out.append(r)
    return out


def sets(battery=None, clean=True):
    """group rows into probe sets (the report5 key law: id minus the v5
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


def phase_of(row):
    return row["meta"]["pins"].get("config_state", "S0")


def summarize(battery):
    from collections import Counter
    c = Counter(verdict(r) for r in rows(battery, clean=True))
    ca = Counter(verdict(r) for r in rows(battery, clean=False))
    cav = Counter(str(r["caveat"]) for r in rows(battery, clean=False))
    return {"battery": battery, "clean_verdicts": dict(c),
            "all_verdicts": dict(ca), "caveats": dict(cav),
            "post_cure_crosscheck": crosscheck_note(battery)}


def reconcile(verbose=True):
    """count reconciliation against the sidecar (the trip-5 prompt: quote
    exact numbers). Returns the numbers; asserts the structure."""
    side = sidecar()
    b = base()
    agenda_total = len(b)
    blocked = sum(1 for r in b if r["blocked"] and r["obs"] is None)
    obs = sum(1 for r in b if r["obs"] is not None)
    excl = sum(1 for r in b if r["excluded"])
    cav_rows = sum(1 for r in b
                   if r["caveat"] in ("voided-zero-read", "poison-terminus"))
    benign = sum(1 for r in b if r["benign_zero_read"])
    tail_live = sum(1 for r in b if r["tail_live"])
    cross = sum(1 for r in b if r["caveat"] == "post-cure-crosscheck")
    # sidecar-quoted numbers (VERBATIM fields)
    s_jrows, s_done = side["journal_rows"], side["done_rows"]
    s_benign, s_checked = side["benign_zero_read_rows"], side["checked_rows"]
    s_peek = side["peek_rows"]
    s_cwr = len(side["cure_window_read_rows"])
    s_cross = len(side["post_cure_crosscheck_rows"])
    s_excl = len(side["exclusion_set"])
    s_phase = len(side["phase_rows"])
    n_cycles = len(side["cure_cycles"])
    tl = sum(1 for v in side["rows"].values() if v.get("tail_live"))

    # structural asserts (mechanical, same spirit as probe5_cure_windows.verify)
    assert agenda_total == 1789, agenda_total
    assert blocked == 144, blocked                      # cat0/cat1 §6 amendment
    assert obs == 1645, obs                             # agenda 1,645 `done`
    assert s_jrows == 2000 and s_done == 1645
    assert s_benign == s_checked == 202
    assert s_peek == 0 and s_cwr == 0                   # NON-LATCHING boot
    assert cav_rows == 2, cav_rows                      # VOID 1 + terminus 1
    # exclusion set 155 = 146 agenda rows (144 blocked + VOID + terminus)
    # + 9 sidecar journal rows (2 ctl/decay@ + 2 cure@ + 2 peek@ + 3 state@)
    assert excl == 146 and s_excl == 155, (excl, s_excl)
    assert benign == 202 and cross == s_cross == 14
    assert tail_live == tl == 72, (tail_live, tl)
    assert n_cycles == 2 and s_phase == 3
    # journal-shape reconciliation (the sidecar's own identity):
    # 2000 = 1645 done + 144 blocked + 202 checked + 3 state@
    #        + 2 cure-attempt + 2 cure-gate + 1 cured + 1 decay
    lines = [json.loads(l) for l in JOURNAL.read_text().splitlines() if l.strip()]
    from collections import Counter
    st = Counter(r["status"] for r in lines)
    assert st["done"] == 1645 and st["blocked"] == 144 and st["checked"] == 202
    assert st["phase"] == 3 and st["cure-attempt"] == 2 and st["cure-gate"] == 2
    assert st["cured"] == 1 and st["decay"] == 1
    # exclusion-set composition: the agenda rows inside = the 144 BLOCKED
    # (never run) + the VOID trigger + the terminus (the [trigger->gate]
    # window law, asserted: no other agenda rows in a cure window)
    ag_in_excl = [r["id"] for r in b if r["excluded"]]
    assert sorted(ag_in_excl) == sorted(
        [r["id"] for r in b if r["blocked"]]
        + ["v5/3/src_r4_-2.7/bank/S1/s7", "v5/tail/ff71/s11"]), len(ag_in_excl)

    rec = {"agenda_rows": agenda_total, "blocked_rows": blocked,
           "runnable_done": obs, "excluded_agenda_rows": excl,
           "void_plus_terminus": cav_rows, "benign_zero_read": benign,
           "tail_live": tail_live, "post_cure_crosscheck": cross,
           "sidecar": {"journal_rows": s_jrows, "done_rows": s_done,
                       "benign_zero_read_rows": s_benign,
                       "checked_rows": s_checked, "peek_rows": s_peek,
                       "cure_window_read_rows": s_cwr,
                       "post_cure_crosscheck_rows": s_cross,
                       "exclusion_set": s_excl, "phase_rows": s_phase,
                       "cure_cycles": n_cycles},
           "journal_status_counts": dict(st)}
    if verbose:
        print("probe5 fit-base reconciliation (sidecar quoted VERBATIM):")
        print(f"  agenda rebuild: {agenda_total} rows = {obs} runnable done "
              f"+ {blocked} BLOCKED (cat0/cat1 hw-store, §6 amendment)")
        print(f"  journal: {s_jrows} lines = 1645 done + 144 blocked + 202 "
              f"checked + 3 state@ + 2 cure-attempt + 2 cure-gate + 1 cured "
              f"+ 1 decay (status counts {dict(st)})")
        print(f"  sidecar: 286 caveated rows, exclusion set {s_excl}; VOID 1 "
              f"+ terminus 1 (agenda rows in the exclusion set: exactly the "
              f"two); cure-window-read {s_cwr}; peek {s_peek} (NON-LATCHING "
              f"boot); benign zero-reads {s_benign}; post-cure crosscheck "
              f"{s_cross}; tail-live {tail_live}; cure cycles {n_cycles}; "
              f"phases {side['phase_rows']}")
    return rec


if __name__ == "__main__":
    reconcile()
    b = base()
    print(f"fit base: {len(b)} agenda rows "
          f"({sum(1 for r in b if r['obs'] is not None)} with observations)")
    for bat in sorted({r["battery"] for r in b}, key=str):
        print(json.dumps(summarize(bat)))
