#!/usr/bin/env python3
"""probe5 cure-window sidecar (probes-v5 harness, 2026-12-11) — NEW tool.

The BENCH trip-3/trip-4 derivation law (probe4_cure_windows.py) EXTENDED per
probes_v5_design.md §1.9, VERBATIM base rules plus the v5 extensions:

  - mechanical derivation: `cure@<id>` (cure-attempt) + `cure-gate`
    (n, gate12) + `ctl/decay@<id>` (cured/checked) rows + monotonic `ts`;
    the journal is append-only and NEVER edited;
  - VOID rows (zero-read poison triggers) = the rows that armed the cure
    cycle read all-zero inside [trigger -> gate] — `caveat:
    voided-zero-read`; the terminus v5/tail/ff71/s11 = `caveat:
    poison-terminus` (zeros = row COMPLETED, report-sidecar, excluded);
  - the seed-integrity caveat NARROWS to the [trigger -> gate] interval
    (run4 law: seed pokes are re-issued after the readback-verified gate);
  - rows within ~5 s after a gate carry the rule-(a) `post-cure-crosscheck`
    flag (never fit a law on them without a cross-check);
  - raw zeros on cured-window rows = write window, not register bits
    (rule (b));
  - **v5 extension 1** (§1.9): v5 DELIBERATELY places declared read rows
    inside the [trigger -> gate] window (v5-7 design) — any agenda row
    recorded between a trigger and its gate is tagged `cure-window-read`
    (words + stability, seed-independent reads by design, §2);
  - **v5 extension 2**: `peek@<id>` sidecar rows (the ARM console peek
    list, journalized BEFORE the cure fires) are tagged
    `armed-state-evidence` and attached to their cure cycle (asserted to
    precede the cure-attempt);
  - the 12-seed control rows that read all-zero and whose fresh-poke
    control passes journalize `checked` = BENIGN zero reads (flag only,
    keep as-is); non-terminus tail rows that read LIVE = tail_live
    rig-state evidence flag (latch state is boot-dependent);
  - `state@<phase>` rows (the runner PHASE table: console tone on/off)
    are listed as rig-state timeline evidence.

The EXCLUSION SET is exactly the cure-window flavors: the sidecar rows
(cure@/cure-gate/cured/decay@/blocked/peek@/state@), the VOID triggers,
the in-window cure-window-read rows, and the terminus. Cure-window rows
(ALL flavors) are excluded from every future fit; post-cure-crosscheck
rows stay in the corpus WITH the cross-check flag (they are not in the
exclusion set — the v5-7 POST rows are the RESTORED-state measurement).

Usage:
    python3 tools/probe5_cure_windows.py            # build + verify sidecar
    python3 tools/probe5_cure_windows.py --quiet
Output: docs/kernels/probe5_cure_windows.json
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
JOURNAL = ROOT / "docs" / "kernels" / "probe5_journal.jsonl"
SIDECAR = ROOT / "docs" / "kernels" / "probe5_cure_windows.json"

TERMINUS = "v5/tail/ff71/s11"
CROSSCHECK_SECS = 5.0            # §1.9: rows within ~5 s after a gate
CURE_BATTERIES = ("3", "7")      # v5-3 / v5-7: the cure-window batteries


def load_journal(path=JOURNAL):
    return [json.loads(l) for l in path.read_text().splitlines() if l.strip()]


def is_zero(rec):
    return rec["status"] == "done" and "out" in rec and \
        all(w == [0, 0] for w in rec["out"])


def battery_of(rid):
    parts = rid.split("/")
    return parts[1] if len(parts) > 1 and parts[0] == "v5" else None


def journal_shape_ok(lines):
    """§1.9 journal-shape law: {"id", "status", "seed", "out": [[ieee, raw]],
    "ts"} per row so the derivation is mechanical; ts monotonic."""
    last = None
    for d in lines:
        assert "id" in d and "status" in d and "ts" in d, d
        if d["status"] == "done":
            assert "seed" in d and "out" in d, d
            assert all(len(w) == 2 for w in d["out"]), d
        if last is not None:
            assert d["ts"] >= last, (d["id"], d["ts"], last)
        last = d["ts"]
    return True


def build(journal_path=JOURNAL):
    lines = load_journal(journal_path)
    journal_shape_ok(lines)
    n = len(lines)
    by_id = {d["id"]: i for i, d in enumerate(lines)
             if d["status"] == "done"}
    rows = {}
    cycles = []

    # ---- cure cycles: cure@<id> attempt -> gate -> cured (§1.9 base law)
    for i, d in enumerate(lines):
        if d["status"] != "cure-attempt":
            continue
        trig_id = d["id"][len("cure@"):]
        gate = next((j for j in range(i + 1, n)
                     if lines[j]["id"] == d["id"]
                     and lines[j]["status"] == "cure-gate"), None)
        cured = next((j for j in range(i + 1, n)
                      if lines[j]["status"] == "cured"), None)
        trig_i = by_id.get(trig_id)
        assert trig_i is not None, f"no trigger row for {d['id']}"
        assert is_zero(lines[trig_i]), f"trigger row {trig_id} not all-zero"
        assert gate is not None, f"no cure-gate for {d['id']}"
        gate_rec = lines[gate]
        # peek@ sidecars: the v5-7 armed-state evidence, journalized BEFORE
        # the cure fires (design §5(a)): every peek row must precede i.
        peek = [j for j, e in enumerate(lines)
                if e["status"] in ("peek", "peek-error")
                and e["id"] == f"peek@{trig_id}"]
        assert all(j < i for j in peek) or battery_of(trig_id) != "7", \
            f"peek rows must precede the cure: {trig_id}"
        for j in peek:
            rows[lines[j]["id"]] = {"tag": "armed-state-evidence",
                                    "note": "ARM console peek (DSP-side read "
                                            "path muted while latched); "
                                            "0x4110_x310 = F000_0000 on a "
                                            "HEALTHY rig: differential-only; "
                                            "excluded from instruction-law "
                                            "fits (rig-state evidence)"}
        # v5 extension (§1.9): DECLARED read rows inside [trigger -> gate]
        inside = [lines[k]["id"] for k in range(trig_i + 1, gate)
                  if lines[k]["status"] == "done" and "out" in lines[k]]
        for rid in inside:
            rows[rid] = {"caveat": "cure-window-read",
                         "note": "agenda row recorded inside the "
                                 "[trigger -> gate] poison window: words + "
                                 "stability evidence (seed-independent by "
                                 "design, §2), excluded from fits (§1.9)",
                         "raw_zero_semantics": "write-window, not register "
                                               "bits"}
        cycles.append({
            "trigger_row": trig_id, "trigger_idx": trig_i,
            "gate_idx": gate, "gate_n": gate_rec.get("n"),
            "gate12": gate_rec.get("gate12"),
            "cured_idx": cured,
            "peek_rows": [lines[j]["id"] for j in peek],
            "in_window_rows": inside,
            "class": "terminus" if trig_id == TERMINUS else
                     ("E-band-latch" if battery_of(trig_id) == "3" else
                      "v5-7-latch" if battery_of(trig_id) == "7" else
                      "tail-poison"),
        })
        if trig_id == TERMINUS:
            rows[trig_id] = {"caveat": "poison-terminus",
                             "note": "agenda-LAST campaign-terminating ff71 "
                                     "read; zeros = row COMPLETED (design "
                                     "poison law), report-sidecar, excluded "
                                     "from verdicts"}
        else:
            rows[trig_id] = {"caveat": "voided-zero-read",
                             "note": "all-zero read at the [trigger -> gate] "
                                     "poison window (latch-class form, §1.1 "
                                     "wider band): rig-state evidence, not "
                                     "data",
                             "raw_zero_semantics": "write-window, not "
                                                   "register bits"}
        # post-cure crosscheck rows: agenda rows after the gate, ts within
        # ~5 s (rule (a)); v5 cure-window batteries are 3 (v5-3) and 7
        # (v5-7 POST rows = the RESTORED-state measurement)
        if cured is not None:
            t0 = lines[cured]["ts"]
            cross = []
            for k in range(cured + 1, n):
                rec = lines[k]
                if rec["status"] != "done" or "out" not in rec:
                    continue
                if rec["ts"] - t0 > CROSSCHECK_SECS:
                    break
                if battery_of(rec["id"]) in CURE_BATTERIES:
                    rows.setdefault(rec["id"], {})[
                        "caveat"] = "post-cure-crosscheck"
                    rows[rec["id"]]["note"] = (
                        "measured within ~5 s after a 12/12 cure gate: "
                        "rule (a) cross-check required (gate is readback-"
                        "verified, seed re-poked post-gate — narrow caveat)")
                    rows[rec["id"]]["raw_zero_semantics"] = (
                        "write-window, not register bits")
                    cross.append(rec["id"])
            cycles[-1]["post_cure_crosscheck_rows"] = cross

    # ---- BENIGN zero reads: `checked` = all-zero trigger whose fresh-poke
    # control read LIVE -> not poison; keep as-is (flag only)
    benign = []
    for d in lines:
        if d["status"] == "checked":
            trig = d["id"][len("ctl/decay@"):]
            k = by_id.get(trig)
            if k is not None and is_zero(lines[k]):
                rows.setdefault(trig, {})["benign_zero_read"] = True
                rows[trig]["note"] = ("all-zero read; fresh-poke control "
                                      "read LIVE (checked): benign bank-"
                                      "window zero, keep in corpus as-is")
                benign.append(trig)
    assert len(benign) == sum(1 for d in lines if d["status"] == "checked")

    # ---- tail rows that read LIVE (non-latching boot: rig-state evidence,
    # scored as normal verdicts — trip-4 datum, latch state boot-dependent)
    tail_live = []
    for d in lines:
        if d["status"] == "done" and battery_of(d["id"]) == "tail" \
                and d["id"] != TERMINUS and not is_zero(d):
            rows[d["id"]] = dict(rows.get(d["id"], {}), tail_live=True)
            rows[d["id"]]["note"] = ("read LIVE on a non-latching boot: "
                                     "device data, scored as normal verdicts "
                                     "(poison law unchanged: latch state is "
                                     "boot-dependent)")
            tail_live.append(d["id"])

    # ---- terminus: the agenda-LAST ff71 read: zeros = row COMPLETED law,
    # sidecar + exclusion EVEN without a cure cycle (synthetic journals)
    for i, d in enumerate(lines):
        if d["id"] == TERMINUS and d["status"] == "done":
            rows[TERMINUS] = {"caveat": "poison-terminus",
                              "note": "agenda-LAST campaign-terminating ff71 "
                                      "read; zeros = row COMPLETED (design "
                                      "poison law), report-sidecar, excluded "
                                      "from verdicts"}

    # ---- the runner PHASE table (state@ rows: console tone on/off) = the
    # config-state timeline (v5-3 S0/S1/S2 decode statistic axis)
    phases = [d["id"] for d in lines if d["status"] == "phase"]

    # ---- the EXCLUSION SET: exactly the cure-window flavors (§1.9)
    exclusion = sorted(
        set(rows.get(r, {}).get("caveat") and r for r in rows
            if rows[r].get("caveat") in ("voided-zero-read",
                                         "cure-window-read",
                                         "poison-terminus")) |
        set(f"peek@{c['trigger_row']}" for c in cycles) |
        {d["id"] for d in lines
         if d["status"] in ("cure-attempt", "cure-gate", "cured", "decay",
                            "blocked", "peek", "peek-error", "phase")})

    return {
        "law": "BENCH trips 3-4 derivation law EXTENDED per probes-v5 "
               "design §1.9: cure windows derive mechanically from "
               "cure@<id> (cure-attempt) + cure-gate (n, gate12) + "
               "ctl/decay@<id> (cured/checked) + monotonic ts; VOID = the "
               "zero-read latch triggers; the seed-integrity caveat NARROWS "
               "to [trigger -> gate] (post-cure pokes are re-issued after "
               "the readback-verified gate); ~5 s post-gate rows carry the "
               "rule-(a) crosscheck flag; raw zeros on cured-window rows = "
               "write window (rule (b)); v5 EXTENSIONS: declared in-window "
               "agenda rows tag cure-window-read, peek@<id> sidecars tag "
               "armed-state-evidence (asserted BEFORE the cure fires); ALL "
               "cure-window flavors enter the exclusion set (every future "
               "fit excludes them); state@ phase rows = the config-state "
               "timeline (v5-3); benign checked rows and LIVE tail rows "
               "keep their verdicts (flags only)",
        "journal": Path(journal_path).name,
        "journal_rows": n,
        "done_rows": sum(1 for d in lines if d["status"] == "done"),
        "checked_rows": sum(1 for d in lines if d["status"] == "checked"),
        "cure_cycles": cycles,
        "voided_rows": sorted(r for r, v in rows.items()
                              if v.get("caveat") == "voided-zero-read"),
        "cure_window_read_rows": sorted(r for r, v in rows.items()
                                        if v.get("caveat") == "cure-window-read"),
        "peek_rows": sum(len(c["peek_rows"]) for c in cycles),
        "terminus": TERMINUS,
        "post_cure_crosscheck_rows": sorted(
            r for r, v in rows.items()
            if v.get("caveat") == "post-cure-crosscheck"),
        "phase_rows": phases,
        "benign_zero_read_rows": len(benign),
        "tail_live_rows": len(tail_live),
        "exclusion_set": exclusion,
        "rows": rows,
    }


def verify(sc):
    """journal-reconciliation asserts (mechanical, trip-independent): the
    derivation is self-consistent with the journal record."""
    # (journal shape was asserted mechanically inside build())
    # every cure-attempt has a 12/12 gate, every gate12 has a `cured`
    for c in sc["cure_cycles"]:
        assert c["gate_idx"] > c["trigger_idx"], c
        assert (c["gate12"] is True) == (c["gate_n"] == 12), c
        if c["gate12"]:
            assert c["cured_idx"] is not None, c
        # v4/§1.9: in-window agenda rows are tagged, mechanically
        assert all(r in set(sc["cure_window_read_rows"])
                   for r in c["in_window_rows"]), c
        assert c["trigger_row"] in set(sc["voided_rows"]) | {sc["terminus"]}, c
    # terminus sidecar: present iff the terminus row is in the journal
    if sc["terminus"] in sc["rows"]:
        assert sc["rows"][sc["terminus"]]["caveat"] == "poison-terminus"
    for r in sc["post_cure_crosscheck_rows"]:
        assert r not in set(sc["exclusion_set"]), r      # kept, cross-checked
    for r in sc["voided_rows"] + sc["cure_window_read_rows"]:
        assert r in set(sc["exclusion_set"]), r
    # the v5-7 peek law: every v5-7 latch cycle carries its peek sidecars
    for c in sc["cure_cycles"]:
        if c["class"] == "v5-7-latch":
            assert len(c["peek_rows"]) > 0, c
    return True


def main():
    quiet = "--quiet" in sys.argv
    sc = build()
    verify(sc)
    SIDECAR.write_text(json.dumps(sc, indent=1, sort_keys=True) + "\n")
    if not quiet:
        print(f"wrote {SIDECAR.relative_to(ROOT)} "
              f"({len(sc['rows'])} caveated rows, exclusion set "
              f"{len(sc['exclusion_set'])})")
        for c in sc["cure_cycles"]:
            print(f"  {c['class']:>13}  trigger {c['trigger_row']} "
                  f"gate12={c['gate12']} n={c['gate_n']} "
                  f"peek {len(c['peek_rows'])} in-window "
                  f"{len(c['in_window_rows'])} post-cure crosscheck "
                  f"{len(c.get('post_cure_crosscheck_rows', []))}")
        print(f"VOID {len(sc['voided_rows'])} · terminus 1 · cure-window-"
              f"read {len(sc['cure_window_read_rows'])} · peek rows "
              f"{sc['peek_rows']} · benign zero-reads "
              f"{sc['benign_zero_read_rows']} · tail-live "
              f"{sc['tail_live_rows']} · crosscheck "
              f"{len(sc['post_cure_crosscheck_rows'])} · phases "
              f"{sc['phase_rows']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
