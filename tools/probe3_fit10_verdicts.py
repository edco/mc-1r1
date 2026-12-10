#!/usr/bin/env python3
"""probe3 battery #10 verdict + disposition sidecar (FIT session 2026-12-10).

Per (class,len) variant of the program-context battery: the verdict against
the frozen pre-registered expectation (layout-DB fitted layout = model
prediction, scored with the recorded shadow-position law: positions 5/7
excluded — the bic promotion precedent), the device signature (per-position
category + value identities against the sentinel algebra), and a DISPOSITION:

  promoted            IEEE+RAW clean on all 12 seeds, all clean positions
                      -> isa.json inferred -> measured (protocol + gates)
  promoted-ieee       IEEE lane clean 12/12, RAW lane outliers (recorded;
                      RAW-lane law open — cured-window raw-zero semantics)
  law-store-result    device r4 = r6 = rD and the store-target cell = rD
                      (model X28/XB5 arithmetic REFUTED) — RECORDED law
  law-broadcast       device writes ALL registers = r0 (the 0x1e0/AAT
                      signature, generalized) — RECORDED law
  inert               device clean positions all keep the seed (model
                      over-predicts writes; slot-domain lesson: inert rows
                      never license a global class-inertness claim)
  undetermined        no law separates the rows — probes-v4 named item

Mask candidates: thin variants whose base (min-endpoint) and max-endpoint
forms give the device IDENTICAL readbacks on all 12 seeds — the swept
endpoint field is dead in program context (feeds the reveng mask grammar).

Every row of the cure-window sidecar (Step 0) is excluded (clean corpus).
"""
import json
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe3_fit_base as F  # noqa: E402

OUT = ROOT / "docs" / "kernels" / "probe3_fit10_verdicts.json"
CLEAN = [0, 1, 2, 3, 4, 6]


def sig_of(ent):
    parts = []
    for p in CLEAN:
        cats = ent["pos_cat"][str(p)]
        tot = sum(cats.values())
        top = max(cats.items(), key=lambda kv: kv[1])[0] if cats else "-"
        parts.append(f"{p}:{top}")
    return " ".join(parts)


def main():
    sig = json.load(open("/tmp/opencode/fit/probe3_b10_sig.json"))
    sets = F.sets("10", clean=True)

    verdicts = {}
    disp_count = Counter()
    for key, rs in sorted(sets.items()):
        ent = sig[key]
        n = ent["n"]
        exp0 = rs[0]["expected"]
        c6 = ent["c6"]
        ieee6 = sum(
            1 for r in rs
            if not r["expected"].get("refused")
            and all(r["obs"][p] == r["expected"]["ieee"][p] for p in CLEAN))
        s = sig_of(ent)
        dev_ids = Counter()
        for p in CLEAN:
            for ident, k in ent["pos_val"].get(str(p), []):
                if ident.startswith("DEV:"):
                    dev_ids[ident[4:]] += k
        cats = ent["cats"]
        model_pos = sorted(int(p) for p in ent["model_writes"])

        # dispositions (precedence)
        if c6 == n and n == 12:
            disp = "promoted"
        elif ieee6 == n:
            disp = "promoted-ieee"
        elif ent["bcast"] == n:
            disp = "law-broadcast"
        elif cats.get("keep", 0) + cats.get("model-hit", 0) == 6 * n \
                and not dev_ids:
            disp = "inert"
        elif model_pos and set(model_pos) <= {4, 6} and \
                dev_ids.most_common(1) and \
                dev_ids.most_common(1)[0][0] == "seed[3]" and \
                ent["family"] in ("base", "win"):
            disp = "law-store-result"
        else:
            disp = "undetermined"
        disp_count[disp] += 1
        verdicts[key] = {
            "family": ent["family"],
            "n_seeds": n,
            "verdict_frozen": "mismatch" if c6 < n else "match-clean6",
            "clean6_seeds": c6,
            "ieee6_seeds": ieee6,
            "signature": s,
            "model_write_positions": model_pos,
            "device_value_identities": dev_ids.most_common(6),
            "disposition": disp,
            "pins_thin": ent.get("pins", {}).get("thin", False),
        }

    # Mask candidates: thin-endpoint twins. The fit flags the /max endpoint
    # form as diverging (pins.thin); if the device gives the IDENTICAL
    # readback for base (min-endpoint) and max forms on all 12 seeds, the
    # swept endpoint field is dead in program context (feeds the reveng
    # mask grammar; probes_v3_design s2: dead field -> mask candidate).
    rows10 = F.rows("10", clean=True)
    mask_cand = []
    for key, ent in sorted(verdicts.items()):
        mkey = key + "/max"
        if ent["family"] != "base" or mkey not in verdicts:
            continue
        rows_b = sorted((r for r in rows10
                         if r["id"].startswith("v3/" + key[3:] + "/s")),
                        key=lambda r: r["seed"])
        rows_m = sorted((r for r in rows10
                         if r["id"].startswith("v3/" + key[3:] + "/max/s")),
                        key=lambda r: r["seed"])
        if len(rows_b) == len(rows_m) == 12:
            same = all(rb["obs"] == rm["obs"] and rb["obs_raw"] == rm["obs_raw"]
                       for rb, rm in zip(rows_b, rows_m))
            if same:
                mask_cand.append(key)

    out = {
        "law": "probe3 battery #10 program-context fit (2026-12-10 fit "
               "session): verdicts vs the frozen pre-registered expectation "
               "(layout-DB fitted layout = model prediction), scored on "
               "clean positions 0-4/6 IEEE+RAW, shadow positions 5/7 "
               "excluded (recorded baseline, bic precedent); cure-window "
               "sidecar rows excluded (tools/probe3_cure_windows.py)",
        "dispositions": dict(disp_count),
        "mask_candidates_dead_endpoints": mask_cand,
        "verdicts": verdicts,
    }
    OUT.write_text(json.dumps(out, indent=1, sort_keys=True) + "\n")
    print("wrote", OUT)
    print("dispositions:", dict(disp_count))
    print("mask candidates (identical min/max device signature):",
          len(mask_cand), mask_cand)


if __name__ == "__main__":
    main()
