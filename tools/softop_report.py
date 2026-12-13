#!/usr/bin/env python3
"""Per-segment soft-op EXTRACTION + cohort report (playbook loop step 1).

    python3 tools/softop_report.py [--quarantine on|off] [--jobs N] [--json P]

kernel_stats.py tallies floors per segment; this tool answers the next
question of the loop: WHICH MNEMONICS carry each segment's soft ops, on
which floors. A soft op is a decoded unit whose variant floor is below
`exact` (measured / inferred / fitted) - the rungs a probe campaign can
retire. Quarantine view (`--quarantine off`, the evidence view): all
forms decode and are tagged; quarantined variants are counted, flagged,
and EXCLUDED from targeting (transcription-only rule).

Output (docs/kernels/softop_cohort.json):
  per_family:  mnemonic -> {status, quarantined, form, soft counts by
               floor, segments carrying it, cohort sizes}
  per_segment: seg -> {soft_total, mnemonics: {mn: count}}
  cohorts:     per family, segments where THIS family carries ALL of the
               segment's soft ops (one campaign retires those segments);
               the segs 522-535 single-inferred-op cohort is verifiable
               here (playbook scoreboard).
  siblings:    per family, exact/measured variants of the same ISA form
               (measured-sibling presence = offline law constraint).

Cached like kernel_stats (key: isa.json hash + quarantine view).
"""
import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(ROOT, os.pardir, "roland-plugout-reveng")
OUT = os.path.join(ROOT, "docs", "kernels", "softop_cohort.json")

SOFT = ("measured", "inferred", "fitted")
ARGS = {}


def _init(quarantine):
    sys.path.insert(0, os.path.join(RPR, "asm"))
    sys.path.insert(0, HERE)
    import isa, disasm                       # noqa: F401,E402
    ARGS["disasm"] = disasm
    ARGS["isa"] = isa
    ARGS["table"] = isa.Table.load(quarantine=quarantine)
    from gen_prog_golden import program_insns
    ARGS["program_insns"] = program_insns


def unit_mnemonics(table, text):
    """['mac_p1wc3r', 'st', 'st', 'st'] from a decoded line's unit text."""
    return [u.strip().split()[0].rstrip(",;") for u in text.split(" | ")
            if u.strip()]


def _extract(seg):
    disasm, isa, table = ARGS["disasm"], ARGS["isa"], ARGS["table"]
    ins_list = list(ARGS["program_insns"](seg))
    words = [w for x in ins_list for w in x]
    rows = []                      # (mnemonic, unit_status, line_status, quarantined)
    i, n_raw = 0, 0
    while i < len(words):
        n = words[i] & 0x1F
        if n == 0 or i + n > len(words):
            break                  # tail (.words): no mnemonics
        ins = words[i:i + n]
        if n == 1:
            i += 1                 # class 0x000 one-word no-op: exact, no soft op
            continue
        dec = disasm.disassemble_insn(table, ins)
        if dec.status != "raw" and not disasm.assembles_to(
                table, dec.text, ins, dec.free, slots=dec.slots):
            if not disasm.assembles_to(table, dec.text, ins, dec.free,
                                       pin=ins[0] >> 5, slots=dec.slots):
                dec = disasm.raw(ins, "reassembly")
        if dec.status == "raw":
            n_raw += 1
        else:
            for mn in unit_mnemonics(table, dec.text):
                v = table.mnemonics.get(mn)
                st = v.status if v is not None else dec.status
                rows.append([mn, st, dec.status, bool(v and v.quarantined)])
        i += n
    return {"seg": seg, "rows": rows, "raw_lines": n_raw}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--quarantine", choices=("on", "off"), default="off")
    ap.add_argument("--jobs", type=int, default=os.cpu_count())
    ap.add_argument("--json", default=OUT)
    a = ap.parse_args()
    isa_hash = hashlib.sha256(open(os.path.join(RPR, "asm", "isa.json"),
                                   "rb").read()).hexdigest()[:16]
    cache = OUT + ".cache"
    key = isa_hash + ":" + a.quarantine
    if os.path.exists(cache):
        d = json.load(open(cache))
        if d.get("key") == key:
            rows = d["segments"]
        else:
            rows = None
    else:
        rows = None
    segs = [p["id"] for p in
            json.load(open(os.path.join(ROOT, "dsp-model", "kernels",
                                        "programs.json")))]
    if rows is None:
        with concurrent.futures.ProcessPoolExecutor(
                max_workers=a.jobs, initializer=_init,
                initargs=(a.quarantine,)) as ex:
            rows = list(ex.map(_extract, segs, chunksize=8))
        json.dump({"key": key, "segments": rows}, open(cache, "w"))

    # ---- aggregate ----------------------------------------------------
    table = isa_table = None
    sys.path.insert(0, os.path.join(RPR, "asm"))
    import isa as isa_mod
    table = isa_mod.Table.load(quarantine=a.quarantine)

    family = {}                    # mn -> dict
    per_seg = {}                   # seg -> {mn: count}, + raw_lines
    for r in rows:
        seg = r["seg"]
        cnt = collections.Counter()
        for mn, st, line_st, quar in r["rows"]:
            f = family.setdefault(mn, {
                "form": table.mnemonics[mn].form.name
                if mn in table.mnemonics else "?",
                "status": table.mnemonics[mn].status
                if mn in table.mnemonics else "?",
                "quarantined": quar,
                "by_floor": collections.Counter(),
                "soft": 0, "ops": 0, "segments": set()})
            f["by_floor"][st] += 1
            f["ops"] += 1
            if st in SOFT:
                f["soft"] += 1
                f["segments"].add(seg)
                cnt[mn] += 1
        per_seg[seg] = {"soft_total": sum(cnt.values()),
                        "mnemonics": dict(cnt),
                        "raw_lines": r["raw_lines"]}

    # cohorts: segments whose ENTIRE soft-op load is this family (all of
    # its mnemonics; a family = one ISA form, so group mnemonics by form)
    by_form = collections.defaultdict(list)
    for mn, f in family.items():
        by_form[f["form"]].append(mn)
    cohorts = {}
    for form, mns in by_form.items():
        sole = [seg for seg, s in per_seg.items()
                if s["soft_total"] and set(s["mnemonics"]) <= set(mns)]
        # siblings: same form, status at exact/measured floor (probe anchors)
        sib = sorted(m for m in mns
                     if family[m]["status"] in ("exact", "measured"))
        cohorts[form] = {
            "sole_carrier_segments": sorted(sole),
            "sole_carrier_n": len(sole),
            "single_soft_op_segments": sorted(
                seg for seg in sole if per_seg[seg]["soft_total"] == 1),
            "measured_or_exact_siblings": sib,
        }

    fam = {mn: {"form": f["form"], "status": f["status"],
                "quarantined": f["quarantined"],
                "by_floor": dict(f["by_floor"]),
                "soft": f["soft"], "ops": f["ops"],
                "segments": len(f["segments"])}
           for mn, f in sorted(family.items(),
                               key=lambda kv: -kv[1]["soft"])}

    inferred_ops = sum(f["soft"] for f in family.values()
                       if not f["quarantined"] and f["status"] == "inferred")
    fitted_ops = sum(f["soft"] for f in family.values()
                     if not f["quarantined"] and f["status"] == "fitted")
    measured_ops = sum(f["soft"] for f in family.values()
                       if not f["quarantined"] and f["status"] == "measured")
    doc = {"isa_sha": isa_hash, "quarantine": a.quarantine,
           "n_segments": len(rows),
           "totals": {
               "ops": sum(f["ops"] for f in family.values()),
               "soft_ops": sum(f["soft"] for f in family.values()),
               "soft_ops_targetable": sum(
                   f["soft"] for f in family.values()
                   if not f["quarantined"]),
               "soft_ops_inferred": inferred_ops,
               "soft_ops_fitted": fitted_ops,
               "soft_ops_measured": measured_ops,
               "soft_ops_quarantined": sum(
                   f["soft"] for f in family.values() if f["quarantined"]),
               "raw_lines": sum(r["raw_lines"] for r in rows)},
           "families": fam, "cohorts": cohorts, "segments": per_seg}
    json.dump(doc, open(a.json, "w"), indent=1)

    tot = doc["totals"]
    print("segments:", len(rows), "| units:", tot["ops"],
          "| soft ops:", tot["soft_ops"],
          "(inferred %d / fitted %d / measured %d; quarantined %d)"
          % (tot["soft_ops_inferred"], tot["soft_ops_fitted"],
             tot["soft_ops_measured"], tot["soft_ops_quarantined"]),
          "| raw lines:", tot["raw_lines"])
    print("\nfamily                       form            floor      soft  segs  sole-cohort")
    seen_form = set()
    for mn, f in fam.items():
        if f["soft"] == 0:
            continue
        c = cohorts[f["form"]]
        formtag = f["form"] if f["form"] not in seen_form else ""
        seen_form.add(f["form"])
        q = "Q" if f["quarantined"] else " "
        print("%-26s %-14s %s%-7s %6d %5d %7d%s" % (
            mn, formtag, q, f["status"], f["soft"], f["segments"],
            c["sole_carrier_n"],
            "  1-op segs: %d" % len(c["single_soft_op_segments"])
            if c["single_soft_op_segments"] else ""))
    print("->", a.json)


if __name__ == "__main__":
    main()
