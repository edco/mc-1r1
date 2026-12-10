#!/usr/bin/env python3
"""probe4 cure-window sidecar (FIT session 4 step 1, 2026-12-11) — NEW tool.

Derives, from the append-only probe4 journal (NEVER edited), the row-level
data-quality caveats per the BENCH.md trip-4 "Data-quality guidance for the
probe4 fit session (same derivation law as trip 3)":

  - mechanical derivation: `cure@<id>` (cure-attempt) + `cure-gate`
    (n, gate12) + `ctl/decay@<id>` (cured/checked) rows + monotonic `ts`;
  - VOID rows (zero-read poison triggers, battery #2): the rows that
    armed the cure cycle read all-zero INSIDE the [trigger -> gate]
    interval — `caveat: voided-zero-read` (the 2 recorded triggers:
    v4/2/sweep_8e20/bank/s2, v4/2/cat0/bank/s6);
  - the terminus v4/tail/ff71/s11 is report-sidecar: `caveat:
    poison-terminus` (zeros = row COMPLETED, excluded from verdicts);
  - run4 law: post-cure seed pokes are RE-ISSUED after the gate and the
    12/12 gate is readback-verified, so the trip-3 seed-integrity caveat
    NARROWS to the [trigger -> gate] interval, whose ONLY agenda rows are
    the trigger rows themselves (asserted per cycle);
  - first battery-#2 rows after each gate (ts within ~5 s) carry
    `caveat: post-cure-crosscheck` — rule (a): never fit a law on them
    without a cross-check;
  - the 94 `checked` rows mark BENIGN zero reads (bank windows; the
    fresh-poke controls read live) — their trigger rows are NOT poison
    and stay in the corpus as-is: `benign_zero_read: true` flag only;
  - raw-lane law (rule (b)) unchanged: raw zeros on cured-window rows =
    write window, not "no transfer" (flagged per row);
  - the 48 non-terminus tail rows read LIVE on this boot (non-latching
    boot, recorded): scored as normal verdicts — `tail_live: true` is a
    rig-state evidence flag, not a caveat.

Every probe4 fit excludes the VOID + terminus rows and cross-checks the
post-cure-crosscheck rows. Journal untouched; this file is the sidecar.

Usage:
    python3 tools/probe4_cure_windows.py            # build + verify sidecar
    python3 tools/probe4_cure_windows.py --quiet
Output: docs/kernels/probe4_cure_windows.json
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
JOURNAL = ROOT / "docs" / "kernels" / "probe4_journal.jsonl"
SIDECAR = ROOT / "docs" / "kernels" / "probe4_cure_windows.json"

TERMINUS = "v4/tail/ff71/s11"
CROSSCHECK_SECS = 5.0     # BENCH trip-4: first ~10 battery-#2 rows after a
                          # gate are ts-within-~5-s rows

VOID_EXPECT = {"v4/2/sweep_8e20/bank/s2", "v4/2/cat0/bank/s6"}


def load_journal(path=JOURNAL):
    return [json.loads(l) for l in path.read_text().splitlines() if l.strip()]


def is_zero(rec):
    return rec["status"] == "done" and "out" in rec and \
        all(w == [0, 0] for w in rec["out"])


def battery_of(rid):
    parts = rid.split("/")
    return parts[1] if len(parts) > 1 and parts[0] == "v4" else None


def build(journal_path=JOURNAL):
    lines = load_journal(journal_path)
    n = len(lines)
    by_id = {d["id"]: i for i, d in enumerate(lines) if "id" in d}
    rows = {}
    cycles = []

    # ---- cure cycles: cure@<id> attempt -> gate -> cured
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
        gate_rec = lines[gate]
        # the [trigger -> gate] span: agenda rows inside = only the trigger
        inside = [lines[k]["id"] for k in range(trig_i, gate + 1)
                  if lines[k]["status"] == "done" and "out" in lines[k]]
        cycles.append({
            "trigger_row": trig_id, "trigger_idx": trig_i,
            "gate_idx": gate, "gate_n": gate_rec.get("n"),
            "gate12": gate_rec.get("gate12"),
            "cured_idx": cured,
            "agenda_rows_in_window": inside,
            "class": "terminus" if trig_id == TERMINUS else "E-band-latch",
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
                                     "poison window (E-band store latch): "
                                     "rig-state evidence, not data",
                             "raw_zero_semantics": "write-window, not "
                                                   "register bits"}
        # post-cure crosscheck rows: agenda rows after the gate, ts within
        # ~5 s (battery-#2 rows per the trip-4 guidance; all gates close
        # mid-battery-#2 on this run)
        if cured is not None:
            t0 = lines[cured]["ts"]
            cross = []
            for k in range(cured + 1, n):
                rec = lines[k]
                if rec["status"] != "done" or "out" not in rec:
                    continue
                if rec["ts"] - t0 > CROSSCHECK_SECS:
                    break
                if battery_of(rec["id"]) == "2":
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

    # ---- the 94 benign zero reads: `checked` = all-zero trigger whose
    # fresh-poke control read LIVE -> not poison; keep as-is (flag only)
    benign = []
    for i, d in enumerate(lines):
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

    # ---- the 48 non-terminus tail rows read LIVE this boot (rig-state
    # evidence: non-latching boot; scored as normal verdicts)
    tail_live = []
    for i, d in enumerate(lines):
        if d["status"] == "done" and battery_of(d["id"]) == "tail" \
                and d["id"] != TERMINUS and not is_zero(d):
            rows[d["id"]] = dict(rows.get(d["id"], {}), tail_live=True)
            rows[d["id"]]["note"] = ("read LIVE on a non-latching boot "
                                     "(48/48 non-terminus tail rows): "
                                     "device data, scored as normal "
                                     "verdicts (poison law unchanged: "
                                     "latch state is boot-dependent)")
            tail_live.append(d["id"])

    return {
        "law": "BENCH.md 2026-12-11 trip-4 data-quality guidance: cure "
               "windows derived mechanically from cure@<id> (cure-attempt) "
               "+ cure-gate (n, gate12) + ctl/decay@<id> (cured/checked) + "
               "monotonic ts; the journal is append-only and untouched; "
               "VOID rows = the zero-read poison triggers (battery #2), "
               "terminus = report-sidecar; the seed-integrity caveat NARROWS "
               "to the [trigger -> gate] interval (post-cure seed pokes are "
               "re-issued after the readback-verified gate) — its only "
               "agenda rows are the triggers; first ~10 battery-#2 rows "
               "after each gate (ts ~5 s) cross-check per rule (a); raw "
               "zeros on cured-window rows = write window, not register "
               "bits (rule (b)); the 94 checked rows = BENIGN zero reads, "
               "keep as-is; the 48 non-terminus tail rows read LIVE "
               "(non-latching boot) and score as normal verdicts",
        "journal": JOURNAL.name,
        "journal_rows": n,
        "done_rows": sum(1 for d in lines if d["status"] == "done"),
        "checked_rows": sum(1 for d in lines if d["status"] == "checked"),
        "cure_cycles": cycles,
        "voided_rows": sorted(r for r, v in rows.items()
                              if v.get("caveat") == "voided-zero-read"),
        "terminus": TERMINUS,
        "post_cure_crosscheck_rows": sorted(
            r for r, v in rows.items()
            if v.get("caveat") == "post-cure-crosscheck"),
        "benign_zero_read_rows": len(benign),
        "tail_live_rows": len(tail_live),
        "rows": rows,
    }


def verify(sc):
    """self-checks against the BENCH trip-4 record (VERBATIM counts)."""
    assert sc["journal_rows"] == 8012, sc["journal_rows"]
    assert sc["done_rows"] == 7909, sc["done_rows"]
    assert sc["checked_rows"] == 94, sc["checked_rows"]
    assert len(sc["cure_cycles"]) == 3, len(sc["cure_cycles"])
    for c in sc["cure_cycles"]:
        assert c["gate12"] is True and c["gate_n"] == 12, c
        # run4 law: the [trigger -> gate] window contains ONLY the trigger
        assert c["agenda_rows_in_window"] == [c["trigger_row"]], c
    assert set(sc["voided_rows"]) == VOID_EXPECT, sc["voided_rows"]
    assert sc["terminus"] in sc["rows"]
    assert sc["rows"][sc["terminus"]]["caveat"] == "poison-terminus"
    assert sc["benign_zero_read_rows"] == 94, sc["benign_zero_read_rows"]
    assert sc["tail_live_rows"] == 48, sc["tail_live_rows"]
    # the 3 cycles per BENCH: 2 battery-#2 E-band latches + the terminus
    kinds = [c["class"] for c in sc["cure_cycles"]]
    assert kinds == ["E-band-latch", "E-band-latch", "terminus"], kinds
    return True


def main():
    quiet = "--quiet" in sys.argv
    sc = build()
    verify(sc)
    SIDECAR.write_text(json.dumps(sc, indent=1, sort_keys=True) + "\n")
    if not quiet:
        print(f"wrote {SIDECAR.relative_to(ROOT)} "
              f"({len(sc['rows'])} caveated rows)")
        for c in sc["cure_cycles"]:
            print(f"  {c['class']:>12}  trigger {c['trigger_row']} "
                  f"gate12={c['gate12']} n={c['gate_n']} "
                  f"window rows {c['agenda_rows_in_window']} "
                  f"post-cure crosscheck {len(c['post_cure_crosscheck_rows'])}")
        print(f"VOID {len(sc['voided_rows'])} · terminus 1 · benign "
              f"zero-reads {sc['benign_zero_read_rows']} · tail-live "
              f"{sc['tail_live_rows']} · post-cure crosscheck rows "
              f"{len(sc['post_cure_crosscheck_rows'])}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
