#!/usr/bin/env python3
"""probe4 shadow-law fit (FIT session 4, 2026-12-11) — NEW tool.

Fits the register-lane/window-lane shadow families of probe4 as ONE law
(the (7,)/(5,7)/(4,5,6,7) family = the v3-recorded shadow sub-law row,
replaced here) and scores every family row.

LAW-S (window-store broadcast law, probe-rig readback view):
  Let E = the probe program's window-region WRITE event stream (writes
  into 0x0780..0x079F - seed-preamble cell fills and body stores - and
  into 0x0400..0x041F grid/xfer bundles in the probe2c layout, in
  execution order, one event per instruction group; grid-LOAD groups
  read cells and do NOT count). LAW-S fires on a WINDOW-region readback
  (read_off inside the region) when E is non-empty. Then the device
  view broadcasts
      window words 4..7 = quant(E[-2]), RAW mirror = raw_encode(E[-2])
  (the 2nd-from-last window WRITE broadcast to the 4 tail words - the
  BENCH trip-3 headline "device = value of cell 0x793, the second-to-
  last thing the probe wrote", generalized to the whole stream).
  Register readbacks (0x10): NO law - register lanes 4..7 carry
  DEVICE-INTERNAL state (lane 4 = quant(E[-2]) for cell-storing probes,
  e.g. ldidx Q(1.3) = 0x3fa66000 on all 12 seeds; lane 5 = constant
  0xc02cc000 = -Q16(2.7), seed-independent; lanes 6,7 = seed-preserved
  layout values; recorded families, not fit).
  The model's source-register clobber law (positions 0-3) is UNCHANGED.

Falsifiable predictions: the v3 record "register lane 5/7 = model 12/12
(NO-SHADOW survives on the register lane)" is REFUTED by probe4 (the
shadow moves live on the register lane, BENCH trip-4 headline 1); the
window tail ("tail = shadow slot, cell-0x790-driven, stores never update
the tail", v3 record) is REPLACED: the tail = quant(2nd-from-last window
WRITE) broadcast to words 4..7 (fills/stores ARE the tail driver).

Law-scored families (probe4): the ldidx WIN readbacks are the law's
12/12 domain - 7 sets IEEE-clean on all 12 seeds (ldidx5 = 11/12, one
pos-3 letter outlier; ldidx1/6 each 1 RAW-mirror drift row on a
non-shadow lane, RAW = raw_encode(E[-2]) holds on the rest). The st WIN
readbacks are PARTIAL: 54/96 fixed (the seed-fill broadcast quant(2nd
fill) lands; the rest mix store-target values - probe-v5 #6).
Register-lane residuals recorded per-row (not laws): (7,) ld rows =
model load-write over-prediction (device keeps seed[7] 10-11/12 per
set); (7,) st rows = shadow-slot residue value = store value -
Q16(0.7001953125); the register lane-4 constant 0x3fa66000 = Q(1.3)
(RAW mirror = the cell-address pattern 0x0790..0x0793) = the same
model raw-cell echo word the law broadcasts (device-internal view).
#3 len5/6/7 A-forms: the tail = SEED-PRESERVED layout values (device
lanes 4..7 keep seed grid values under a program-dependent lane
permutation; model over-predicts A-letter writes) - LAW-S REFUTED
there (neutral), certification CLOSED (0/117 forms);
#6 win forms: LAW-S neutral (0 fixed, 0 broken): tail = store-target /
seed-preserved layout family, certification CLOSED (0/305).
#3/#1 pos1/pos-1 = 0.0 families = layout-DB letter write
over-prediction REFUTED (the v2 B1 zero-write lesson, generalized).

Effect measurement on the ported-replay residual: probe2c corpus
(agenda2 rebuild + probe2c_journal) baseline = 16,312 IEEE word diffs
(BENCH 2026-12-10, model as-is): LAW-S applied (window stores + echo
bundles + grid-load groups as events) -> recomputed word diffs.

Exclusions: cure-window sidecar rows (VOID/terminus) never scored
(tools/probe4_fit_base).

Output: docs/kernels/probe4_shadow_verdicts.json + stdout summary.
"""
import json
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import probe4_fit_base as F  # noqa: E402
import probe_campaign as PC  # noqa: E402

OUT = ROOT / "docs" / "kernels" / "probe4_shadow_verdicts.json"
WIN = ((0x0780, 0x079F),)
WIN2 = ((0x0780, 0x079F), (0x0400, 0x041F))    # probe2c mode (DRAM 0x0410)


def f32(u):
    return struct.unpack("<f", struct.pack("<I", u & 0xFFFFFFFF))[0]


def in_win(a, regions):
    return any(lo <= a <= hi for lo, hi in regions)


def event_stream(words, seed, regions=WIN, machine=None, prog=None):
    """window-region data-transfer events in execution order:
    store groups (mem writes into the window) + grid-load groups
    (register writes whose group reads a window cell — the v2 L-family
    loads; group granularity = instruction header). Returns the value list."""
    dspref = PC.ref_model()
    m = machine or dspref.Machine()
    m.regs = list(seed)
    for i, v in enumerate(seed):
        m.mem[0xA000 + i] = v
    prog = prog or PC.RIG_PREAMBLE + list(words)
    # window cells the program READS (group reference words in the window)
    read_cells = set()
    i = len(PC.RIG_PREAMBLE)
    while i < len(prog):
        n = prog[i] & 0x1F or 1
        for w in prog[i + 1:i + n]:
            if in_win(w & 0x3FFF, regions) and (w >> 12) < 8:
                read_cells.add(w & 0x3FFF)
        i += n
    evs = []
    addrs = [a for lo, hi in regions for a in range(lo, hi + 1)]
    i = 0
    while i < len(prog):
        n = prog[i] & 0x1F or 1
        grp = prog[i:i + n]
        snap = {a: m.mem[a] for a in addrs if a in m.mem}
        try:
            m.run(grp)
        except (ValueError, IndexError):
            pass  # v2 group-boundary tail artifacts: skip, no event
        writes = {a: m.mem[a] for a in addrs
                  if a in m.mem and m.mem[a] != snap.get(a, 0.0)}
        if writes:
            # group event: grid-word value when the group touches a grid
            # cell (addr % 0x2000 == 0x410, the v2 0x0410 tail-source law),
            # else the highest-addressed write. window events = WRITES only
            # (stores / xfer bundles); grid-LOAD groups read cells and are
            # NOT events (ldidx/probe2c tail laws: loads don't drive the slot).
            grids = [v for a, v in writes.items() if a % 0x2000 == 0x410]
            v = grids[0] if grids else writes[max(writes, key=lambda a: (a, writes[a]))]
            evs.append(v)
        i += n
    return evs


def law_patch(row, regions=WIN):
    """expected with LAW-S applied; None when the law does not fire.
    LAW-S fires on window-region readbacks of probes whose program wrote
    window cells (the seed-preamble fills count; bank-cell fills do not
    create window events). Register readbacks (0x10): no law (lanes 4..7
    = device-internal state, recorded)."""
    ro = row["read_off"]
    if not any(lo <= ro <= hi for lo, hi in regions):
        return None, []
    evs = event_stream(row["words"], row["seed_obs"], regions)
    if len(evs) < 1:
        return None, evs
    dspref = PC.ref_model()
    V = dspref.quant(evs[-2] if len(evs) >= 2 else evs[0])
    exp = dict(row["expected"])
    exp["ieee"] = list(exp["ieee"])
    exp["raw"] = list(exp["raw"])
    vword = PC.f32_to_u32(V)
    rword = PC.raw_encode(V)
    for p in range(4, 8):
        if p < len(exp["ieee"]):
            exp["ieee"][p] = vword
            exp["raw"][p] = rword
    return exp, evs


def score(battery, regions=WIN):
    out = {}
    for key, rs in sorted(F.sets(battery, clean=True).items()):
        res = Counter()
        detail = []
        for r in sorted(rs, key=lambda x: x["seed"]):
            if r["obs"] is None or r["expected"].get("refused"):
                res[("model-refused", "model-refused")] += 1
                continue
            exp, evs = law_patch(r, regions)
            if exp is None:
                exp = r["expected"]
            n = len(r["obs"])
            v = ("match" if r["obs"] == exp["ieee"][:n]
                 and r["obs_raw"] == exp["raw"][:n] else
                 "match-ieee" if r["obs"] == exp["ieee"][:n] else "mismatch")
            base = F.verdict(r)
            res[(base, v)] += 1
            detail.append((r["seed"], base, v, len(evs)))
        out[key] = {"n": len(rs), "transitions": {f"{a}->{b}": c for
                                                  (a, b), c in res.items()},
                    "law_verdicts": dict(Counter(v for _, _, v, _ in detail))}
    return out


def replay2c():
    """LAW-S effect on the probe2c corpus: baseline 16,312 IEEE word diffs
    (model as-is) vs law-patched. Stream = stores + grid-load groups
    (window 0x0780-0x079F + 0x0400-0x041F)."""
    ag = PC.agenda2()
    journal = ROOT / "docs" / "kernels" / "probe2c_journal.jsonl"
    by_id = {}
    for line in journal.read_text().splitlines():
        rec = json.loads(line)
        if rec.get("status") == "done" and "out" in rec:
            by_id[rec["id"]] = rec
    dspref = PC.ref_model()
    seed_grid = PC.seeds()
    base = {"ieee": 0, "raw": 0}
    law = {"ieee": 0, "raw": 0}
    sets = {"rows": 0, "base_full": 0, "law_full": 0, "law_applied_rows": 0}
    per_bat = defaultdict(lambda: [0, 0])
    cache = Path("/tmp/opencode/fit/probe2c_streams.json")
    stream_cache = json.loads(cache.read_text()) if cache.exists() else {}
    dirty = cache.exists() is False
    for p in ag:
        rec = by_id.get(p["id"])
        if not rec:
            continue
        exp = p["expected"]  # agenda2 schema: list of IEEE words / 'refused'
        if not exp:
            continue
        obs = [w[0] for w in rec["out"]]
        obsr = [w[1] for w in rec["out"]]
        n = min(len(obs), len(exp))
        exp = [e if isinstance(e, int) else None for e in exp[:n]]
        bi = sum(1 for q in range(n) if exp[q] is not None and obs[q] != exp[q])
        br = sum(1 for q in range(n)
                 if exp[q] is not None and obsr[q] != PC.raw_encode(exp[q]))
        base["ieee"] += bi
        base["raw"] += br
        sets["rows"] += 1
        sets["base_full"] += 1 if bi == 0 else 0
        per_bat[str(p.get("battery", "?"))][0] += bi
        skey = p["id"]
        if skey in stream_cache:
            evs = stream_cache[skey]
        else:
            evs = event_stream(p["words"], seed_grid[p["seed"]], WIN2)
            stream_cache[skey] = evs
        lexp = list(exp)
        ro = p["read_off"]
        if any(lo <= ro <= hi for lo, hi in WIN2) and evs:
            V = dspref.quant(evs[-2] if len(evs) >= 2 else evs[0])
            vw = PC.f32_to_u32(V)
            for q in range(4, min(n, 8)):
                lexp[q] = vw
            sets["law_applied_rows"] += 1
        li = sum(1 for q in range(n) if lexp[q] is not None and obs[q] != lexp[q])
        lr = sum(1 for q in range(n)
                 if lexp[q] is not None and obsr[q] != PC.raw_encode(lexp[q]))
        law["ieee"] += li
        law["raw"] += lr
        sets["law_full"] += 1 if li == 0 else 0
        per_bat[str(p.get("battery", "?"))][1] += li
    if dirty:
        cache.parent.mkdir(parents=True, exist_ok=True)
        cache.write_text(json.dumps(stream_cache))
    return {"rows_scored": sets["rows"], "baseline_ieee": base["ieee"],
            "baseline_raw": base["raw"], "law_ieee": law["ieee"],
            "law_raw": law["raw"], "full_match_base": sets["base_full"],
            "full_match_law": sets["law_full"],
            "law_applied_rows": sets["law_applied_rows"],
            "per_battery_ieee": {k: v for k, v in per_bat.items()}}


def main():
    result = {"law": "LAW-S window-store broadcast law: window-region "
                     "WRITE events E (0x0780-0x079F fills/stores, "
                     "0x0400-0x041F bundles; 1/group, grid loads do NOT "
                     "count); fires on a WINDOW-region readback when E "
                     "non-empty: window words 4..7 = quant(E[-2]) (RAW "
                     "mirror = raw_encode). Register readbacks (0x10): "
                     "no law, lanes 4..7 = device-internal (lane 4 = the "
                     "model raw-cell echo word, lane 5 constant "
                     "-Q16(2.7), lanes 6,7 seed-preserved layout - "
                     "recorded). Source-register clobber law (positions "
                     "0-3) unchanged. Replaces the v3 sub-law records "
                     "('register lane 5/7 = model 12/12 NO-SHADOW' REFUTED "
                     "by probe4; 'tail = shadow slot, stores never update "
                     "the tail' REFUTED: the tail = 2nd-from-last window-"
                     "store value broadcast).",
            "sidecar_law": "cure-window VOID + terminus rows excluded "
                           "(tools/probe4_cure_windows.py); post-cure "
                           "crosscheck rows cross-checked per rule (a)",
            "families": {}}
    for bat in ("1", "3", "6", "7", "2"):
        result["families"][bat] = score(bat)
    # 12/12 law-clean per set
    clean12 = {b: sum(1 for v in result["families"][b].values()
                      if v["law_verdicts"].get("match", 0) == v["n"])
               for b in result["families"]}
    result["sets_law_clean_12of12"] = clean12
    # effect on the ported replay residual
    result["replay2c"] = replay2c()
    OUT.write_text(json.dumps(result, indent=1) + "\n")
    print(f"wrote {OUT.relative_to(ROOT)}")
    for b in result["families"]:
        sc = result["families"][b]
        tr = Counter()
        for v in sc.values():
            for k, c in v["transitions"].items():
                tr[k] += c
        print(f"battery #{b}: {len(sc)} sets, law-clean 12/12: "
              f"{clean12[b]}; verdict transitions: {dict(tr)}")
    r = result["replay2c"]
    print(f"probe2c replay: rows {r['rows_scored']}; baseline IEEE word diffs "
          f"{r['baseline_ieee']} (BENCH pinned 16,312), RAW {r['baseline_raw']}; "
          f"LAW-S IEEE {r['law_ieee']} (delta {r['law_ieee']-r['baseline_ieee']}), "
          f"RAW {r['law_raw']}; law applied on {r['law_applied_rows']} rows")
    return 0


if __name__ == "__main__":
    sys.exit(main())
