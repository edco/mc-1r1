#!/usr/bin/env python3
"""Agenda-file bench driver (macph Phase C / solver-probe windows).

Consumes generator-form agenda JSON entries (the schema probe_g9_5
knows: words / read_off / read_words / regs) and journals device
rows in the EXACT probe_journal.jsonl format (id / status / seed /
out[i] = [ieee, raw]) so the analysis bridge works untouched.

Bench laws honored: journal is APPEND-ONLY and ids already done are
SKIPPED (idempotent re-run); every entry preloads from e["regs"]
(custom values, campaign seeds not consulted); on timeout/ERR the
row is journaled `crash`, the recovery registry runs, and the window
continues (healed) or stops (not healed) - never a silent continue.

Pre-registered predictions (ISA-GAPS 2026-12-13) are compared live:
c1/p3lo selector points (predicted dest = 6 + sign*(1+n)), the
3-operand structural pair {6, 13}, c2 unity-blend points (exact vs
f32-chain), and macp6 plane-grid rows (pred kind "value": the dest
must equal the pre-registered staged/poked value). Results summary
-> --out JSON.
"""
import argparse
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from probe_g9_5 import Mc101Probe, raw_value  # noqa: E402
from probe_lib.numfmt import f32 as f3        # noqa: E402
from probe_lib.journal import check_unique_ids  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def predict(e):
    """pre-registered prediction for this entry (None = observation
    only). Returns (kind, payload). Data-driven first: generator
    entries may carry their own pre-registered prediction in e["pred"]
    (kinds: ref = store the dest word under a key; word_eq = dest WORD
    must equal a stored word (contamination-guard repeats, r-suffix
    pairs); pair = dest is one of {ref, ref + delta} (decoded-plane
    selectors)). Legacy stage-based predictions follow (macph Phase C
    agenda files)."""
    p = e.get("pred")
    if p:
        kind = p.get("kind")
        if kind == "ref":
            return ("store", p.get("store"))
        if kind == "word_eq":
            return ("word_eq", (p.get("ref"), p.get("store")))
        if kind == "pair":
            return ("npair", (p.get("ref"), p.get("delta")))
        if kind == "value":
            return ("dest", p.get("v"))
    st = e.get("stage", "")
    if st.startswith("c1/") and st.split("/")[1] == "p3lo":
        r, sg = e["field"]["rendered"][3]
        return ("dest", 6.0 + sg * (1.0 + r))
    if st.startswith("c1/") and len(e["field"].get("rendered", [])) == 3:
        return ("pair", (6.0, 13.0))
    if st.startswith("c2"):
        # fitted law for the bound-carrier form (measured 2026-12-13):
        # dest = f32chain[r5*C] + f32chain[-r6*Y] (+r6 term select-routed)
        y, c = e["imms"][0], e["imms"][1]
        a = e["regs"][e["ops"][0]["reg"]]
        b = e["regs"][6]              # hidden-plane cell (canon_regs[1])
        exact = a * c - b * y
        chain = f3(f3(a * c) + f3(-b * y))
        return ("blend", (exact, chain))
    if st.startswith("c3") and e.get("field") is not None:
        # macp5 unity-grid rows: the law shape is not pre-known (the
        # fit grid decides EXACT vs CHAIN offline) - observation rows
        return (None, None)
    if st.startswith("c3"):
        # canonical word, measured law: atoms (-r6*Y, r5*C, r6),
        # left-associated RNE f32 chain vs single-round exact
        y, c = e["imms"][0], e["imms"][1]
        a = e["regs"][e["ops"][0]["reg"]]
        b = e["regs"][6]
        exact = a * c + b * (1 - y)
        chain = f3(f3(f3(-b * y) + f3(a * c)) + b)
        return ("blend", (exact, chain))
    if st.startswith("c4"):
        y, c = e["imms"][0], e["imms"][1]
        a = e["regs"][e["ops"][0]["reg"]]
        b = e["regs"][6]
        return ("leak", a * c + b * (1 - y))
    return (None, None)


def _default_out_path(agenda_paths):
    stem = os.path.splitext(os.path.basename(agenda_paths[0]))[0]
    if stem.endswith("_probes"):
        stem = stem[:-7]
    return os.path.join(ROOT, "docs", "kernels", f"{stem}_results.json")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--agenda", nargs="+", required=True,
                    help="agenda JSON file(s)")
    ap.add_argument("--journal",
                    default=os.path.join(ROOT, "docs", "kernels",
                                         "probe_journal.jsonl"))
    ap.add_argument("--out", default=None,
                    help="summary JSON path (default: docs/kernels/<agenda_stem>_results.json)")
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--dry", action="store_true")
    ap.add_argument("--only", help="substring filter on ids")
    ap.add_argument("--limit", type=int, default=0,
                    help="run at most N pending probes (validation slice)")
    a = ap.parse_args()
    out_path = a.out or _default_out_path(a.agenda)

    entries = []
    for path in a.agenda:
        entries += json.load(open(path))
    check_unique_ids(entries, context=",".join(a.agenda))

    done = {}
    if os.path.exists(a.journal):
        for line in open(a.journal):
            line = line.strip()
            if not line:
                continue
            rec = json.loads(line)
            if rec.get("status") == "done" and rec["id"] not in done:
                done[rec["id"]] = rec

    plan, results = [], []
    store_map = {}          # key -> (ieee, raw, value) live registry (pre-populated from done refs)
    n_skip = 0
    for e in entries:
        if a.only and a.only not in e["id"]:
            continue
        kind, pred = predict(e)
        if e["id"] in done:
            n_skip += 1
            plan.append((e["id"], "SKIP (done)"))
            # Pre-populate store_map so resumed word_eq / npair rows can check against
            # already-benched reference rows.
            rec = done[e["id"]]
            if "out" in rec and "D" in e and e["D"] < len(rec["out"]):
                w_i, w_r = rec["out"][e["D"]]
                obs = raw_value(w_r)
                if kind == "store" and pred:
                    store_map[pred] = (w_i, w_r, obs)
                elif kind == "word_eq" and pred[1]:
                    store_map[pred[1]] = (w_i, w_r, obs)
            continue
        if a.limit and len(results) >= a.limit:
            continue
        plan.append((e["id"], "RUN pred=%s" % (pred,)))
        results.append((e, kind, pred))

    for eid, what in plan:
        print("  %-56s %s" % (eid, what))
    if a.dry:
        print("dry run: %d to_run, %d skipped (done) [total %d]"
              % (len(results), n_skip, len(plan)))
        return 0

    probe = Mc101Probe(a.port)
    if not probe.recover():
        print("PREFLIGHT: rig not healed by recovery registry - STOP")
        return 1
    n_done = n_crash = n_match = 0
    with open(a.journal, "a") as jf:
        for e, kind, pred in results:
            if e["id"] in done:
                continue
            try:
                probe.set_regs(e["regs"])
                out = probe.run_words(e["words"], e["read_off"],
                                      e.get("read_words", 8))
                rec = {"id": e["id"], "status": "done",
                       "seed": list(e["regs"]),
                       "out": [[i, r] for (i, r) in out],
                       "ts": time.time()}
                jf.write(json.dumps(rec) + "\n")
                jf.flush()
                done[e["id"]] = rec
                n_done += 1
                obs = raw_value(out[e["D"]][1])
                tag = "obs=%r" % obs
                if kind == "store":
                    store_map[pred] = (out[e["D"]][0], out[e["D"]][1], obs)
                    tag += "  REF stored"
                elif kind == "word_eq":
                    ref, skey = pred
                    w = (out[e["D"]][0], out[e["D"]][1])
                    if ref and ref in store_map:
                        hit = w == store_map[ref][:2]
                        n_match += hit
                        tag += "  %s" % ("EQ" if hit else "NEQ")
                    if skey:
                        store_map[skey] = (w[0], w[1], obs)
                elif kind == "npair":
                    ref, deltas = pred
                    if ref in store_map:
                        d0 = store_map[ref][2]
                        cands = [d0] + [d0 + d for d in (deltas or [])]
                        hit = any(f3(obs) == f3(c) for c in cands)
                        n_match += hit
                        tag += "  pair=%s  %s" % (str(cands),
                                                  "MATCH" if hit
                                                  else "DIVERGE")
                elif kind == "dest":
                    hit = f3(obs) == f3(pred)
                    n_match += hit
                    tag += "  pred=%r  %s" % (pred, "MATCH" if hit
                                              else "DIVERGE")
                elif kind == "pair":
                    hit = any(f3(obs) == f3(p) for p in pred)
                    n_match += hit
                    tag += "  pair=%s  %s" % (str(pred),
                                              "MATCH" if hit else "DIVERGE")
                elif kind == "blend":
                    ex, ch = pred
                    he, hc = f3(obs) == f3(ex), f3(obs) == f3(ch)
                    n_match += he or hc
                    tag += "  exact=%r chain=%r  %s" % (
                        ex, ch, "EXACT" if he else
                        ("CHAIN" if hc else "NEITHER"))
                elif kind == "leak":
                    delta = obs - pred
                    tag += "  pred=%r  DELTA=%r (=%.2f of 300-cell LSB)" % (
                        pred, delta, delta / 2 ** -15)
                print("  %-56s %s" % (e["id"], tag))
            except (TimeoutError, RuntimeError) as exc:
                json.dump({"id": e["id"], "status": "crash",
                           "err": str(exc)}, jf)
                jf.write("\n")
                jf.flush()
                n_crash += 1
                print("  %-56s CRASH %s -> recovery" % (e["id"], exc))
                if not probe.recover():
                    print("rig not healed - STOP")
                    break
    summary = {"entries_planned": len(plan), "to_run": len(results),
               "skipped": n_skip, "done": n_done,
               "crash": n_crash, "prediction_hits": n_match,
               "journal": a.journal}
    json.dump(summary, open(out_path, "w"), indent=1)
    print("done=%d crash=%d prediction_hits=%d/%d -> %s"
          % (n_done, n_crash, n_match, len(results), out_path))
    return 0


if __name__ == "__main__":
    sys.exit(main())
