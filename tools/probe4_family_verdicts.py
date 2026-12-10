#!/usr/bin/env python3
"""probe4 per-family verdicts (FIT session 4, 2026-12-11) — NEW tool.

Records the fit verdict for every probe4 signature family (the 638
mismatch-signature sets mined per instruction), complementing the
window-store broadcast law (tools/probe4_shadow_fit.py). Laws are
recorded only where they score 12/12 on all 12 seeds; everything else
is a named record (probes-v5 candidate), never a patched law. Cure-
window VOID/terminus rows are excluded (tools/probe4_fit_base).

Output: docs/kernels/probe4_family_verdicts.json + stdout summary.
"""
import json
import struct
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe4_fit_base as F  # noqa: E402


def f32(u):
    return struct.unpack("<f", struct.pack("<I", u & 0xFFFFFFFF))[0]


def sig(r):
    return tuple(p for p in range(len(r["obs"]))
                 if r["obs"][p] != r["expected"]["ieee"][p])


def rows(bat, lane):
    out = []
    for key, rs in F.sets(bat, clean=True).items():
        if key.endswith("/" + lane):
            out.extend(rs)
    return [r for r in out if not r["expected"].get("refused")]


def main():
    v = {"date": "2026-12-11", "law_ref": "probe4_shadow_verdicts.json",
         "families": {}}

    # #3 regs: pos-1 dominant 0.0 identity (layout-DB A-letters)
    rs = rows("3", "regs")
    pos1 = [r for r in rs if 1 in sig(r)]
    zero1 = sum(1 for r in pos1 if r["obs"][1] == 0
                and r["expected"]["ieee"][1] != 0)
    v["families"]["#3-reg-pos1"] = {
        "rows": len(rs), "pos1_diff_rows": len(pos1),
        "obs1_zero_model_nonzero": zero1,
        "verdict": ("REFUTED: the layout-DB A-letter write predictions "
                    "at register 1 do not happen - the device keeps 0.0; "
                    "generalizes the v2 B1 zero-write lesson. No law; "
                    "certification CLOSED (0/117 forms)."),
        "probe_v5": "letter-granular write-observability probe (which "
                    "A-letters write lane 1 on the device) - probe-gated"}

    # #3 win: store-target cells (STORE-RESULT law at the window lane)
    rs = rows("3", "win")
    d03 = Counter()
    devseed = tot = 0
    for r in rs:
        s3 = tuple(p for p in range(4) if r["obs"][p] != r["expected"]["ieee"][p])
        d03[s3] += 1
        for p in s3:
            tot += 1
            if f32(r["obs"][p]) in r["seed_obs"]:
                devseed += 1
    v["families"]["#3-win-store-targets"] = {
        "rows": len(rs), "pos0_3_clean": d03[()], "pos0_3_diff_rows": len(rs) - d03[()],
        "diff_cells_device_seedval": devseed, "diff_cells_total": tot,
        "verdict": ("STORE-RESULT law (store-target cell = rD value) "
                    "HOLDS at the window lane: pos0-3 match the model in "
                    f"{d03[()]}/{len(rs)} rows; the {len(rs)-d03[()]} "
                    "outlier rows keep seed values (device echo). Tail "
                    "words 4..7 = shadow family (see shadow verdicts).")}

    # #4: 0x1f dump rows (model-refused) and zlen rows
    sets4 = F.sets("4", clean=True)
    refused = sum(1 for rs in sets4.values() for r in rs
                  if r["expected"].get("refused"))
    live = sum(1 for rs in sets4.values() for r in rs
               if r["expected"].get("refused") and any(r["obs"]))
    v["families"]["#4-0x1f-dump"] = {
        "rows": sum(len(v2) for v2 in sets4.values()),
        "model_refused": refused, "refused_rows_with_live_reads": live,
        "verdict": ("the 0x1f-slot readbacks return LIVE device contents "
                    "the model refuses to predict; BENCH trip-4 (47/48 "
                    "live). Record, not a law. zlen (empty program) "
                    "readbacks are all-live: device RAM, not zeros."),
        "probe_v5": "0x1f-slot live-content identity probe (map the live "
                    "words to the config/RAM view) - probe-gated"}

    # #5 unitb: E-bank unit view live values + the shared constant
    rs = rows("5", "dump")
    words = Counter(w for r in rs for w in r["obs"] if w)
    share = 0xc02cc000
    v["families"]["#5-unitb-ebank"] = {
        "rows": len(rs), "distinct_live_words": len(words),
        "constant_c02cc000_hits": words.get(share, 0),
        "top_live": [{"word": hex(w), "f32": f32(w), "n": c}
                     for w, c in words.most_common(8)],
        "verdict": ("unit-view reads of the E-bank slots return LIVE "
                    "values: seed-grid contents + device constants. The "
                    "constant 0xc02cc000 = -Q16(2.7) (f32 -2.69921875) "
                    "is the SAME word register-lane 5 shows on register "
                    "readbacks: register lane 5 = the E-bank RAM view "
                    "(unit view + config-state law, census-binding). "
                    "BMC_INIT_WRITES are u32 router-register values "
                    "(0x801/0xC01) - no direct IEEE-word correlation to "
                    "the cell reads; the config-vs-drop correlation needs "
                    "an E-bank WRITE journal."),
        "probe_v5": "ebank-write journal probe: write-then-read the unit "
                    "slots across audio-router config states (BMC init -> "
                    "playing -> cured) - probe-gated"}

    # #7 newton: refused (r7) + d-family divergence
    sets7 = F.sets("7", clean=True)
    refused = sum(1 for rs in sets7.values() for r in rs
                  if r["expected"].get("refused"))
    n = sum(len(rs) for rs in sets7.values())
    v["families"]["#7-newton"] = {
        "rows": n, "model_refused": refused,
        "verdict": ("newton-with-r7 rows: the model raises (refused) "
                    "exactly where the device diverges (pair-shaped "
                    "1/~144 d-family, S1-RE scorecard row); (5,7)=60 "
                    "shadow rows = device-internal lanes. No law "
                    "reachable offline (1/~144 pair shape)."),
        "probe_v5": "newton d0..d5 pair-shape probe (fixed d, sweep "
                    "operands) - probe-gated"}

    # certification closure (BENCH trip-4 evidence)
    v["certification"] = {
        "forms_certified": 0, "forms_tested_6": 305, "forms_tested_3": 117,
        "thin27_diverge": "27/27",
        "verdict": ("CERTIFICATION HUNTING IS CLOSED as a strategy: 0/305 "
                    "forms certified on battery #6, 0/117 on #3, and all "
                    "27 thin-27 forms diverge; the layout-DB path cannot "
                    "certify forms offline (BENCH 2026-12-10). isa.json "
                    "promotion stays reserved for emergent 12/12 laws via "
                    "the full protocol (census 1,561/1,561, partition, "
                    "collisions, per-length grammar); the window-store "
                    "broadcast law is a RIG READBACK-VIEW law (probe "
                    "readback semantics), not an instruction-semantics "
                    "law: it lives in the fit tools + verdict JSONs and "
                    "replaces the v3 record 'register lane 5/7 = model "
                    "12/12 NO-SHADOW survives' (REFUTED by probe4) and "
                    "the v3 'tail = shadow slot, stores never update the "
                    "tail' record (the tail = quant(2nd-from-last window "
                    "WRITE) broadcast).")}

    # xfer r0 = 0.0 (BENCH: 12/48)
    v["families"]["#2-xfer-r0"] = {
        "verdict": ("xfer with r0 = 0.0: 12/48 - the seed grid never "
                    "holds 0.0 exactly at r0, so the 0.0-xfer case is "
                    "seed-dependent; BENCH 2026-12-10. Record."),
        "probe_v5": "seed-including-0.0 probe - probe-gated"}

    out = ROOT / "docs" / "kernels" / "probe4_family_verdicts.json"
    out.write_text(json.dumps(v, indent=1) + "\n")
    print(f"wrote {out.relative_to(ROOT)}")
    for k, fam in v["families"].items():
        print(k, {x: fam[x] for x in fam if x not in ("verdict", "probe_v5",
                                                      "top_live")})
    return 0


if __name__ == "__main__":
    sys.exit(main())
