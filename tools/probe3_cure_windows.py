#!/usr/bin/env python3
"""probe3 cure-window sidecar (FIT session step 0, 2026-12-10) — NEW tool.

Derives, from the append-only probe3 journal (NEVER edited), the poison ->
cure -> 12/12-resume windows and emits a sidecar JSON mapping agenda row-ids
to data-quality caveats, per the BENCH.md trip-3 "Data-quality guidance for
the probe3 fit session" audit:

  - journal rows with `status: decay` + `ctl/decay@v3/*` ids + monotonic `ts`
    mark the 3 poison->cure->12/12-resume cycles (+ the minor serial-reopen
    events and the agenda-LAST ff71 terminus poison);
  - agenda rows between a poison STOP (the zero-read row that armed the decay
    arm) and the next green 12/12 gate (the `status: checked` / `decay` row
    that closes the event) carry the seed-integrity caveat:
    `caveat: cured-window` (seed pokes are NOT readback-verified post-cure;
    one stale r7 OBSERVED seed 6);
  - all-zero agenda reads inside those windows are rig-state evidence, not
    data: `caveat: voided-zero-read`; the 24 seed-7 dead-rig-window rows
    (between STOP #3 and the ff70 cure) stay in the journal as evidence —
    the `#rerun` rows are the valid data (this sidecar maps base-id -> rerun);
  - raw-channel = 0 on cured-window rows means "write window, not register
    bits" — do NOT read raw zeros as "no transfer" (flagged per row);
  - the ff71 terminus row reads zeros by design: `caveat: poison-terminus`
    (the zeros are the row-COMPLETED signal, not the read datum).

Every probe3 fit must exclude caveat rows or cross-check them.

Usage:
    python3 tools/probe3_cure_windows.py            # build + verify sidecar
    python3 tools/probe3_cure_windows.py --quiet
Output: docs/kernels/probe3_cure_windows.json
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
JOURNAL = ROOT / "docs" / "kernels" / "probe3_journal.jsonl"
SIDECAR = ROOT / "docs" / "kernels" / "probe3_cure_windows.json"

GAP_SECS = 300          # intervention gap: human/supervisor recovery (observed
                        # 617 / 1019 / 2254 / 14013 s; normal cadence <= 60 s)
TERMINUS = "v3/6/ff71/s11"


def load_journal(path=JOURNAL):
    return [json.loads(l) for l in path.read_text().splitlines() if l.strip()]


def is_zero(rec):
    return rec["status"] == "done" and "out" in rec and \
        all(w == [0, 0] for w in rec["out"])


def build(journal_path=JOURNAL):
    lines = load_journal(journal_path)
    n = len(lines)

    # Every zero-read agenda row arms the decay arm: it is followed by a
    # `decay` row (STOP: 30 of them) or a `checked` row (fresh-poke control
    # passes: the structural pre-amendment false positives + the post-cure
    # gates). A poison window spans from the zero-read trigger row to the
    # gate row that closes the event; agenda rows inside the span are
    # cured-window data (seed integrity unverified). Cascades merge
    # (overlapping spans -> one window).
    spans = []
    checked_idx = [i for i, d in enumerate(lines) if d["status"] == "checked"]
    for i, d in enumerate(lines):
        if d["status"] in ("decay", "checked") and i > 0 and \
                is_zero(lines[i - 1]):
            # a decay STOP's window runs to the next green 12/12 gate;
            # a checked row closes its own event
            gate = i if d["status"] == "checked" else \
                next((c for c in checked_idx if c > i), n)
            spans.append([i - 1, gate])
    merged = []
    for s in sorted(spans, key=lambda s: s[0]):
        if merged and s[0] <= merged[-1][1]:
            merged[-1][1] = max(merged[-1][1], s[1])
        else:
            merged.append(s)

    # intervention-gap classification (cure markers): the ts gap after the
    # span's cascade tail
    for m in merged:
        k = m[0]
        while k + 1 < n and (lines[k + 1]["status"] in ("decay",)
                             or is_zero(lines[k + 1])):
            k += 1
        gap = (lines[k + 1]["ts"] - lines[k]["ts"]) if k + 1 < n else None
        trig_id = lines[m[0]]["id"]
        m.append("terminus-cure" if trig_id == TERMINUS else
                 "major-cure" if gap is not None and gap > GAP_SECS
                 else "serial-reopen")
        m.append(gap)

    rows = {}
    wins = []
    for start, gate, kind, gap in merged:
        ids = []
        for i in range(start, min(gate, n)):
            rec = lines[i]
            if rec["status"] != "done" or "out" not in rec:
                continue
            rid = rec["id"]
            if rid == TERMINUS:
                rows[rid] = {"caveat": "poison-terminus",
                             "note": "agenda-LAST campaign-terminating ff71 "
                                     "read; zeros = row COMPLETED (design "
                                     "poison law), not the read datum"}
            elif is_zero(rec):
                rows[rid] = {"caveat": "voided-zero-read",
                             "note": "all-zero read in a poison window: rig "
                                     "muted / write-window, not data "
                                     "(rig-state evidence)",
                             "raw_zero_semantics": "write-window, not "
                                                   "register bits"}
            else:
                rows[rid] = {"caveat": "cured-window",
                             "note": "measured between a poison STOP and the "
                                     "next green 12/12 gate: seed pokes not "
                                     "readback-verified post-cure",
                             "raw_zero_semantics": "write-window, not "
                                                   "register bits"}
            ids.append(rid)
        wins.append({"trigger_row": lines[start]["id"],
                     "trigger_idx": start,
                     "gate_idx": gate,
                     "gate_row": lines[gate]["id"] if gate < n else None,
                     "class": kind, "gap_secs": gap,
                     "rows": ids})

    # the #rerun block: appended post-terminus-cure (ts 617 s after the ff71
    # decay) — valid data for the 24 voided seed-7 rows, seed-integrity caveat
    reruns = {}
    for rec in lines:
        if "#rerun" in rec.get("id", ""):
            base = rec["id"].replace("#rerun", "")
            reruns[base] = rec["id"]
            rows.setdefault(rec["id"], {
                "caveat": "cured-window",
                "note": "post-ff70-cure rerun of a voided dead-rig row: "
                        "valid data, seed pokes not readback-verified "
                        "post-cure",
                "raw_zero_semantics": "write-window, not register bits"})

    # seed 6: stale r7 OBSERVED in the post-cure 12/12 gate (BENCH trip-3) —
    # seed-6 agenda rows measured AFTER the major cure gap (ts-ordered) carry
    # an advisory seed-poke flag (cross-check, not blanket-exclude)
    cure3_ts = None
    for m in merged:
        if m[2] == "major-cure" and m[3] and m[3] > 2 * GAP_SECS and \
                m[1] < n:
            cure3_ts = lines[m[1]]["ts"]
    seed6 = []
    if cure3_ts is not None:
        for rec in lines:
            if rec["status"] == "done" and "out" in rec \
                    and rec["ts"] > cure3_ts and rec.get("seed") == 6:
                rows.setdefault(rec["id"], {})["seed6_post_cure"] = True
                seed6.append(rec["id"])

    return {
        "law": "BENCH.md 2026-12-10 trip-3 data-quality guidance: cure "
               "windows derived from status:decay + ctl/decay@v3/* ids + "
               "monotonic ts; the journal is append-only and untouched; "
               "fits must exclude or cross-check caveat rows; raw-channel=0 "
               "on cured-window rows = write window, not register bits; "
               "the 24 voided seed-7 rows stay as rig-state evidence — use "
               "the #rerun records (merged per base_id); seed 6 has one "
               "OBSERVED stale r7 post-cure",
        "journal": JOURNAL.name,
        "journal_rows": len(lines),
        "decay_rows": sum(1 for d in lines if d["status"] == "decay"),
        "checked_rows": sum(1 for d in lines if d["status"] == "checked"),
        "windows": wins,
        "major_cures": sum(1 for m in merged if m[2] == "major-cure"),
        "reruns": reruns,
        "seed6_post_cure_rows": len(seed6),
        "rows": rows,
    }


def verify(sc):
    """self-checks against the BENCH trip-3 record."""
    assert sc["journal_rows"] == 8705, sc["journal_rows"]
    assert sc["decay_rows"] == 30, sc["decay_rows"]
    assert sc["checked_rows"] == 155, sc["checked_rows"]
    assert len(sc["reruns"]) == 24, len(sc["reruns"])
    voided = [r for r, v in sc["rows"].items()
              if v.get("caveat") == "voided-zero-read"]
    # every all-zero agenda read in a poison window (185 total): 184 voided +
    # the ff71 terminus row (classified poison-terminus) — the 24 seed-7
    # dead-rig rows (rerun post-cure) + the decay-arm trigger rows (one zero
    # read per poison/gate event)
    assert len(voided) == 184, f"voided-zero-read: {len(voided)}"
    assert TERMINUS in sc["rows"]
    majors = [w for w in sc["windows"] if w["class"] == "major-cure"]
    assert len(majors) == 3, f"major cures: {len(majors)}"
    voided_with_rerun = [r for r in voided if r in sc["reruns"]]
    assert len(voided_with_rerun) == 24, len(voided_with_rerun)
    for w in sc["windows"]:
        assert w["trigger_idx"] <= w["gate_idx"]
    return True


def main():
    quiet = "--quiet" in sys.argv
    sc = build()
    verify(sc)
    SIDECAR.write_text(json.dumps(sc, indent=1, sort_keys=True) + "\n")
    if not quiet:
        print(f"wrote {SIDECAR.relative_to(ROOT)} "
              f"({len(sc['rows'])} caveated rows)")
        for w in sc["windows"]:
            if w["class"] == "serial-reopen" and len(w["rows"]) < 2:
                continue
            print(f"  {w['class']:>14}  trigger {w['trigger_row']} "
                  f"rows {w['trigger_idx']}..{w['gate_idx']} "
                  f"gate {w['gate_row']} gap {w['gap_secs']}")
        print(f"reruns {len(sc['reruns'])} · seed6 post-cure rows "
              f"{sc['seed6_post_cure_rows']} · major cures {sc['major_cures']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
