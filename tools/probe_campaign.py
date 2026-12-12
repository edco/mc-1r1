#!/usr/bin/env python3
"""G8.3 open item 5 — resumable DspProbe campaign harness (reference-model growth).

The campaign's safe agenda (task_G8_3.md): A/B slot discrimination for the
probe-pending classes (the 58 `?` slots + 17 unprobed classes in
`g9_5_probes.json`, multi-seed), newton register-form vector probes at d=6
(controls, predictable by the reference model) and d=7 (the model refuses
`dspcore.h:323` — the device defines), and the transport sanity probe.

Design laws of this harness:
  * **Journal**: every completed probe appends one JSONL line to
    `--journal`; a probe with a `done` line is never re-run. After a crash
    power-cycle, rerunning the campaign resumes exactly where it stopped.
  * **Crash-pause**: a timeout/serial fault records a `crash` line and stops
    the runner (exit 3). Crash lines are re-run after the device returns.
  * **Predict offline, compare on device**: A/B slot verdicts need all
    seeds to match the law bit-close (probe_g9_5.py laws: A slot ->
    r3 = r3 + r1, B slot -> r3 = |r3| + r1 for the 0x3CC1 pattern).

    python3 tools/probe_campaign.py --build            # agenda -> stdout
    python3 tools/probe_campaign.py --run --port /dev/ttyACM0
    python3 tools/probe_campaign.py --report           # journal -> report json
    python3 tools/probe_campaign.py --run --stages a --limit 20
        validation slice: preflight, then the first <=20 probes of the
        seed-major queue (journal resume, crash-pause laws unchanged)
    python3 tools/probe_campaign.py --selftest         # offline, no device
"""
import argparse
import collections
import importlib.util
import json
import random
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROBES = ROOT / "docs" / "kernels" / "g9_5_probes.json"
JOURNAL = ROOT / "docs" / "kernels" / "probe_journal.jsonl"
REPORT = ROOT / "docs" / "kernels" / "probe_campaign_report.json"

VALUES = [k / 8 for k in range(-7, 8) if k] + [1.5, -1.5]
NSEED = 12
AB_PATTERN = 0x3CC1          # unit A: r3 = r3 + r1; unit B: r3 = |r3| + r1


def seeds():
    rnd = random.Random(20261208)
    return [[rnd.choice(VALUES) for _ in range(8)] for _ in range(NSEED)]


def a_law(regs):
    return regs[3] + regs[1]


def b_law(regs):
    return abs(regs[3]) + regs[1]


def agenda():
    """The probe list. Each probe: id, kind, words, read_off, seed index, meta."""
    probes = [{
        "id": "sanity", "kind": "sanity", "seed": 0,
        "words": [0x0902, 0x3C01], "read_off": 0x10, "read_words": 8,
    }]
    for ent in json.load(open(PROBES)):
        cls = int(ent["class"], 16)
        tpl = ent["template"]
        ab = ent.get("ab_probe", {})
        # slots needing determination: `?` observations, or every A/B slot of
        # a never-probed class (ab_probe == {})
        slots = []
        for p, ch in enumerate(tpl, start=1):
            if ch not in ("A", "B"):
                continue
            obs = ab.get(str(p))
            if not ab or (obs and str(obs).startswith("?")):
                slots.append(p)
        for p in slots:
            hdr = (cls << 5) | ent["len"]
            body = [0x0000] * (ent["len"] - 1)
            body[p - 1] = AB_PATTERN
            for si in range(NSEED):
                probes.append({
                    "id": f"{ent['class']}/slot{p}/seed{si}", "kind": "ab",
                    "class": ent["class"], "slot": p, "seed": si,
                    "words": [hdr] + body, "read_off": 0x13, "read_words": 2,
                })
    # newton register-form vectors (op==0, x==2, mode==0): d6 control is
    # model-predictable, d7 is the model's refusal (dspcore.h:323)
    for d, tag in ((6, "d6"), (7, "d7")):
        for si in range(NSEED):
            probes.append({
                "id": f"newton/{tag}/seed{si}", "kind": "newton", "d": d,
                "seed": si, "words": [0x0002, (d << 12) | (2 << 6)],
                "read_off": 0x10, "read_words": 8,
            })
    # lift prerequisites (2026-12-09, candidacy screen): exemplars of the
    # raw (non-emittable) classes that gate the lift ladder — Thru's E-bank
    # cell write, the amp classes, Mid-Side Delay's five true raw classes
    # (labels recomputed from header words: 0x6f0/0x0e8/0x446/0x58a/0x5c6).
    # These instructions run in vendor FX segments (safe agenda). Records
    # are raw: classification happens in the fit step, not here.
    # G9.5 rig substrate: each exemplar also gets BANK-addressed read
    # probes (LIFT_READ_SPECS): the probe runs the exemplar (its writes
    # land in bank cells), then the bank-mode postamble loads exactly
    # those cells into r0..r7 and stores them to the DT40 scratch cells
    # (shared::dspprobe; Vol. II ch.6 §7.1 bank law). The register read
    # stays as before; ab/newton probes are register-only, unchanged.
    for tag, ins in LIFT_EXEMPLARS:
        for si in range(NSEED):
            probes.append({
                "id": f"lift/{tag}/seed{si}", "kind": "lift", "seed": si,
                "words": ins, "read_off": 0x10, "read_words": 8,
            })
            for wtag, off, cnt in LIFT_READ_SPECS.get(tag, []):
                probes.append({
                    "id": f"lift/{tag}/seed{si}/{wtag}", "kind": "lift_bank",
                    "seed": si, "bank": wtag,
                    "words": ins, "read_off": off, "read_words": cnt,
                })
    # param-window scale-law census: the AB pattern with the mode field
    # (bits 4-5) swept — reveals the mode semantics on the unit form
    for m in range(4):
        for si in range(NSEED):
            probes.append({
                "id": f"lift/param_mode{m}/seed{si}", "kind": "lift_mode",
                "mode": m, "seed": si,
                "words": [0x0002, AB_PATTERN | (m << 4)],
                "read_off": 0x10, "read_words": 8,
            })
    # queued generated agendas (P6-MACNULL, P6-MACP2 et al.): machine-
    # emitted, layout self-verified by their generator; merged when present
    for extra in sorted((ROOT / "docs" / "kernels").glob("p6_*_probes.json")):
        probes.extend(json.load(open(extra)))
    return probes


# (tag, instruction words) — first instance per class from the loader
# catalog (seg 750 Thru, 1054 amp, 807 Mid-Side Delay), verbatim.
LIFT_EXEMPLARS = [
    ("thru_ecell_0x050", [0x0a02, 0x8ee0]),
    ("amp_cls_0x440", [0x8809, 0x0c8b, 0x4d8b, 0x8f60, 0xcf60, 0x3fe4,
                       0x9000, 0xd004, 0x00aa]),
    ("amp_cls_0x320", [0x6406, 0x3044, 0xeda1, 0x1b31, 0x3fe0, 0x00ab]),
    ("amp_cls_0x0d0", [0x1a03, 0xdee5, 0x00f8]),
    ("midside_cls_0x6f0", [0xde0c, 0x9068, 0x6fe0, 0x7fe2, 0x4fe4, 0x0fe6,
                           0x0080, 0x0081, 0x400d, 0x4011, 0x2fff, 0x8000]),
    ("midside_cls_0x0e8", [0x1d04, 0x4050, 0x2a80, 0x000f]),
    ("midside_cls_0x446", [0x88cf, 0x2c4b, 0x6d4f, 0x9f60, 0xdf60, 0xafe4,
                           0x3fe6, 0xefe8, 0x7fea, 0xa000, 0xe004, 0x00ac,
                           0xc1ff, 0x00af, 0xc1ff]),
    ("midside_cls_0x58a", [0xb149, 0x08c1, 0x49c5, 0x9f61, 0xdf61, 0x3fe0,
                           0x7fe2, 0xc1fb, 0xc1fb]),
    ("midside_cls_0x5c6", [0xb8cf, 0x2c81, 0x6d85, 0xafe0, 0x3fe2, 0xefe4,
                           0x7fe6, 0x1fe8, 0x5fea, 0x00ab, 0xc1fe, 0x00ae,
                           0xc1fe, 0x00b2, 0x00b5]),
]

# Bank-addressed read specs per lift exemplar (G9.5 rig substrate): the
# window(s) each exemplar's cell writes land in, read back by the
# bank-mode postamble after the exemplar runs. Window words are the
# references decoded from the exemplar words (thru: 0x0EE0/0x0E93-style
# E-region targets of the `8e..` store word; amp: the param-window
# scale-law cells at 0xc1f4+0x14i, G9.3 window law; midside: c1fb..c1ff,
# a000, and the 0x400d/0x4011 delay-window taps).
# Legality (Vol. II ch.6 §7.1 + §3.1): bank 6 params are read-only for
# the DSP and `ld`-visible (1985 ld / 0 st corpus); bank 7 (`E000`-`E0FF`)
# is `ld`-visible hardware state (7 ld / 0 st, tag [code]); bank 2 taps
# are plain loads in vendor chorus code. No probe stores into banks 6/7 —
# the postamble only ever stores to the bank-0 scratch cells 0x0010+.
# Spec-legal subset, and the E-cell probe doubles as the write-effect
# (indirect) probe: run the exemplar, then read the E/param region for
# the downstream effect.
LIFT_READ_SPECS = {
    "thru_ecell_0x050": [("e0e", 0xE0E0, 8), ("e9", 0xE930, 8)],
    "amp_cls_0x440": [("c1f", 0xC1F4, 8)],
    "amp_cls_0x320": [("c1f", 0xC1F4, 8)],
    "amp_cls_0x0d0": [("c1f", 0xC1F4, 8)],
    "midside_cls_0x6f0": [("d2", 0x400A, 8)],
    "midside_cls_0x446": [("c1f", 0xC1F8, 8), ("a0", 0xA000, 8)],
    "midside_cls_0x58a": [("c1f", 0xC1F8, 8)],
    "midside_cls_0x5c6": [("c1f", 0xC1F8, 8)],
}


def _f32(w):
    import struct
    return struct.unpack("<f", struct.pack("<I", w & 0xFFFFFFFF))[0]


def classify_ab(cls, slot, rows):
    """rows: [(seed_regs, observed r3 raw-pair values)] across seeds."""
    ok_a = all(abs(v - a_law(r)) < 1e-9 for r, v in rows)
    ok_b = all(abs(v - b_law(r)) < 1e-9 for r, v in rows)
    inert = all(abs(v - r[3]) < 1e-9 for r, v in rows)
    if ok_a:
        return "A"
    if ok_b:
        return "B"
    if inert:
        return "inactive"
    return "?"


def journal_done(path):
    done = set()
    if path.exists():
        for line in path.read_text().splitlines():
            rec = json.loads(line)
            if rec["status"] == "done":
                done.add(rec["id"])
    return done


def preflight(pk):
    """DPC4 canary + recovery (registry: tools/silicon_recovery.py).
    The rig law (VERIFIED): `0a02 ff71`/8f60 latch the slot scheduler
    off for the boot (poison class); `0a02 ff70` re-arms it remotely
    (BENCH.md probe3-cure, x3+x3); console reboot does NOT heal it;
    power-cycle heals via the same re-arm, heavier.  The canary is
    NEVER journal-skipped: it aborts (exit 4) only when the full
    remote-recovery registry fails."""
    import silicon_recovery
    if silicon_recovery.recover(pk):
        return 0
    print("Campaign NOT started.", file=sys.stderr)
    return 4


def run(pk, journal_path, limit=0, stages=()):
    """seed-major sweep over the merged agenda. `limit` (validation
    slice, playbook: <= 20 probes before the full campaign) truncates
    the seed-major queue. `stages` restricts the sweep to stage
    prefixes (a = encoding tier, b = law tier) so Phase A runs and is
    analysed before Phase B; journal resume, crash-pause and the
    preflight law are unchanged."""
    if preflight(pk) != 0:
        return 4
    done = journal_done(journal_path)
    probes = [p for p in agenda() if p["id"] not in done]
    if stages:
        probes = [p for p in probes
                  if p["stage"].split("/")[0].startswith(tuple(stages))]
    jf = open(journal_path, "a")
    by_seed = {}
    for p in probes:
        by_seed.setdefault(p["seed"], []).append(p)
    queue = [p for si in sorted(by_seed) for p in by_seed[si]]
    if limit:
        queue = queue[:limit]
        print(f"--limit {limit}: validation slice = {len(queue)} probes "
              f"of {len(probes)} pending", flush=True)
    all_seeds = seeds()
    ran, cur = 0, None
    for p in queue:
        si = p["seed"]
        if si != cur:                      # one preload per seed group
            pk.set_regs(all_seeds[si])
            cur = si
        try:
            if p.get("regs") and p["regs"] != all_seeds[si]:
                pk.set_regs(p["regs"])     # probe-specific preload
            out = pk.run_words(p["words"], p["read_off"], p["read_words"])
            if p["kind"] == "sanity":
                v = _f32(out[3][0])
                if abs(v - (all_seeds[si][0] + all_seeds[si][1])) > 1e-9:
                    raise RuntimeError(f"sanity probe mismatch: r3={v}")
            if p.get("regs") and p["regs"] != all_seeds[si]:
                pk.set_regs(all_seeds[si])   # restore group preload
        except Exception as exc:  # crash-pause: record and stop
            jf.write(json.dumps({"id": p["id"], "status": "crash",
                                 "err": str(exc), "ts": time.time()}) + "\n")
            jf.flush()
            print(f"CRASH-PAUSED at probe {p['id']}: {exc}", file=sys.stderr)
            return 3
        jf.write(json.dumps({"id": p["id"], "status": "done",
                             "seed": all_seeds[si],
                             "out": [[b_i, b_r] for b_i, b_r in out],
                             "ts": time.time()}) + "\n")
        ran += 1
        jf.flush()
    done = journal_done(journal_path)
    print(f"{ran} probes recorded ({len(done)} total done)", flush=True)
    return 0


def report(journal_path, out_path):
    rows = {}
    for line in journal_path.read_text().splitlines():
        rec = json.loads(line)
        rows[rec["id"]] = rec
    ent_by_class = {e["class"]: e for e in json.load(open(PROBES))}
    res, all_seeds = {}, seeds()

    for ent in ent_by_class.values():
        verdicts = {}
        for p in agenda():
            if p.get("class") != ent["class"] or p["kind"] != "ab":
                continue
            rec = rows.get(p["id"])
            if not rec:
                continue
            key = f"slot{p['slot']}"
            verdicts.setdefault(key, []).append(
                (all_seeds[p["seed"]], _f32(rec["out"][0][0])))
        agg = {}
        for key, rws in verdicts.items():
            if len(rws) == NSEED:
                agg[key] = classify_ab(ent["class"], key, rws)
        if agg:
            res[ent["class"]] = {"template": ent["template"], "slots": agg}
    newt = {}
    for d, tag in ((6, "d6"), (7, "d7")):
        obs = [rows[f"newton/{tag}/seed{si}"] for si in range(NSEED)
               if f"newton/{tag}/seed{si}" in rows]
        if obs:
            newt[tag] = [{"seed": r["seed"], "out": r["out"]} for r in obs]
    lift = {}
    for p in agenda():
        if p["kind"] not in ("lift", "lift_mode", "lift_bank"):
            continue
        rec = rows.get(p["id"])
        if rec:
            parts = p["id"].split("/")
            key = parts[1] if len(parts) == 3 else f"{parts[1]}@{parts[3]}"
            lift.setdefault(key, []).append(
                {"seed": rec["seed"], "out": rec["out"],
                 "read_off": p["read_off"], "read_words": p["read_words"]})
    out_path.write_text(json.dumps({"ab_verdicts": res, "newton_raw": newt,
                                    "lift_raw": lift}, indent=1) + "\n")
    n_ok = sum(1 for v in res.values() for s in v["slots"].values()
               if s in ("A", "B"))
    print(f"verdicts: {n_ok} slots A/B determined, "
          f"{sum(1 for v in res.values() for s in v['slots'].values() if s == '?')} "
          f"still ?, {len(newt)} newton vector sets, {len(lift)} lift "
          f"exemplar sets recorded -> {out_path}")
    return 0


class FakeProbe:
    """--selftest transport: every ab probe answers with the A law, and
    bank-addressed reads are served from a fake bank-cell region (the
    word at cell `c` reads back as float `c`, ieee == raw)."""
    def __init__(self):
        self.regs = [0.0] * 8

    def set_regs(self, regs):
        self.regs = list(regs)

    def console(self, line, timeout=1.5):
        import struct
        parts = line.split()
        if parts and parts[0] == "poke" and len(parts) == 3:
            addr, val = int(parts[1], 16), int(parts[2], 16)
            if 0x41124000 <= addr <= 0x4112401C:
                self.regs[(addr - 0x41124000) // 4] = \
                    struct.unpack("<f", struct.pack("<I", val))[0]
        return ["OK"]

    def run_words(self, words, read_off=0x10, read_words=8):
        import struct
        def w(v):
            return [struct.unpack("<I", struct.pack("<f", v))[0], 0]
        if read_off >> 13:                       # bank mode (shared::dspprobe)
            assert read_words <= 8, "bank reads are register-limited"
            bank, off = read_off >> 13, read_off & 0x1FFF
            mask = 0x7FF if bank in (0, 1, 5) else 0x1FFF
            return [w(((bank << 13) | ((off + k) & mask)))[:2]
                    for k in range(read_words)]
        out = [w(r) for r in self.regs]
        out[3] = w(self.regs[0] + self.regs[1] if words[:2] == [0x0902, 0x3C01]
                   else a_law(self.regs))
        base = read_off - 0x10
        return [(pair[0], pair[1]) for pair in out[base:base + read_words]]


class CrashingProbe(FakeProbe):
    def __init__(self, after):
        self.n = 0
        self.after = after
        self.regs = [0.0] * 8

    def run_words(self, words, read_off=0x10, read_words=8):
        self.n += 1
        if self.n > self.after:
            raise TimeoutError("simulated device hang")
        return super().run_words(words, read_off, read_words)


def selftest(tmp):
    import struct  # noqa: F401
    ag = agenda()
    ab = sum(1 for p in ag if p["kind"] == "ab")
    lift = sum(1 for p in ag if p["kind"] in ("lift", "lift_mode", "lift_bank"))
    print(f"agenda: {len(ag)} probes ({ab} ab-slot, "
          f"{sum(1 for p in ag if p['kind'] == 'newton')} newton, "
          f"{lift} lift, 1 sanity)")
    jp = tmp / "journal.jsonl"
    rc = run(FakeProbe(), jp)
    assert rc == 0, rc
    done = journal_done(jp)
    assert len(done) == len(ag), (len(done), len(ag))
    rc = run(FakeProbe(), jp)  # resume: everything already done
    assert len(journal_done(jp)) == len(ag)
    assert rc == 0
    rp = tmp / "report.json"
    report(jp, rp)
    data = json.load(open(rp))
    vs = [s for v in data["ab_verdicts"].values() for s in v["slots"].values()]
    assert vs and all(v == "A" for v in vs), set(vs)
    n_bank_specs = sum(len(v) for v in LIFT_READ_SPECS.values())
    n_lift_tags = len(LIFT_EXEMPLARS) + 4 + n_bank_specs  # + mode sweep + banks
    assert len(data["lift_raw"]) == n_lift_tags, data["lift_raw"].keys()
    assert all(len(v) == NSEED for v in data["lift_raw"].values())
    # bank-region reads: the lift exemplars' bank probes recorded the
    # served bank words (not the register block), at the spec read_off
    for tag, specs in LIFT_READ_SPECS.items():
        for wtag, off, cnt in specs:
            rows = data["lift_raw"][f"{tag}@{wtag}"]
            assert all(r["read_off"] == off and r["read_words"] == cnt
                       for r in rows)
            first = struct.unpack("<f", struct.pack("<I", rows[0]["out"][0][0]))[0]
            assert int(first) == off, (tag, wtag, first, off)
    print(f"selftest: {len(vs)} fake slots classified A; resume recorded 0 "
          f"new probes; {n_lift_tags} lift sets x {NSEED} seeds recorded "
          f"({n_bank_specs} with bank-region reads); journal+report write OK")
    # crash-pause: device hangs mid-agenda -> runner stops with 3, journal
    # has a crash line; after the "power cycle" the campaign resumes and
    # re-runs exactly the crashed probe
    cp = tmp / "journal_crash.jsonl"
    assert run(CrashingProbe(after=10), cp) == 3
    recs = [json.loads(l) for l in cp.read_text().splitlines()]
    crashes = [r for r in recs if r["status"] == "crash"]
    assert len(crashes) == 1, crashes
    assert run(FakeProbe(), cp) == 0
    assert len(journal_done(cp)) == len(agenda())
    print("selftest: crash-pause recorded, resume completed the agenda")
    return 0


# ---------------------------------------------------------------------------
# Probes v2 (design: docs/kernels/probes_v2_design.md, 2026-12-10)
#
# Same journal/crash-pause/resume laws as v1 (journal NEVER edited). New
# laws of the v2 layer:
#   * every probe carries `expected` (the IEEE32 words the reference model
#     `dspref` predicts for the device read-back, over the full rig
#     program: 26-word rig preamble + probe program + postamble) —
#     pre-registered expectations, in the device's own currency;
#   * the harness REFUSES probe programs over the core1 staging cap
#     (32 words) at build time: the rig truncates silently beyond it;
#   * classification is comparison-only: match / mismatch / model-refused
#     (exact IEEE word equality).

REPORT2 = ROOT / "docs" / "kernels" / "probe2_campaign_report.json"
JOURNAL2 = ROOT / "docs" / "kernels" / "probe2_journal.jsonl"
STAGE_CAP = 32            # core1: prog_words.min(32) truncation law
RIG_PREAMBLE = [
    0x0C03, 0x0FE0, 0xA000, 0x0C03, 0x1FE0, 0xA001, 0x0C03, 0x2FE0, 0xA002,
    0x0C03, 0x3FE0, 0xA003, 0x0C03, 0x4FE0, 0xA004, 0x0C03, 0x5FE0, 0xA005,
    0x0C03, 0x6FE0, 0xA006, 0x0C03, 0x7FE0, 0xA007, 0x0001, 0x0001]
LEGACY_POST = [0x0001, 0x0001] + [w for q in (
    (0x8FE0, 0x0010), (0x9FE0, 0x0011), (0xAFE0, 0x0012), (0xBFE0, 0x0013),
    (0xCFE0, 0x0014), (0xDFE0, 0x0015), (0xEFE0, 0x0016), (0xFFE0, 0x0017))
    for w in (0x0C03, q[0], q[1])]
SEED_CELLS = [0x0790, 0x0791, 0x0792, 0x0793]   # input-cell window (F3)
SEED_PREAMBLE = [w for q in ((0x8FE0, 0x0790), (0x9FE0, 0x0791),
                             (0xAFE0, 0x0792), (0xBFE0, 0x0793))
                 for w in (0x0C03, q[0], q[1])]  # st r0..r3 -> 0790..0793
SEED_MID = [0x0C03, 0x8FE0, 0x079E]             # st r3 -> 0x079E witness

_dspref = None


def ref_model():
    """the reference core, lazily (compiles the C lib on first use)."""
    global _dspref
    if _dspref is None:
        import os
        RPR = ROOT.parent / "roland-plugout-reveng"
        for p in (RPR / "examples/from_scratch/emu", RPR / "asm"):
            sys.path.insert(0, str(p))
        import dspref
        _dspref = dspref
    return _dspref


def bank_post(read_off, n):
    """the device bank-mode postamble (shared::dspprobe): ld cells ->
    r0..r(n-1), st r0..r(n-1) -> scratch — built for the simulator."""
    words = [0x0001, 0x0001]
    for i in range(n):
        words += [0x0C03, (i << 12) | 0x0FE0, 0, cell_ref16(read_off, i)]
    for i in range(n):
        words += [0x0C03, ((8 + i) << 12) | 0x0FE0, 0x0010 + i]
    return words


def cell_ref16(base, i):
    """the shared::dspprobe::cell_ref normalization law: banks 0/1/5
    repeat every 0x800, banks 2..4/6/7 use the 13-bit field."""
    bank = base >> 13
    mask = 0x7FF if bank in (0, 1, 5) else 0x1FFF
    return (bank << 13) | (((base & 0x1FFF) + i) & mask)


def simulate(program, seed_regs, read_off, read_words):
    """reference-model expectation: run rig preamble + program + postamble
    on dspref with the seed; return the expected IEEE32 WORDS of the
    device read-back (the device's own currency: IEEE/RAW pairs, exact
    word equality), or ('refused', reason)."""
    dspref = ref_model()
    m = dspref.Machine()
    m.regs = list(seed_regs)
    for i, v in enumerate(seed_regs):
        m.mem[0xA000 + i] = v          # DPC window the rig preamble loads
    prog = RIG_PREAMBLE + list(program)
    prog += LEGACY_POST if (read_off >> 13) == 0 else bank_post(read_off, read_words)
    try:
        i = 0
        while i < len(prog):
            m.run(prog[i:i + (prog[i] & 0x1F) or 1])
            i += prog[i] & 0x1F or 1
    except (ValueError, IndexError) as exc:      # undecodable / newton d7
        return ("refused", str(exc))
    base = (0x0010 + (read_off & 0xFFF) - 0x10) if (read_off >> 13) == 0 \
        else 0x0010
    return [f32_to_u32(dspref.quant(m.mem[base + k])) for k in range(read_words)]


def f32_to_u32(v):
    import struct
    return struct.unpack("<I", struct.pack("<f", v))[0]


def baseline(program, seed_regs, read_off, read_words):
    """the no-effect baseline: the program with its probe instruction
    replaced by NOP padding (register mode) — the `inconclusive` anchor."""
    prog = list(program)
    for i in range(len(prog)):
        if (prog[i] & 0x1F) >= 2:
            prog[i] = (prog[i] & ~0x1F) | (prog[i] & 0x1F)   # keep header
            for k in range(1, prog[i] & 0x1F):
                prog[i + k] = 0x0000
            break                                          # first insn body
    return simulate(prog, seed_regs, read_off, read_words)


_INST_INDEX = None


def inst_index():
    """one-pass catalog scan: (class, body-length) -> first instances.
    The segment walk is `gen_prog_golden.program_insns`' loader law, run
    over a single shared read of the SDRAM image (the per-segment reader
    re-reads the blob; a 77-class scan must not pay that 77 times)."""
    global _INST_INDEX
    if _INST_INDEX is not None:
        return _INST_INDEX
    import array
    from gen_prog_golden import SDRAM, PROGRAMS
    raw = open(SDRAM, "rb").read()
    IMG, VMA = 0x20, 0x61000000
    n4 = (len(raw) - IMG) & ~3
    sw = array.array("H", bytes(b for k in range(IMG, IMG + n4, 4)
                                for b in (raw[k + 2:k + 4] + raw[k:k + 2])))
    idx = collections.defaultdict(list)
    for p in json.load(open(PROGRAMS)):
        base = (p["start"] - VMA) // 2
        hw = list(sw[base:base + p["words"]])
        i = 0
        while i < len(hw):
            n = hw[i] & 0x1F
            if n == 0 or i + n > len(hw):
                break
            ins = hw[i:i + n]
            key = (ins[0] >> 5, n)
            if len(idx[key]) < 2:
                idx[key].append((p["id"], ins))
            i += n
    _INST_INDEX = idx
    return idx


def catalog_instances(cls, length, limit=1):
    """first `limit` catalog instructions of (class, body-length)."""
    return inst_index().get((cls, length), [])[:limit]


_agenda2_cache = None


def agenda2():
    """the v2 agenda: batteries B1 (slot v2), B2 (residues), B3 (refusal
    reps), B4 (law confirmations), B5 (fitted). Expectations embedded.
    Cached: the build is a full catalog scan + a core simulation per
    probe; every consumer (selftest, report) wants the same list."""
    global _agenda2_cache
    if _agenda2_cache is None:
        _agenda2_cache = _agenda2_build()
    return _agenda2_cache


def _agenda2_build():
    probes = []
    rep = json.load(open(REPORT))
    ent_by_class = {e["class"]: e for e in json.load(open(PROBES))}
    all_seeds = seeds()

    def add(pid, battery, words, read_off, read_words, si):
        assert len(words) <= STAGE_CAP, f"{pid}: {len(words)} > stage cap"
        exp = simulate(words, all_seeds[si], read_off, read_words)
        probes.append({"id": pid, "battery": battery, "seed": si,
                       "words": words, "read_off": read_off,
                       "read_words": read_words, "expected": exp})

    # B1: slot discrimination v2 over the v1 report's 77 rows
    for cls, row in sorted(rep["ab_verdicts"].items()):
        ent = ent_by_class[cls]
        inst = catalog_instances(int(cls, 16), ent["len"], limit=1)
        for slot in sorted(row["slots"], key=lambda s: int(s[4:])):
            p = int(slot[4:])
            hdr = (int(cls, 16) << 5) | ent["len"]
            body = [0x0000] * (ent["len"] - 1)
            body[p - 1] = AB_PATTERN
            for si in range(NSEED):
                add(f"v2/{cls}/slot{p}/f1/s{si}", "B1", [hdr] + body,
                    0x10, 8, si)
                for m in (1, 2, 3):
                    add(f"v2/{cls}/slot{p}/f2m{m}/s{si}", "B1",
                        [hdr] + body[:p - 1] + [AB_PATTERN | (m << 4)]
                        + body[p:], 0x10, 8, si)
            if inst and len(inst[0][1]) + len(SEED_PREAMBLE) + len(SEED_MID) \
                    <= STAGE_CAP:   # F3: seeded-write probe, real instance
                seg, ins = inst[0]
                prog3 = SEED_PREAMBLE + list(ins) + SEED_MID
                for si in range(NSEED):
                    add(f"v2/{cls}/slot{p}/f3/s{si}", "B1", prog3, 0x10, 8, si)
    # B2a: 0x1e0/0x170 collision pair
    for pid, tag, words in (
            ("", "170_exemplar", [0x2E05, 0x0403, 0x4503, 0xAFE0, 0x8404]),
            ("", "1e0_len3", [0x1E0 << 5 | 3, 0x4005, 0x00FD, 0xE9CD][:4])):
        for si in range(NSEED):
            add(f"v2/residue/{tag}/s{si}", "B2", words, 0x10, 8, si)
    # B2d: Thru E-cell full instances (class 0x050: store + reference)
    for seg, ins in catalog_instances(0x050, 3, limit=1):
        for si in range(NSEED):
            add(f"v2/residue/thru_ecell/s{si}", "B2", ins, 0x10, 8, si)
            # E0E0 bank-7 read QUARANTINED 2026-12-10 (VERIFIED rig
            # poison law): reading the hw-counter cells mutes the DPC4
            # preload path permanently for the boot (registers read
            # zero for every later probe; power-cycle restores). The
            # one observation that armed the law reads 511.875 = the
            # counter cell value (probe2b_journal e0e/s0). E930 was
            # §9-safe; E0E0 is the poison region.
    # B3: refusal-family representatives (catalog first instances per family)
    for tag, words in (
            ("f5Y_ff59", [0x2C04, 0x0406, 0x1446, 0xFF59]),
            # unitB_ff71 QUARANTINED 2026-12-10 (VERIFIED rig-poison
            # law, twice: probe2b + probe2 journals): executing
            # `0a02 ff71` mutes the DPC4 preload path for the whole
            # boot (every later probe reads zero registers; power-
            # cycle restores). The family rep is the v1-proven-safe
            # `8f60` instance (240 catalog uses, run x12 in v1):
            ("unitB_8f60", [0x2806, 0x454B, 0x8F60, 0x8FE2, 0x0004, 0x20CB]),
            ("xfer_0a80", [0xB809, 0x1ED0, 0x7C0E, 0x0A80, 0x4FE2, 0x0FE4,
                           0x3000, 0x4000, 0xA0B3]),
            ("xfer_0ff0", [0x3E07, 0x0FF0, 0x8FE2, 0x9FE4, 0xAC43, 0x20A8,
                           0x20A7]),
            ("x9by_c9b3", [0x96CE, 0x548C, 0x4043, 0xEE14, 0x2750, 0x1E40,
                           0xDFE6, 0xC9B3, 0x3FE8, 0x0012, 0x0000, 0x0000,
                           0xA0B6, 0xA0AE])):
        for si in range(NSEED):
            add(f"v2/refusal/{tag}/s{si}", "B3", words, 0x10, 8, si)
    # B4: scheduling-law confirmations (L2/L3/L4/L5/L6; L1 gated on the
    # condition-word calibration; L7 = the bad-forms battery, gated on B0)
    law = [
        # (tag, program): L5 load->consumer at distance 1 (LAT2=0 law):
        # cell 0791 is re-written with r0's seed, so a FRESH r1 (r0's
        # seed, via the load) is distinguishable from the stale register
        ("L5_ld_use1", SEED_PREAMBLE + [0x0C03, 0x8FE0, 0x0791]
         + [0x0C03, 0x1FE0, 0x0791] + [0x0A02, 0x3CC1] + SEED_MID),
        # L5 with the NOP pad the scheduler law prescribes (control)
        ("L5_ld_use_pad", SEED_PREAMBLE + [0x0C03, 0x8FE0, 0x0791]
         + [0x0C03, 0x1FE0, 0x0791] + [0x0001] + [0x0A02, 0x3CC1] + SEED_MID),
        # L3: hset h6 -> ldidx at distance 2
        ("L3_hset_dist2", [0x1D03, 0x4081, 0x0283]),
        # L4: two indexed loads in one instruction (S1: both = the 2nd)
        ("L4_ldidx_pair", [0x1D03, 0x0283, 0x1283]),
        # L6: bank-0 0x800-repeat alias write/read pair
        ("L6_alias_800", SEED_PREAMBLE + [0x0C03, 0x8FE0, 0x0410]
         + [0x0C03, 0x7FE0, 0x0C10] + SEED_MID),
        # B5: fitted bic semantics, written INTO the witness register r3
        ("B5_bic", SEED_PREAMBLE + [0x0A02, 0xBE42] + SEED_MID),
    ]
    for tag, words in law:
        for si in range(NSEED):
            add(f"v2/law/{tag}/s{si}", "B4", words, 0x10, 8, si)
    # B0 gate probe (crashy: only run when explicitly selected)
    for si in range(1):
        add("v2/gate/badform_maxmax/s0", "B0", [0x1903, 0xD442, 0xE483],
            0x10, 8, si)
    # L7: the bad-forms sweep. Pre-registered expectation: hang (S1 law).
    # B0 gate 2026-12-10: max|max ran INERT on MC-101 (no hang) -> the
    # crash premise is falsified for the gate group; the sweep proceeds
    # as a SAFE battery (12 seeds), crash-pause law armed as ever.
    for gid, words in BAD_FORM_VECTORS:
        for si in range(NSEED):
            add(f"v2/badforms/{gid}/s{si}", "B4L7", words, 0x10, 8, si)
    return probes


# fused bad-form vectors (asm.Assembler encodings, verified encodable;
# asm/bad_forms.txt groups, S1-forbidden op pairs). Substitutions,
# recorded: `min:imm + min:imm` has no encodable variant in the table;
# `family:minmax + family:minmax` is represented by the min/max cross
# pair; `family:macp2 + family:macp2` by the mac_p1c1/c2 coefficient pair.
BAD_FORM_VECTORS = [
    ("max_max", [0x1903, 0xD442, 0xE483]),
    ("min_min", [0x1903, 0xD042, 0xE083]),
    ("ph_wrap_pair", [0x1903, 0xDEE2, 0xEEE3]),
    ("ph_clamp_pair", [0x1903, 0xDED2, 0xEED3]),
    ("minn_pair", [0x1903, 0xD242, 0xE283]),
    ("maxn_pair", [0x1903, 0xD642, 0xE683]),
    ("absx_pair", [0x1903, 0xD840, 0xE880]),
    ("absy_pair", [0x1903, 0xDA42, 0xEA83]),
    ("max_min_cross", [0x1903, 0xD442, 0xE083]),
    ("ph_clamp_tri", [0x1903, 0xDED2, 0xEEE3]),
    ("e_cmp_bic", [0x1903, 0xDE02, 0xEE43]),
    ("shift_pair", [0x1903, 0xDC52, 0xECA3]),
    ("sfu_pair", [0x1903, 0xDF39, 0xEF32]),
    ("abs_absadd", [0x1903, 0x5C42, 0xE880]),
    ("macp2_pair", [0x1005, 0x5442, 0x6483, 0x0404, 0x0804]),
    ("mac_c1_any", [0x1104, 0x5442, 0x7043, 0x0404]),
]


def run2(pk, journal_path, only=None, skip=()):
    done = journal_done(journal_path)
    probes = [p for p in agenda2()
              if p["id"] not in done and p["id"] not in set(skip)
              and (not only or p["battery"] in only.split(","))]
    jf = open(journal_path, "a")
    # cold-boot law (bench 2026-12-09): the first probe of a boot is the
    # one-shot cold_boot_init and reads zeros; absorb it, then re-poke.
    try:
        pk.run_words([0x0001])
    except Exception:
        pass                                  # warm device: harmless
    by_seed = {}
    for p in probes:
        by_seed.setdefault(p["seed"], []).append(p)
    all_seeds = seeds()
    ran = 0
    for si in sorted(by_seed):
        pk.set_regs(all_seeds[si])
        for p in by_seed[si]:
            if p.get("regs") and p["regs"] != all_seeds[si]:
                pk.set_regs(p["regs"])       # probe-specific preload
            try:
                out = pk.run_words(p["words"], p["read_off"], p["read_words"])
            except Exception as exc:      # crash-pause, same law as v1
                jf.write(json.dumps({"id": p["id"], "status": "crash",
                                     "err": str(exc), "ts": time.time()}) + "\n")
                jf.flush()
                print(f"CRASH-PAUSED at probe {p['id']}: {exc}", file=sys.stderr)
                return 3
            jf.write(json.dumps({"id": p["id"], "status": "done",
                                 "seed": all_seeds[si],
                                 "out": [[b_i, b_r] for b_i, b_r in out],
                                 "ts": time.time()}) + "\n")
            ran += 1
        jf.flush()
        print(f"seed {si}: {ran} v2 probes recorded", flush=True)
    return 0


def report2(journal_path, out_path):
    rows = {}
    for line in journal_path.read_text().splitlines():
        rec = json.loads(line)
        rows[rec["id"]] = rec
    ag = agenda2()
    batteries = collections.defaultdict(lambda: collections.defaultdict(list))
    for p in ag:
        rec = rows.get(p["id"])
        if not rec:
            continue
        key = "/".join(p["id"].split("/")[1:-1])
        exp = p["expected"]
        obs = [w[0] for w in rec["out"]]        # IEEE32 words, the rig's currency
        if isinstance(exp, list):
            v = "match" if obs == exp[:len(obs)] else "mismatch"
        else:                                   # refused: model abstains
            v = "model-refused"
        batteries[p["battery"]][key].append((p["seed"], v, obs))
    summary = {}
    for bat, keys in batteries.items():
        summary[bat] = {}
        for key, rowsv in keys.items():
            vs = [v for _, v, _ in rowsv]
            full = sum(1 for r in ag
                       if r["battery"] == bat and "/".join(r["id"].split("/")[1:-1]) == key)
            tag = ("match" if all(x == "match" for x in vs) else
                   "mismatch" if any(x == "mismatch" for x in vs) else
                   vs[0])
            summary[bat][key] = {"verdict": tag, "n": len(rowsv),
                                 "expected_n": full,
                                 "raw": [{"seed": s, "verdict": v, "obs": o}
                                         for s, v, o in rowsv]}
    out_path.write_text(json.dumps({"v2_verdicts": summary}, indent=1) + "\n")
    n_m = sum(1 for b in summary.values() for r in b.values()
              if r["verdict"] == "mismatch")
    n_ok = sum(1 for b in summary.values() for r in b.values()
               if r["verdict"] == "match")
    print(f"v2 report: {n_ok} match, {n_m} mismatch, "
          f"{sum(1 for b in summary.values() for r in b.values())} probe sets "
          f"-> {out_path}")
    return 0


def collections_defaultdict():
    return collections.defaultdict(list)


class FakeProbe2:
    """--selftest v2 transport: serves each probe's recorded expectation
    (so every probe classifies `match`), keyed by probe id. `run2` passes
    positional words, so the fake is wrapped by Fake2Adapter in selftest2."""
    def __init__(self, ag, crash_after=None):
        self.exp = {p["id"]: p["expected"] for p in ag}
        self.n = 0
        self.crash_after = crash_after
        self._cur = None

    def set_regs(self, regs):
        pass

    def serve(self, pid):
        self._cur = pid

    def run_words(self, words, read_off=0x10, read_words=8):
        self.n += 1
        if self.crash_after is not None and self.n > self.crash_after:
            raise TimeoutError("simulated device hang")
        e = self.exp[self._cur]
        if not isinstance(e, list):            # model-refused probe
            return [(0, 0)] * read_words
        return [(w, 0) for w in e]             # expected ARE IEEE words


class Fake2Adapter:
    """run2's loop calls run_words(words, off, n); this adapter resolves
    each call to the agenda probe that owns the signature: probe words
    repeat (across seeds and families), so signatures map to the agenda
    ORDER queue of ids and the adapter pops the first not-yet-done one —
    run2 iterates the agenda in that same order."""
    def __init__(self, ag, fake, journal_path=None, only=None, skip=()):
        done = journal_done(journal_path) if journal_path else set()
        # mirror run2's iteration exactly: agenda filter, seed-major
        probes = [p for p in ag
                  if p["id"] not in done and p["id"] not in set(skip)
                  and (not only or p["battery"] in only.split(","))]
        self.queue = collections.defaultdict(list)
        by_seed = {}
        for p in probes:
            by_seed.setdefault(p["seed"], []).append(p)
        for si in sorted(by_seed):
            for p in by_seed[si]:
                self.queue[(tuple(p["words"]), p["read_off"],
                            p["read_words"])].append(p["id"])
        self.fake = fake

    def set_regs(self, regs):
        self.fake.set_regs(regs)

    def run_words(self, words, read_off=0x10, read_words=8):
        pid = self.queue[(tuple(words), read_off, read_words)].pop(0)
        self.fake.serve(pid)
        return self.fake.run_words(words, read_off, read_words)


def selftest2(tmp):
    ag = agenda2()
    by_bat = {}
    for p in ag:
        by_bat[p["battery"]] = by_bat.get(p["battery"], 0) + 1
    assert all(p["id"].startswith("v2/") for p in ag)
    assert all(len(p["words"]) <= STAGE_CAP for p in ag)
    lists = sum(1 for p in ag if isinstance(p["expected"], list))
    print(f"v2 agenda: {len(ag)} probes {by_bat}; "
          f"{lists} with numeric expectations, {len(ag) - lists} model-refused")
    # determinism: building the agenda twice yields identical expectations
    ag2 = agenda2()
    assert [p["expected"] for p in ag2] == [p["expected"] for p in ag]
    jp = tmp / "journal2.jsonl"
    rc = run2(Fake2Adapter(ag, FakeProbe2(ag), jp), jp)
    assert rc == 0, rc
    assert len(journal_done(jp)) == len(ag)
    rp = tmp / "report2.json"
    report2(jp, rp)
    data = json.load(open(rp))
    vs = [r["verdict"] for b in data["v2_verdicts"].values() for r in b.values()]
    assert vs and all(v in ("match", "model-refused") for v in vs), set(vs)
    # resume law: rerun on a complete journal records nothing new
    assert run2(Fake2Adapter(ag, FakeProbe2(ag), jp), jp) == 0
    assert len(journal_done(jp)) == len(ag)
    # crash-pause on the v2 agenda, then resume completes it
    cp = tmp / "journal2_crash.jsonl"
    assert run2(Fake2Adapter(ag, FakeProbe2(ag, crash_after=7), cp), cp) == 3
    recs = [json.loads(l) for l in cp.read_text().splitlines()]
    assert sum(1 for r in recs if r["status"] == "crash") == 1
    assert run2(Fake2Adapter(ag, FakeProbe2(ag), cp), cp) == 0
    assert len(journal_done(cp)) == len(ag)
    print(f"v2 selftest: {len(vs)} sets match/model-refused; agenda "
          f"deterministic; resume + crash-pause laws exercised")
    return 0


# ---------------------------------------------------------------------------
# Probes v3 (design: docs/kernels/probes_v3_design.md, 2026-12-10, pre-bench)
#
# Batteries #1..#11, expectations PRE-REGISTERED in the design doc and carried
# on every agenda row as `meta` (so --report3 scores per battery). Laws:
#   * the v2 rig substrate (probes_v2_design §1, VERIFIED) unchanged: 26-word
#     rig preamble, ≤ 32 staged probe words (core1 truncation: the generator
#     REFUSES longer programs), preamble+probe+postamble ≤ 128 halfwords;
#   * every row carries the model's prediction in BOTH readback lanes
#     (IEEE + RAW, the device's own currency) and the model's store set;
#   * rig discipline (design §1): decay controls at start and mid-agenda
#     (12-seed bit-exactness), an all-zero read arms an immediate decay check
#     (decay = STOP, human power-cycle); `0a02 ff71` is exactly ONE agenda-LAST
#     campaign-terminating row (battery #6) with the 11 `0a02 8f60` in-slot
#     controls; E0E0 (bank-7 hw counters) stays quarantined — NO agenda row
#     reads that window (build-time law check);
#   * rig safety (inherited, probes_v2 §5 LIFT_READ_SPECS note): a probe never
#     stores into hardware banks 3 (IOMD) / 6 (params) / 7 (hw): transfer
#     reference fields are driven to the seeded sentinel cell window; a row the
#     model still sends a store to a hardware bank is marked BLOCKED — the
#     runner REFUSES to run it: journalized loud, never silent, and the
#     campaign continues around the quarantine;
#   * journal `probe3_journal.jsonl`, append-only, resume by row id, crash-pause
#     exit 3, `--skip` quarantine honored.
#
#     python3 tools/probe_campaign.py --build3      # agenda -> stdout
#     python3 tools/probe_campaign.py --selftest3   # offline certification
#     python3 tools/probe_campaign.py --run3 --port /dev/ttyACM0
#     python3 tools/probe_campaign.py --report3     # journal -> report json
# ---------------------------------------------------------------------------

JOURNAL3 = ROOT / "docs" / "kernels" / "probe3_journal.jsonl"
REPORT3 = ROOT / "docs" / "kernels" / "probe3_campaign_report.json"
STAGE_TOTAL = 128               # core1 probe slot: 64 x 32-bit words of halfwords
CTRL_WORDS = [0x0902, 0x3C01]   # decay control = the v1 sanity vector (r3 = r0 + r1,
                                # class 0x48 op-add; 12/12 model == silicon, v1 law)
CELL_WINDOW = 0x0790            # seeded sentinel cells (bank 0, visible DRAM window)
DUMP_WINDOW = 0x0780            # mid-program register dump window (bank 0)
FE_MODES = (0xFE, 0xFF, 0x3E, 0x0E, 0x10, 0x12)   # measured plain cell access
HW_STORE_BANKS = (3, 6, 7)      # IOMD / params / hardware state: probe stores banned
POISON_READ = (0xE0E0, 0xE0E7)  # bank-7 hw counters: VERIFIED rig poison (v2 law)
DATA_LETTERS = "RNSI"           # template letters marking data (non-unit) slot words
UNIT_LETTERS = "ABCMTCJ"
NEWTON_HDR = 0x0902             # class 0x048 len 2: the encodable A-unit form
RIG_NEWTON_HDR = 0x0002         # class 0x000 len 2: the v1 rig form (model: no template)
XFER_MODE3_REP = [0x3E07, 0x0FF0, 0x8FE2, 0x9FE4, 0xAC43, 0x20A8, 0x20A7]
XFER_MODE1_REP = [0xB809, 0x1ED0, 0x7C0E, 0x0A80, 0x4FE2, 0x0FE4, 0x3000, 0x4000, 0xA0B3]
UNITB_REP = [0x2806, 0x454B, 0x8F60, 0x8FE2, 0x0004, 0x20CB]
X9BY_CLASSES = [(0x56C, 9), (0x4B6, 14)]          # catalog (class, words) with a c9b3 word
ECELL_BAND_CELLS = [0x8E00, 0x8E20, 0x8E40, 0x8E80, 0x8EC0, 0x8EE0]
STREAM_SPLIT_CLASSES = [(0x1E0, 4), (0x59C, 9), (0x628, 7), (0x5B2, 9), (0x058, 2),
                        (0x4D8, 10), (0x268, 8), (0x478, 14), (0x57C, 10), (0x000, 31)]
FF71_WORDS = [0x0A02, 0xFF71]   # the rig poison (VERIFIED x2): agenda-LAST only
FF71_CONTROL_WORDS = [0x0A02, 0x8F60]   # non-poison in-slot control (v1-proven safe)
FF71_READ_OFF = 0xFF71          # the read address the battery asks about

# design §2, condensed to the pre-registered expectation carried per battery
V3_EXPECT = {
    "ctl": "rig decay control: 12/12 bit-exact (r3 = r0 + r1); decay = STOP",
    "1": "shadow registers: ld r7 fills BOTH positions; RAW lane = load-result grid "
         "words; store probes read (1st,3rd)-from-last; 0x079x store clobbers its "
         "source; the NO-SHADOW model is predicted to FAIL at indices 5/7 on every "
         "row with a load-to-{5,7}",
    "2": "all-register broadcast V(seed) (12/12 run-fit); the model's reading of the "
         "form is the falsifiable baseline, not silicon behavior; 0x00fd = the "
         "31-stream split family (loader walk law)",
    "3": "unitB_8f60: visible silicon writes (the 'no visible effect' reading was "
         "REFUTED on MC-101); the model's write-set is predicted to diverge",
    "4": "xfer mode-3: device writes r0 = 0.0 (generalizes the 12/12 observation); "
         "the model predicts per layout-DB (inert)",
    "5": "x9by_c9b3: the model over/under-predicts writes (VERIFIED pattern); verdict "
         "= per-word set-difference against the recorded model write set",
    "6": "ff71: agenda-LAST, campaign-terminating; every probe after it reads zeros "
         "(poison recurrence = the row COMPLETED); answer recorded raw, no promotion",
    "7": "E-cell: the CURRENT model write-set (diverged 11/12 wholesale on the 3c "
         "canary) is pre-registered as the thing expected to FAIL; success = 12-seed "
         "data in which the true write law is separable",
    "8": "newton register form: S1/S8 pair writes at d0..d5 pre-registered to FAIL; "
         "MC-101 predicted INERT for all d; any write = S1-RE-DIVERGENCE evidence",
    "9": "B1 f1 r0 side-write: r0 is bus-residue shaped, NOT a function of the "
         "sentinel values; the 0x450/slot3 B-law (r3 = |r3| + r1) holds in every row",
    "10": "program-context: the layout-DB fitted layout is the prediction (the golden "
          "path IS the core decoder); match -> inferred->measured eligible, mismatch "
          "-> layout correction, dead field -> mask candidate",
    "11": "0x001F: executes as a 1-word NOP and the interpreter CONTINUES to the "
          "postamble; if the postamble does not run, 0x001F is an interpreter STOP",
}


def raw_encode(v):
    """the device RAW-lane word of a value (asm/isa.json number_format law):
    sign | exponent (2 bits, steps of x16) | 29-bit mantissa; smallest exponent
    with mantissa < 2**29, mantissa = round(|v| * 2**(32 - 4*e)). Validated
    against the probe2c RAW lane on every model-match word (375/376; the one
    exception is a mode-2-immediate row, recorded in task_G9_5)."""
    import math
    v = ref_model().quant(float(v))
    sign = 1 << 31 if math.copysign(1.0, v) < 0 else 0
    a = abs(v)
    if a == 0:
        return sign
    for e in range(4):
        m = int(a * (2 ** (32 - 4 * e)) + 0.5)
        if m < (1 << 29):
            break
    return sign | (e << 29) | m


def raw16_encode(v):
    """the 16-bit RAW immediate of a value (same law, 13-bit mantissa field);
    None when the value is out of the raw16 domain."""
    import math
    sign = 1 << 15 if math.copysign(1.0, v) < 0 else 0
    a = abs(v)
    if a == 0:
        return sign
    for e in range(4):
        m = int(a * (2 ** (16 - 4 * e)) + 0.5)
        if m < (1 << 13):
            return sign | (e << 13) | m
    return None


def post_len(read_off, read_words):
    """the shared::dspprobe::read_plan postamble length (python mirror of
    bank_post/LEGACY_POST): register mode = 26; bank mode = 2 + 4n + 3n."""
    if (read_off >> 13) == 0:
        return len(LEGACY_POST)
    return 2 + 7 * min(read_words, 8)


def stage_words(words, read_off, read_words):
    """rig staging law (core1): probe words <= 32 (silent truncation) and
    preamble 26 + probe + postamble <= 128 halfwords. Returns (ok, why)."""
    if len(words) > STAGE_CAP:
        return False, f"{len(words)} staged words > core1 cap {STAGE_CAP}"
    total = len(RIG_PREAMBLE) + len(words) + post_len(read_off, read_words)
    if total > STAGE_TOTAL:
        return False, f"staged span {total} > {STAGE_TOTAL} halfwords"
    return True, ""


def read_off_clean(read_off, read_words):
    """quarantine law (v2, VERIFIED rig poison): no agenda row reads the bank-7
    hardware-counter window E0E0..E0E7."""
    lo, hi = POISON_READ
    if (read_off >> 13) != (lo >> 13):
        return True
    return all(not (lo <= cell_ref16(read_off, i) <= hi) for i in range(read_words))


def simulate3(words, seed, read_off, read_words):
    """the model-side prediction of one agenda row, in the device's currency:
    the IEEE and RAW mirror words of the read span + the model's write set
    (register writes + cell stores, taken by memory diff AFTER the probe
    segment — no access hook: the hook sits below the rig's memory map and
    would desugar the preamble's aliased loads) + a refusal note when the
    core abstains."""
    dspref = ref_model()
    m = dspref.Machine()
    m.regs = list(seed)
    for i, v in enumerate(seed):
        m.mem[0xA000 + i] = v          # DPC window the rig preamble loads
    prog = RIG_PREAMBLE + list(words)
    prog += LEGACY_POST if (read_off >> 13) == 0 else bank_post(read_off, read_words)
    refused = None
    stores = []
    i = 0
    snap = reg0 = None
    probe_end = len(RIG_PREAMBLE) + len(words)
    try:
        while i < len(prog):
            n = prog[i] & 0x1F or 1
            if i == len(RIG_PREAMBLE):          # snapshot at the probe boundary
                snap, reg0 = dict(m.mem.items()), list(m.regs)
            m.run(prog[i:i + n])
            i += n
            if i == probe_end:
                stores = _mem_diff(m, snap, reg0)
    except (ValueError, IndexError) as exc:      # undecodable / newton / walk derails
        refused = str(exc)
        if snap is not None:
            stores = _mem_diff(m, snap, reg0)
    base = (0x0010 + (read_off & 0xFFF) - 0x10) if (read_off >> 13) == 0 else 0x0010
    vals = [dspref.quant(m.mem[base + k]) for k in range(read_words)]
    return {"ieee": [f32_to_u32(v) for v in vals],
            "raw": [raw_encode(v) for v in vals],
            "regs": [dspref.quant(v) for v in m.regs],
            "stores": stores,
            "refused": refused}


def _mem_diff(m, snap, reg0):
    """the model write set after a probe segment: register writes (indices
    0..7, mirrored as regfile cells 0x0..0x7) + cell stores (the model's
    nonzero-word view, minus the seed/DPC preload window). A store of exactly
    0.0 is invisible in the model's flat memory (as on the rig's mirror)."""
    out = [[i, float(m.regs[i])] for i in range(8)
           if abs(m.regs[i] - reg0[i]) > 1e-12]
    out += [[int(a), float(v)]
            for a, v in m.mem.items() if not (0xA000 <= a < 0xA008)
            and (a not in snap or abs(v - snap[a]) > 1e-12)]
    return out


def model_write_banks(sim):
    return {((a >> 13) & 7) for a, _ in sim["stores"]}


def pin_transfers(words, letters, cell_base=CELL_WINDOW):
    """rig safety law: drive every measured plain-access transfer's reference
    field to a seeded sentinel cell (the design's 'fields driven by sentinels'),
    so a probe never stores into hardware banks. Plain-access words are the
    measured FE modes AND the mode-0 STORE shape (the 0xf000-style st r7
    word: mode field 0, R >= 8 — the model executes it as a cell store;
    other low-mode words are ALU/MAC operands, untouched).
    Returns (words, pin log)."""
    out = list(words)
    body = out[1:]
    log = []
    data = [i for i, ch in enumerate(letters) if ch in DATA_LETTERS]
    for i, ch in enumerate(letters):
        if ch not in ("T", "S") or i + 1 >= len(out):
            continue
        w = out[i + 1]
        mode = (w >> 4) & 0xFF
        if mode == 0x00 and w >> 12 >= 8:
            # the model law for the mode-0 STORE word: the word IS the cell
            # address (no Y reference): pin the whole word to a sentinel cell
            out[i + 1] = cell_base + (len(log) % 4)
            log.append({"t_word": i, "mode0_store": hex(w),
                        "cell": hex(out[i + 1])})
            continue
        if mode not in FE_MODES:
            continue
        slot = (w & 15) >> 1
        cell = cell_base + (len(log) % 4)
        if 1 <= slot <= len(body) and letters[slot - 1] in DATA_LETTERS:
            out[slot] = cell
            log.append({"t_word": i, "ref_slot": slot, "cell": hex(cell)})
        elif data:
            j = data[0]
            out[j + 1] = cell
            out[i + 1] = (w & ~0xF) | (2 * (j + 1))
            log.append({"t_word": i, "ref_slot": j + 1, "cell": hex(cell),
                        "y_set": 2 * (j + 1)})
        else:
            log.append({"t_word": i, "ref_slot": slot, "cell": None})
    return out, log


def fitted_body(key, endpoint="min", sentinels=(3, 1, 2)):
    """the layout-DB fitted words of a (class, body-length) variant: const
    fields pinned; var fields at a fitted-interval endpoint; register-index
    fields (d/x/y) driven to the sentinel registers when the fitted interval
    admits them (design #10: fields driven by sentinels)."""
    ent = layouts()[key]
    out = []
    for w in ent["words"]:
        val = 0
        for f in w["fields"]:
            width = f["hi"] - f["lo"] + 1
            mask = ((1 << width) - 1) << f["lo"]
            if f.get("var"):
                if f["name"] in ("d", "x", "y") and f["lo"] == 0 and width == 4:
                    sent = sentinels["dxy".index(f["name"])]
                    v = sent if f["min"] <= sent <= f["max"] else f["min"]
                else:
                    v = f["min"] if endpoint == "min" else f["max"]
            else:
                v = f.get("const", 0)
            val |= (int(v) << f["lo"]) & mask
        out.append(val)
    return out


LAYOUTS3 = ROOT / "docs" / "kernels" / "inferred_layouts.json"
ISA_JSON3 = ROOT.parent / "roland-plugout-reveng" / "asm" / "isa.json"


def inferred_variants():
    """the 202 mask-promoted (class, body-length) variants of asm/isa.json."""
    raw = json.load(open(ISA_JSON3))
    out = sorted((int(n, 16), L)
                 for n, c in raw["classes"].items()
                 if isinstance(c, dict) and c.get("status") == "inferred"
                 for L in (c.get("body_lengths") or []))
    return out


def mac_inferred_variants():
    """the 30 MAC variants with syntax (isa.json mac instruction, status inferred)."""
    raw = json.load(open(ISA_JSON3))
    return [v for v in raw["instructions"][4]["variants"] if v.get("status") == "inferred"]


_assembler = None


def reveng_assembler():
    """reveng's asm.Assembler, lazily (the blessed encoding path)."""
    global _assembler
    if _assembler is None:
        RPR = ROOT.parent / "roland-plugout-reveng"
        sys.path.insert(0, str(RPR / "asm"))
        import asm
        _assembler = asm.Assembler(allow_inferred=True)
    return _assembler


def asm_words(text):
    """one instruction's words from the blessed assembler (None when rejected)."""
    r = reveng_assembler().assemble(text)
    return list(r.words) if r.ok and r.words else None


def mid_dump(n=3, window=DUMP_WINDOW):
    """the v2 F3 pin law, widened: a mid-program store dump of registers
    (0, 3, 5, 7 prefixes) into the bank-0 dump window (no 0x79x clobber law)."""
    regs = [0, 3, 5, 7][:n]
    return [w for q in ((8 + r, window + i) for i, r in enumerate(regs))
            for w in (0x0C03, (q[0] << 12) | 0x0FE0, q[1])]


def sentinel_load(reg, value):
    """a non-grid sentinel register load: `mov rN, #imm16` (the RAW16 immediate
    is the encodable non-grid value)."""
    w = asm_words(f"mov r{reg}, #{value}")
    return w


def b1_rows_v3():
    """the 77 B1 (class, slot) rows of the v1 report (the #9 agenda base)."""
    rep = json.load(open(REPORT))
    ent_by_class = {e["class"]: e for e in json.load(open(PROBES))}
    out = []
    for cls, row in sorted(rep["ab_verdicts"].items()):
        for slot in sorted(row["slots"], key=lambda s: int(s[4:])):
            out.append((cls, int(slot[4:]), ent_by_class[cls]["len"]))
    return out


_agenda3_cache = None


def agenda3():
    """the v3 agenda, in design §3 order: controls -> #1 -> #10 -> #2/#3/#4/#5/
    #9/#11 -> #8 -> #7 -> mid decay control -> #10 tail -> #6 ff71 LAST
    (campaign-terminating). Every row carries its pre-registered expectation."""
    global _agenda3_cache
    if _agenda3_cache is None:
        _agenda3_cache = _agenda3_build()
    return _agenda3_cache


def layouts():
    """the fitted layout DB (docs/kernels/inferred_layouts.json), cached."""
    global _layouts
    if _layouts is None:
        _layouts = json.load(open(LAYOUTS3))
    return _layouts


_layouts = None


def _agenda3_build():
    probes = []
    all_seeds = seeds()
    blocked = []

    def add(pid, battery, words, read_off, read_words, si, role,
            model_expect, pins=None):
        ok, why = stage_words(words, read_off, read_words)
        if not ok:
            raise AssertionError(f"{pid}: stage law violated: {why}")
        if not read_off_clean(read_off, read_words):
            raise AssertionError(f"{pid}: reads the quarantined E0E0 poison window")
        sim = simulate3(words, all_seeds[si], read_off, read_words)
        meta = {"expectation": V3_EXPECT[battery], "battery_expect_q": V3_EXPECT[battery],
                "model_role": role, "model_expect": model_expect, "pins": pins or {}}
        row = {"id": pid, "battery": battery, "seed": si, "words": list(words),
               "read_off": read_off, "read_words": read_words,
               "expected": sim, "meta": meta}
        banks = model_write_banks(sim)
        if banks & set(HW_STORE_BANKS) and not sim["refused"]:
            row["blocked"] = f"BLOCKED:hw-store-target {sorted(banks)}"
            blocked.append(pid)
        probes.append(row)
        return sim

    def ctl(tag, si):
        add(f"v3/ctl/{tag}/s{si}", "ctl", CTRL_WORDS, 0x10, 8, si, "predict", "match",
            {"law": "r3 = r0 + r1, bit-exact",
             "want": all_seeds[si][0] + all_seeds[si][1]})

    # ---- session-start decay controls (design §1.1: 12-seed bit-exactness)
    for si in range(NSEED):
        ctl("start", si)

    # ---- battery #1: shadow registers — load/store sweeps on a seeded DRAM
    # window; the NO-SHADOW model is the recorded baseline, pre-registered to
    # FAIL at indices 5/7 (never asserted true)
    load_x = lambda reg, cell: [0x0C03, (reg << 12) | 0x0FE0, cell]
    store_x = lambda reg, cell: [0x0C03, ((8 + reg) << 12) | 0x0FE0, cell]
    load_sets = [[], [7], [5], [1, 5], [5, 7], [1, 5, 7], [3, 5, 7], [1, 3, 5, 7]]
    store_sets = [[], [5], [7], [5, 7], [3, 5, 7], [1, 3, 5, 7]]
    mix_sets = [([1, 5], [5, 7]), ([5, 7], [7, 5]), ([1, 3], [5, 7])]
    for k, targets in enumerate(load_sets):
        prog = SEED_PREAMBLE + [w for t, c in zip(targets, range(len(targets)))
                                for w in load_x(t, CELL_WINDOW + c)]
        for si in range(NSEED):
            for off in (0x10, CELL_WINDOW):
                add(f"v3/1/load{k}/s{si}/r{off:03x}", "1", prog, off, 8, si,
                    "predict" if not targets else "baseline",
                    "match" if not targets else "fail",
                    {"sweep": "load", "count": k, "targets": targets,
                     "fail_indices": [5, 7] if targets else [],
                     "shadow_law": "device r5/r7 = load-result chain (RAW lane); "
                                   "ld r7 fills BOTH readback positions"})
    for k, sources in enumerate(store_sets):
        prog = SEED_PREAMBLE + [w for s, c in zip(sources, range(len(sources)))
                                for w in store_x(s, CELL_WINDOW + c)]
        for si in range(NSEED):
            for off in (0x10, CELL_WINDOW):
                add(f"v3/1/store{k}/s{si}/r{off:03x}", "1", prog, off, 8, si,
                    "predict" if not sources else "baseline",
                    "match" if not sources else "fail",
                    {"sweep": "store", "count": k, "sources": sources,
                     "fail_indices": [5, 7] if sources else [],
                     "clobber_window": CELL_WINDOW,
                     "store_law": "store probes read (1st,3rd)-from-last; the "
                                  "0x079x window clobbers its source register"})
    for k, (targets, sources) in enumerate(mix_sets):
        prog = (SEED_PREAMBLE
                + [w for t, c in zip(targets, range(len(targets)))
                   for w in load_x(t, CELL_WINDOW + c)]
                + [w for s, c in zip(sources, range(len(sources)))
                   for w in store_x(s, CELL_WINDOW + 4 + c)])
        for si in range(NSEED):
            for off in (0x10, CELL_WINDOW):
                add(f"v3/1/mix{k}/s{si}/r{off:03x}", "1", prog, off, 8, si,
                    "baseline", "fail",
                    {"sweep": "mix", "loads": targets, "stores": sources,
                     "fail_indices": [5, 7]})

    # ---- battery #10 (main): every inferred (class, len) variant at its fitted
    # layout, transfer references pinned to sentinel cells, register fields at
    # sentinels; variants with transfers ride a window-read twin (the store
    # targets are the evidence); the 27 thin (<4 instance) variants ride the
    # max-endpoint form in the tail (the predicted-divergence cluster)
    nwin = 0
    for cls, L in inferred_variants():
        key = f"0x{cls:03x}/len{L}"
        ins = [(cls << 5) | (L + 1)] + fitted_body(key)
        letters = ref_model().template(ins) or ""
        pinned, plog = pin_transfers(ins, letters)
        prog = SEED_PREAMBLE + pinned
        ent = layouts()[key]
        pins = {"layout": ent["layout"], "letters": letters, "endpoint": "min",
                "thin": ent.get("instances", 99) < 4, "transfers": plog,
                "sentinels": {"d": 3, "x": 1, "y": 2}}
        for si in range(NSEED):
            add(f"v3/10/{key}/s{si}", "10", prog, 0x10, 8, si, "predict", "match",
                dict(pins))
            if plog:
                nwin += 1
                add(f"v3/10/{key}/win/s{si}", "10", prog, CELL_WINDOW, 8, si,
                    "predict", "match", dict(pins, read="store targets"))

    # ---- battery #10 (cont.): the 30 MAC-inferred syntax variants + bic's
    # floor-instance form, assembled blessed, run in program context (design §2.10)
    for v in mac_inferred_variants():
        mn = v["mnemonic"]
        shows = v.get("shows") or ["D", "X", "Y"]
        ops_map = {"D": "r3", "X": "r1", "Y": "r2", "Z": "r5", "W": "r4"}
        words = None
        for coef in ("#1.0", "r0"):        # coef_imm (mode c1) vs coef (mode c0)
            ops = [coef if n == "C" else ops_map[n] for n in shows]
            words = asm_words(f"{mn} " + ", ".join(ops))
            if words:
                break
        assert words, f"mac variant {mn} does not assemble (syntax gap)"
        letters = ref_model().template(words) or ""
        pinned, plog = pin_transfers(list(words), letters)
        prog = SEED_PREAMBLE + pinned
        for si in range(NSEED):
            add(f"v3/10/mac_{mn}/s{si}", "10", prog, 0x10, 8, si,
                "predict", "match",
                {"layout": f"mac-syntax {mn} ({v.get('result', '')})",
                 "letters": letters, "endpoint": "syntax", "thin": False,
                 "transfers": plog, "sentinels": {"d": 3, "x": 1, "y": 2}})
    bic_words = collections.Counter(
        w for _, ins in (kv for vl in inst_index().values() for kv in vl)
        for w in ins[1:] if (w >> 12) >= 8 and (w >> 8) & 0xF == 14)
    for tag, words in (("floor_cat", [0x0A02, bic_words.most_common(1)[0][0]]) if bic_words
                       else (), ("asm_form", asm_words("bic r7, r1, r2"))):
        letters = ref_model().template(list(words)) or ""
        pinned, plog = pin_transfers(list(words), letters)
        prog = SEED_PREAMBLE + pinned
        for si in range(NSEED):
            add(f"v3/10/bic_{tag}/s{si}", "10", prog, 0x10, 8, si,
                "predict", "match",
                {"layout": f"bic floor form ({tag}: D>=8, e_family=1)",
                 "letters": letters, "endpoint": "syntax", "thin": False,
                 "transfers": plog, "sentinels": {"d": 3, "x": 1, "y": 2}})

    # ---- battery #2: the 0x1e0/len3 broadcast family (AAT) + mode boundary
    # forms + the 0x00fd 31-stream split family; the model's (inert) reading
    # is the recorded falsifiable baseline, the broadcast is the device claim
    for endpoint in ("min", "max"):
        form = [(0x1E0 << 5) | 4] + fitted_body("0x1e0/len3", endpoint)
        for si in range(NSEED):
            add(f"v3/2/aat_{endpoint}/s{si}", "2", form, 0x10, 8, si,
                "baseline", "fail",
                {"family": "0x1e0/len3(AAT)", "boundary": endpoint,
                 "device_claim": "all-register broadcast V(seed) (12/12 run-fit)"})
    for widx in (0, 1):
        for m in (1, 2, 3):
            body = fitted_body("0x1e0/len3")
            body[widx] = (body[widx] & ~0x30) | (m << 4)
            form = [(0x1E0 << 5) | 4] + body
            for si in range(NSEED):
                add(f"v3/2/mode_w{widx}_{m}/s{si}", "2", form, 0x10, 8, si,
                    "baseline", "fail",
                    {"family": "0x1e0/len3(AAT)", "boundary": f"mode_w{widx}_{m}"})
    for _, ins in catalog_instances(0x1E0, 4, limit=1):
        for si in range(NSEED):
            add(f"v3/2/cat_1e0_len3/s{si}", "2", list(ins), 0x10, 8, si,
                "baseline", "fail",
                {"family": "0x1e0/len3(AAT)", "boundary": "catalog instance"})
    for cls, L in STREAM_SPLIT_CLASSES:
        for seg, ins in catalog_instances(cls, L, limit=1):
            for si in range(NSEED):
                add(f"v3/2/fd_0x{cls:03x}_{L}/s{si}", "2", list(ins), 0x10, 8, si,
                    "baseline", "fail",
                    {"family": "0x00fd 31-stream split", "segment": seg,
                     "loader_walk": "the 0x00fd word: loader stream-split law"})

    # ---- battery #3: unitB_8f60 — the family with silicon-visible writes;
    # the word rides every body slot, registers AND a mid-program dump read;
    # the model write set (recorded) is expected to diverge from the device
    cls3, len3w = UNITB_REP[0] >> 5, UNITB_REP[0] & 0x1F
    for slot in range(1, len3w):
        for word, tag in ((0x8F60, "8f60"), (AB_PATTERN, "ab")):
            body = [0x0000] * (len3w - 1)
            body[slot - 1] = word
            prog = [UNITB_REP[0]] + body + mid_dump(3)
            for si in range(NSEED):
                add(f"v3/3/{tag}/slot{slot}/dump/s{si}", "3", prog, DUMP_WINDOW,
                    8, si, "baseline", "fail",
                    {"family": "unitB_8f60", "slot": slot, "word": hex(word),
                     "mid_dump": hex(DUMP_WINDOW),
                     "device_claim": "silicon-visible writes (the 'no visible "
                                     "effect' reading was REFUTED on MC-101)"})
                add(f"v3/3/{tag}/slot{slot}/regs/s{si}", "3", prog, 0x10, 8, si,
                    "baseline", "fail",
                    {"family": "unitB_8f60", "slot": slot, "word": hex(word)})

    # ---- battery #4: xfer mode-3 address law — the transfer's address carrier
    # (its reference slot word) swept; the model is inert on every row, the
    # device writes r0 = 0.0 (12/12, to be generalized)
    for tag, carrier in (("fitted", None), ("sentinel", CELL_WINDOW),
                         ("scratch", 0x0010), ("window_hi", 0x079F)):
        for rep, rtag in ((XFER_MODE3_REP, "0ff0"), (XFER_MODE1_REP, "0a80")):
            words = list(rep)
            if carrier is not None:
                words[1] = carrier              # the transfer's reference slot word
            for si in range(NSEED):
                add(f"v3/4/{rtag}_{tag}/s{si}", "4", words, 0x10, 8, si,
                    "baseline", "fail",
                    {"family": f"xfer_{rtag}", "addr_sweep": tag,
                     "carrier": hex(words[1]),
                     "device_claim": "r0 = 0.0 (generalizes the 12/12 observation)"})

    # ---- battery #5: x9by_c9b3 — the over/under-predicted write family:
    # every catalog instance (transfers pinned), registers + sentinel-window
    # reads; verdict = set-difference against the recorded model write set
    for cls, L in X9BY_CLASSES:
        for n, (seg, ins) in enumerate(catalog_instances(cls, L, limit=2)):
            letters = ref_model().template(list(ins)) or ""
            pinned, plog = pin_transfers(list(ins), letters)
            for si in range(NSEED):
                add(f"v3/5/0x{cls:03x}_{L}_{n}/regs/s{si}", "5", pinned, 0x10, 8, si,
                    "baseline", "fail",
                    {"family": "x9by_c9b3", "segment": seg,
                     "sentinel_window": hex(CELL_WINDOW), "transfers": plog})
                add(f"v3/5/0x{cls:03x}_{L}_{n}/win/s{si}", "5", pinned, CELL_WINDOW,
                    8, si, "baseline", "fail",
                    {"family": "x9by_c9b3", "segment": seg,
                     "sentinel_window": hex(CELL_WINDOW), "transfers": plog})

    # ---- battery #9: B1 f1 r0 side-write — sentinels in r1/r3 (mov #imm16),
    # the f1 pattern at each B1 unit slot, mid-program dump + register reads.
    # Long classes shed dump registers, then sentinels (the 32-word cap)
    for cls, slot, clen in b1_rows_v3():
        hdr = (int(cls, 16) << 5) | clen
        body = [0x0000] * (clen - 1)
        body[slot - 1] = AB_PATTERN
        sent = [(1, 1.3), (3, -2.7)]
        for nreg in (4, 3, 2):
            for nsent in (2, 1, 0):
                movs = [w for r, v in sent[:nsent] for w in (sentinel_load(r, v) or [])]
                prog = movs + [hdr] + body + mid_dump(nreg)
                if len(prog) <= STAGE_CAP:
                    break
            if len(prog) <= STAGE_CAP:
                break
        assert len(prog) <= STAGE_CAP, f"{cls}/slot{slot}: no shape fits the cap"
        sentinels = {f"r{r}": v for r, v in sent[:nsent]}
        for si in range(NSEED):
            add(f"v3/9/{cls}/slot{slot}/dump/s{si}", "9", prog, DUMP_WINDOW, 8, si,
                "baseline", "fail",
                {"family": "B1 f1", "class": cls, "slot": slot,
                 "sentinels": sentinels, "mid_dump": hex(DUMP_WINDOW),
                 "b_law_control": cls == "0x450",
                 "b_law_device": abs(-2.69921875) + 1.2998046875,
                 "model_baseline": "r3 = r3 + r1 (unit A); r0 NOT written"})
            add(f"v3/9/{cls}/slot{slot}/regs/s{si}", "9", prog, 0x10, 8, si,
                "baseline", "fail",
                {"family": "B1 f1", "class": cls, "slot": slot,
                 "sentinels": sentinels, "b_law_control": cls == "0x450"})

    # ---- battery #11: 0x001F stream terminator at positions 0..3 of a
    # sentinel consumer; postamble staged in every row — if the readback is
    # the consumer's answer, the interpreter CONTINUED; zeros = it STOPPED
    for pos in range(4):
        words = [0x0A02, AB_PATTERN]
        words.insert(pos, 0x001F)
        prog = words + mid_dump(3)
        for si in range(NSEED):
            for off, tag in ((DUMP_WINDOW, "dump"), (0x10, "regs")):
                add(f"v3/11/pos{pos}/{tag}/s{si}", "11", prog, off, 8, si,
                    "baseline", "refused",
                    {"position": pos, "postamble_present": True,
                     "model_walk": "0x001F = class 0x000 / len 31: no class-0 "
                                   "template -> the core walk derails; the model "
                                   "abstains (recorded baseline)"})

    # ---- battery #8: newton register form d0..d7 — the blessed encodable
    # form (the model's pair write (d, d+1 mod 8) = the recorded S1/S8-style
    # baseline, pre-registered to FAIL) + the v1 rig header form (the model
    # refuses: no class-0 template); MC-101 prediction: INERT for all d
    for d in range(8):
        blessed = asm_words(f"newton r{d}, r0") or [0x0902, (d << 12) | 0x0080]
        rig = [0x0002, (d << 12) | 0x0080]
        for si in range(NSEED):
            add(f"v3/8/d{d}/enc/s{si}", "8", blessed, 0x10, 8, si,
                "baseline", "fail",
                {"d": d, "form": "encodable (class 0x048 len 2)",
                 "model_writes": f"pair (d{d}, d{(d + 1) % 8}) + X=r0 when r0 "
                                 "is not a newton fixed point (model law); "
                                 + ("d7: the model is inert on all 12 seeds"
                                    if d == 7 else ""),
                 "baseline_hypothesis": f"pair writes at d{d}, d{(d + 1) % 8} "
                                        f"(the model; S1/S8 law)",
                 "predicted_silicon": "INERT for all d (register form); any "
                                      "write = S1-RE-DIVERGENCE evidence"})
            add(f"v3/8/d{d}/rig/s{si}", "8", rig, 0x10, 8, si,
                "baseline", "refused",
                {"d": d, "form": "v1 rig header (class 0x000 len 2, runs on silicon)",
                 "predicted_silicon": "INERT for all d (register form)"})
    for tag, words in (("y1_enc", asm_words("newton r7, r1") or [0x0902, 0x7081]),
                       ("y1_rig", [0x0002, 0x7081])):
        for si in range(NSEED):
            add(f"v3/8/0x7081/{tag}/s{si}", "8", words, 0x10, 8, si,
                "baseline", "fail" if tag.endswith("enc") else "refused",
                {"instance": "0x7081 (y = 1)", "form": tag})

    # ---- battery #7: E-cell (E-bank) write law — the current model write set
    # is pre-registered as the thing expected to FAIL; success = 12-seed data
    # separating the true law. Band cells + the design's thru-forms
    ecell_forms = []
    for n, (seg, ins) in enumerate(catalog_instances(0x050, 3, limit=2)):
        ecell_forms.append((f"cat3_{n}", list(ins)))
    ecell_forms += [("thru_8e93", [0x0A02, 0x8E93]), ("thru_8ee0", [0x0A02, 0x8EE0])]
    for cell in ECELL_BAND_CELLS:
        ecell_forms.append((f"sweep_{cell:04x}", [0x0A03, 0x9FE0, cell]))
    for tag, words in ecell_forms:
        for si in range(NSEED):
            add(f"v3/7/{tag}/regs/s{si}", "7", words, 0x10, 8, si,
                "baseline", "fail",
                {"family": "E-cell 0x050", "form": tag,
                 "bank_read": "0xEE00 (bank 7 off 0xE00 band; E0E0 quarantined)"})
            add(f"v3/7/{tag}/e7/s{si}", "7", words, 0xEE00, 8, si,
                "baseline", "fail",
                {"family": "E-cell 0x050", "form": tag, "bank_read": "0xEE00"})

    # ---- mid-agenda decay control (design §3)
    for si in range(NSEED):
        ctl("mid", si)

    # ---- battery #10 tail: the thin (<4-instance) variants at the max
    # endpoint of their fitted intervals — the predicted-divergence cluster
    for cls, L in inferred_variants():
        key = f"0x{cls:03x}/len{L}"
        ent = layouts()[key]
        if ent.get("instances", 99) >= 4:
            continue
        ins = [(cls << 5) | (L + 1)] + fitted_body(key, "max")
        letters = ref_model().template(ins) or ""
        pinned, plog = pin_transfers(ins, letters)
        prog = SEED_PREAMBLE + pinned
        for si in range(NSEED):
            add(f"v3/10/{key}/max/s{si}", "10", prog, 0x10, 8, si,
                "predict", "match",
                {"layout": ent["layout"], "letters": letters, "endpoint": "max",
                 "thin": True, "transfers": plog, "cluster": "predicted divergence",
                 "sentinels": {"d": 3, "x": 1, "y": 2}})

    # ---- battery #6 LAST: 11 in-slot non-poison controls (the row shape
    # measured 11x safe), then the ff71 row, agenda-LAST, campaign-terminating
    for si in range(NSEED - 1):
        add(f"v3/6/control/s{si}", "6", FF71_CONTROL_WORDS, FF71_READ_OFF, 8, si,
            "baseline", "fail",
            {"role": "in-slot non-poison control (row shape measured 11x)",
             "words": "0a02 8f60 (v1-proven safe)"})
    probes.append({
        "id": f"v3/6/ff71/s{NSEED - 1}", "battery": "6", "seed": NSEED - 1,
        "words": list(FF71_WORDS), "read_off": FF71_READ_OFF, "read_words": 8,
        "expected": simulate3(FF71_WORDS, all_seeds[NSEED - 1], FF71_READ_OFF, 8),
        "terminus": True,
        "meta": {"expectation": V3_EXPECT["6"], "battery_expect_q": V3_EXPECT["6"],
                 "model_role": "baseline", "model_expect": "raw",
                 "pins": {"poison_law": "0a02 ff71 mutes the DPC4 preload path "
                                         "for the whole boot (VERIFIED x2, "
                                         "2026-12-10); every later probe reads "
                                         "zeros = the row COMPLETED; power-cycle "
                                         "resumes",
                          "campaign": "TERMINATES after this row",
                          "promotion": "none (answer recorded raw)"}}})
    if blocked:
        print(f"BLOCKED rows at build ({len(blocked)}): "
              f"{', '.join(sorted(blocked)[:8])}", file=sys.stderr)
    return probes


def run3(pk, journal_path, only=None, skip=()):
    done = journal_done(journal_path)
    probes = [p for p in agenda3()
              if p["id"] not in done and p["id"] not in set(skip)
              and (not only or p["battery"] in only.split(","))]
    jf = open(journal_path, "a")
    blocked = [p for p in probes if p.get("blocked")]
    if blocked:
        # rig safety law: the generator marked these rows BLOCKED (the model's
        # store set reaches a hardware bank); the runner REFUSES to run them —
        # journalized loud, never silent, and the campaign continues
        for p in blocked:
            jf.write(json.dumps({"id": p["id"], "status": "blocked",
                                 "why": p["blocked"], "ts": time.time()}) + "\n")
        jf.flush()
        print(f"BLOCKED v3 rows ({len(blocked)}) NOT RUN (rig law: "
              f"{blocked[0]['blocked']}): "
              f"{', '.join(p['id'] for p in blocked[:8])}", file=sys.stderr)
        probes = [p for p in probes if not p.get("blocked")]
    try:                                    # cold-boot law: absorb the one-shot init
        pk.run_words([0x0001])
    except Exception:
        pass
    by_seed = {}
    for p in probes:
        by_seed.setdefault(p["seed"], []).append(p)
    all_seeds = seeds()
    ran = 0
    for si in sorted(by_seed):
        pk.set_regs(all_seeds[si])
        for p in by_seed[si]:
            if p.get("regs") and p["regs"] != all_seeds[si]:
                pk.set_regs(p["regs"])       # probe-specific preload
            try:
                out = pk.run_words(p["words"], p["read_off"], p["read_words"])
            except Exception as exc:        # crash-pause, same law as v1/v2
                jf.write(json.dumps({"id": p["id"], "status": "crash",
                                     "err": str(exc), "ts": time.time()}) + "\n")
                jf.flush()
                print(f"CRASH-PAUSED at probe {p['id']}: {exc}", file=sys.stderr)
                return 3
            jf.write(json.dumps({"id": p["id"], "status": "done",
                                 "seed": all_seeds[si],
                                 "out": [[b_i, b_r] for b_i, b_r in out],
                                 "ts": time.time()}) + "\n")
            jf.flush()
            ran += 1
            if all(b_i == 0 and b_r == 0 for b_i, b_r in out):
                # rig decay law (design §1.1): an all-zero read arms an immediate
                # 12-seed bit-exactness check; a failing check = STOP for power-cycle
                # BENCH-DIRECTED 2026-12-10 (bench trip #3, stop at probe 148):
                # the control runs on a FRESH seed poke. Register-writing
                # batteries (#10) legally clobber r0/r1 mid-seed, so a
                # post-drift control is structurally false-positive (measured:
                # control r3 = -0.25 = drift, fresh-poke control = -1.0 exact).
                # A dead rig answers zeros after the fresh poke -> STOP stands.
                pk.set_regs(all_seeds[si])
                try:
                    ctl = pk.run_words(CTRL_WORDS, 0x10, 8)
                except Exception as exc:
                    jf.write(json.dumps({"id": f"ctl/decay@{p['id']}",
                                         "status": "crash", "err": str(exc),
                                         "ts": time.time()}) + "\n")
                    jf.flush()
                    print(f"CRASH-PAUSED at decay check for {p['id']}: {exc}",
                          file=sys.stderr)
                    return 3
                v = _f32(ctl[3][0])
                if abs(v - (all_seeds[si][0] + all_seeds[si][1])) > 1e-9:
                    jf.write(json.dumps({"id": f"ctl/decay@{p['id']}",
                                         "status": "decay", "r3": v,
                                         "want": all_seeds[si][0] + all_seeds[si][1],
                                         "ts": time.time()}) + "\n")
                    jf.flush()
                    print(f"RIG DECAY at probe {p['id']}: control r3 = {v}, "
                          f"want bit-exact sum — STOP, human power-cycle required",
                          file=sys.stderr)
                    return 3
                jf.write(json.dumps({"id": f"ctl/decay@{p['id']}",
                                     "status": "checked", "ts": time.time()}) + "\n")
            if p.get("terminus"):
                print(f"{ran} v3 probes recorded; ff71 row complete: CAMPAIGN "
                      f"TERMINATED (design §2.6: agenda-last, campaign-terminating)",
                      flush=True)
                return 0
        print(f"seed {si}: {ran} v3 probes recorded", flush=True)
    return 0


def report3(journal_path, out_path):
    rows = {}
    for line in journal_path.read_text().splitlines():
        rec = json.loads(line)
        rows[rec["id"]] = rec
    batteries = collections.defaultdict(lambda: collections.defaultdict(list))
    for p in agenda3():
        rec = rows.get(p["id"])
        if not rec:
            continue
        key = "/".join(p["id"].split("/")[1:-1])
        exp = p["expected"]
        obs_i = [w[0] for w in rec["out"]]
        obs_r = [w[1] for w in rec["out"]]
        if exp.get("refused"):
            v = "model-refused"
        else:
            v = ("match" if obs_i == exp["ieee"][:len(obs_i)]
                 and obs_r == exp["raw"][:len(obs_r)] else
                 "match-ieee" if obs_i == exp["ieee"][:len(obs_i)] else "mismatch")
        batteries[p["battery"]][key].append({"seed": rec["seed"], "verdict": v,
                                             "obs": obs_i, "obs_raw": obs_r})
    summary = {}
    for bat, keys in batteries.items():
        summary[bat] = {}
        for key, rws in keys.items():
            vs = [r["verdict"] for r in rws]
            tag = ("match" if all(x == "match" for x in vs) else
                   "match-ieee" if all(x in ("match", "match-ieee") for x in vs) else
                   "mismatch" if any(x == "mismatch" for x in vs) else vs[0])
            summary[bat][key] = {"verdict": tag, "n": len(rws), "raw": rws}
    meta = {p["battery"]: p["meta"] for p in agenda3()}
    out_path.write_text(json.dumps({"v3_verdicts": summary,
                                    "pre_registered": meta}, indent=1) + "\n")
    counts = collections.Counter(r["verdict"] for b in summary.values()
                                 for r in b.values())
    print(f"v3 report: {len(summary)} batteries, {sum(len(b) for b in summary.values())} "
          f"probe sets {dict(counts)} -> {out_path}")
    return 0


class FakeProbe3:
    """--selftest3 transport: serves each row's recorded prediction in BOTH
    lanes (so every row classifies `match`), serves the bit-exact decay-control
    answer for the runner's all-zero-read check, and rigs mismatches on
    request. run3 passes positional words, so the fake rides Fake3Adapter."""
    def __init__(self, ag, crash_after=None, nudge=None):
        self.exp = {p["id"]: p["expected"] for p in ag}
        self.n = 0
        self.crash_after = crash_after
        self.nudge = nudge            # row-id substring whose IEEE word is perturbed
        self._cur = None
        self.regs = [0.0] * 8

    def set_regs(self, regs):
        self.regs = list(regs)

    def serve(self, pid):
        self._cur = pid

    def run_words(self, words, read_off=0x10, read_words=8):
        self.n += 1
        if self.crash_after is not None and self.n > self.crash_after:
            raise TimeoutError("simulated device hang")
        if self._cur == "ctl/decay":      # the runner's decay check: bit-exact
            # answer = the control row's FULL model prediction (seeded regs,
            # r3 = r0 + r1), so a real ctl row served this id scores match too
            regs = [ref_model().quant(v) for v in self.regs]
            regs[3] = ref_model().quant(self.regs[0] + self.regs[1])
            return [(f32_to_u32(regs[i]), raw_encode(regs[i]))
                    for i in range(read_words)]
        e = self.exp[self._cur]
        if e.get("refused"):
            return [(0, 0)] * read_words     # the model abstains: the rig reads zeros
        ieee, raw = list(e["ieee"]), list(e["raw"])
        if self.nudge and self.nudge in self._cur:
            ieee[0] ^= 0x00000001
        return list(zip(ieee, raw))


class Fake3Adapter:
    """run3's loop calls run_words(words, off, n); this adapter resolves each
    call to the agenda row that owns the signature, mirroring run3's filter +
    seed-major iteration exactly (v2 adapter law). An exhausted signature queue
    is the runner's decay check (the control words run again as an all-zero
    response probe): it maps to the synthetic `ctl/decay` id."""
    def __init__(self, ag, fake, journal_path=None, only=None, skip=()):
        done = journal_done(journal_path) if journal_path else set()
        probes = [p for p in ag
                  if p["id"] not in done and p["id"] not in set(skip)
                  and (not only or p["battery"] in only.split(","))]
        self.queue = collections.defaultdict(list)
        by_seed = {}
        for p in probes:
            by_seed.setdefault(p["seed"], []).append(p)
        for si in sorted(by_seed):
            for p in by_seed[si]:
                self.queue[(tuple(p["words"]), p["read_off"],
                            p["read_words"])].append((p["id"], si))
        self.fake = fake
        self.cur = None

    def set_regs(self, regs):
        self.cur = tuple(regs)
        self.fake.set_regs(regs)

    def run_words(self, words, read_off=0x10, read_words=8):
        q = self.queue[(tuple(words), read_off, read_words)]
        # pop the front row that belongs to the CURRENT seed (run3 iterates
        # seed-major); a queue with only later seeds' rows = the runner's
        # decay check, served as the synthetic ctl/decay id
        for k, (_pid, si) in enumerate(q):
            if self.cur is not None and si == seed_index(self.cur):
                q.pop(k)
                self.fake.serve(_pid)
                break
        else:
            self.fake.serve("ctl/decay")
        return self.fake.run_words(words, read_off, read_words)


_seed_keys = None


def seed_index(regs):
    global _seed_keys
    if _seed_keys is None:
        _seed_keys = {tuple(s): i for i, s in enumerate(seeds())}
    return _seed_keys.get(tuple(regs))


def selftest3(tmp):
    """offline certification of the v3 agenda: every row decodes, stages,
    predicts and scores; the design-pinned model predictions are asserted
    where the design pins them (#8 pair-write baseline, #4 inert, #10 layout
    decode, #2 inert baseline) and RECORDED as falsifiable where the design
    pre-registers a model FAIL (#1 shadow 5/7, #3/#5/#7 write sets, #9,
    #11, #6). Green = the agenda may drive the bench."""
    ag = agenda3()
    ids = [p["id"] for p in ag]
    assert len(ids) == len(set(ids)), "agenda3 row ids must be unique"
    by_bat = collections.Counter(p["battery"] for p in ag)
    print("v3 agenda: {} rows; per battery: ".format(len(ag))
          + " ".join(f"#{b}={by_bat[b]}" for b in sorted(by_bat, key=str)))

    # determinism: a rebuild yields identical rows
    global _agenda3_cache
    _agenda3_cache = None
    ag2 = agenda3()
    assert [p["id"] for p in ag2] == ids, "agenda3 must be deterministic in order"
    assert [p["words"] for p in ag2] == [p["words"] for p in ag]
    assert [p["expected"] for p in ag2] == [p["expected"] for p in ag]

    # staging / quarantine / expectation laws on every row
    trunc = sum(1 for p in ag if not stage_words(p["words"], p["read_off"],
                                                 p["read_words"])[0])
    assert trunc == 0, f"{trunc} truncation-law violations"
    for p in ag:
        assert p["id"].startswith("v3/"), p["id"]
        assert read_off_clean(p["read_off"], p["read_words"]), p["id"]
        for k in ("expectation", "battery_expect_q", "model_role",
                  "model_expect", "pins"):
            assert k in p["meta"], (p["id"], k)
        assert p["meta"]["model_role"] in ("predict", "baseline"), p["id"]
        assert p["meta"]["model_expect"] in ("match", "fail", "refused",
                                             "raw"), p["id"]
        assert set(p["expected"]) >= {"ieee", "raw", "regs", "stores", "refused"}
    blocked = [p for p in ag if p.get("blocked")]
    print(f"stage law: 0 truncation violations (max staged "
          f"{max(len(p['words']) for p in ag)} words); BLOCKED rows: "
          f"{len(blocked)} {sorted({p['blocked'] for p in blocked})}")

    all_seeds = seeds()
    q = ref_model().quant

    def rows(bat):
        return [p for p in ag if p["battery"] == bat]

    def model_reg_writes(p):
        s = all_seeds[p["seed"]]
        return [i for i in range(8) if abs(p["expected"]["regs"][i] - q(s[i])) > 1e-12]

    # ---- controls: the model pins bit-exact r3 = r0 + r1
    for p in rows("ctl"):
        s = all_seeds[p["seed"]]
        assert not p["expected"]["refused"], p["id"]
        assert p["expected"]["ieee"][3] == f32_to_u32(q(s[0] + s[1])), p["id"]
        assert p["meta"]["pins"]["law"].startswith("r3 = r0 + r1")

    # ---- #1: shadow law — rows touching {5,7} carry the model-FAIL pin at
    # indices 5/7 (recorded, never asserted true); the seed-only rows predict
    n_fail = 0
    for p in rows("1"):
        pins = p["meta"]["pins"]
        touched = set(pins.get("targets", [])) | set(pins.get("sources", [])) \
            | set(pins.get("loads", [])) | set(pins.get("stores", []))
        if touched & {5, 7}:
            assert p["meta"]["model_expect"] == "fail", p["id"]
            assert p["meta"]["model_role"] == "baseline", p["id"]
            assert pins["fail_indices"] == [5, 7], p["id"]
            n_fail += 1
        else:
            assert pins["fail_indices"] == [], p["id"]
            assert not p["expected"]["refused"], p["id"]
    assert n_fail, "battery #1 must carry shadow-baseline rows"

    # ---- #2: the model reads the 0x1e0 family as INERT: the recorded baseline
    # (the broadcast V(seed) is the device claim, not the model)
    fam = [p for p in rows("2")
           if p["meta"]["pins"].get("family", "").startswith("0x1e0")]
    assert fam, "battery #2 must carry the 0x1e0/len3 family"
    for p in fam:
        if not p["expected"]["refused"]:
            s = all_seeds[p["seed"]]
            assert all(abs(p["expected"]["regs"][i] - q(s[i])) < 1e-12
                       for i in range(8)), p["id"]

    # ---- #3/#5/#7/#9: model-FAIL baselines with the write set RECORDED per row
    for bat in ("3", "5", "7", "9"):
        for p in rows(bat):
            assert p["meta"]["model_role"] == "baseline", p["id"]
            assert p["meta"]["model_expect"] == "fail", p["id"]
            p["meta"]["pins"]["write_set_cells"] = sorted(a for a, _ in p["expected"]["stores"]
                                                           if a >= 8)
            p["meta"]["pins"]["write_set_regs"] = model_reg_writes(p)
        n_reg = sum(1 for p in rows(bat) if p["meta"]["pins"]["write_set_regs"])
        n_cell = sum(1 for p in rows(bat) if p["meta"]["pins"]["write_set_cells"])
        print(f"#{bat}: write set recorded on {len(rows(bat))} rows "
              f"({n_reg} rows with model register writes, {n_cell} with cell stores)")

    # ---- #9: the model's r0 is sentinel-INDEPENDENT (no r0 write: the bus-
    # residue r0 is a device-only observation); the 0x450 B-law row: the
    # model's unit-A law on the sentinels is the recorded baseline
    for p in rows("9"):
        assert 0 not in model_reg_writes(p), p["id"]
    bl = [p for p in rows("9") if p["meta"]["pins"].get("b_law_control")]
    assert bl, "the 0x450 B-law row must ride the #9 agenda"
    for p in bl:
        want = q(-2.69921875 + 1.2998046875)          # unit A on the sentinels
        assert abs(p["expected"]["regs"][3] - want) < 1e-12, (p["id"], want)

    # ---- #4: the model is inert on the mode-3 family (the design's battery;
    # device: r0 = 0.0); the mode-1 control family rides as a recorded
    # model-FAIL baseline (the model executes its own reading, not inert)
    for p in rows("4"):
        s = all_seeds[p["seed"]]
        if p["meta"]["pins"]["family"] == "xfer_0ff0":
            assert all(abs(p["expected"]["regs"][i] - q(s[i])) < 1e-12
                       for i in range(8)), p["id"]
        assert p["meta"]["model_expect"] == "fail"

    # ---- #6: exactly one ff71 row, agenda-LAST, with the 11 in-slot controls
    ff = [p for p in ag if p["words"] == FF71_WORDS]
    assert len(ff) == 1, ff
    assert ag[-1]["id"] == ff[0]["id"], "the ff71 row must be agenda-LAST"
    assert ff[0].get("terminus") and ff[0]["seed"] == NSEED - 1
    assert ff[0]["read_off"] == FF71_READ_OFF and ff[0]["read_words"] == 8
    assert len([p for p in rows("6") if p["words"] == FF71_CONTROL_WORDS]) == NSEED - 1
    assert "poison_law" in ff[0]["meta"]["pins"]

    # ---- #8: the encodable form's model write set is the pair (d, d+1 mod 8)
    # — the recorded S1/S8-style baseline, pre-registered to FAIL on silicon;
    # the rig-header form is a model refusal (no class-0 template)
    for d in range(8):
        enc = [p for p in rows("8") if p["meta"]["pins"].get("d") == d
               and p["meta"]["pins"]["form"].startswith("encodable")]
        rig = [p for p in rows("8") if p["meta"]["pins"].get("d") == d
               and p["meta"]["pins"]["form"].startswith("v1 rig")]
        assert len(enc) == NSEED and len(rig) == NSEED
        for p in enc:
            w = model_reg_writes(p)
            pair = {d, (d + 1) % 8}
            assert set(w) <= pair | {0}, (p["id"], d, w)
            p["meta"]["pins"]["model_writes_observed"] = w
        if d == 7:
            # the model's OWN newton d7 is inert on all 12 seeds (the recorded
            # baseline; silicon is pre-registered inert too: the discriminating
            # rows are d0..d6)
            assert all(not model_reg_writes(p) for p in enc), f"d{d}: not inert"
        else:
            assert any(set(p["meta"]["pins"]["model_writes_observed"]) >= pair
                       for p in enc), f"newton d{d}: no pair-write seed"
        for p in rig:
            assert p["expected"]["refused"], p["id"]
            assert p["meta"]["model_expect"] == "refused"

    # ---- #10: the golden path IS the core decoder: every fitted variant form
    # decodes and simulates (no refusal); pins carry letters/endpoint/thin
    n10 = sum(1 for p in rows("10"))
    n10thin = sum(1 for p in rows("10") if p["meta"]["pins"].get("thin"))
    ntr = sum(1 for p in rows("10") if p["meta"]["pins"].get("transfers"))
    assert n10, "battery #10 must produce rows"
    for p in rows("10"):
        assert p["meta"]["pins"].get("letters"), p["id"]
        assert not p["expected"]["refused"], (p["id"], p["expected"]["refused"])
        assert p["meta"]["pins"]["endpoint"] in ("min", "max", "syntax"), p["id"]
    print(f"#10: {n10} rows decoded+pinned (thin-cluster rows {n10thin}, "
          f"transfer rows {ntr})")

    # ---- #11: the model abstains (the 0x001F class-0/len-31 walk derails);
    # the abstention is the recorded baseline; the postamble rides every row
    for p in rows("11"):
        assert p["expected"]["refused"], p["id"]
        assert p["meta"]["model_expect"] == "refused"
        assert p["meta"]["pins"]["postamble_present"]
    assert {p["meta"]["pins"]["position"] for p in rows("11")} == {0, 1, 2, 3}

    # ---- agenda order law (design §3)
    order = [p["battery"] for p in ag]

    def first(bat):
        return min(i for i, b in enumerate(order) if b == bat)

    seq = ["ctl", "1", "10", "2", "3", "4", "5", "9", "11", "8", "7", "6"]
    assert [first(b) for b in seq] == sorted(first(b) for b in seq), \
        f"agenda order violates design §3: {[first(b) for b in seq]}"
    assert order[-1] == "6" and order.count("6") == NSEED, "battery #6 LAST"

    # ---- fake campaign: every row classifies match/model-refused; resume,
    # report, rigged mismatch, crash-pause, --skip, decay laws. BLOCKED rows
    # are journalized by the runner (loud) and NOT run, so `done` = rows - blocked.
    nb = len(blocked)
    jp = tmp / "journal3.jsonl"
    rc = run3(Fake3Adapter(ag, FakeProbe3(ag), jp), jp)
    assert rc == 0, rc
    assert len(journal_done(jp)) == len(ag) - nb, (len(journal_done(jp)), len(ag))
    recs = [json.loads(l) for l in jp.read_text().splitlines()]
    assert sum(1 for r in recs if r["status"] == "blocked") == nb, "BLOCKED rows journalized"
    assert run3(Fake3Adapter(ag, FakeProbe3(ag), jp), jp) == 0    # resume: no-ops
    assert len(journal_done(jp)) == len(ag) - nb
    rp = tmp / "report3.json"
    report3(jp, rp)
    data = json.load(open(rp))
    vs = [r["verdict"] for b in data["v3_verdicts"].values() for r in b.values()]
    assert vs and all(v in ("match", "model-refused") for v in vs), set(vs)
    assert set(data["v3_verdicts"]) == set(by_bat), data["v3_verdicts"].keys()
    assert data["pre_registered"], "the report carries the pre-registered expectations"

    # a rigged device (one row's IEEE lane perturbed) scores mismatch
    rig = [p for p in rows("10") if not p["expected"]["refused"]][0]
    jp2 = tmp / "journal3_rig.jsonl"
    run3(Fake3Adapter(ag, FakeProbe3(ag, nudge=rig["id"]), jp2), jp2)
    rp2 = tmp / "report3_rig.json"
    report3(jp2, rp2)
    d2 = json.load(open(rp2))
    tags = [r["verdict"] for b in d2["v3_verdicts"].values() for r in b.values()]
    assert "mismatch" in tags, tags[:4]

    # crash-pause on the v3 agenda, then resume completes it
    cp = tmp / "journal3_crash.jsonl"
    assert run3(Fake3Adapter(ag, FakeProbe3(ag, crash_after=9), cp), cp) == 3
    recs = [json.loads(l) for l in cp.read_text().splitlines()]
    assert sum(1 for r in recs if r["status"] == "crash") == 1
    assert run3(Fake3Adapter(ag, FakeProbe3(ag), cp), cp) == 0
    assert len(journal_done(cp)) == len(ag) - nb

    # --skip honors the quarantine law
    sp = tmp / "journal3_skip.jsonl"
    skipped = f"v3/6/ff71/s{NSEED - 1}"
    assert run3(Fake3Adapter(ag, FakeProbe3(ag), sp, skip=(skipped,)), sp,
                skip=(skipped,)) == 0
    assert len(journal_done(sp)) == len(ag) - nb - 1, len(journal_done(sp))

    # decay law: an all-zero read arms the 12-seed bit-exactness check; a
    # device whose control read fails = STOP (exit 3) with a decay line
    dp = tmp / "journal3_decay.jsonl"

    class DeadDevice(Fake3Adapter):
        def run_words(self, words, read_off=0x10, read_words=8):
            self.fake.serve(None)
            return [(0, 0)] * read_words

    assert run3(DeadDevice(ag, FakeProbe3(ag), dp), dp) == 3
    recs = [json.loads(l) for l in dp.read_text().splitlines()]
    assert any(r["status"] == "decay" for r in recs), recs[-2:]

    print(f"selftest3: {len(ag)} rows / {len(by_bat)} batteries certified — "
          f"every row decodes/stages/predicts/scores, 0 truncation violations, "
          f"expectation metadata on every row, agenda order per design §3, ff71 "
          f"agenda-LAST (1 terminus + {NSEED - 1} controls), match/resume/"
          f"crash-pause/skip/decay laws exercised")
    return 0


# ---------------------------------------------------------------------------
# Probes v4 (design: docs/kernels/probes_v4_design.md, 2026-12-10, pre-bench)
#
# Batteries #1..#7 per design §2, agenda order §3 (controls -> #1 -> #3 -> #6
# -> #4 -> #5 -> #7 -> #2 -> POISON-GROUP TAIL -> controls end, ff71 LAST),
# expectations PRE-REGISTERED in §2 and carried as row metadata. Laws:
#   * the v3 rig substrate inherited whole (probes_v3_design §1 + the 128-
#     halfword staging amendment): probe words <= 32, preamble + probe +
#     postamble <= 128 halfwords, enforced at BUILD (stage law refuses);
#   * §1.1 poison classes GROUPED AT THE TAIL: `0a02 ff71` (1 terminus row,
#     agenda-LAST), `0a02 8f60` in-slot executor (the v3 "safe control"
#     reading is REFUTED — VERIFIED x3), `0x8EE0`-band stores, `0xEE00`
#     bank-7 reads. Build law: those forms appear ONLY in the tail group;
#     any non-tail row carrying them REFUSES the build. E0E0 never generated
#     (read_off_clean on every row);
#   * §1.2 cure law: the runner auto-cures `0a02 ff70` at every decay-STOP
#     and gates resume on the 12-seed bit-exact control (supervisor v2 law,
#     VERIFIED x3); cure-window rows are journalized as sidecar evidence
#     (data-quality law: fits exclude them);
#   * §1.4 fresh-poke decay controls (trip-3 amendment) inherited;
#   * §1.6: cold-boot absorb, 12 seeds (v1 set), journal
#     `probe4_journal.jsonl` append-only, resume by row id, crash-pause
#     exit 3, `--skip` honored, BLOCKED rows journalized loud, never silent;
#   * bank-mode model predictions ride `simulate4` — the rig law mirror
#     (core1 `shared::dspprobe::read_plan`: 3-word bank loads, postamble
#     4 + 6n; the v2-era python `bank_post` carries a 4-word load group
#     that desyncs the model walk — bank-mode refusal there is a mirror
#     artifact, the rig runs the 3-word form; v2/v3 records untouched).
#
#     python3 tools/probe_campaign.py --build4      # agenda -> stdout
#     python3 tools/probe_campaign.py --selftest4   # offline certification
#     python3 tools/probe_campaign.py --run4 --port /dev/ttyACM0
#     python3 tools/probe_campaign.py --report4     # journal -> report json
# ---------------------------------------------------------------------------

JOURNAL4 = ROOT / "docs" / "kernels" / "probe4_journal.jsonl"
REPORT4 = ROOT / "docs" / "kernels" / "probe4_campaign_report.json"
FIT10_VERDICTS = ROOT / "docs" / "kernels" / "probe3_fit10_verdicts.json"

CURE_WORDS = [0x0A02, 0xFF70]            # VERIFIED remote cure (BENCH trip 3)
FF71_IN_SLOT = [0x0A02, 0x8F60]          # in-slot executor: poison class (x3)
CELL_8EE0 = 0x8EE0                       # band store: shallow-latch poison
EE00_BAND = (0xEE00, 0xEE07)             # bank-7 read band: shallow-latch poison
COVERAGE_MIN_LINES = 10                  # #6 top-stratum cut: layout-DB corpus
                                         # lines >= 10 -> 153/197 undetermined
                                         # variants = 97.2% of the undetermined
                                         # corpus weight (mechanical, §2 #6)
NEWTON_V3_RECORD = ("the v3-observed write pattern (enc pair law 44/96 exact + "
                    "52/96 extra r7 writes; rig forms r7-only 45/108) "
                    "reproduces on sentinels — expectation FLIPPED from the "
                    "v3 INERT prediction by the recorded divergence")

# design §2, condensed to the pre-registered expectation carried per battery
V4_EXPECT = {
    "ctl": "rig control: 12/12 bit-exact r3 = r0 + r1 on a FRESH seed poke "
           "(trip-3 amendment); all-zero + failed fresh-poke control = cure "
           "cycle (0a02 ff70, 12/12 gate), gate FAIL = STOP human power-cycle",
    "1": "shadow-window tail: the recorded sub-law reproduces (window words "
         "0-3 = r0..r3 for every seed; register lane 5/7 = model 12/12 — the "
         "NO-SHADOW baseline survives on the register lane); the tail law is "
         "NOT pre-registered (unknown by design) — success = data in which the "
         "tail law is separable (12-seed value pattern), not a specific value",
    "2": "E-cell: the current model write-set is the RECORDED baseline (it "
         "matched the register lane 12/12 on v3 forms); the bank-lane outcome "
         "is the open measurement; success = a write law separable from "
         "12-seed data (offline fit, then 3c). Reads ride SAFE bank-7 windows "
         "only (13-bit field, NOT the 0x8EE0/0xEE00 poison band)",
    "3": "0x3b0 len5/len7 certification: the layout-DB fitted layout (the "
         "`inferred` claim) is the falsifiable baseline; match-12/12 -> "
         "per-length `measured` promotion (len6 precedent); mismatch -> "
         "per-variant law-fit material",
    "4": "0x001F split law: v3 #11's RECORDED outcome generalizes (pos0/pos2 "
         "STOP, pos1 CONTINUE, pos3 mixed) — pre-registered from the v3 "
         "verdict, not from the model; a STOP/continue flip at any form = "
         "per-form signature recorded. Zero-length-header forms: the loader "
         "walk law (length-0 header stops the walk) is VERIFIED, runtime is "
         "OPEN; the model's continue-walk is the recorded falsifiable baseline",
    "5": "unitB/xfer/x9by closure: the probe3 recorded laws reproduce on "
         "sentinels (xfer mode-3 writes r0 = 0.0 on the sweep; x9by write-set "
         "= the recorded set-difference; unitB visible writes); divergence = "
         "per-word signatures recorded. NO in-slot executor forms before the "
         "tail group (§1.1)",
    "6": "coverage tail: layout-DB baseline per variant (ranked stratum = "
         "undetermined variants by corpus lines x fit-ability, top stratum "
         "corpus lines >= 10); match-12/12 -> per-length promotion; the "
         "thin-27 control stratum (max endpoint) is predicted divergent",
    "7": "newton d0..d5: the v3-OBSERVED pattern is the pre-registered "
         "expectation — S1-style pair writes (d, d+1 mod 8) reproduce on "
         "sentinels, expectation FLIPPED from v3's INERT by the recorded "
         "divergence (pair law 44/96 exact + 52/96 extra r7 writes); success "
         "= write law fittable offline",
    "tail": "poison-group tail (§1.1): executor-class forms run AFTER the "
            "valid cure; every probe in the poison window reads zeros = the "
            "row COMPLETED; the runner auto-cures 0a02 ff70 and gates resume "
            "on 12/12; answers recorded raw, no promotion",
}


def bank_post4(read_off, n):
    """the bank-mode postamble at the RIG law (core1 shared::dspprobe::
    read_plan): 2 NOP + n x [hdr, ld, cell] + 2 NOP + n x [hdr, st, scratch]
    = 4 + 6n words. The v2-era python bank_post carries an extra 0-word per
    load (4-word groups under a length-3 header) — desyncs a model walk;
    core1 (the rig) uses this 3-word form, VERIFIED on silicon (bank reads
    c1f4/e930/a010 answered, probe2c/probe3 bank rows)."""
    words = [0x0001, 0x0001]
    for i in range(n):
        words += [0x0C03, (i << 12) | 0x0FE0, cell_ref16(read_off, i)]
    words += [0x0001, 0x0001]
    for i in range(n):
        words += [0x0C03, ((8 + i) << 12) | 0x0FE0, 0x0010 + i]
    return words


def post_len4(read_off, read_words):
    """postamble length at the rig law (v3 post_len mirror with the 3-word
    bank-load group): register mode = 26, bank mode = 4 + 6n."""
    if (read_off >> 13) == 0:
        return len(LEGACY_POST)
    return 4 + 6 * min(read_words, 8)


def stage_words4(words, read_off, read_words):
    """v4 stage law: probe words <= 32 and preamble 26 + probe + postamble
    (rig law) <= 128 halfwords. Returns (ok, why)."""
    if len(words) > STAGE_CAP:
        return False, f"{len(words)} staged words > core1 cap {STAGE_CAP}"
    total = len(RIG_PREAMBLE) + len(words) + post_len4(read_off, read_words)
    if total > STAGE_TOTAL:
        return False, f"staged span {total} > {STAGE_TOTAL} halfwords"
    return True, ""


def simulate4(words, seed, read_off, read_words):
    """the v4 model-side prediction: simulate3 with the rig-law bank-mode
    postamble (bank reads predict the unwritten-cell law: cells read 0.0
    until a probe writes them)."""
    dspref = ref_model()
    m = dspref.Machine()
    m.regs = list(seed)
    for i, v in enumerate(seed):
        m.mem[0xA000 + i] = v
    prog = RIG_PREAMBLE + list(words)
    prog += (LEGACY_POST if (read_off >> 13) == 0
             else bank_post4(read_off, read_words))
    refused = None
    stores = []
    i = 0
    snap = reg0 = None
    probe_end = len(RIG_PREAMBLE) + len(words)
    try:
        while i < len(prog):
            n = prog[i] & 0x1F or 1
            if i == len(RIG_PREAMBLE):
                snap, reg0 = dict(m.mem.items()), list(m.regs)
            m.run(prog[i:i + n])
            i += n
            if i == probe_end:
                stores = _mem_diff(m, snap, reg0)
    except (ValueError, IndexError) as exc:
        refused = str(exc)
        if snap is not None:
            stores = _mem_diff(m, snap, reg0)
    base = (0x0010 + (read_off & 0xFFF) - 0x10) if (read_off >> 13) == 0 else 0x0010
    vals = [dspref.quant(m.mem[base + k]) for k in range(read_words)]
    return {"ieee": [f32_to_u32(v) for v in vals],
            "raw": [raw_encode(v) for v in vals],
            "regs": [dspref.quant(v) for v in m.regs],
            "stores": stores,
            "refused": refused}


def ee00_band_read(read_off, read_words):
    """§1.1: True when the read span touches the 0xEE00 bank-7 poison band."""
    if (read_off >> 13) != (EE00_BAND[0] >> 13):
        return False
    lo, hi = EE00_BAND
    return any(lo <= cell_ref16(read_off, i) <= hi for i in range(read_words))


def poison_form(words):
    """§1.1 poison classes (form-level): the ff71 system-start shape, the
    8f60 IN-SLOT executor form (the standalone `0a02 8f60` scheduled
    program-slot form; body-slot 8f60 words rode 240 v3 #3 rows clean), and
    the 0x8EE0-band STORE shapes: the cell-reference word of an XFER store
    group (mode 0xFE / mode-0 address, R >= 8) at 0x8EE0. A fitted raw16
    IMMEDIATE equal to the 0x8EE0 bit pattern is data, not a cell
    reference — not the poison shape."""
    if words == FF71_WORDS or words == FF71_IN_SLOT:
        return True
    i = 0
    while i < len(words):
        n = words[i] & 0x1F or 1
        grp = words[i:i + n]
        if len(grp) == 2 and grp[1] == CELL_8EE0:
            return True
        if len(grp) >= 3:
            xfer, ref = grp[1], grp[2]
            if (xfer >> 12) >= 8 and ((xfer >> 4) & 0xFF) in (0x00, 0xFE) \
                    and ref == CELL_8EE0:
                return True
        i += n
    return False


_catalog_all = None


def catalog_all(cls, nwords):
    """every catalog instance of (class, word-count) in loader-segment order
    (the #3 corpus forms: 0x3b0 word-count 6 = len5, 8 = len7)."""
    global _catalog_all
    if _catalog_all is None:
        _catalog_all = collections.defaultdict(list)
        import array
        from gen_prog_golden import SDRAM, PROGRAMS
        raw = open(SDRAM, "rb").read()
        IMG, VMA = 0x20, 0x61000000
        n4 = (len(raw) - IMG) & ~3
        sw = array.array("H", bytes(b for k in range(IMG, IMG + n4, 4)
                                    for b in (raw[k + 2:k + 4] + raw[k:k + 2])))
        for p in json.load(open(PROGRAMS)):
            base = (p["start"] - VMA) // 2
            hw = list(sw[base:base + p["words"]])
            i = 0
            while i < len(hw):
                n = hw[i] & 0x1F
                if n == 0 or i + n > len(hw):
                    break
                _catalog_all[(hw[i] >> 5, n)].append((p["id"], hw[i:i + n]))
                i += n
    return _catalog_all[(cls, nwords)]


def coverage_stratum():
    """the #6 ranking (design §2): the 281-value-identity undetermined list
    of probe3_fit10_verdicts.json (197 base (class,len) variants), ranked by
    corpus line count x fit-ability (layout-DB instances; every variant
    decodes — fit-ability = 1), top stratum = corpus lines >= 10 (97.2% of
    the undetermined corpus weight). Returns (top, thin, weight, total)."""
    fit10 = json.load(open(FIT10_VERDICTS))
    lay = layouts()
    und = {f"{k.split('/')[1]}/len{k.split('/')[2][3:]}": w
           for k, w in ((k, lay.get(f"{k.split('/')[1]}/len{k.split('/')[2][3:]}", {})
                         .get("instances", 0))
                        for k, x in fit10["verdicts"].items()
                        if x["disposition"] == "undetermined"
                        and k.count("/") == 2)}
    total = sum(und.values())
    top = {k: v for k, v in und.items() if v >= COVERAGE_MIN_LINES}
    # the 0x3b0/len6 12/12 control stratum rides the ranking (design §2 #6:
    # the per-length-promoted length of the top family — its layout-DB form
    # is the POSITIVE control the ranking is calibrated against)
    top.setdefault("0x3b0/len6", layouts()["0x3b0/len6"].get("instances", 0))
    thin = [f"0x{n:03x}/len{L}" for n, L in inferred_variants()
            if layouts()[f"0x{n:03x}/len{L}"].get("instances", 99) < 4]
    return top, thin, total


_agenda4_cache = None


def agenda4():
    """the v4 agenda, design §3 order: controls -> #1 -> #3 -> #6 -> #4 ->
    #5 -> #7 -> #2 -> poison-group TAIL -> controls end -> ff71 LAST."""
    global _agenda4_cache
    if _agenda4_cache is None:
        _agenda4_cache = _agenda4_build()
    return _agenda4_cache


def _agenda4_build():
    probes = []
    all_seeds = seeds()
    blocked = []

    def add(pid, battery, words, read_off, read_words, si, role,
            model_expect, pins=None):
        ok, why = stage_words4(words, read_off, read_words)
        if not ok:
            raise AssertionError(f"{pid}: stage law violated: {why}")
        if not read_off_clean(read_off, read_words):
            raise AssertionError(f"{pid}: reads the quarantined E0E0 poison window")
        if battery != "tail" and (poison_form(words)
                                  or ee00_band_read(read_off, read_words)):
            raise AssertionError(
                f"{pid}: poison-class form outside the tail group (§1.1)")
        sim = simulate4(words, all_seeds[si], read_off, read_words)
        meta = {"expectation": V4_EXPECT[battery], "battery_expect_q": V4_EXPECT[battery],
                "model_role": role, "model_expect": model_expect, "pins": pins or {}}
        row = {"id": pid, "battery": battery, "seed": si, "words": list(words),
               "read_off": read_off, "read_words": read_words,
               "expected": sim, "meta": meta}
        banks = model_write_banks(sim)
        if banks & set(HW_STORE_BANKS) and not sim["refused"]:
            row["blocked"] = f"BLOCKED:hw-store-target {sorted(banks)}"
            blocked.append(pid)
        probes.append(row)
        return row

    def ctl(tag, si):
        add(f"v4/ctl/{tag}/s{si}", "ctl", CTRL_WORDS, 0x10, 8, si, "predict", "match",
            {"law": "r3 = r0 + r1, bit-exact, FRESH seed poke (§1.4)",
             "want": all_seeds[si][0] + all_seeds[si][1]})

    def write_set_pins(sim, seed):
        """record the model write set per row (§2 baselines recorded, never
        asserted true): register writes + cell stores."""
        q = ref_model().quant
        return {"write_set_regs": [i for i in range(8)
                                   if abs(sim["regs"][i] - q(seed[i])) > 1e-12],
                "write_set_cells": sorted(a for a, _ in sim["stores"] if a >= 8)}

    # ---- session-start controls (design §1.3: 12-seed bit-exactness)
    for si in range(NSEED):
        ctl("start", si)

    # ---- battery #1: shadow-window tail — cell-0x790 index discriminator
    # (gaps #1b) + 0x790 cell-value sweep; sentinel cell grid at 0x794..0x797;
    # sub-law RECORDED falsifiable, tail law open by design
    grid4 = [(4, 1.3), (5, -2.7)]        # sentinel cells 0x794/0x795 (the
                                         # 32-word cap: 12 seed-preamble + 12
                                         # grid-fill + 3 probe words)
    grid_fill = []
    for i, (r, v) in enumerate(grid4):
        mov = sentinel_load(r, v)
        assert mov, f"sentinel {v} not encodable"
        grid_fill += mov + [w for q in ((((8 + r) << 12) | 0x0FE0, 0x794 + i),)
                            for w in (0x0C03, q[0], q[1])]
    for c in range(8):
        prog = SEED_PREAMBLE + grid_fill + [0x0C03, 0x7FE0, 0x790 + c]
        for si in range(NSEED):
            for off, tag in ((0x10, "regs"), (CELL_WINDOW, "win")):
                add(f"v4/1/ldidx{c}/{tag}/s{si}", "1", prog, off, 8, si,
                    "baseline", "fail",
                    {"sweep": "cell-index", "cell": hex(0x790 + c),
                     "sub_law": "window words 0-3 = r0..r3 (recorded, falsifiable)",
                     "tail_law": "NOT pre-registered (open by design)",
                     "sentinels": {f"0x794+i": v for i, (_, v) in enumerate(grid4)},
                     "register_lane_baseline": "model 12/12 (NO-SHADOW survives on "
                                               "the register lane — recorded)"})
    for r in range(8):
        prog = SEED_PREAMBLE + [0x0C03, ((8 + r) << 12) | 0x0FE0, CELL_WINDOW]
        for si in range(NSEED):
            for off, tag in ((0x10, "regs"), (CELL_WINDOW, "win")):
                add(f"v4/1/st{r}/{tag}/s{si}", "1", prog, off, 8, si,
                    "baseline", "fail",
                    {"sweep": "cell-value", "source_reg": r,
                     "cell": hex(CELL_WINDOW),
                     "sub_law": "window words 0-3 = r0..r3 (recorded, falsifiable)",
                     "tail_law": "NOT pre-registered (open by design)",
                     "clobber_law": "the 0x079x store window clobbers its source "
                                    "register (recorded v2 sub-law)"})

    # ---- battery #3: 0x3b0 len5/len7 certification — the 100 corpus len5
    # forms + 13 corpus len7 forms + boundary forms (fitted-layout endpoints),
    # transfer references pinned to sentinel cells, register + window readback
    for L, wcount, ntag in ((5, 6, "len5"), (7, 8, "len7")):
        for i, (seg, ins) in enumerate(catalog_all(0x3B0, wcount)):
            letters = ref_model().template(list(ins)) or ""
            pinned, plog = pin_transfers(list(ins), letters)
            prog = SEED_PREAMBLE + pinned
            pins = {"family": f"0x3b0/{ntag}", "form_index": i, "segment": seg,
                    "layout": layouts()[f"0x3b0/{ntag}"]["layout"],
                    "letters": letters, "endpoint": "catalog",
                    "transfers": plog, "sentinels": {"d": 3, "x": 1, "y": 2}}
            for si in range(NSEED):
                add(f"v4/3/{ntag}/{i:03d}/regs/s{si}", "3", prog, 0x10, 8, si,
                    "predict", "match", dict(pins))
                if plog:
                    add(f"v4/3/{ntag}/{i:03d}/win/s{si}", "3", prog, CELL_WINDOW,
                        8, si, "predict", "match", dict(pins, read="store targets"))
        for endpoint in ("min", "max"):
            form = [(0x3B0 << 5) | wcount] + fitted_body(f"0x3b0/{ntag}", endpoint)
            letters = ref_model().template(form) or ""
            pinned, plog = pin_transfers(form, letters)
            prog = SEED_PREAMBLE + pinned
            for si in range(NSEED):
                add(f"v4/3/{ntag}/bnd_{endpoint}/s{si}", "3", prog, 0x10, 8, si,
                    "predict", "match",
                    {"family": f"0x3b0/{ntag}", "boundary": endpoint,
                     "layout": layouts()[f"0x3b0/{ntag}"]["layout"],
                     "letters": letters, "endpoint": endpoint, "transfers": plog})

    # ---- battery #6: coverage tail — the ranked stratum of the undetermined
    # 0x3b0-excluded families (design §2 #6 ranking), per-variant layout-DB
    # baseline; the thin-27 control stratum (max endpoint) rides as the
    # predicted-divergence cluster
    top, thin, wtotal = coverage_stratum()
    for key in sorted(top, key=lambda k: (-top[k], k)):
        cls = int(key.split("/")[0], 16)
        L = int(key.split("/len")[1])
        ins = [(cls << 5) | (L + 1)] + fitted_body(key)
        letters = ref_model().template(ins) or ""
        pinned, plog = pin_transfers(ins, letters)
        prog = SEED_PREAMBLE + pinned
        ent = layouts()[key]
        pins = {"layout": ent["layout"], "letters": letters, "endpoint": "min",
                "thin": False, "transfers": plog,
                "corpus_lines": top[key], "cluster": "coverage-top-stratum",
                "sentinels": {"d": 3, "x": 1, "y": 2}}
        for si in range(NSEED):
            add(f"v4/6/{key}/s{si}", "6", prog, 0x10, 8, si, "predict", "match",
                dict(pins))
            if plog:
                add(f"v4/6/{key}/win/s{si}", "6", prog, CELL_WINDOW, 8, si,
                    "predict", "match", dict(pins, read="store targets"))
    for key in thin:
        cls = int(key.split("/")[0], 16)
        L = int(key.split("/len")[1])
        ins = [(cls << 5) | (L + 1)] + fitted_body(key, "max")
        letters = ref_model().template(ins) or ""
        pinned, plog = pin_transfers(ins, letters)
        prog = SEED_PREAMBLE + pinned
        ent = layouts()[key]
        for si in range(NSEED):
            add(f"v4/6/{key}/max/s{si}", "6", prog, 0x10, 8, si,
                "predict", "match",
                {"layout": ent["layout"], "letters": letters, "endpoint": "max",
                 "thin": True, "transfers": plog,
                 "cluster": "thin-27 control stratum (predicted divergence)",
                 "sentinels": {"d": 3, "x": 1, "y": 2}})

    # ---- battery #4: 0x001F at positions 0..3 (extends v3 #11) +
    # zero-length-header forms; postamble staged in every row. The MODEL
    # abstains at every position (the walk derails, v3 #11); the v3 #11
    # RECORDED RUNTIME position law rides per-form — pos1 CONTINUE is the
    # recorded model/runtime divergence the battery measures against
    v3_pos_law = {"pos0": "STOP", "pos1": "CONTINUE", "pos2": "STOP",
                  "pos3": "mixed (14/24 STOP)"}
    for pos in range(4):
        for terminator, tag, role, mexp, law in (
                (0x001F, "001f", "baseline", "refused",
                 "model abstains at every position (walk derails, v3 #11); "
                 "v3 RECORDED RUNTIME position law: " + v3_pos_law[f"pos{pos}"]
                 + (" — pos1: the recorded runtime CONTINUE is the model/"
                    "runtime divergence this battery measures" if pos == 1
                    else "")),
                (0x0000, "zlen", "baseline",
                 "refused" if pos == 1 else "fail",
                 "the loader walk law (length-0 header STOPS the walk) is "
                 "VERIFIED, runtime is OPEN. Model per-position walk: "
                 + ("ABSTAINS (the 0-header shifts the walk onto the AB "
                    "pattern as a length-1 group — undecodable)"
                    if pos == 1 else
                    "CONTINUES (length-0 header = NOP pad) — the model "
                    "continue = recorded falsifiable baseline"))):
            words = [0x0A02, AB_PATTERN]
            words.insert(pos, terminator)
            prog = words + mid_dump(3)
            for si in range(NSEED):
                for off, rtag in ((DUMP_WINDOW, "dump"), (0x10, "regs")):
                    add(f"v4/4/pos{pos}/{tag}/{rtag}/s{si}", "4", prog, off, 8,
                        si, role, mexp,
                        {"terminator": hex(terminator), "position": pos,
                         "postamble_present": True, "walk_law": law})

    # ---- battery #5: unitB / xfer / x9by closure on sentinel grids —
    # body-slot unitB forms (the IN-SLOT executor form is tail-group only,
    # §1.1), mid-program dumps, pinned transfer references
    unitb_sent = [(1, 1.3), (3, -2.7)]
    movs = [w for r, v in unitb_sent for w in (sentinel_load(r, v) or [])]
    cls5, len5w = UNITB_REP[0] >> 5, UNITB_REP[0] & 0x1F
    for slot in range(1, len5w):
        for word, tag in ((0x8F60, "8f60"), (AB_PATTERN, "ab")):
            body = [0x0000] * (len5w - 1)
            body[slot - 1] = word
            prog = movs + [UNITB_REP[0]] + body + mid_dump(3)
            sentinels = {f"r{r}": v for r, v in unitb_sent}
            for si in range(NSEED):
                add(f"v4/5/unitb_{tag}/slot{slot}/dump/s{si}", "5", prog,
                    DUMP_WINDOW, 8, si, "baseline", "fail",
                    {"family": "unitB body-slot", "slot": slot, "word": hex(word),
                     "sentinels": sentinels, "mid_dump": hex(DUMP_WINDOW),
                     "device_claim": "silicon-visible writes (the 'no visible "
                                     "effect' reading REFUTED on MC-101)"})
                add(f"v4/5/unitb_{tag}/slot{slot}/regs/s{si}", "5", prog,
                    0x10, 8, si, "baseline", "fail",
                    {"family": "unitB body-slot", "slot": slot, "word": hex(word),
                     "sentinels": sentinels})
    for tag, carrier in (("fitted", None), ("sentinel", CELL_WINDOW),
                         ("scratch", 0x0010), ("window_hi", 0x079F)):
        for rep, rtag in ((XFER_MODE3_REP, "0ff0"), (XFER_MODE1_REP, "0a80")):
            words = list(rep)
            if carrier is not None:
                words[1] = carrier
            for si in range(NSEED):
                add(f"v4/5/xfer_{rtag}_{tag}/s{si}", "5", words, 0x10, 8, si,
                    "baseline", "fail",
                    {"family": f"xfer_{rtag}", "addr_sweep": tag,
                     "carrier": hex(words[1]),
                     "device_claim": "mode-3: r0 = 0.0 on the sweep (probe3 "
                                     "recorded law, to generalize)"})
    for cls, L in X9BY_CLASSES:
        for n, (seg, ins) in enumerate(catalog_instances(cls, L, limit=2)):
            letters = ref_model().template(list(ins)) or ""
            pinned, plog = pin_transfers(list(ins), letters)
            for si in range(NSEED):
                add(f"v4/5/x9by_0x{cls:03x}_{L}_{n}/regs/s{si}", "5", pinned,
                    0x10, 8, si, "baseline", "fail",
                    {"family": "x9by_c9b3", "segment": seg, "transfers": plog,
                     "device_claim": "write-set = the recorded set-difference "
                                     "(probe3 fit)"})
                add(f"v4/5/x9by_0x{cls:03x}_{L}_{n}/win/s{si}", "5", pinned,
                    CELL_WINDOW, 8, si, "baseline", "fail",
                    {"family": "x9by_c9b3", "segment": seg, "transfers": plog})

    # ---- battery #7: newton d0..d5 register forms — sentinel X/r0 grids,
    # full readback; the expectation is FLIPPED from v3: the recorded pair-
    # write pattern is pre-registered to reproduce
    for d in range(6):
        blessed = asm_words(f"newton r{d}, r0") or [0x0902, (d << 12) | 0x0080]
        rig = [0x0002, (d << 12) | 0x0080]
        sent = sentinel_load(0, 1.3) + blessed
        for si in range(NSEED):
            add(f"v4/7/d{d}/enc/s{si}", "7", blessed, 0x10, 8, si,
                "baseline", "fail",
                {"d": d, "form": "encodable (class 0x048 len 2)",
                 "model_writes": f"pair (d{d}, d{(d + 1) % 8}) + X=r0 when r0 "
                                 "is not a newton fixed point (the model "
                                 "baseline)",
                 "v3_recorded": NEWTON_V3_RECORD})
            add(f"v4/7/d{d}/rig/s{si}", "7", rig, 0x10, 8, si,
                "baseline", "refused",
                {"d": d, "form": "v1 rig header (class 0x000 len 2, runs on "
                                 "silicon; model refuses: no class-0 template)",
                 "v3_recorded": "rig forms r7-only 45/108 (probe3 fit #8)"})
            add(f"v4/7/d{d}/sent/s{si}", "7", sent, 0x10, 8, si,
                "baseline", "fail",
                {"d": d, "form": "sentinel r0 grid (mov r0 #1.3 + newton)",
                 "sentinels": {"r0": 1.3},
                 "v3_recorded": NEWTON_V3_RECORD})

    # ---- battery #2: E-cell write forms on the REGISTER LANE + SAFE bank-7
    # window reads (13-bit field 0xE930, §9-VERIFIED safe; NOT the
    # 0x8EE0/0xEE00 poison band — those forms are tail-group only, §1.1).
    # The model write-set is the recorded baseline (register lane 12/12
    # model-clean on v3 forms); the bank lane is the open measurement
    ecell_forms = [(f"cat{i}", list(ins))
                   for i, (_, ins) in enumerate(catalog_instances(0x050, 3, limit=2))]
    ecell_forms += [("thru_8e93", [0x0A02, 0x8E93])]
    ecell_forms += [(f"sweep_{cell:04x}", [0x0A03, 0x9FE0, cell])
                    for cell in (0x8E00, 0x8E20, 0x8E40, 0x8E80, 0x8EC0)]
    for tag, words in ecell_forms:
        for si in range(NSEED):
            for read_off, lane, extra in (
                    (0x10, "register",
                     {"baseline_law": "the current model write-set is the "
                                      "RECORDED baseline (register lane 12/12 "
                                      "model-clean on v3 forms)"}),
                    (0xE930, "bank",
                     {"bank_read": "0xE930 (SAFE bank-7 13-bit field; "
                                   "0x8EE0/0xEE00 poison band = tail group, §1.1)",
                      "open_measurement": "bank-lane outcome is the open "
                                          "measurement (success = separable "
                                          "write law -> 3c)"})):
                row = add(f"v4/2/{tag}/{lane}/s{si}", "2", words, read_off, 8,
                          si, "baseline", "fail",
                          dict({"family": "E-cell 0x050", "form": tag,
                                "lane": lane}, **extra))
                row["meta"]["pins"]["model_write_set"] = write_set_pins(
                    row["expected"], all_seeds[si])

    # ---- poison-group TAIL (§1.1: executor-class forms AFTER the valid
    # corpus; the runner auto-cures between events, 12/12 gate)
    for si in range(NSEED):
        add(f"v4/tail/in-slot-8f60/s{si}", "tail", FF71_IN_SLOT, 0x10, 8, si,
            "baseline", "fail",
            {"poison_class": "unitB in-slot executor (VERIFIED x3: probe2, "
                             "probe2b, probe3@5086; the v3 'safe control' "
                             "reading is REFUTED — scheduled program-slot "
                             "executor)",
             "completion_law": "zero readback = the row COMPLETED (poison); "
                               "the runner auto-cures 0a02 ff70 + 12/12 gate",
             "promotion": "none (answer recorded raw)"})
    for si in range(NSEED):
        add(f"v4/tail/store-8ee0/s{si}", "tail", [0x0A02, CELL_8EE0], 0x10, 8, si,
            "baseline", "fail",
            {"poison_class": "0x8EE0-band store (shallow preload latch; serial "
                             "reopen recovers, VERIFIED trip-3)",
             "completion_law": "zero readback = the row COMPLETED; cure automated"})
    for si in range(NSEED):
        add(f"v4/tail/sweep-8ee0/s{si}", "tail", [0x0A03, 0x9FE0, CELL_8EE0],
            0x10, 8, si, "baseline", "fail",
            {"poison_class": "0x8EE0-band store (transfer form)",
             "completion_law": "zero readback = the row COMPLETED; cure automated"})
    for si in range(NSEED):
        add(f"v4/tail/read-ee00/s{si}", "tail", [0x0A02, 0x8E93], 0xEE00, 8, si,
            "baseline", "fail",
            {"poison_class": "0xEE00 bank-7 read band (shallow preload latch)",
             "completion_law": "zero readback = the row COMPLETED; serial "
                               "reopen / cure recovers"})

    # ---- session-end controls (design §3: controls end — the post-tail
    # 12/12 gate after the cure automation)
    for si in range(NSEED):
        ctl("end", si)

    # ---- the ff71 terminus: agenda-LAST, campaign-terminating (§1.1, v3 law)
    probes.append({
        "id": f"v4/tail/ff71/s{NSEED - 1}", "battery": "tail", "seed": NSEED - 1,
        "words": list(FF71_WORDS), "read_off": FF71_READ_OFF, "read_words": 8,
        "expected": simulate4(FF71_WORDS, all_seeds[NSEED - 1], FF71_READ_OFF, 8),
        "terminus": True,
        "meta": {"expectation": V4_EXPECT["tail"], "battery_expect_q": V4_EXPECT["tail"],
                 "model_role": "baseline", "model_expect": "raw",
                 "pins": {"poison_law": "0a02 ff71 mutes the DPC4 preload path "
                                         "for the whole boot (VERIFIED x2 + "
                                         "cure VERIFIED x3); every later probe "
                                         "reads zeros = the row COMPLETED",
                          "campaign": "TERMINATES after this row; the runner "
                                      "auto-cures ff70 for the post-session rig",
                          "promotion": "none (answer recorded raw)"}}})
    if blocked:
        print(f"BLOCKED v4 rows at build ({len(blocked)}): "
              f"{', '.join(sorted(blocked)[:8])}", file=sys.stderr)
    return probes


def run4(pk, journal_path, only=None, skip=(), agenda=None):
    """the v4 runner: v3 laws (crash-pause, cold-boot absorb, fresh-poke
    decay controls, BLOCKED journalized loud, --skip, journal resume) + the
    §1.2 CURE LAW: every decay-STOP first auto-cures 0a02 ff70 and gates
    resume on the 12-seed bit-exact control (gate FAIL = the v3 decay STOP,
    human power-cycle)."""
    ag = agenda if agenda is not None else agenda4()
    done = journal_done(journal_path)
    probes = [p for p in ag
              if p["id"] not in done and p["id"] not in set(skip)
              and (not only or p["battery"] in only.split(","))]
    jf = open(journal_path, "a")
    blocked = [p for p in probes if p.get("blocked")]
    if blocked:
        for p in blocked:
            jf.write(json.dumps({"id": p["id"], "status": "blocked",
                                 "why": p["blocked"], "ts": time.time()}) + "\n")
        jf.flush()
        print(f"BLOCKED v4 rows ({len(blocked)}) NOT RUN (rig law: "
              f"{blocked[0]['blocked']}): "
              f"{', '.join(p['id'] for p in blocked[:8])}", file=sys.stderr)
        probes = [p for p in probes if not p.get("blocked")]
    all_seeds = seeds()

    def ctl_ok(seed):
        pk.set_regs(seed)
        out = pk.run_words(CTRL_WORDS, 0x10, 8)
        want = f32_to_u32(ref_model().quant(seed[0] + seed[1]))
        return out[3][0] == want

    def cure_and_gate(pid):
        """the VERIFIED cure law (bench3_cure / supervisor v2): send the
        cure word, certify 12/12; journalized as sidecar rows (fits exclude
        cure-window rows). Returns 12 on a green gate, <12/raises on failure."""
        jf.write(json.dumps({"id": f"cure@{pid}", "status": "cure-attempt",
                             "cure_words": "0a02 ff70",
                             "cure-window": True, "ts": time.time()}) + "\n")
        jf.flush()
        try:
            pk.run_words(CURE_WORDS, 0x10, 8)
        except Exception as exc:
            jf.write(json.dumps({"id": f"cure@{pid}", "status": "crash",
                                 "err": str(exc), "cure-window": True,
                                 "ts": time.time()}) + "\n")
            jf.flush()
            return -1
        n = 0
        for s in all_seeds:
            try:
                n += 1 if ctl_ok(s) else 0
            except Exception as exc:
                jf.write(json.dumps({"id": f"cure@{pid}", "status": "crash",
                                     "err": str(exc), "cure-window": True,
                                     "ts": time.time()}) + "\n")
                jf.flush()
                return -1
        jf.write(json.dumps({"id": f"cure@{pid}", "status": "cure-gate",
                             "n": n, "gate12": n == NSEED, "cure-window": True,
                             "ts": time.time()}) + "\n")
        jf.flush()
        return n

    try:                                    # cold-boot law: absorb the one-shot init
        pk.run_words([0x0001])
    except Exception:
        pass
    by_seed = {}
    for p in probes:
        by_seed.setdefault(p["seed"], []).append(p)
    ran = 0
    for si in sorted(by_seed):
        pk.set_regs(all_seeds[si])
        for p in by_seed[si]:
            if p.get("regs") and p["regs"] != all_seeds[si]:
                pk.set_regs(p["regs"])       # probe-specific preload
            try:
                out = pk.run_words(p["words"], p["read_off"], p["read_words"])
            except Exception as exc:        # crash-pause, same law as v1-v3
                jf.write(json.dumps({"id": p["id"], "status": "crash",
                                     "err": str(exc), "ts": time.time()}) + "\n")
                jf.flush()
                print(f"CRASH-PAUSED at probe {p['id']}: {exc}", file=sys.stderr)
                return 3
            jf.write(json.dumps({"id": p["id"], "status": "done",
                                 "seed": all_seeds[si],
                                 "out": [[b_i, b_r] for b_i, b_r in out],
                                 "ts": time.time()}) + "\n")
            jf.flush()
            ran += 1
            if all(b_i == 0 and b_r == 0 for b_i, b_r in out):
                # decay arm on a FRESH seed poke (§1.4); a failing control =
                # poison: auto-cure + 12/12 gate (§1.2) BEFORE the STOP law
                try:
                    pk.set_regs(all_seeds[si])
                    ctl = pk.run_words(CTRL_WORDS, 0x10, 8)
                except Exception as exc:
                    jf.write(json.dumps({"id": f"ctl/decay@{p['id']}",
                                         "status": "crash", "err": str(exc),
                                         "ts": time.time()}) + "\n")
                    jf.flush()
                    print(f"CRASH-PAUSED at decay check for {p['id']}: {exc}",
                          file=sys.stderr)
                    return 3
                v = _f32(ctl[3][0])
                if abs(v - (all_seeds[si][0] + all_seeds[si][1])) > 1e-9:
                    n = cure_and_gate(p["id"])
                    if n != NSEED:
                        jf.write(json.dumps({"id": f"ctl/decay@{p['id']}",
                                             "status": "decay", "r3": v,
                                             "cure_gate": n,
                                             "want": all_seeds[si][0]
                                             + all_seeds[si][1],
                                             "ts": time.time()}) + "\n")
                        jf.flush()
                        print(f"RIG POISON at probe {p['id']}: control r3 = "
                              f"{v}, cure gate {n}/12 — STOP, human "
                              f"power-cycle required", file=sys.stderr)
                        return 3
                    jf.write(json.dumps({"id": f"ctl/decay@{p['id']}",
                                         "status": "cured", "ts": time.time()})
                            + "\n")
                    jf.flush()
                    pk.set_regs(all_seeds[si])      # re-poke after the gate
                    print(f"poison at {p['id']}: ff70 cure + 12/12 gate, "
                          f"resumed", flush=True)
                else:
                    jf.write(json.dumps({"id": f"ctl/decay@{p['id']}",
                                         "status": "checked",
                                         "ts": time.time()}) + "\n")
            if p.get("terminus"):
                print(f"{ran} v4 probes recorded; ff71 row complete: CAMPAIGN "
                      f"TERMINATED (design §3: agenda-last, campaign-"
                      f"terminating)", flush=True)
                return 0
        print(f"seed {si}: {ran} v4 probes recorded", flush=True)
    return 0


def report4(journal_path, out_path, agenda=None):
    """per-battery scoring vs the frozen §2 expectations + the data-quality
    sidecar: cure-window rows (cure-attempt/cure-gate/cured, zero-reads
    between them) are journalized evidence, EXCLUDED from verdicts."""
    ag = agenda if agenda is not None else agenda4()
    rows = {}
    for line in journal_path.read_text().splitlines():
        rec = json.loads(line)
        rows[rec["id"]] = rec
    sidecar = collections.Counter()
    batteries = collections.defaultdict(lambda: collections.defaultdict(list))
    for p in ag:
        rec = rows.get(p["id"])
        if not rec:
            continue
        key = "/".join(p["id"].split("/")[1:-1])
        exp = p["expected"]
        obs_i = [w[0] for w in rec["out"]]
        obs_r = [w[1] for w in rec["out"]]
        is_zero = all(b_i == 0 and b_r == 0 for b_i, b_r in rec["out"])
        if is_zero and (p["battery"] == "tail" or p.get("terminus")):
            sidecar["poison-window-zero-read"] += 1      # row COMPLETED law
            continue
        if exp.get("refused"):
            v = "model-refused"
        else:
            v = ("match" if obs_i == exp["ieee"][:len(obs_i)]
                 and obs_r == exp["raw"][:len(obs_r)] else
                 "match-ieee" if obs_i == exp["ieee"][:len(obs_i)] else "mismatch")
        batteries[p["battery"]][key].append({"seed": rec["seed"], "verdict": v,
                                             "obs": obs_i, "obs_raw": obs_r})
    for line in journal_path.read_text().splitlines():
        rec = json.loads(line)
        if rec["status"] != "done":
            sidecar[rec["status"]] += 1
    summary = {}
    for bat, keys in batteries.items():
        summary[bat] = {}
        for key, rws in keys.items():
            vs = [r["verdict"] for r in rws]
            tag = ("match" if all(x == "match" for x in vs) else
                   "match-ieee" if all(x in ("match", "match-ieee") for x in vs) else
                   "mismatch" if any(x == "mismatch" for x in vs) else vs[0])
            summary[bat][key] = {"verdict": tag, "n": len(rws), "raw": rws}
    meta = {}
    for p in ag:
        meta.setdefault(p["battery"], p["meta"])
    out_path.write_text(json.dumps({"v4_verdicts": summary,
                                    "sidecar": dict(sidecar),
                                    "sidecar_law": "cure-window rows "
                                    "(cure-attempt/cure-gate/cured/decay/"
                                    "blocked + poison-window zero-reads) are "
                                    "evidence, excluded from verdicts "
                                    "(BENCH trip-3 data-quality law)",
                                    "pre_registered": meta}, indent=1) + "\n")
    counts = collections.Counter(r["verdict"] for b in summary.values()
                                 for r in b.values())
    print(f"v4 report: {len(summary)} batteries, "
          f"{sum(len(b) for b in summary.values())} probe sets {dict(counts)} "
          f"sidecar {dict(sidecar)} -> {out_path}")
    return 0


class FakeProbe4:
    """--selftest4 transport: serves each row's recorded prediction in BOTH
    lanes; the control vector ALWAYS answers bit-exact from the live poked
    registers (the real rig law — decay/cure gates are control-word reads);
    nudge rigs a mismatch; dead/cured device classes drive the cure law."""
    def __init__(self, ag, crash_after=None, nudge=None):
        self.exp = {p["id"]: p["expected"] for p in ag}
        self.n = 0
        self.crash_after = crash_after
        self.nudge = nudge
        self._cur = None
        self.regs = [0.0] * 8

    def set_regs(self, regs):
        self.regs = list(regs)

    def serve(self, pid):
        self._cur = pid

    def _ctl_answer(self, read_words):
        q = ref_model().quant
        regs = [q(v) for v in self.regs]
        regs[3] = q(self.regs[0] + self.regs[1])
        return [(f32_to_u32(regs[i]), raw_encode(regs[i]))
                for i in range(read_words)]

    def run_words(self, words, read_off=0x10, read_words=8):
        self.n += 1
        if self.crash_after is not None and self.n > self.crash_after:
            raise TimeoutError("simulated device hang")
        if words == CTRL_WORDS and read_off == 0x10:
            return self._ctl_answer(read_words)   # bit-exact control answer
        if self._cur in ("ctl/cure", "ctl/live"):
            # the cure-word call and unkeyed replays: the live control answer
            return self._ctl_answer(read_words)
        e = self.exp[self._cur]
        if e.get("refused"):
            return [(0, 0)] * read_words
        ieee, raw = list(e["ieee"]), list(e["raw"])
        if self.nudge and self.nudge in self._cur:
            ieee[0] ^= 0x00000001
        return list(zip(ieee, raw))


class Fake4Adapter:
    """run4's positional call -> agenda-row resolution (v2/v3 adapter law:
    mirror the filter + seed-major iteration). Control words and the cure
    word map to synthetic ids (the control/cure answers are live-register
    law, not row predictions)."""
    def __init__(self, ag, fake, journal_path=None, only=None, skip=()):
        done = journal_done(journal_path) if journal_path else set()
        probes = [p for p in ag
                  if p["id"] not in done and p["id"] not in set(skip)
                  and (not only or p["battery"] in only.split(","))]
        self.queue = collections.defaultdict(list)
        by_seed = {}
        for p in probes:
            by_seed.setdefault(p["seed"], []).append(p)
        for si in sorted(by_seed):
            for p in by_seed[si]:
                self.queue[(tuple(p["words"]), p["read_off"],
                            p["read_words"])].append((p["id"], si))
        self.fake = fake
        self.cur = None

    def set_regs(self, regs):
        self.cur = tuple(regs)
        self.fake.set_regs(regs)

    def run_words(self, words, read_off=0x10, read_words=8):
        if words == CTRL_WORDS and read_off == 0x10:
            self.fake.serve("ctl/live")
            return self.fake.run_words(words, read_off, read_words)
        if words == CURE_WORDS:
            self.fake.serve("ctl/cure")
            return self.fake.run_words(words, read_off, read_words)
        q = self.queue[(tuple(words), read_off, read_words)]
        for k, (_pid, si) in enumerate(q):
            if self.cur is not None and si == seed_index(self.cur):
                q.pop(k)
                self.fake.serve(_pid)
                break
        else:
            self.fake.serve("ctl/live")     # unkeyed replay = live control law
        return self.fake.run_words(words, read_off, read_words)

    def _poisoned(self, read_words):
        return [(0, 0)] * read_words


class DeadDevice4(Fake4Adapter):
    """a rig that never recovers: every answer is zeros (cure included) ->
    decay arm -> cure attempt -> gate FAIL -> STOP."""
    def run_words(self, words, read_off=0x10, read_words=8):
        self.fake.serve(None)
        return self._poisoned(read_words)


class CuredDevice4(Fake4Adapter):
    """a rig that poisons on its first probe and revives at the ff70 cure
    word: exercises the auto-cure + 12/12-gate resume law offline (the
    trip-3 supervisor v2 cycle)."""
    poison_left = 1
    alive = True

    def run_words(self, words, read_off=0x10, read_words=8):
        if words == CURE_WORDS:
            self.alive = True
            self.fake.serve("ctl/cure")
            return self.fake.run_words(words, read_off, read_words)
        if self.poison_left and words not in (CTRL_WORDS, [0x0001]):
            self.poison_left -= 1
            self.alive = False              # the first probe poisons
        if not self.alive:
            # rig poison law: the controls read ZERO in the poisoned interval
            # (the fresh-poke control fails -> the cure arm fires)
            return self._poisoned(read_words)
        return super().run_words(words, read_off, read_words)


def selftest4(tmp):
    """offline certification of the v4 agenda (green BEFORE the bench):
    every row decodes, stages, computes the model prediction through dspref
    on all 12 seeds; expectation metadata on every row; the §2-pinned model
    predictions asserted; recorded-as-falsifiable baselines RECORDED, never
    asserted true; agenda deterministic (2x rebuild); 0 truncation
    violations; quarantines load-bearing (E0E0 never; poison forms tail-
    only); the cure/supervisor laws exercised via the Dead/Cured device
    pattern."""
    ag = agenda4()
    ids = [p["id"] for p in ag]
    assert len(ids) == len(set(ids)), "agenda4 row ids must be unique"
    by_bat = collections.Counter(p["battery"] for p in ag)
    print("v4 agenda: {} rows; per battery: ".format(len(ag))
          + " ".join(f"#{b}={by_bat[b]}" for b in sorted(by_bat, key=str)))

    # determinism: a rebuild yields identical rows
    global _agenda4_cache
    _agenda4_cache = None
    ag2 = agenda4()
    assert [p["id"] for p in ag2] == ids, "agenda4 must be deterministic in order"
    assert [p["words"] for p in ag2] == [p["words"] for p in ag]
    assert [p["expected"] for p in ag2] == [p["expected"] for p in ag]

    # staging / quarantine / expectation laws on every row
    trunc = sum(1 for p in ag
                if not stage_words4(p["words"], p["read_off"], p["read_words"])[0])
    assert trunc == 0, f"{trunc} truncation-law violations"
    for p in ag:
        assert p["id"].startswith("v4/"), p["id"]
        assert read_off_clean(p["read_off"], p["read_words"]), p["id"]
        for k in ("expectation", "battery_expect_q", "model_role",
                  "model_expect", "pins"):
            assert k in p["meta"], (p["id"], k)
        assert p["meta"]["model_role"] in ("predict", "baseline"), p["id"]
        assert p["meta"]["model_expect"] in ("match", "fail", "refused",
                                             "raw"), p["id"]
        assert set(p["expected"]) >= {"ieee", "raw", "regs", "stores", "refused"}
    # quarantines load-bearing (§1.1): poison forms ONLY in the tail group
    tail0 = min(i for i, p in enumerate(ag) if p["battery"] == "tail")
    for p in ag[:tail0]:
        assert not poison_form(p["words"]), p["id"]
        assert not ee00_band_read(p["read_off"], p["read_words"]), p["id"]
    assert all(p["battery"] == "tail" for p in ag[tail0:]
               if poison_form(p["words"]) or ee00_band_read(p["read_off"],
                                                            p["read_words"]))
    ff = [p for p in ag if p["words"] == FF71_WORDS]
    assert len(ff) == 1, ff
    assert ag[-1]["id"] == ff[0]["id"], "the ff71 row must be agenda-LAST"
    assert ff[0].get("terminus") and ff[0]["seed"] == NSEED - 1
    assert len([p for p in ag if p["words"] == FF71_IN_SLOT]) == NSEED
    blocked = [p for p in ag if p.get("blocked")]
    print(f"stage law: 0 truncation violations (max staged "
          f"{max(len(p['words']) for p in ag)} words); BLOCKED rows: "
          f"{len(blocked)} {sorted({p['blocked'] for p in blocked})}")

    all_seeds = seeds()
    q = ref_model().quant

    def rows(bat):
        return [p for p in ag if p["battery"] == bat]

    # ---- controls: the model pins bit-exact r3 = r0 + r1
    for p in rows("ctl"):
        s = all_seeds[p["seed"]]
        assert not p["expected"]["refused"], p["id"]
        assert p["expected"]["ieee"][3] == f32_to_u32(q(s[0] + s[1])), p["id"]
        assert p["meta"]["pins"]["law"].startswith("r3 = r0 + r1")
    assert len([p for p in rows("ctl") if "/start/" in p["id"]]) == NSEED
    assert len([p for p in rows("ctl") if "/end/" in p["id"]]) == NSEED

    # ---- #1: sub-law + tail-law metadata RECORDED on every row (falsifiable
    # baseline, never asserted true); the register-lane NO-SHADOW baseline is
    # the model's own prediction (no shadow positions in the model)
    for p in rows("1"):
        pins = p["meta"]["pins"]
        assert "sub_law" in pins and "tail_law" in pins, p["id"]
        assert p["meta"]["model_role"] == "baseline"
        assert p["meta"]["model_expect"] == "fail"
    n_ld = len([p for p in rows("1") if p["meta"]["pins"].get("sweep") == "cell-index"])
    assert n_ld == 8 * NSEED * 2, n_ld

    # ---- #3: the layout-DB baseline = the model's own decode: every corpus
    # form + boundary form simulates (no refusal), layout pin present; the
    # corpus counts ARE the census: 100 len5 + 13 len7
    # the corpus law: 100 len5 + 13 len7 catalog forms (census 03b0/5,
    # 03b0/7). Rows are keyed by FORM INDEX (the pinned rig-safe program
    # collapses field diversity into few distinct word sets — the pin law
    # (rig safety) drives transfer references to sentinel cells, recorded)
    n5 = len({p["meta"]["pins"]["form_index"] for p in rows("3")
              if p["meta"]["pins"]["family"] == "0x3b0/len5"
              and "form_index" in p["meta"]["pins"]})
    n7 = len({p["meta"]["pins"]["form_index"] for p in rows("3")
              if p["meta"]["pins"]["family"] == "0x3b0/len7"
              and "form_index" in p["meta"]["pins"]})
    assert n5 == 100 and n7 == 13, (n5, n7)
    for p in rows("3"):
        assert not p["expected"]["refused"], (p["id"], p["expected"]["refused"])
        assert p["meta"]["pins"].get("layout") == "CCTTR", p["id"]
        assert p["meta"]["model_expect"] == "match"   # falsifiable recorded
    assert len([p for p in rows("3")
                if p["meta"]["pins"].get("boundary")]) == 4 * NSEED

    # ---- #6: the ranked stratum is mechanical and covers the corpus;
    # the thin-27 control stratum carries its predicted-divergence cluster
    top, thin, wtotal = coverage_stratum()

    def base_ids(ps):
        out = set()
        for p in ps:
            if p["seed"] != 0:
                continue
            k = p["id"].rsplit("/s0", 1)[0]
            out.add(k.removesuffix("/win").removesuffix("/max"))
        return out

    n6 = len(base_ids([p for p in rows("6")
                       if not p["meta"]["pins"].get("thin")]))
    assert n6 == len(top), (n6, len(top))
    assert sum(top.values()) >= 0.9 * wtotal, (sum(top.values()), wtotal)
    assert len(thin) == 27, len(thin)
    nthin = len(base_ids([p for p in rows("6") if p["meta"]["pins"].get("thin")]))
    assert nthin == 27, nthin
    for p in rows("6"):
        assert not p["expected"]["refused"], p["id"]
        assert p["meta"]["model_expect"] == "match"
        if p["meta"]["pins"].get("thin"):
            assert "thin-27" in p["meta"]["pins"]["cluster"], p["id"]
    # the 0x3b0/len6 12/12 control stratum rides #6 (len6 = the promoted
    # length of the class; the layout-DB form of the promoted set)
    assert [p for p in rows("6") if "/0x3b0/len6/" in p["id"]], \
        "the len6 control stratum must ride #6"

    # ---- #4: the model abstains on every 0x001F position (v3 #11 pattern);
    # the v3 RECORDED RUNTIME position law (pos0/2 STOP, pos1 CONTINUE,
    # pos3 mixed) rides per-form — pos1 is the recorded model/runtime
    # divergence. Zero-length-header: the model CONTINUES at pos 0/2/3 and
    # ABSTAINS at pos1 (the shifted walk hits the AB pattern as a length-1
    # group); the loader STOP law is VERIFIED, runtime OPEN — the model
    # behaviour is the recorded falsifiable baseline per position
    for p in rows("4"):
        pins = p["meta"]["pins"]
        assert pins["postamble_present"], p["id"]
        if pins["terminator"] == "0x1f":
            assert p["expected"]["refused"], p["id"]
            assert p["meta"]["model_expect"] == "refused", p["id"]
            assert "v3 RECORDED RUNTIME position law" in pins["walk_law"], p["id"]
        else:
            assert bool(p["expected"]["refused"]) == (pins["position"] == 1), \
                (p["id"], p["expected"]["refused"])
            assert p["meta"]["model_expect"] == (
                "refused" if pins["position"] == 1 else "fail"), p["id"]
    assert {p["meta"]["pins"]["position"] for p in rows("4")} == {0, 1, 2, 3}

    # ---- #5: recorded model write-set on every row (§2: baselines recorded,
    # never asserted true); NO in-slot executor form outside the tail
    for p in rows("5"):
        assert p["meta"]["model_role"] == "baseline", p["id"]
        assert p["meta"]["model_expect"] == "fail", p["id"]
        assert p["words"] != FF71_IN_SLOT, p["id"]
    fam5 = collections.Counter(p["meta"]["pins"]["family"] for p in rows("5"))
    assert fam5["unitB body-slot"] == 240 and fam5["xfer_0ff0"] == 48 \
        and fam5["xfer_0a80"] == 48 and fam5["x9by_c9b3"] == 96, dict(fam5)

    # ---- #7: the expectation is FLIPPED by the v3 divergence record and
    # carried on every row; the model's pair-write baseline is asserted
    # consistent (writes ⊆ {d, d+1 mod 8, 0}); rig forms = model refusal
    for d in range(6):
        enc = [p for p in rows("7") if p["meta"]["pins"].get("d") == d
               and p["meta"]["pins"]["form"].startswith("encodable")]
        rig = [p for p in rows("7") if p["meta"]["pins"].get("d") == d
               and p["meta"]["pins"]["form"].startswith("v1 rig")]
        sent = [p for p in rows("7") if p["meta"]["pins"].get("d") == d
                and "sentinel" in p["meta"]["pins"]["form"]]
        assert len(enc) == len(rig) == len(sent) == NSEED, (d, len(enc), len(rig),
                                                            len(sent))
        pair = {d, (d + 1) % 8}
        for p in enc + sent:
            w = [i for i in range(8)
                 if abs(p["expected"]["regs"][i] - q(all_seeds[p["seed"]][i])) > 1e-12]
            assert set(w) <= pair | {0}, (p["id"], d, w)
            p["meta"]["pins"]["model_writes_observed"] = w
            assert "pair" in p["meta"]["pins"]["v3_recorded"], p["id"]
        assert any(set(p["meta"]["pins"]["model_writes_observed"]) >= pair
                   for p in enc), f"newton d{d}: no pair-write seed"
        for p in rig:
            assert p["expected"]["refused"], p["id"]
            assert p["meta"]["model_expect"] == "refused"

    # ---- #2: the write set RECORDED per row (never asserted true); the
    # bank-lane rows read SAFE windows only; the model's bank read predicts
    # the unwritten-cell law (all zeros) — recorded, open measurement
    for p in rows("2"):
        pins = p["meta"]["pins"]
        assert "model_write_set" in pins, p["id"]
        assert set(pins["model_write_set"]) >= {"write_set_regs",
                                                "write_set_cells"}
        assert not ee00_band_read(p["read_off"], p["read_words"]), p["id"]
        assert not poison_form(p["words"]), p["id"]
        if pins["lane"] == "bank":
            assert p["read_off"] == 0xE930, p["id"]
            assert all(w == 0 for w in p["expected"]["ieee"]), p["id"]
        assert p["meta"]["model_expect"] == "fail"

    # ---- tail: the four poison families + controls-end + terminus
    tail = rows("tail")
    fam_t = collections.Counter(p["id"].split("/")[2] for p in tail)
    assert fam_t["in-slot-8f60"] == NSEED and fam_t["store-8ee0"] == NSEED \
        and fam_t["sweep-8ee0"] == NSEED and fam_t["read-ee00"] == NSEED \
        and fam_t["ff71"] == 1, dict(fam_t)
    assert tail[-1]["id"] == ag[-1]["id"]

    # ---- agenda order law (design §3)
    order = [p["battery"] for p in ag]

    def first(bat):
        return min(i for i, b in enumerate(order) if b == bat)

    seq = ["ctl", "1", "3", "6", "4", "5", "7", "2", "tail"]
    assert [first(b) for b in seq] == sorted(first(b) for b in seq), \
        f"agenda order violates design §3: {[first(b) for b in seq]}"
    ctl_end_idx = [i for i, p in enumerate(ag) if "/ctl/end/" in p["id"]]
    tail_idx = [i for i, p in enumerate(ag) if p["battery"] == "tail"]
    assert min(tail_idx) < min(ctl_end_idx), "poison tail BEFORE controls end"
    assert max(tail_idx) == len(ag) - 1, "ff71 terminus agenda-LAST"

    # ---- fake campaign: every row classifies match/model-refused; resume,
    # report, rigged mismatch, crash-pause, --skip, decay + CURE laws.
    nb = len(blocked)
    jp = tmp / "journal4.jsonl"
    rc = run4(Fake4Adapter(ag, FakeProbe4(ag), jp), jp)
    assert rc == 0, rc
    assert len(journal_done(jp)) == len(ag) - nb, (len(journal_done(jp)), len(ag))
    recs = [json.loads(l) for l in jp.read_text().splitlines()]
    assert sum(1 for r in recs if r["status"] == "blocked") == nb
    assert run4(Fake4Adapter(ag, FakeProbe4(ag), jp), jp) == 0    # resume no-ops
    assert len(journal_done(jp)) == len(ag) - nb
    rp = tmp / "report4.json"
    report4(jp, rp)
    data = json.load(open(rp))
    vs = [r["verdict"] for b in data["v4_verdicts"].values() for r in b.values()]
    assert vs and all(v in ("match", "model-refused") for v in vs), set(vs)
    assert set(data["v4_verdicts"]) == set(by_bat), data["v4_verdicts"].keys()
    assert data["pre_registered"], "the report carries the pre-registered expectations"
    # the terminus + tail zero-read law: a faked poison tail reads zeros and
    # is EXCLUDED from verdicts as sidecar (data-quality law)

    class ZeroTail(Fake4Adapter):
        def run_words(self, words, read_off=0x10, read_words=8):
            if words in (FF71_IN_SLOT, [0x0A02, CELL_8EE0],
                         [0x0A03, 0x9FE0, CELL_8EE0]) \
                    or (read_off == 0xEE00 and self.cur is not None):
                self.fake.serve("tail/zero")
                return self._poisoned(read_words)
            return super().run_words(words, read_off, read_words)

    jz = tmp / "journal4_tail.jsonl"
    assert run4(ZeroTail(ag, FakeProbe4(ag), jz), jz) == 0
    rz = tmp / "report4_tail.json"
    report4(jz, rz)
    dz = json.load(open(rz))
    assert dz["sidecar"].get("poison-window-zero-read", 0) >= 12, dz["sidecar"]
    assert all(r["verdict"] in ("match", "model-refused")
               for b in dz["v4_verdicts"].values() for r in b.values())

    # a rigged device (one row's IEEE lane perturbed) scores mismatch
    rig = [p for p in rows("3") if not p["expected"]["refused"]][0]
    jp2 = tmp / "journal4_rig.jsonl"
    run4(Fake4Adapter(ag, FakeProbe4(ag, nudge=rig["id"]), jp2), jp2)
    rp2 = tmp / "report4_rig.json"
    report4(jp2, rp2)
    d2 = json.load(open(rp2))
    tags = [r["verdict"] for b in d2["v4_verdicts"].values() for r in b.values()]
    assert "mismatch" in tags, tags[:4]

    # crash-pause on the v4 agenda, then resume completes it
    cp = tmp / "journal4_crash.jsonl"
    assert run4(Fake4Adapter(ag, FakeProbe4(ag, crash_after=9), cp), cp) == 3
    recs = [json.loads(l) for l in cp.read_text().splitlines()]
    assert sum(1 for r in recs if r["status"] == "crash") == 1
    assert run4(Fake4Adapter(ag, FakeProbe4(ag), cp), cp) == 0
    assert len(journal_done(cp)) == len(ag) - nb

    # --skip honors the quarantine law
    sp = tmp / "journal4_skip.jsonl"
    skipped = f"v4/tail/ff71/s{NSEED - 1}"
    assert run4(Fake4Adapter(ag, FakeProbe4(ag), sp, skip=(skipped,)), sp,
                skip=(skipped,)) == 0
    assert len(journal_done(sp)) == len(ag) - nb - 1, len(journal_done(sp))

    # decay + CURE law (trip-3 supervisor law at runner level): a dead rig
    # arms the fresh-poke control, auto-cures, gates 12/12, and STOPS LOUD
    # when the cure fails
    dp = tmp / "journal4_decay.jsonl"
    assert run4(DeadDevice4(ag, FakeProbe4(ag), dp), dp) == 3
    recs = [json.loads(l) for l in dp.read_text().splitlines()]
    assert any(r["status"] == "cure-attempt" for r in recs), recs[-2:]
    assert any(r["status"] == "cure-gate" and r["n"] < NSEED for r in recs)
    assert any(r["status"] == "decay" for r in recs), recs[-2:]

    # the cure RESUMES: a rig that revives at the ff70 cure completes the
    # agenda (auto-cure at STOP + 12/12 resume gate, journal append-only)
    gp = tmp / "journal4_cure.jsonl"
    assert run4(CuredDevice4(ag, FakeProbe4(ag), gp), gp) == 0
    recs = [json.loads(l) for l in gp.read_text().splitlines()]
    gates = [r for r in recs if r["status"] == "cure-gate"]
    assert gates and all(r["n"] == NSEED for r in gates), gates[:2]
    assert sum(1 for r in recs if r["status"] == "cured") == len(gates)
    assert len(journal_done(gp)) == len(ag) - nb

    # BLOCKED rows fail LOUD at bench, never silently: journalized + not run
    bp = tmp / "journal4_blocked.jsonl"
    probe = {"id": "v4/tail/blocked-fixture/s0", "battery": "tail", "seed": 0,
             "words": [0x0C03, 0xFFE0, 0xC1F4],   # st r7 -> bank 6 (HW store)
             "read_off": 0x10, "read_words": 8,
             "expected": simulate4([0x0C03, 0xFFE0, 0xC1F4], all_seeds[0],
                                   0x10, 8),
             "meta": {"expectation": V4_EXPECT["tail"],
                      "battery_expect_q": V4_EXPECT["tail"],
                      "model_role": "baseline", "model_expect": "fail",
                      "pins": {}}}
    banks = model_write_banks(probe["expected"])
    assert banks & set(HW_STORE_BANKS), banks    # the fixture IS hw-targeted
    probe["blocked"] = f"BLOCKED:hw-store-target {sorted(banks)}"
    assert run4(Fake4Adapter([probe], FakeProbe4([probe]), bp), bp,
                agenda=[probe]) == 0
    recs = [json.loads(l) for l in bp.read_text().splitlines()]
    assert any(r["status"] == "blocked" for r in recs), recs
    assert not journal_done(bp), "BLOCKED rows are never `done`"

    print(f"selftest4: {len(ag)} rows / {len(by_bat)} batteries certified — "
          f"every row decodes/stages/predicts (dspref, 12 seeds), "
          f"expectation metadata on every row, 0 truncation violations, "
          f"agenda order per design §3, poison forms TAIL-only (E0E0 never; "
          f"ff71 1 terminus agenda-LAST, 8f60 in-slot/0x8EE0/0xEE00 = "
          f"{NSEED} each in the tail group), pinned model predictions "
          f"asserted (#3/#6 decode, #7 pair writes, #4 0x001F abstain), "
          f"recorded-falsifiable baselines RECORDED never asserted (#1, #2, "
          f"#4 zlen, #5, tail), match/resume/report/crash-pause/--skip/"
          f"decay-cure/12-12-gate-resume/BLOCKED-loud laws exercised")
    return 0


# ============================================================================
# probes v5 — design docs/kernels/probes_v5_design.md (2026-12-11, FROZEN
# pre-bench). 7 law-material batteries + controls + the poison TAIL; v5-8
# parked (no rows). Row shape inherited from agenda4; config-state phase
# rides meta.pins (§5(b)); cure-window sidecar law EXTENDED per §1.9
# (tools/probe5_cure_windows.py).
# ============================================================================

JOURNAL5 = ROOT / "docs" / "kernels" / "probe5_journal.jsonl"
REPORT5 = ROOT / "docs" / "kernels" / "probe5_campaign_report.json"

TERMINUS5 = f"v5/tail/ff71/s{NSEED - 1}"

# §2 expectations, condensed to the per-battery carrier on every row
V5_EXPECT = {
    "ctl": "rig control: 12/12 bit-exact r3 = r0 + r1 on a FRESH seed poke "
           "(§1.4); all-zero + failed fresh-poke control = cure cycle "
           "(0a02 ff70, 12/12 gate), gate FAIL = STOP human power-cycle",
    "1": "letter-granular write observability (named item 1): sentinel-driven "
         "letter-position sweep on 0x3b0 len5/len7 canonical forms; the "
         "layout-DB letter-write claim is the RECORDED falsifiable baseline "
         "(#3-reg-pos1 REFUTED, 1,058/1,173 device 0.0 — expect mostly "
         "non-landing). PRE-REGISTERED success = 12-seed SEPARABILITY of the "
         "(a) seed-echo / (b) sentinel-tracking / (c) constant-word "
         "classification per (form, slot, lane), NOT all-(a); falsifier = "
         "every letter reads (a) under sentinel drive (write-landing not "
         "observable on the register lane — named, writability law stays "
         "ungateable on this transport)",
    "2": "0x1f-slot live-content identity (named item 2): each live dump "
         "word classifies (a) seed-tracking / (b) prior-seed echo (pass-2 "
         "no-repoke law) / (c) constant-across-seeds (words + stability, "
         "lens law, NO numeric reading); success = complete per-word class "
         "map, no unclassifiable residue; recorded baseline: 119/120 "
         "model-refused rows read LIVE, zlen all-live (probe4 #4-0x1f-dump)",
    "3": "E-bank write journal across audio-router config states (named "
         "item 3, FLAGSHIP): all forms latch-class (§1.1 wider band — "
         "cure-window battery). PRE-REGISTERED: (i) unwritten-cell zero law "
         "reproduces (91/96, v4 #2) on non-write lanes; (ii) bank-visible "
         "write events EXIST (5 live reads, v4 #2); (iii) E930-37 mirror "
         "discriminator: sentinel-from-r2 rows return the sentinel at "
         "0xE934..37 on a NON-LATCHING boot (r2-sentinel rows; NOT the "
         "seed-r4 grid value). Lane-5 decode matrix for 0xc02cc000: NOT a "
         "BMC_INIT match (router values are u32 0x801/0xC01), grid "
         "fingerprint PRESENT, PRE-REGISTERED CONSTANT across S0/S1/S2 — "
         "FALSIFIER = the word changes between phases (config-linked). "
         "Success = (form, source, state, lane) cells classify "
         "write/drop/latch; separability, not a value",
    "4": "seed-including-0.0 xfer (named item 4): with r0 = 0.0 (the "
         "missing sentinel, mov r0 #0 — §5(g) build-assert), the mode-3 form "
         "leaves r0 = 0.0 (probe3 B3 12/12 + v4 12/48 seed-conditioned "
         "shape: 0.0-in ⇒ 0.0-out per carrier); 1.3/seed-source rows are "
         "the absence controls. Falsifier: a non-zero word lands on "
         "0.0-source rows (shape record REFUTED, mode-3 address law "
         "re-opens). No number claims: r0 scored as words + stability",
    "5": "newton d0..d5 pair-shape (named item 5): pair writes (d, d+1 mod "
         "8) stay RARE (≈1/144 recorded, probe4 #7-newton; the v4 FLIP is "
         "REFUTED — recorded baseline, not the model). Pair-shape scored on "
         "clean lanes 0..3 as WORDS + stability; lanes 4..7 carry "
         "device-internal state (LAW-S record). Success = separable "
         "per-(d, form) write map; falsifier of the recorded reading = pair "
         "shape DOMINATES the clean lanes on 12 seeds for some d",
    "6": "st-win multi-store tail vs LAW-S (named item 6): N = 1..5 window "
         "stores with pairwise-distinct sentinel sources; PRE-REGISTERED "
         "(falsifiable): LAW-S reproduces — tail = quantize(E[-2]) with E = "
         "the window-region WRITE event stream (seed preamble fills + "
         "stores, one per group; grid LOAD groups do NOT count; 150 rows "
         "fixed 0 broken, offsets bic (1,3), L6 (2,2), probe4 (2,2,2)). "
         "Falsifiers recorded per row: tail = quantize(E[-1]) (bic family) "
         "or store-target-cell echo (STORE-RESULT law at the window lane). "
         "Success = the tail offset law resolved per store-count",
    "7": "post-latch/pre-cure interconnect state (census discriminator (b), "
         "hypothesis 2): 3 latch-class triggers × 2 seed windows: baseline "
         "read-set → trigger → POST read-set BEFORE any cure. PRE-REGISTERED: "
         "the POST/peek state DIFFERS from the baseline after ANY latch form "
         "(armed handshake state is READABLE, latch set = FORMS not values). "
         "On latching boots the armed evidence is the ARM-side peek@ sidecar "
         "(journalized BEFORE the cure fires; 0x4110_x310 reads F000_0000 on "
         "a HEALTHY rig — differential only); on non-latching boots the POST "
         "rows run live and ARE the armed reads. FALSIFIER: baseline-identical "
         "POST + zero peek differentials (rig cure-BLIND at this granularity "
         "— hypothesis 2 WEAKENED, both directions are law material). "
         "Scoring = WORDS + stability (lens law), no numeric reading",
    "tail": "poison-group TAIL (§1.1 grouped per design §3: in-slot 8f60, "
            "store-8ee0, sweep-8ee0, sweep-8e20, sweep-8e40, read-ee00): "
            "zero readback = the row COMPLETED; the runner auto-cures "
            "0a02 ff70 + 12/12 gate; answers recorded raw, no promotion",
}

# §2 v5-8 / §5: parked row classes — NO agenda5 rows; selftest5 asserts the
# parked list BY NAME (never silently dropped).
V5_PARKED = [
    {"battery": "v5-8", "name": "second-DSP-unit probe (census discriminator (c))",
     "status": "BLOCKED:probe-transport-single-unit", "rows": 0,
     "gap": "DspProbe chan field + probe-handler chan support + row unit "
            "field (design §2 v5-8, §5(c)); bench-lite peek-map half rides "
            "the runner peek hook (§5(b))"},
    {"battery": "census-iomd-stores",
     "name": "census IOMD-store discriminators st r_k,[0x623c]/[0x66bf]",
     "status": "BLOCKED:hw-store-target", "rows": 0,
     "gap": "design §5(d): banks 3/6/7 store ban (VERIFIED rig safety); the "
            "IOMD-presence question routes through v5-7 READS + peek"},
    {"battery": "scheduler-fband",
     "name": "scheduler-zone (F-band) write probes (0xEE9C, 0xEEDE, ...)",
     "status": "PARKED:poison-adjacent-by-construction", "rows": 0,
     "gap": "design §5(e): ff71/ff70 ARE scheduler-domain references; "
            "F-band reads unrecorded risk; rides v5-7's peek channel (v6)"},
    {"battery": "e0e0-counter",
     "name": "counter N-samples-apart identity on the E0E0 family",
     "status": "QUARANTINED:e0e0-never-generated", "rows": 0,
     "gap": "design §5(f): the E0E0 read stays quarantined; the E000-E007 "
            "NOP-pair rows in v5-7 answer the census mod-512 discriminator"},
]

# §1.1 WIDER latch band (trip-4 lesson): the E-band (bank 4, 0x8000..0x9FFF)
# store/transfer forms latch at bench — the 0x8EE0 cell, the 0x8E20/0x8E40
# sweeps, the thru 0x8E93 form and the in-slot 8f60 executor shape. A raw16
# IMMEDIATE landing in the band (fit data words) is NOT the store shape
# (v4 law preserved); register-indirect mode-3 reps (7/9-word groups, mode
# 0xFF0 address) ran clean ×48 rows on trip 4 and are NOT latch.
LATCH_BANK = 4                                   # 0x8000..0x9FFF E-bank


def latch_form5(words):
    """§1.1 poison classes at form level, WIDENED law: the ff71 system-start
    shape, the 8f60 in-slot executor, and ANY bank-4 (E-band) store/transfer
    cell reference: 2-word transfer forms (class 0x050) at bank-4 cells, and
    3-word transfer stores (mode 0x00/0xFE, R >= 8) at bank-4 cells.
    Latch-class rows live ONLY in cure-window batteries {3, 7} or the TAIL."""
    if words == FF71_WORDS or words == FF71_IN_SLOT:
        return True
    i = 0
    while i < len(words):
        n = words[i] & 0x1F or 1
        grp = words[i:i + n]
        cls = (grp[0] >> 5) & 0x7FF
        if len(grp) == 2 and cls == 0x050 and (grp[1] >> 13) == LATCH_BANK:
            return True
        if len(grp) == 3 and cls == 0x050 and (grp[1] >> 12) >= 8 \
                and ((grp[1] >> 4) & 0xFF) in (0x00, 0xFE) \
                and (grp[2] >> 13) == LATCH_BANK:
            return True
        i += n
    return False


def hw_store_target5(words):
    """§1.6: form-level probe stores into hardware banks 3/6/7 (IOMD/params/
    hardware state) = BLOCKED:hw-store-target (journalized loud, never
    silent; §5(d): the 0x623c/0x66bf census forms land here)."""
    hits = []
    i = 0
    while i < len(words):
        n = words[i] & 0x1F or 1
        grp = words[i:i + n]
        cls = (grp[0] >> 5) & 0x7FF
        cell = None
        if len(grp) == 2 and cls == 0x050:
            cell = grp[1]
        if len(grp) == 3 and cls in (0x050, 0x060) and (grp[1] >> 12) >= 8:
            cell = grp[2]
        if cell is not None and (cell >> 13) in HW_STORE_BANKS:
            hits.append(f"{cell:04x}")
        i += n
    return hits


def window_write_events(prog, seed):
    """LAW-S E-stream (probe4_shadow_verdicts.json): the window-region
    (0x0780..0x079F) WRITE events IN PROGRAM ORDER, one per instruction
    group — grid LOAD groups read cells and do NOT count; seed-preamble
    fills DO count. Returns the list of written values."""
    dspref = ref_model()
    m = dspref.Machine()
    m.regs = list(seed)
    for i, v in enumerate(seed):
        m.mem[0xA000 + i] = v
    full = RIG_PREAMBLE + list(prog)
    win = range(0x0780, 0x07A0)          # the flat mem has 0x10000 words:
    prev = {c: m.mem.get(c, 0.0) for c in win}   # watch ONLY the window
    ev = []
    i = 0
    while i < len(full):
        n = full[i] & 0x1F or 1
        grp = full[i:i + n]
        try:
            m.run(grp)
        except (ValueError, IndexError):
            break
        for c in win:
            v = m.mem.get(c, 0.0)
            if v != prev[c]:
                ev.append(v)
                prev[c] = v
        i += n
    return ev


# v5-7 ARM-side peek list (design §2 v5-7 / §5(a)): console `peek` reads —
# the DSP-side read path is MUTED while latched (trip-3 recovery evidence).
PEEK5 = (
    (0x4110_8310, 1, "DSP4 control block +0x310 (run/task word; reads "
                     "F000_0000 EVEN on a HEALTHY rig — differential only)"),
    (0x4110_8318, 1, "DSP4 control block +0x318 (task mask)"),
    (0x4113_C080, 2, "IOMD0 window: DAC words 6020/6021 -> 0x4113_C080/84"),
    (0x4110_0030, 1, "DSP_SYS +0x30 (sample counter)"),
    (0x4110_0048, 1, "DSP_SYS +0x48 (EDM monitor, Vol II debug-page law)"),
    (0x4110_0058, 1, "DSP_SYS +0x58 (IDM monitor, Vol II debug-page law)"),
)

# v5-1 letter-slot sentinels: distinct NON-grid values (§1.4 VALUES set has
# none of these); the raw16 encoding law is sentinel_load's (imm16).
V5_SENTINELS = [1.3, -2.7, 3.3, -1.7, 2.9, -3.1, 4.2]

# v5-3 forms (§2 D): ALL latch-class — catalog class-0x050 E-forms cat0/cat1
# (their cell refs 0x623c/0x66bf are bank-3 = hw-store-target: the rows
# journalize BLOCKED loud, design §1.6/§5(d) + 2026-12-11 amendment), the
# thru form, the two named sweeps, and the census register-source
# discriminators ("sentinel V from r2 (not r4)" verbatim, e_cell_census d).
def _v5_3_forms():
    forms = [(f"cat{i}", list(ins))
             for i, (_, ins) in enumerate(catalog_instances(0x050, 3, limit=2))]
    forms += [("thru_8e93", [0x0A02, 0x8E93]),
              ("sweep_8e20", [0x0A03, 0x9FE0, 0x8E20]),
              ("sweep_8e40", [0x0A03, 0x9FE0, 0x8E40])]
    m2 = sentinel_load(2, 1.3)
    m4 = sentinel_load(4, -2.7)
    assert m2 and m4, "sentinel mov not encodable (§5(g) fail-loud)"
    forms += [("src_r2_1.3", m2 + [0x0A03, 0xAFE0, 0x8E93]),
              ("src_r4_-2.7", m4 + [0x0A03, 0xCFE0, 0x8E93])]
    return forms


# v5-7 baseline/post read-set (11 rows, seed-independent by design): 5 IOMD
# bank-3 windows (Vol II §7.1), 2 bank-2 tap/EDM anchors, the bank-7 E000
# counters (NOT the quarantined E0E0), 2 NOP-pair double-read rows (the
# census "N samples apart" discriminator, 6-NOP pad), SAFE E930.
V5_7_NOPPAIR = [0x0C03, 0x0FE0, 0xE000] + [0x0001] * 6 + \
               [0x0C03, 0x1FE0, 0xE000] + \
               [0x0C03, 0x8FE0, 0x0790, 0x0C03, 0x9FE0, 0x0791]


def _v5_7_readset():
    rows = [(f"iomd_{off:04x}", [0x0001], off)
            for off in (0x6000, 0x6008, 0x6010, 0x6018, 0x6020)]
    rows += [(f"tap_{off:04x}", [0x0001], off) for off in (0x4000, 0x4300)]
    rows += [("counters_e000", [0x0001], 0xE000)]
    rows += [("noppair_a", V5_7_NOPPAIR, CELL_WINDOW),
             ("noppair_b", V5_7_NOPPAIR, CELL_WINDOW)]
    rows += [("e930_safe", [0x0001], 0xE930)]
    assert len(rows) == 11, len(rows)
    return rows


V5_7_TRIGGERS = {"t8e20": [0x0A03, 0x9FE0, 0x8E20],
                 "t8e40": [0x0A03, 0x9FE0, 0x8E40],
                 "tinslot8f60": FF71_IN_SLOT}


def agenda5():
    """the v5 agenda, design §3 order: ctl start -> v5-1 -> v5-4 -> v5-5 ->
    v5-6 -> v5-2 (agenda-safe) -> v5-3 S0 -> (tone on) -> v5-3 S1 -> v5-3 S2
    -> (tone off) -> v5-7 -> poison TAIL -> ctl end -> ff71 terminus LAST."""
    global _agenda5_cache
    if _agenda5_cache is None:
        _agenda5_cache = _agenda5_build()
    return _agenda5_cache


_agenda5_cache = None


def _agenda5_build():
    probes = []
    all_seeds = seeds()
    blocked = []

    def add(pid, battery, words, read_off, read_words, si, role,
            model_expect, pins=None, phase="S0", repoke=True):
        ok, why = stage_words4(words, read_off, read_words)
        if not ok:
            raise AssertionError(f"{pid}: stage law violated: {why}")
        if not read_off_clean(read_off, read_words):
            raise AssertionError(f"{pid}: reads the quarantined E0E0 poison window")
        for w in words:
            if POISON_READ[0] <= w <= POISON_READ[1]:
                raise AssertionError(f"{pid}: E0E0 word in the program")
        if battery not in ("3", "7", "tail") and \
                (latch_form5(words) or ee00_band_read(read_off, read_words)):
            raise AssertionError(
                f"{pid}: latch-class form outside the cure-window group "
                f"{{3, 7, tail}} (§1.1 wider 0x8Exx band)")
        sim = simulate4(words, all_seeds[si], read_off, read_words)
        meta = {"expectation": V5_EXPECT[battery],
                "battery_expect_q": V5_EXPECT[battery],
                "model_role": role, "model_expect": model_expect,
                "pins": dict({"config_state": phase}, **(pins or {}))}
        row = {"id": pid, "battery": battery, "seed": si,
               "words": list(words), "read_off": read_off,
               "read_words": read_words, "expected": sim, "meta": meta}
        if not repoke:
            row["repoke"] = False              # v5-2 pass-2 no-repoke law
        hw = hw_store_target5(words)
        if hw:
            row["blocked"] = f"BLOCKED:hw-store-target {sorted(set(hw))}"
            blocked.append(pid)
        probes.append(row)
        return row

    def lens_pins(lane, extra=None):
        """lens law (BENCH 2026-12-11): rows carry RAW hex + the word/
        stability scoring hooks; numeric reading is NOT claimed."""
        p = {"lens": {"lane": lane,
                      "word": "report5: per-position RAW-word frequency",
                      "stability": "report5: max word frequency / n (words + "
                                   "stability stats, no numeric reading)",
                      "grid_fingerprint_flag":
                          "raw word low 16 bits zero = RAW-grid quantized "
                          "live state (flagged, not read as a float)"}}
        if extra:
            p.update(extra)
        return p

    # ---- session-start controls (12, fresh seed poke, §1.4)
    for si in range(NSEED):
        add(f"v5/ctl/start/s{si}", "ctl", CTRL_WORDS, 0x10, 8, si,
            "predict", "match",
            {"law": "r3 = r0 + r1, bit-exact, FRESH seed poke (§1.4)",
             "want": all_seeds[si][0] + all_seeds[si][1]},
            phase="S0")

    # ---- v5-1 letter-granular write observability (named item 1): one
    # letter slot per row carries a distinct non-grid raw16 sentinel, the
    # rest ride the seed grid; transfers pinned (rig-safety law); window-
    # lane rows only where the form pins transfers; controls all-sentinel /
    # all-seed per length. The layout-DB letter-write claim is the RECORDED
    # falsifiable baseline (REFUTED battery-wide) — separability is the
    # pre-registered success, no value claimed.
    cat5 = catalog_all(0x3B0, 6)
    cat7 = catalog_all(0x3B0, 8)
    v51_forms = [("cat000_len5", list(cat5[0][1])),
                 ("cat049_len5", list(cat5[49][1])),
                 ("min_len5", [(0x3B0 << 5) | 6] + fitted_body("0x3b0/len5", "min")),
                 ("cat000_len7", list(cat7[0][1])),
                 ("min_len7", [(0x3B0 << 5) | 8] + fitted_body("0x3b0/len7", "min"))]
    # Window-lane scope (2026-12-11 §6 amendment #3): ALL five canonical
    # forms pin transfers (pin law: word 2 -> 0x790 in both lengths, word 3
    # -> 0x791 in len7), so "window-lane rows where the form pins transfers"
    # is scoped by the binding §2 budget (420 = 348 + 24 + 48): the 24
    # window rows ride exactly the catalog-000 forms (the design's canonical
    # names) at the transfer-PINNING source slot (slot 1 — the only slot
    # whose sentinel provably lands in a window cell under the pin law).
    v51_win = {("cat000_len5", 1), ("cat000_len7", 1)}
    for tag, form in v51_forms:
        L = len(form) - 1
        for slot in range(L):
            f2 = list(form)
            f2[1 + slot] = raw16_encode(V5_SENTINELS[slot])
            letters = ref_model().template(f2) or ""
            pinned, plog = pin_transfers(f2, letters)
            prog = SEED_PREAMBLE + pinned
            pins = {"family": f"0x3b0/len{L}", "form": tag, "slot": slot,
                    "letter": (letters[slot] if slot < len(letters) else "?"),
                    "sentinel": V5_SENTINELS[slot], "letters": letters,
                    "transfers": plog,
                    "recorded_baseline": "layout-DB letter-write claim REFUTED "
                                         "battery-wide (probe4 #3-reg-pos1: "
                                         "1,058/1,173 pos-1 diff rows device "
                                         "0.0) — expect mostly non-landing",
                    "success_law": "per (form, slot, lane) 12-seed "
                                   "classification (a) seed-echo / (b) "
                                   "sentinel-tracking / (c) constant word "
                                   "must be SEPARABLE and NOT all-(a)"}
            for si in range(NSEED):
                add(f"v5/1/{tag}/slot{slot}/regs/s{si}", "1", prog, 0x10, 8,
                    si, "baseline", "fail", dict(pins, **lens_pins("register")))
            if (tag, slot) in v51_win:
                for si in range(NSEED):
                    add(f"v5/1/{tag}/slot{slot}/win/s{si}", "1", prog,
                        CELL_WINDOW, 8, si, "baseline", "fail",
                        dict(pins, read="store targets",
                             **lens_pins("window")))
    for tag, form in (("cat000_len5", list(cat5[0][1])),
                      ("cat000_len7", list(cat7[0][1]))):
        L = len(form) - 1
        for ctl_tag, f2 in (("ctl_all_sentinel",
                             [form[0]] + [raw16_encode(V5_SENTINELS[s % 7])
                                          for s in range(L)]),
                            ("ctl_all_seed", list(form))):
            letters = ref_model().template(f2) or ""
            pinned, plog = pin_transfers(f2, letters)
            prog = SEED_PREAMBLE + pinned
            for si in range(NSEED):
                add(f"v5/1/{ctl_tag}/{tag}/s{si}", "1", prog, 0x10, 8, si,
                    "baseline", "fail",
                    {"family": f"0x3b0/len{L}", "control": ctl_tag,
                     "letters": letters, "transfers": plog,
                     **lens_pins("register")})

    # ---- v5-4 seed-including-0.0 xfer (named item 4): reps × r0-source
    # {seed grid, mov r0 #0 (the missing sentinel — §5(g) build-assert),
    # mov r0 #1.3} × carrier {fitted, sentinel cell} × register lane.
    zero = sentinel_load(0, 0.0)
    assert zero is not None, \
        "BLOCKED:sentinel-not-encodable — mov r0 #0 refused (§5(g) fail loud)"
    one3 = sentinel_load(0, 1.3)
    assert one3 is not None, "sentinel 1.3 not encodable (§5(g))"
    for rep, rtag in ((XFER_MODE3_REP, "0ff0"), (XFER_MODE1_REP, "0a80")):
        for src, pre in (("grid", []), ("zero", zero), ("one3", one3)):
            for car, car_addr in (("fit", None), ("sentinel", CELL_WINDOW)):
                w = list(rep)
                if car_addr is not None:
                    w[1] = car_addr
                prog = list(pre) + w
                pins = {"family": f"xfer_{rtag}",
                        "carrier": car, "cell": f"{w[1]:04x}",
                        "r0_source": src,
                        "sentinels": {"zero": 0.0, "one3": 1.3}.get(src),
                        "recorded_law": "mode-3 writes r0 = 0.0 on the "
                                        "sweep (probe3 B3 12/12; v4 12/48 "
                                        "seed-conditioned) — 0.0-in ⇒ 0.0-out "
                                        "shape claim, falsifiable",
                        **lens_pins("register")}
                for si in range(NSEED):
                    add(f"v5/4/{rtag}/{src}/{car}/s{si}", "4", prog, 0x10, 8,
                        si, "baseline", "fail", dict(pins))

    # ---- v5-5 newton d0..d5 pair-shape (named item 5): enc form (mov r0
    # #1.3 sentinel prefix + newton) + the v1 rig form (model refuses,
    # refused-baseline scoring); the PAIR-RARE recorded baseline (1/~144),
    # NOT the model, is the pre-registered expectation; pair-shape scored on
    # clean lanes 0..3 (WORDS + stability).
    for d in range(6):
        blessed = asm_words(f"newton r{d}, r0")
        assert blessed, "newton asm form not encodable (§5(g) fail loud)"
        enc = one3 + blessed
        rig = [0x0002, (d << 12) | 0x0080]
        for si in range(NSEED):
            add(f"v5/5/d{d}/enc/s{si}", "5", enc, 0x10, 8, si,
                "baseline", "fail",
                {"d": d, "form": "encodable (class 0x048 len 2, mov r0 #1.3 "
                                 "sentinel prefix — 1.3 is not a newton "
                                 "fixed point)",
                 "pair_law_recorded": "pair-shape (d, d+1 mod 8) writes stay "
                                      "RARE (≈1/144, probe4 #7-newton; the "
                                      "v4 FLIP REFUTED) — recorded baseline",
                 **lens_pins("register")})
            add(f"v5/5/d{d}/rig/s{si}", "5", rig, 0x10, 8, si,
                "baseline", "refused",
                {"d": d, "form": "v1 rig header (class 0x000 len 2, runs on "
                                 "silicon; model refuses: no class-0 "
                                 "template)",
                 "pair_law_recorded": "rig forms r7-only 45/108 (probe3 fit "
                                      "#8); 72/216 model-refused = newton-"
                                      "with-r7 exactly where the device "
                                      "diverges (probe4)",
                 **lens_pins("register")})

    # ---- v5-6 st-win multi-store tail vs LAW-S (named item 6): N = 1..5
    # window stores, pairwise-distinct sentinel sources (mov rK #v + st rK),
    # two target patterns, window lane; fresh-poke controls bracket. LAW-S
    # tail = quantize(E[-2]) is PRE-REGISTERED (150 rows fixed 0 broken) and
    # carried per row with the E-stream; the N=1 program rides the seed
    # preamble fills so E[-2] is defined (stage law: N>=2 drops it, 30-word
    # cap).
    for N in range(1, 6):
        for pattern, ptag in (("single", "cell0790"), ("cycling", "cyc0790_4")):
            stores = []
            for k in range(N):
                mv = sentinel_load(k + 1, V5_SENTINELS[k])
                assert mv, f"sentinel {V5_SENTINELS[k]} not encodable (§5(g))"
                cell = 0x0790 if pattern == "single" else 0x0790 + (k % 5)
                stores += mv + [0x0C03, ((8 + k + 1) << 12) | 0x0FE0, cell]
            prog = (SEED_PREAMBLE + stores) if N == 1 else stores
            for si in range(NSEED):
                seed = all_seeds[si]
                ev = window_write_events(prog, seed)
                assert len(ev) >= 2, (N, len(ev))
                assert ev[-1] != ev[-2], (N, "E[-1]/E[-2] not readable")
                q = ref_model().quant
                tail_word = f32_to_u32(q(ev[-2]))
                row = add(f"v5/6/n{N}/{ptag}/s{si}", "6", prog, CELL_WINDOW,
                          8, si, "baseline", "fail",
                          {"n_stores": N, "target_pattern": ptag,
                           "sentinels": V5_SENTINELS[:N],
                           "law_s": {
                               "law": "tail (window words 4..7) = "
                                      "quantize(E[-2]), E = window-region "
                                      "WRITE event stream (seed preamble "
                                      "fills + stores, per group; grid LOADs "
                                      "do NOT count) — PRE-REGISTERED "
                                      "(probe4_shadow_verdicts: 150 rows "
                                      "fixed 0 broken)",
                               "e_values_last4": [q(v) for v in ev[-4:]],
                               "e_last2": [q(ev[-2]), q(ev[-1])],
                               "pred_tail_words": [f"{tail_word:08x}"] * 4,
                               "pred_tail_raw":
                                   [f"{raw_encode(q(ev[-2])):08x}"] * 4,
                               "falsifiers": ["tail = quantize(E[-1]) (bic "
                                              "(1,3) family)",
                                              "tail = store-target-cell echo "
                                              "(STORE-RESULT law at the "
                                              "window lane)"]},
                           **lens_pins("window")})

    for si in range(NSEED):                   # fresh-poke bracket controls
        add(f"v5/6/ctl/s{si}", "6", CTRL_WORDS, 0x10, 8, si,
            "predict", "match",
            dict({"law": "r3 = r0 + r1, bit-exact, FRESH seed poke (§1.4)",
                  "want": all_seeds[si][0] + all_seeds[si][1]},
                 **lens_pins("register")))

    # ---- v5-2 0x1f-slot live-content identity (named item 2): the v4 #4
    # stream family (AB pattern with 0x001F at positions 0..3 + mid_dump(3))
    # with DUMP_WINDOW + register lanes (96); a SECOND consecutive pass of
    # the same streams WITHOUT any register re-poke between rows (the prior-
    # seed echo test, 48); zlen controls (48). Lens classes per word.
    lens_classes = ["seed-tracking (equals the current seed's grid-decoded "
                    "value: the consumer executed)",
                    "prior-seed echo (equals the prior pass's value: RAM "
                    "history, not the program)",
                    "constant-across-seeds (machine/config word: report word "
                    "+ stability, no numeric reading)"]
    for pos in range(4):
        words = [0x0A02, AB_PATTERN]
        words.insert(pos, 0x001F)
        prog = words + mid_dump(3)
        for off, rtag in ((DUMP_WINDOW, "dump"), (0x10, "regs")):
            for si in range(NSEED):
                add(f"v5/2/pos{pos}/001f/{rtag}/s{si}", "2", prog, off, 8,
                    si, "baseline", "refused",
                    {"terminator": "0x1f", "position": pos,
                     "recorded": "119/120 model-refused rows read LIVE "
                                 "(probe4 #4-0x1f-dump): the model predicts "
                                 "NOTHING",
                     "lens_classes": lens_classes,
                     **lens_pins("register" if rtag == "regs" else "dump")})
        for si in range(NSEED):               # pass 2: NO re-poke (echo test)
            add(f"v5/2/pos{pos}/pass2/s{si}", "2", prog, DUMP_WINDOW, 8,
                si, "baseline", "refused",
                {"terminator": "0x1f", "position": pos, "pass": 2,
                 "no_repoke_law": "no register re-poke between rows: RAM "
                                  "echo predicts the dump words equal the "
                                  "PREVIOUS row's seed-derived values",
                 "lens_classes": lens_classes,
                 **lens_pins("dump")}, repoke=False)
        words = [0x0A02, AB_PATTERN]
        words.insert(pos, 0x0000)
        zprog = words + mid_dump(3)
        for si in range(NSEED):
            add(f"v5/2/pos{pos}/zlen/s{si}", "2", zprog, DUMP_WINDOW, 8,
                si, "baseline", "refused" if pos == 1 else "fail",
                {"terminator": "0x0", "position": pos,
                 "recorded": "zlen readbacks all-live ('device RAM, not "
                             "zeros', probe4 #4-0x1f-dump)",
                 "lens_classes": lens_classes,
                 **lens_pins("dump")})

    # ---- v5-3 E-bank write journal × config states (FLAGSHIP, named item
    # 3): 7 forms × register lane (lane-5 decode target 0xc02cc000) + SAFE
    # bank window 0xE930 × 3 config states (S0 cold/init, S1 engine-playing
    # — tone on, S2 post-cure) × 12 seeds = 504. ALL forms latch-class:
    # the battery lives in the cure-window group (§1.1). cat0/cat1 store to
    # bank 3 (0x623c/0x66bf): BLOCKED:hw-store-target per §1.6/§5(d) + the
    # 2026-12-11 design amendment (journalized loud at bench, never run).
    lane5_decode = {
        "word": "0xc02cc000",
        "bmc_init_match": False,
        "bmc_init_note": "pre-registered NOT to match (probe4 #5: "
                         "BMC_INIT_WRITES are u32 router values 0x801/0xC01, "
                         "no IEEE-word correlation offline)",
        "grid_fingerprint": "pre-registered PRESENT (lens law: low bits "
                            "exactly zero = RAW-grid quantized live state)",
        "stability": "PRE-REGISTERED CONSTANT across S0/S1/S2 (machine "
                     "state: seed-invariance 84×, BMC init one-shot per "
                     "boot)",
        "falsifier": "the word CHANGES between phases -> config-linked "
                     "state; the change pattern vs the state@/cure@ "
                     "timeline is the hypothesis-3 datum",
    }
    e930_claim = {
        "cells": "0xE934..0xE937",
        "law": "census d (verbatim): if 0xE934..37 mirror the LAST E-band "
               "store's DATA register, a sweep writing a sentinel V from r2 "
               "(not r4) mid-program must return V at those cells "
               "(window-lane readback) on a non-latching boot",
    }
    for state in ("S0", "S1", "S2"):        # design §3: contiguous phase
        for tag, words in _v5_3_forms():    # blocks (tone on/off between S0,
            for off, lane in ((0x10, "regs"), (0xE930, "bank")):  # S1, S2)
                pins = {"family": "E-band latch (§1.1 wider band)",
                        "form": tag, "lane": lane,
                        "latch_class": True,
                        "cure_window_battery": True}
                if lane == "regs":
                    pins["lane5_decode"] = dict(lane5_decode)
                    pins.update(lens_pins("register"))
                else:
                    pins["bank_read"] = "0xE930 SAFE (VERIFIED §1.6); RAW-hex " \
                                        "journal per position (lens law)"
                    pins["zero_law"] = "unwritten-cell zero law reproduces " \
                                       "(91/96, v4 #2) on non-write lanes — " \
                                       "pre-registered"
                    pins["bank_visible"] = "bank-visible write events EXIST " \
                                           "(5 live reads, v4 #2) — the " \
                                           "separability material"
                    pins.update(lens_pins("bank"))
                if tag.startswith("src_"):
                    pins["e930_mirror_claim"] = dict(
                        e930_claim,
                        sentinel=1.3 if "r2" in tag else -2.7,
                        source="r2" if "r2" in tag else "r4",
                        expectation="the sentinel V lands at 0xE934..37 "
                                   "(NOT the seed-r4 grid value: the v4 "
                                   "observed pattern with seed sources)")
                for si in range(NSEED):
                    add(f"v5/3/{tag}/{lane}/{state}/s{si}", "3", words, off,
                        8, si, "baseline", "fail", dict(pins), phase=state)

    # ---- v5-7 post-latch/pre-cure interconnect state (census
    # discriminator (b)): 3 latch triggers × 2 seeds: fresh-poke ctl →
    # 11-row BASELINE read-set → trigger → 11-row POST read-set (immediately
    # after, BEFORE any cure: on latching boots the POST rows run post-gate
    # = RESTORED state, the armed evidence is the peek@ sidecar; on non-
    # latching boots they run live = the armed reads). 3 × 2 × 24 + 12 = 156.
    readset = _v5_7_readset()
    for trig, twords in V5_7_TRIGGERS.items():
        for si in (0, 1):                     # armed state is seed-independent
            base = f"v5/7/{trig}/s{si}"
            add(f"{base}/ctl", "7", CTRL_WORDS, 0x10, 8, si, "predict",
                "match", dict({"window_role": "ctl-bracket", "trigger": trig,
                               "law": "fresh-poke 12/12 control (§1.4)",
                               "cure_window_battery": True},
                              **lens_pins("register")))
            for role in ("base", "post"):
                for name, rwords, roff in readset:
                    add(f"{base}/{role}/{name}", "7", rwords, roff, 8, si,
                        "baseline", "fail",
                        {"window_role": role, "trigger": trig,
                         "seed_independent": True,
                         "counter_law": "NOP-pair rows: the census counter "
                                        "discriminator — reading E000 (Vol "
                                        "II frame counter) N=6 NOP samples "
                                        "apart must return values increasing "
                                        "by N mod 512 (the recorded E0E0 "
                                        "datum is 511.875 in a mod-511 ring)"
                                        if name.startswith("noppair") else
                                        None,
                         "cure_window_battery": True,
                         **lens_pins("register" if roff == 0x10 else
                                     ("window" if roff == CELL_WINDOW
                                      else "bank-hw"))})
            add(f"{base}/trig", "7", twords, 0x10, 8, si, "baseline", "fail",
                {"window_role": "trigger", "trigger": trig,
                 "latch_class": True,
                 "peek_list": [{"addr": f"{a:08x}", "words": n, "note": note}
                               for a, n, note in PEEK5],
                 "peek_law": "on a latch zero-read the runner runs the peek "
                             "list (ARM side, console `peek`) BEFORE the "
                             "ff70 cure fires: DSP4 +0x310/+0x318, IOMD0 "
                             "window (DAC 6020/6021 -> 0x4113_C080/84), "
                             "DSP_SYS +0x30/+0x48/+0x58 — journalized "
                             "peek@<id>, tag armed-state-evidence (§1.9); "
                             "0x4110_x310 reads F000_0000 EVEN on a HEALTHY "
                             "rig: the indicator is the DIFFERENTIAL, never "
                             "the absolute",
                 "cure_window_battery": True,
                 **lens_pins("register")})
    for si in range(NSEED):                   # battery-7 ctl bracket (12)
        add(f"v5/7/ctl/s{si}", "7", CTRL_WORDS, 0x10, 8, si, "predict",
            "match", dict({"window_role": "ctl",
                           "law": "fresh-poke 12/12 control (§1.4)",
                           "cure_window_battery": True},
                          **lens_pins("register")))

    # ---- poison TAIL (§1.1 grouped per design §3, wider latch band):
    # in-slot 8f60, store-8ee0, sweep-8ee0, sweep-8e20, sweep-8e40,
    # read-ee00 × 12.
    tail_groups = [
        ("in-slot-8f60", FF71_IN_SLOT, 0x10,
         "unitB in-slot executor (VERIFIED x3 deaths; the 'safe control' "
         "reading REFUTED — scheduled program-slot executor)"),
        ("store-8ee0", [0x0A02, CELL_8EE0], 0x10,
         "0x8EE0-band store (shallow preload latch; serial reopen recovers)"),
        ("sweep-8ee0", [0x0A03, 0x9FE0, CELL_8EE0], 0x10,
         "0x8EE0-band store (transfer form)"),
        ("sweep-8e20", [0x0A03, 0x9FE0, 0x8E20], 0x10,
         "wider latch band (§1.1 trip-4): the 0x8E20 sweep latched on bench "
         "(cure@v4/2/sweep_8e20/bank/s2)"),
        ("sweep-8e40", [0x0A03, 0x9FE0, 0x8E40], 0x10,
         "wider latch band (§1.1 trip-4): the 0x8E40 sweep"),
        ("read-ee00", [0x0A02, 0x8E93], 0xEE00,
         "0xEE00 bank-7 read band (shallow preload latch)"),
    ]
    for tag, words, off, cls in tail_groups:
        for si in range(NSEED):
            add(f"v5/tail/{tag}/s{si}", "tail", words, off, 8, si,
                "baseline", "fail",
                {"poison_class": cls,
                 "completion_law": "zero readback = the row COMPLETED "
                                   "(poison); the runner auto-cures "
                                   "0a02 ff70 + 12/12 gate",
                 "promotion": "none (answer recorded raw)"})

    # ---- session-end controls (12, post-tail gate)
    for si in range(NSEED):
        add(f"v5/ctl/end/s{si}", "ctl", CTRL_WORDS, 0x10, 8, si,
            "predict", "match",
            {"law": "r3 = r0 + r1, bit-exact, FRESH seed poke (§1.4)",
             "want": all_seeds[si][0] + all_seeds[si][1]})

    # ---- the ff71 terminus: agenda-LAST, campaign-terminating (§1.1)
    probes.append({
        "id": TERMINUS5, "battery": "tail", "seed": NSEED - 1,
        "words": list(FF71_WORDS), "read_off": FF71_READ_OFF, "read_words": 8,
        "expected": simulate4(FF71_WORDS, all_seeds[NSEED - 1],
                              FF71_READ_OFF, 8),
        "terminus": True,
        "meta": {"expectation": V5_EXPECT["tail"],
                 "battery_expect_q": V5_EXPECT["tail"],
                 "model_role": "baseline", "model_expect": "raw",
                 "pins": {
                     "config_state": "S0",
                     "poison_law": "0a02 ff71 (the system-start shape) mutes "
                                   "the DPC4 preload path for the whole boot "
                                   "(VERIFIED x2 + cure VERIFIED x3); every "
                                   "later probe reads zeros = the row "
                                   "COMPLETED",
                     "campaign": "TERMINATES after this row; the runner "
                                 "auto-cures ff70 for the post-session rig "
                                 "(design §3)",
                     "promotion": "none (answer recorded raw)"}}})
    if blocked:
        print(f"BLOCKED v5 rows at build ({len(blocked)}): "
              f"{', '.join(sorted(blocked)[:8])}", file=sys.stderr)
    return probes


# phase transitions between agenda blocks (design §5(b) runner PHASE table):
# console `tone <hz>` starts the poly4-saw engine (S1; the rig syntax is
# `tone <20..20000>`, the 2026-12-11 amendment), `tone off` stops it.
PHASE_CMD5 = {("S0", "S1"): "tone on", ("S1", "S2"): None, ("S2", "S0"): "tone off"}


def run5(pk, journal_path, only=None, skip=(), agenda=None):
    """the v5 runner: run4 laws verbatim (auto-ff70 cure at decay-STOP,
    12/12 fresh-poke resume gate, STOP on gate failure = human power-cycle,
    append-only journal, resume by row id, crash-pause exit 3, --skip,
    BLOCKED journalized loud) + the v5 harness hooks: PHASE table (console
    tone on/off between blocks -> state@<phase> sidecar rows), the v5-7 PEEK
    hook (on a latch zero-read: run the ARM peek list BEFORE the cure fires,
    journalize peek@<id> tagged armed-state-evidence), and the v5-2
    no-repoke law (repoke=False rows run on the PREVIOUS row's poked
    registers)."""
    ag = agenda if agenda is not None else agenda5()
    done = journal_done(journal_path)
    probes = [p for p in ag
              if p["id"] not in done and p["id"] not in set(skip)
              and (not only or p["battery"] in only.split(","))]
    jf = open(journal_path, "a")
    blocked = [p for p in probes if p.get("blocked")]
    if blocked:
        for p in blocked:
            jf.write(json.dumps({"id": p["id"], "status": "blocked",
                                 "why": p["blocked"], "ts": time.time()}) + "\n")
        jf.flush()
        print(f"BLOCKED v5 rows ({len(blocked)}) NOT RUN (rig law: "
              f"{blocked[0]['blocked']}): "
              f"{', '.join(p['id'] for p in blocked[:8])}", file=sys.stderr)
        probes = [p for p in probes if not p.get("blocked")]
    all_seeds = seeds()

    def jw(rec):
        jf.write(json.dumps(rec) + "\n")
        jf.flush()

    def ctl_ok(seed):
        pk.set_regs(seed)
        out = pk.run_words(CTRL_WORDS, 0x10, 8)
        want = f32_to_u32(ref_model().quant(seed[0] + seed[1]))
        return out[3][0] == want

    def peek_evidence(pid):
        """§1.9 / §5(a): the armed-state evidence on a LATCHING boot is the
        ARM-side peek list, journalized BEFORE the cure fires (the DSP-side
        read path is muted while latched)."""
        for addr, n, note in PEEK5:
            rec = {"id": f"peek@{pid}", "addr": f"{addr:08x}", "words": n,
                   "status": "peek", "tag": "armed-state-evidence",
                   "cure-window": True, "note": note, "ts": time.time()}
            try:
                vals = pk.peek(addr, n)
                rec["vals"] = [f"{v:08x}" for _, v in vals]
            except Exception as exc:
                rec["status"] = "peek-error"
                rec["err"] = str(exc)
            jw(rec)

    def cure_and_gate(pid):
        """the VERIFIED cure law (bench3_cure / supervisor v2 / run4): send
        the cure word, certify 12/12; journalized as sidecar rows."""
        jw({"id": f"cure@{pid}", "status": "cure-attempt",
            "cure_words": "0a02 ff70", "cure-window": True,
            "ts": time.time()})
        try:
            pk.run_words(CURE_WORDS, 0x10, 8)
        except Exception as exc:
            jw({"id": f"cure@{pid}", "status": "crash", "err": str(exc),
                "cure-window": True, "ts": time.time()})
            return -1
        n = 0
        for s in all_seeds:
            try:
                n += 1 if ctl_ok(s) else 0
            except Exception as exc:
                jw({"id": f"cure@{pid}", "status": "crash", "err": str(exc),
                    "cure-window": True, "ts": time.time()})
                return -1
        jw({"id": f"cure@{pid}", "status": "cure-gate", "n": n,
            "gate12": n == NSEED, "cure-window": True, "ts": time.time()})
        return n

    try:                                    # cold-boot law: absorb one-shot init
        pk.run_words([0x0001])
    except Exception:
        pass
    phase = "S0"
    ran = 0
    for p in probes:
        cs = p["meta"]["pins"].get("config_state", "S0")
        if cs != phase:                     # PHASE table: tone on/off (state@ row)
            cmd = PHASE_CMD5.get((phase, cs))
            warn = None
            if cmd is not None:
                try:
                    pk.tone(cmd == "tone on")
                except Exception as exc:
                    warn = str(exc)         # console failure never crashes the campaign
            jw({"id": f"state@{cs}", "status": "phase", "tone": cmd,
                "from": phase, "warn": warn, "ts": time.time()})
            phase = cs
        if p.get("repoke", True):           # v5-2 pass-2 rows ride the prior poke
            pk.set_regs(all_seeds[p["seed"]])
        try:
            out = pk.run_words(p["words"], p["read_off"], p["read_words"])
        except Exception as exc:            # crash-pause, same law as v1-v4
            jw({"id": p["id"], "status": "crash", "err": str(exc),
                "ts": time.time()})
            print(f"CRASH-PAUSED at probe {p['id']}: {exc}", file=sys.stderr)
            return 3
        jw({"id": p["id"], "status": "done", "seed": all_seeds[p["seed"]],
            "out": [[b_i, b_r] for b_i, b_r in out], "ts": time.time()})
        ran += 1
        if all(b_i == 0 and b_r == 0 for b_i, b_r in out):
            # decay arm on a FRESH seed poke (§1.4); failing control = poison:
            # peek evidence (v5-7) THEN auto-cure + 12/12 gate (§1.2)
            try:
                pk.set_regs(all_seeds[p["seed"]])
                ctl = pk.run_words(CTRL_WORDS, 0x10, 8)
            except Exception as exc:
                jw({"id": f"ctl/decay@{p['id']}", "status": "crash",
                    "err": str(exc), "ts": time.time()})
                print(f"CRASH-PAUSED at decay check for {p['id']}: {exc}",
                      file=sys.stderr)
                return 3
            v = _f32(ctl[3][0])
            if abs(v - (all_seeds[p["seed"]][0] + all_seeds[p["seed"]][1])) > 1e-9:
                if p["battery"] == "7":
                    peek_evidence(p["id"])   # BEFORE the cure fires (§5(a))
                n = cure_and_gate(p["id"])
                if n != NSEED:
                    jw({"id": f"ctl/decay@{p['id']}", "status": "decay",
                        "r3": v, "cure_gate": n,
                        "want": all_seeds[p["seed"]][0] + all_seeds[p["seed"]][1],
                        "ts": time.time()})
                    print(f"RIG POISON at probe {p['id']}: control r3 = {v}, "
                          f"cure gate {n}/12 — STOP, human power-cycle "
                          f"required", file=sys.stderr)
                    return 3
                jw({"id": f"ctl/decay@{p['id']}", "status": "cured",
                    "ts": time.time()})
                pk.set_regs(all_seeds[p["seed"]])   # re-poke after the gate
                print(f"poison at {p['id']}: ff70 cure + 12/12 gate, resumed",
                      flush=True)
            else:
                jw({"id": f"ctl/decay@{p['id']}", "status": "checked",
                    "ts": time.time()})
        if p.get("terminus"):
            print(f"{ran} v5 probes recorded; ff71 row complete: CAMPAIGN "
                  f"TERMINATED (design §3: agenda-last, campaign-terminating)",
                  flush=True)
            try:                            # runner auto-cures ff70 for the
                pk.run_words(CURE_WORDS, 0x10, 8)   # post-session rig (§3)
            except Exception:
                pass
            return 0
        if ran % 250 == 0:
            print(f"{ran} v5 probes recorded (battery {p['battery']}, "
                  f"phase {phase})", flush=True)
    return 0


def report5(journal_path, out_path, agenda=None):
    """the v5 report skeleton (design §3 scoring law, lens law binding):
    per-row model comparison recorded raw (match / mismatch-signature /
    inconclusive: baseline-role, model-refused and cure-window rows carry
    NO model claim); battery verdicts score as WORDS + stability statistics
    (per-position RAW-word frequency across seeds AND across config-state
    blocks), numeric reading ONLY where the grid/observability evidence is
    earned (LAW-S-class on the window lane; register lanes carry no earned
    numeric semantics until v5-1/v5-3 establish write observability).
    Cure-window rows (ALL flavors: VOID triggers, in-window reads, peek@
    sidecars, terminus, gates) are EXCLUDED via the §1.9 sidecar law
    (tools/probe5_cure_windows.py). §4 success-criteria sections
    pre-shaped: data hooks filled, verdicts PENDING (post-bench fit owns
    them; sessions score vs frozen §2 expectations only, never fit/promote)."""
    ag = agenda if agenda is not None else agenda5()
    lines = journal_path.read_text().splitlines()
    recs = [json.loads(l) for l in lines if l.strip()]
    rows = {}
    for rec in recs:
        rows[rec["id"]] = rec
    spec = importlib.util.spec_from_file_location(
        "probe5_cure_windows",
        Path(__file__).resolve().parent / "probe5_cure_windows.py")
    p5cw = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(p5cw)
    sidecar5 = p5cw.build(journal_path)
    excl = set(sidecar5["exclusion_set"])

    batteries = collections.defaultdict(lambda: collections.defaultdict(list))
    sidecar = collections.Counter()
    for p in ag:
        rec = rows.get(p["id"])
        if not rec:
            continue
        if p["id"] in excl:
            sidecar["cure-window-excluded"] += 1
            continue
        key = "/".join(p["id"].split("/")[1:-1])
        exp = p["expected"]
        obs_i = [w[0] for w in rec["out"]]
        obs_r = [w[1] for w in rec["out"]]
        is_zero = all(b_i == 0 and b_r == 0 for b_i, b_r in rec["out"])
        if is_zero and (p["battery"] == "tail" or p.get("terminus")):
            sidecar["poison-window-zero-read"] += 1     # row COMPLETED law
            continue
        if p["meta"]["model_role"] == "predict":
            v = ("match" if obs_i == exp["ieee"][:len(obs_i)]
                 and obs_r == exp["raw"][:len(obs_r)] else "mismatch-signature")
        elif exp.get("refused"):
            v = "inconclusive"                          # model-refused (raw)
        else:
            v = "inconclusive"                          # baseline: no model claim
        batteries[p["battery"]][key].append(
            {"seed": rec["seed"], "verdict": v, "obs": obs_i, "obs_raw": obs_r})
    for rec in recs:
        if rec["status"] != "done":
            sidecar[rec["status"]] += 1

    # WORDS + stability scoring (lens law): per battery/form key and word
    # position: RAW-word frequency across seeds, stability = max/n, grid-
    # fingerprint flag = low 16 bits zero. NO numeric reading is performed.
    summary = {}
    for bat, keys in batteries.items():
        summary[bat] = {}
        for key, rws in keys.items():
            vs = [r["verdict"] for r in rws]
            n = len(rws)
            words_stats = []
            for i in range(max(len(r["obs_raw"]) for r in rws)):
                cnt = collections.Counter(r["obs_raw"][i] for r in rws
                                          if i < len(r["obs_raw"]))
                top = cnt.most_common(3)
                words_stats.append({
                    "position": i,
                    "top_raw_words": [f"{w:08x}" for w, _ in top],
                    "stability": round(max(c for _, c in top) / n, 4) if top else 0,
                    "grid_fingerprint": all(w & 0xFFFF == 0 for w in cnt),
                })
            summary[bat][key] = {
                "verdict": "all-" + collections.Counter(vs).most_common(1)[0][0]
                           if len(set(vs)) == 1 else "mixed",
                "row_verdicts": vs,        # per-row match / mismatch-signature
                                           # / inconclusive (scoring law)
                "n": n, "words": words_stats, "raw": rws}
    meta = {}
    for p in ag:
        meta.setdefault(p["battery"], p["meta"])

    # §4 success-criteria sections, pre-shaped (LAW-MATERIAL terms, no
    # promotion criterion; verdicts = post-bench fit, data hooks filled now).
    crit = {
        "1_writability_separable": {
            "design": "v5-1's observability map is non-empty (>= 1 letter "
                      "slot per family tracks a sentinel on a lane) AND v5-3 "
                      "classifies every (form, source, state, lane) cell "
                      "write/drop/latch with the E930-37 data-register-"
                      "mirror discriminator resolved (sentinel-from-r2 "
                      "lands). Both green = the E-bank writability law is "
                      "fittable offline (3c canary gate opens); any "
                      "falsifier = gate stays closed, named missing observable.",
            "inputs": {"v5-1_map": "summary['1'] per (form, slot, lane): "
                                   "seed-echo / sentinel-tracking / constant "
                                   "classification (words + stability)",
                       "v5-3_cells": "summary['3'] per (form, source, "
                                     "state, lane) write/drop/latch",
                       "e930_mirror": "src_r2 rows vs 0xE934..37"},
            "status": "PENDING (post-bench fit)"},
        "2_lane5_word_decode": {
            "design": "0xc02cc000 classified by the §2 v5-3 matrix: "
                      "state-constant = machine state of the unit; state-"
                      "varying = config-linked (timeline-bound); write-"
                      "tracking = writable view. Words + stability stats; "
                      "no float adopted (lens law).",
            "inputs": {"phase_blocks": "summary['3'] regs-lane word "
                                       "stability per S0/S1/S2 block",
                       "sidecars": "state@ + cure@ timeline (journal)"},
            "status": "PENDING (post-bench fit)"},
        "3_armed_state": {
            "design": "v5-7 baseline-vs-post differential (live boots) + "
                      "peek@ sidecars (latching boots) -> hypothesis 2 "
                      "SUPPORTED (latch set = FORMS) or WEAKENED (cure-"
                      "blind at this granularity) — both law material; "
                      "residue = named v6 gap.",
            "inputs": {"windows": "summary['7'] base-vs-post per (trigger, seed)",
                       "peek_rows": sidecar5.get("peek_rows", 0),
                       "cure_cycles": len(sidecar5.get("cure_cycles", []))},
            "status": "PENDING (post-bench fit)"},
        "4_0x1f_content_identity": {
            "design": "the per-word (a)/(b)/(c) class map complete over all "
                      "forms (v5-2); residue enumerated as v6.",
            "inputs": {"pass2_echo": "summary['2'] pos*/pass2 rows (no-"
                                     "repoke law)",
                       "words": "summary['2'] per-position word stats"},
            "status": "PENDING (post-bench fit)"},
        "5_window_view_law": {
            "design": "v5-6 resolves the tail offset per store count (LAW-S "
                      "E[-2] confirmed where due, the 54/96 mix decomposed, "
                      "the bic (1,3) family bounded); v5-5/v5-4 word "
                      "signatures recorded per the recorded baselines.",
            "inputs": {"law_s_per_N": "summary['6'] n1..n5: rows whose "
                                      "window words 4..7 == pins.law_s."
                                      "pred_tail_words",
                       "pair_shape": "summary['5'] clean-lane write maps",
                       "xfer_shape": "summary['4'] r0-source classification"},
            "status": "PENDING (post-bench fit)"},
        "6_panel_gate": {
            "design": "the coverage ledger is UNCHANGED by the v5 design; "
                      "trip #5's law material feeds the fit session that "
                      "moves the ledger — standard protocol, emergent 12/12 "
                      "laws only (charter item 1). Ledger after FIT-4: "
                      "board 1,560/1,567, 7 deferred 0x001F segments; "
                      "census measured 36,047 / inferred 15,482.",
            "inputs": {"ledger": "unchanged by design (this session is "
                                 "tools-only + docs; no isa.json/model/"
                                 "golden change)"},
            "status": "ledger unchanged (design §4.6)"}
    }
    out_path.write_text(json.dumps(
        {"v5_verdicts": summary,
         "sidecar": dict(sidecar),
         "cure_windows": {k: sidecar5[k] for k in
                          ("cure_cycles", "voided_rows", "terminus",
                           "cure_window_read_rows", "peek_rows",
                           "post_cure_crosscheck_rows", "exclusion_set")},
         "sidecar_law": "§1.9 (probe4 derivation law, EXTENDED): cure "
                        "windows derive mechanically from cure@<id> + "
                        "cure-gate + ctl/decay@ + monotonic ts; VOID = "
                        "zero-read triggers; in-window agenda rows tagged "
                        "cure-window-read; peek@ rows tagged armed-state-"
                        "evidence; ~5 s post-gate rows carry the rule-(a) "
                        "crosscheck flag; ALL cure-window flavors EXCLUDED "
                        "from every future fit (tools/probe5_cure_windows.py)",
         "scoring_law": "words + stability statistics (lens law); numeric "
                        "reading only where earned (LAW-S class on the "
                        "window lane); match / mismatch-signature / "
                        "inconclusive per row",
         "success_criteria": crit,
         "pre_registered": meta}, indent=1) + "\n")
    counts = collections.Counter(r["verdict"] for b in summary.values()
                                 for r in b.values())
    print(f"v5 report: {len(summary)} batteries, "
          f"{sum(len(b) for b in summary.values())} probe sets {dict(counts)} "
          f"sidecar {dict(sidecar)} "
          f"(cure-window-excluded {sidecar.get('cure-window-excluded', 0)}) "
          f"-> {out_path}")
    return 0


class FakeProbe5(FakeProbe4):
    """--selftest5 transport: v4 laws + the ARM console hooks (tone state,
    canned peek values: 0x4110_x310 answers F000_0000 exactly like a HEALTHY
    rig — the differential law). A nudge rigs the CONTROL row itself (the
    ctl bypass answers the live-register law, so the rigged rig models a
    decayed control register)."""
    def tone(self, on):
        self.tone_state = on

    def peek(self, addr, words):
        base = 0xF000_0000 if addr in (0x4110_8310, 0x4110_8318) \
            else 0xA113_0000
        return [(addr, (base + i) & 0xFFFF_FFFF) for i in range(words)]

    def run_words(self, words, read_off=0x10, read_words=8):
        if (self.nudge and words == CTRL_WORDS and read_off == 0x10
                and self.nudge.endswith(f"/s{seed_index(tuple(self.regs))}")):
            # the rigged rig: the control answer for the nudged row's seed
            # answers one bit off (a decayed control register).
            out = list(self._ctl_answer(read_words))
            out[0] = ((out[0][0] ^ 0x00000001) & 0xFFFF_FFFF, out[0][1])
            return out
        return super().run_words(words, read_off, read_words)


class Fake5Adapter(Fake4Adapter):
    def tone(self, on):
        self.fake.tone(on)

    def peek(self, addr, words):
        return self.fake.peek(addr, words)


class DeadDevice5(Fake5Adapter):
    """a rig that never recovers: zeros everywhere (cure included) -> decay
    arm -> cure attempt -> gate FAIL -> STOP."""
    def run_words(self, words, read_off=0x10, read_words=8):
        self.fake.serve(None)
        return self._poisoned(read_words)


class CuredDevice5(Fake5Adapter):
    """poisons on its first probe, revives at the ff70 cure word (auto-cure
    + 12/12-gate resume law offline)."""
    poison_left = 1
    alive = True

    def run_words(self, words, read_off=0x10, read_words=8):
        if words == CURE_WORDS:
            self.alive = True
            self.fake.serve("ctl/cure")
            return self.fake.run_words(words, read_off, read_words)
        if self.poison_left and words not in (CTRL_WORDS, [0x0001]):
            self.poison_left -= 1
            self.alive = False
        if not self.alive:
            return self._poisoned(read_words)
        return super().run_words(words, read_off, read_words)


class LatchDevice5(Fake5Adapter):
    """a LATCHING boot (design §2 v5-7): every latch-class form (incl. the
    EE00 read band) zeros the rig; the ff70 cure restores it. Exercises the
    v5-7 peek-before-cure hook, the v5-3 cure cycles, the POST-rows-post-
    gate ordering, and the §1.9 sidecar derivation end-to-end."""
    alive = True

    def run_words(self, words, read_off=0x10, read_words=8):
        if words == CURE_WORDS:
            self.alive = True
            self.fake.serve("ctl/cure")
            return self.fake.run_words(words, read_off, read_words)
        if not self.alive:
            return self._poisoned(read_words)
        if latch_form5(words) or ee00_band_read(read_off, read_words):
            self.alive = False
            return self._poisoned(read_words)
        return super().run_words(words, read_off, read_words)


def selftest5(tmp):
    """offline certification of the v5 agenda (green BEFORE the bench):
    every row decodes/stages/predicts via dspref on 12 seeds; expectation
    metadata + config_state on every row; the §2-pinned predictions
    ASSERTED (v5-3 decode-matrix baselines, v5-6 LAW-S quantize(E[-2]),
    E930-37 mirror claim, ctl bit-exact, v5-5 model-write consistency);
    open/separability baselines RECORDED, never asserted; exact §2 row-count
    budgets + cure-cycle margin; 0 truncation violations; E0E0 = 0 rows;
    poison forms ONLY in cure-window batteries {3, 7} + the TAIL (wider
    band); v5-8 = 0 rows (parked list asserted by name); lens-law shape
    checks; the runner phase/peek/cure laws + the §1.9 sidecar derivation
    exercised on fake rigs."""
    ag = agenda5()
    ids = [p["id"] for p in ag]
    assert len(ids) == len(set(ids)), "agenda5 row ids must be unique"
    by_bat = collections.Counter(p["battery"] for p in ag)
    budget = {"ctl": 24, "1": 420, "2": 192, "3": 504, "4": 144, "5": 144,
              "6": 132, "7": 156, "tail": 73}
    assert dict(by_bat) == budget, f"row counts vs design §2 budgets: {dict(by_bat)}"
    total = sum(budget.values())
    assert total == 1789 == len(ag), (total, len(ag))
    blocked = [p for p in ag if p.get("blocked")]
    runnable = len(ag) - len(blocked)
    assert runnable == 1645 and len(blocked) == 144, (runnable, len(blocked))
    print(f"v5 agenda: {len(ag)} rows (design §2 budget 1,789 EXACT) — "
          f"{runnable} runnable + {len(blocked)} BLOCKED:hw-store-target "
          f"(v5-3 cat0/cat1, §1.6/§5(d) + 2026-12-11 amendment); per "
          f"battery: " + " ".join(f"v5-{b}={by_bat[b]}" for b in
                                  sorted(by_bat, key=str)))

    # determinism: a rebuild yields identical rows
    global _agenda5_cache
    _agenda5_cache = None
    ag2 = agenda5()
    assert [p["id"] for p in ag2] == ids, "agenda5 must be deterministic"
    assert [p["words"] for p in ag2] == [p["words"] for p in ag]
    assert [p["expected"] for p in ag2] == [p["expected"] for p in ag]

    all_seeds = seeds()
    q = ref_model().quant

    def rows(bat):
        return [p for p in ag if p["battery"] == bat]

    # per-row laws: staging, quarantine, expectation metadata, config_state,
    # lens-law shape (raw-hex lane + word/stability hooks)
    for p in ag:
        assert p["id"].startswith("v5/"), p["id"]
        ok, why = stage_words4(p["words"], p["read_off"], p["read_words"])
        assert ok, (p["id"], why)
        assert read_off_clean(p["read_off"], p["read_words"]), p["id"]
        for k in ("expectation", "battery_expect_q", "model_role",
                  "model_expect", "pins"):
            assert k in p["meta"], (p["id"], k)
        assert p["meta"]["model_role"] in ("predict", "baseline"), p["id"]
        assert p["meta"]["model_expect"] in ("match", "fail", "refused",
                                             "raw"), p["id"]
        cs = p["meta"]["pins"].get("config_state")
        assert cs in ("S0", "S1", "S2"), (p["id"], cs)
        assert set(p["expected"]) >= {"ieee", "raw", "regs", "stores",
                                      "refused"}
        assert len(p["expected"]["ieee"]) == len(p["expected"]["raw"]) == \
            p["read_words"], p["id"]          # RAW-hex lane on EVERY row
        # lens law: word + stability metadata on EVERY battery row (any lane)
        if p["battery"] not in ("ctl", "tail"):
            lens = p["meta"]["pins"].get("lens")
            assert lens and "word" in lens and "stability" in lens, p["id"]
    assert max(len(p["words"]) for p in ag) <= STAGE_CAP
    # E0E0 never generated (quarantine law, §1.6/§5(f))
    e0e0 = [p["id"] for p in ag
            if any(POISON_READ[0] <= w <= POISON_READ[1] for w in p["words"])]
    assert not e0e0, e0e0

    # §1.1 wider latch band: latch forms ONLY in cure-window batteries
    for p in ag:
        if p["battery"] not in ("3", "7", "tail"):
            assert not latch_form5(p["words"]), p["id"]
            assert not ee00_band_read(p["read_off"], p["read_words"]), p["id"]
    # the trip-4 clean-running forms are NOT latch (register-indirect reps)
    assert not latch_form5(XFER_MODE3_REP) and not latch_form5(XFER_MODE1_REP)
    assert not hw_store_target5(XFER_MODE3_REP)
    for w in ([0x0A02, 0x8F60], [0x0A02, 0x8EE0], [0x0A03, 0x9FE0, 0x8E20],
              [0x0A03, 0x9FE0, 0x8E40], [0x0A02, 0x8E93],
              sentinel_load(2, 1.3) + [0x0A03, 0xAFE0, 0x8E93]):
        assert latch_form5(w), [hex(x) for x in w]
    # ff71 terminus: exactly 1, agenda-LAST
    ff = [p for p in ag if p["words"] == FF71_WORDS]
    assert len(ff) == 1 and ag[-1]["id"] == ff[0]["id"] == TERMINUS5
    assert ff[0].get("terminus")

    # agenda order (design §3): ctl start -> 1 -> 4 -> 5 -> 6 -> 2 -> 3S0
    # -> 3S1 -> 3S2 -> 7 -> tail -> ctl end -> terminus LAST
    def first(pred):
        return min(i for i, p in enumerate(ag) if pred(p))
    marks = [first(lambda p: "/ctl/start/" in p["id"]),
             first(lambda p: p["battery"] == "1"),
             first(lambda p: p["battery"] == "4"),
             first(lambda p: p["battery"] == "5"),
             first(lambda p: p["battery"] == "6"),
             first(lambda p: p["battery"] == "2"),
             first(lambda p: "/S0/" in p["id"] and p["battery"] == "3"),
             first(lambda p: "/S1/" in p["id"] and p["battery"] == "3"),
             first(lambda p: "/S2/" in p["id"] and p["battery"] == "3"),
             first(lambda p: p["battery"] == "7"),
             first(lambda p: p["battery"] == "tail"),
             first(lambda p: "/ctl/end/" in p["id"])]
    assert marks == sorted(marks), f"agenda order violates design §3: {marks}"
    assert ag[-1]["id"] == TERMINUS5, "ff71 terminus agenda-LAST"

    # v5-8: ZERO rows; the parked list asserted BY NAME (never silent)
    assert not [p for p in ag if p["battery"] == "8" or "/8/" in p["id"]]
    parked = {v["status"] for v in V5_PARKED}
    assert "BLOCKED:probe-transport-single-unit" in parked, V5_PARKED
    assert all(v["rows"] == 0 for v in V5_PARKED)
    assert {"BLOCKED:hw-store-target", "PARKED:poison-adjacent-by-construction",
            "QUARANTINED:e0e0-never-generated"} <= parked

    # controls: the model pins bit-exact r3 = r0 + r1
    for p in rows("ctl"):
        s = all_seeds[p["seed"]]
        assert not p["expected"]["refused"], p["id"]
        assert p["expected"]["ieee"][3] == f32_to_u32(q(s[0] + s[1])), p["id"]
    assert len([p for p in rows("ctl") if "/start/" in p["id"]]) == NSEED
    assert len([p for p in rows("ctl") if "/end/" in p["id"]]) == NSEED

    # ---- v5-1: exactly ONE sentinel slot per row (non-grid), controls
    # all-sentinel / all-seed; window lane only on the pinned forms; the
    # recorded REFUTED baseline + separability law on every row (RECORDED).
    r1 = rows("1")
    assert len(r1) == 420, len(r1)
    for p in r1:
        pins = p["meta"]["pins"]
        assert not p["expected"]["refused"], p["id"]
        if "slot" in pins:
            assert pins["sentinel"] not in VALUES, p["id"]   # non-grid
            assert "success_law" in pins and "recorded_baseline" in pins
    assert len([p for p in r1 if "/win/" in p["id"]]) == 2 * NSEED
    assert len([p for p in r1 if "/ctl_all_sentinel/" in p["id"]]) == 2 * NSEED
    assert len([p for p in r1 if "/ctl_all_seed/" in p["id"]]) == 2 * NSEED

    # ---- v5-2: the 001f rows = model-refused (the consumer model abstains);
    # pass2 rows carry the no-repoke law flag (runner honors repoke=False);
    # lens classes (a/b/c) on every row; zlen pos1 abstains (v4 pattern).
    for p in rows("2"):
        pins = p["meta"]["pins"]
        assert len(pins["lens_classes"]) == 3, p["id"]
        if pins["terminator"] == "0x1f":
            assert p["expected"]["refused"], p["id"]
        else:
            assert bool(p["expected"]["refused"]) == (pins["position"] == 1), p["id"]
    p2 = [p for p in rows("2") if "/pass2/" in p["id"]]
    assert len(p2) == 4 * NSEED and all(p.get("repoke") is False for p in p2)
    assert len([p for p in rows("2") if "/zlen/" in p["id"]]) == 4 * NSEED

    # ---- v5-3: 7 forms × 2 lanes × 3 states × 12 = 504; cat0/cat1 rows =
    # BLOCKED:hw-store-target (bank 3, §1.6/§5(d)); ALL rows latch-class
    # (cure-window battery); the lane-5 decode matrix + E930 mirror claim +
    # zero-law/bank-visible baselines RECORDED; bank rows model-predict the
    # unwritten-cell zeros (recorded baseline).
    r3 = rows("3")
    assert len(r3) == 504
    states = collections.Counter(p["id"].split("/")[4] for p in r3)
    assert dict(states) == {s: 168 for s in ("S0", "S1", "S2")}, dict(states)
    bcat = [p for p in r3 if p.get("blocked")]
    assert len(bcat) == 144 and all("/cat0/" in p["id"] or "/cat1/" in p["id"]
                                    for p in bcat), len(bcat)
    assert all(p["blocked"].startswith("BLOCKED:hw-store-target") for p in bcat)
    for p in r3:
        if p.get("blocked"):
            continue
        assert latch_form5(p["words"]), p["id"]      # cure-window battery law
        pins = p["meta"]["pins"]
        assert pins.get("latch_class") and pins.get("cure_window_battery")
        if p["read_off"] == 0x10:
            m = pins["lane5_decode"]
            assert m["word"] == "0xc02cc000"
            assert m["bmc_init_match"] is False          # pre-registered
            assert "PRESENT" in m["grid_fingerprint"]
            assert "CONSTANT" in m["stability"]
        else:
            assert p["read_off"] == 0xE930 and \
                all(w == 0 for w in p["expected"]["ieee"]), p["id"]
            assert "zero_law" in pins and "bank_visible" in pins
        if p["meta"]["pins"].get("e930_mirror_claim"):
            cl = pins["e930_mirror_claim"]
            assert cl["cells"] == "0xE934..0xE937"
            assert cl["source"] in ("r2", "r4")
            assert cl["sentinel"] in (1.3, -2.7)
    assert all(p["meta"]["pins"]["config_state"] in ("S0", "S1", "S2")
               for p in r3)

    # ---- v5-4: the §5(g) build-assert stood (mov r0 #0 encodable, raw16
    # immediate 0); all 2×3×2×12 rows; the 0.0-in ⇒ 0.0-out shape claim
    # RECORDED per row (falsifiable, never asserted).
    r4 = rows("4")
    assert len(r4) == 144 and sentinel_load(0, 0.0) == [2307, 80, 0]
    assert {p["meta"]["pins"]["r0_source"] for p in r4} == {"grid", "zero", "one3"}
    assert len([p for p in r4 if p["meta"]["pins"]["r0_source"] == "zero"]) == 48
    for p in r4:
        assert "recorded_law" in p["meta"]["pins"], p["id"]

    # ---- v5-5: the model's pair-write baseline is asserted CONSISTENT
    # (writes ⊆ {d, d+1 mod 8, 0}) — model self-law, not the device claim;
    # rig forms = model refusal (refused-baseline scoring); the pair-RARE
    # recorded baseline on every row.
    for d in range(6):
        enc = [p for p in rows("5") if f"/d{d}/enc/" in p["id"]]
        rig = [p for p in rows("5") if f"/d{d}/rig/" in p["id"]]
        assert len(enc) == len(rig) == NSEED
        pair = {d, (d + 1) % 8}
        for p in enc:
            w = [i for i in range(8)
                 if abs(p["expected"]["regs"][i] - q(all_seeds[p["seed"]][i])) > 1e-12]
            assert set(w) <= pair | {0}, (p["id"], d, w)
            assert "RARE" in p["meta"]["pins"]["pair_law_recorded"]
        for p in rig:
            assert p["expected"]["refused"], p["id"]
            assert p["meta"]["model_expect"] == "refused"

    # ---- v5-6: LAW-S pinned prediction ASSERTED per row: the row's
    # pred_tail_words = quantize(E[-2]) recomputed independently from the
    # E-stream; E[-1] ≠ E[-2] (the sentinel distinctness law); N=1..5 ×
    # 2 patterns × 12 + 12 fresh-poke controls = 132.
    r6 = rows("6")
    assert len(r6) == 132
    assert len([p for p in r6 if "/ctl/" in p["id"]]) == NSEED
    for p in r6:
        if "/ctl/" in p["id"]:
            continue
        ls = p["meta"]["pins"]["law_s"]
        ev = window_write_events(p["words"], all_seeds[p["seed"]])
        assert ev[-1] != ev[-2], p["id"]
        assert ls["pred_tail_words"] == [f"{f32_to_u32(q(ev[-2])):08x}"] * 4, \
            (p["id"], ls["pred_tail_words"])
        assert ls["pred_tail_raw"] == [f"{raw_encode(q(ev[-2])):08x}"] * 4
        assert len(ls["falsifiers"]) == 2
    assert len({p["id"].split("/")[2] for p in r6 if "/n" in p["id"]}) == 5
    assert len({p["id"].split("/")[3] for p in r6 if "/n" in p["id"]}) == 2

    # ---- v5-7: 3 triggers × 2 seed windows of 24 rows (1 ctl + 11 base +
    # 1 trigger + 11 post) + 12 ctl = 156; triggers = latch-class; read-set
    # rows seed-independent (no seed words); the peek list + the F000_0000
    # differential caveat on every trigger row.
    r7 = rows("7")
    assert len(r7) == 156
    assert len([p for p in r7 if p["id"].count("/") == 4 and
                p["id"].endswith("/ctl")]) == 6
    assert len([p for p in r7 if "/ctl/s" in p["id"]]) == NSEED
    for trig in V5_7_TRIGGERS:
        for si in (0, 1):
            base = f"v5/7/{trig}/s{si}"
            ws = [p for p in r7 if p["id"].startswith(base + "/")]
            assert len(ws) == 24, (base, len(ws))
            trig_row = [p for p in ws if p["id"] == f"{base}/trig"]
            assert trig_row and latch_form5(trig_row[0]["words"])
            assert trig_row[0]["meta"]["pins"]["peek_list"]
            assert "F000_0000" in trig_row[0]["meta"]["pins"]["peek_law"]
            assert len([p for p in ws if "/base/" in p["id"]]) == 11
            assert len([p for p in ws if "/post/" in p["id"]]) == 11
            for p in ws:
                if "/base/" in p["id"] or "/post/" in p["id"]:
                    assert p["meta"]["pins"]["seed_independent"], p["id"]
                    # read-set safety: NO latch-class form, NO poison read
                    assert not latch_form5(p["words"]), p["id"]
                    assert not hw_store_target5(p["words"]), p["id"]
                    assert not any(POISON_READ[0] <= w <= POISON_READ[1]
                                   for w in p["words"]), p["id"]
                assert p["meta"]["pins"].get("cure_window_battery")
    np_rows = [p for p in r7 if "noppair_a" in p["id"]]
    assert all(p["read_off"] == CELL_WINDOW for p in np_rows)

    # ---- TAIL: the 6 named groups × 12 + terminus = 73 (wider band grouped)
    tail = rows("tail")
    fam_t = collections.Counter(p["id"].split("/")[2] for p in tail)
    assert dict(fam_t) == {"in-slot-8f60": NSEED, "store-8ee0": NSEED,
                           "sweep-8ee0": NSEED, "sweep-8e20": NSEED,
                           "sweep-8e40": NSEED, "read-ee00": NSEED,
                           "ff71": 1}, dict(fam_t)
    assert tail[-1]["id"] == ag[-1]["id"]

    # ---- fake campaign: full run, every predict row classifies match;
    # resume no-ops; report5 scoring + §4 skeleton.
    nb = len(blocked)
    jp = tmp / "journal5.jsonl"
    assert run5(Fake5Adapter(ag, FakeProbe5(ag), jp), jp) == 0
    assert len(journal_done(jp)) == len(ag) - nb, len(journal_done(jp))
    assert run5(Fake5Adapter(ag, FakeProbe5(ag), jp), jp) == 0     # resume
    rp = tmp / "report5.json"
    report5(jp, rp)
    data = json.load(open(rp))
    vs = [v for b in data["v5_verdicts"].values() for r in b.values()
          for v in r["row_verdicts"]]
    assert vs and all(v in ("match", "inconclusive") for v in vs), set(vs)
    agg = [r["verdict"] for b in data["v5_verdicts"].values() for r in b.values()]
    assert all(v in ("all-match", "all-inconclusive", "all-mismatch-signature",
                     "mixed") for v in agg), set(agg)
    assert set(data["v5_verdicts"]) == set(by_bat)
    assert data["pre_registered"], "the report carries pre-registered expectations"
    assert set(data["success_criteria"]) == {
        "1_writability_separable", "2_lane5_word_decode", "3_armed_state",
        "4_0x1f_content_identity", "5_window_view_law", "6_panel_gate"}
    for c in data["success_criteria"].values():
        assert c["inputs"] and c["status"]

    # rigged device: one predict row perturbed -> mismatch-signature.
    # v5 predict rows are ctl rows; the fake ctl bypass answers the
    # live-register law, so FakeProbe5 rigs the control answer itself
    # (a decayed control register on the real rig).
    rig = [p for p in rows("ctl")][0]
    jp2 = tmp / "journal5_rig.jsonl"
    run5(Fake5Adapter(ag, FakeProbe5(ag, nudge=rig["id"]), jp2), jp2)
    rp2 = tmp / "report5_rig.json"
    report5(jp2, rp2)
    d2 = json.load(open(rp2))
    tags = [v for b in d2["v5_verdicts"].values() for r in b.values()
            for v in r["row_verdicts"]]
    assert "mismatch-signature" in tags, tags[:4]

    # crash-pause exit 3, resume completes; --skip honors quarantine law
    cp = tmp / "journal5_crash.jsonl"
    assert run5(Fake5Adapter(ag, FakeProbe5(ag, crash_after=9), cp), cp) == 3
    assert sum(1 for r in (json.loads(l) for l in cp.read_text().splitlines())
               if r["status"] == "crash") == 1
    assert run5(Fake5Adapter(ag, FakeProbe5(ag), cp), cp) == 0
    assert len(journal_done(cp)) == len(ag) - nb
    sp = tmp / "journal5_skip.jsonl"
    skipped = TERMINUS5
    assert run5(Fake5Adapter(ag, FakeProbe5(ag), sp, skip=(skipped,)), sp,
                skip=(skipped,)) == 0
    assert len(journal_done(sp)) == len(ag) - nb - 1

    # decay + CURE laws: dead rig -> cure attempt, gate FAIL, STOP exit 3
    dp = tmp / "journal5_decay.jsonl"
    assert run5(DeadDevice5(ag, FakeProbe5(ag), dp), dp) == 3
    recs = [json.loads(l) for l in dp.read_text().splitlines()]
    assert any(r["status"] == "cure-attempt" for r in recs)
    assert any(r["status"] == "cure-gate" and r["n"] < NSEED for r in recs)
    assert any(r["status"] == "decay" for r in recs)

    # the cure RESUMES (auto-cure + 12/12 gate, journal append-only)
    gp = tmp / "journal5_cure.jsonl"
    assert run5(CuredDevice5(ag, FakeProbe5(ag), gp), gp) == 0
    recs = [json.loads(l) for l in gp.read_text().splitlines()]
    gates = [r for r in recs if r["status"] == "cure-gate"]
    assert gates and all(r["n"] == NSEED for r in gates), gates[:2]
    assert sum(1 for r in recs if r["status"] == "cured") == len(gates)
    assert len(journal_done(gp)) == len(ag) - nb

    # ---- PHASE + PEEK hooks (LatchDevice5: a latching boot): state@ rows
    # journalized at the tone transitions (S1 = tone on, S0 = tone off);
    # peek@<id> rows for EVERY v5-7 trigger cycle, BEFORE the cure fires;
    # POST rows run post-gate; every gate 12/12; agenda completes.
    lp = tmp / "journal5_latch.jsonl"
    assert run5(LatchDevice5(ag, FakeProbe5(ag), lp), lp) == 0
    recs = [json.loads(l) for l in lp.read_text().splitlines()]
    idx = {i: r for i, r in enumerate(recs)}
    phases = [r for r in recs if r["status"] == "phase"]
    assert [p["id"] for p in phases] == ["state@S1", "state@S2", "state@S0"], \
        [p["id"] for p in phases]
    assert phases[0]["tone"] == "tone on" and phases[2]["tone"] == "tone off"
    gates = [r for r in recs if r["status"] == "cure-gate"]
    assert gates and all(r["n"] == NSEED for r in gates)
    attempts = [i for i, r in enumerate(recs) if r["status"] == "cure-attempt"]
    trig_attempts = [i for i in attempts
                     if recs[i]["id"].split("@")[1].startswith("v5/7/")]
    assert len(trig_attempts) == 6, len(trig_attempts)
    for i in trig_attempts:
        pid = recs[i]["id"][len("cure@"):]
        peeks = [j for j, r in enumerate(recs)
                 if r["status"] == "peek" and r["id"] == f"peek@{pid}"]
        assert len(peeks) == len(PEEK5), (pid, len(peeks))
        assert all(j < i for j in peeks), f"peek@ rows must PRECEDE {pid} cure"
        assert all(r["tag"] == "armed-state-evidence"
                   for j, r in enumerate(recs) if j in peeks)
    assert len(journal_done(lp)) == len(ag) - nb

    # ---- §1.9 sidecar derivation (tools/probe5_cure_windows.py) on the
    # latching-boot journal: VOID triggers, peek rows attached, crosscheck
    # flags on post-cure rows, terminus sidecar, exclusion set = exactly the
    # cure-window flavors.
    import importlib.util as ilu
    spec = ilu.spec_from_file_location(
        "probe5_cure_windows",
        Path(__file__).resolve().parent / "probe5_cure_windows.py")
    p5cw = ilu.module_from_spec(spec)
    spec.loader.exec_module(p5cw)
    sc = p5cw.build(lp)
    p5cw.verify(sc)
    assert len(sc["cure_cycles"]) == len(attempts)
    void = set(sc["voided_rows"])
    # VOID = latch-class trigger rows only: cure-window batteries {3, 7} +
    # the poison TAIL + the terminus (latching boot = zero reads, §1.1/§1.9)
    assert all(v.startswith("v5/3/") or v.startswith("v5/7/") or
               v.startswith("v5/tail/") or v == TERMINUS5
               for v in void), sorted(void)[:4]
    assert sum(1 for c in sc["cure_cycles"] if c["peek_rows"]) == 6
    assert sc["terminus"] == TERMINUS5
    excl = set(sc["exclusion_set"])
    assert {TERMINUS5} <= excl and void <= excl
    assert all(f"peek@{c['trigger_row']}" in excl
               for c in sc["cure_cycles"] if c["peek_rows"])
    # POST rows (post-gate) are NOT excluded: cross-check flag only
    post = [p["id"] for p in r7 if "/post/" in p["id"]]
    assert not (set(post) & void)
    assert all(p not in excl for p in post), "post-gate rows keep verdicts"

    # the deliberate-in-window rule (§1.9 v5 extension): a declared read row
    # INSIDE [trigger -> gate] tags cure-window-read (synthetic journal)
    sj = tmp / "journal5_synth.jsonl"
    seed0 = list(all_seeds[0])
    lines = [
        {"id": "v5/ctl/start/s0", "status": "done", "seed": seed0,
         "out": [[1, 2]] * 8, "ts": 100.0},
        {"id": "v5/7/t8e20/s0/trig", "status": "done", "seed": seed0,
         "out": [[0, 0]] * 8, "ts": 101.0},
        {"id": "peek@v5/7/t8e20/s0/trig", "status": "peek",
         "addr": "41108310", "words": 1, "vals": ["f0000000"],
         "tag": "armed-state-evidence", "cure-window": True, "ts": 101.2},
        {"id": "v5/3/thru_8e93/regs/S1/s0", "status": "done", "seed": seed0,
         "out": [[0, 0]] * 8, "ts": 101.3},
        {"id": "cure@v5/7/t8e20/s0/trig", "status": "cure-attempt",
         "cure_words": "0a02 ff70", "cure-window": True, "ts": 101.5},
        {"id": "cure@v5/7/t8e20/s0/trig", "status": "cure-gate", "n": 12,
         "gate12": True, "cure-window": True, "ts": 102.0},
        {"id": "ctl/decay@v5/7/t8e20/s0/trig", "status": "cured", "ts": 102.1},
        {"id": "v5/7/t8e20/s0/post/e930_safe", "status": "done", "seed": seed0,
         "out": [[7, 7]] * 8, "ts": 102.2},
        {"id": TERMINUS5, "status": "done", "seed": list(all_seeds[11]),
         "out": [[0, 0]] * 8, "ts": 110.0},
    ]
    sj.write_text("".join(json.dumps(l) + "\n" for l in lines))
    sc2 = p5cw.build(sj)
    p5cw.verify(sc2)
    assert sc2["voided_rows"] == ["v5/7/t8e20/s0/trig"], sc2["voided_rows"]
    inwin = [r for r, v in sc2["rows"].items()
             if v.get("caveat") == "cure-window-read"]
    assert inwin == ["v5/3/thru_8e93/regs/S1/s0"], inwin
    assert sc2["rows"]["peek@v5/7/t8e20/s0/trig"]["tag"] == "armed-state-evidence"
    assert sc2["rows"]["v5/7/t8e20/s0/post/e930_safe"]["caveat"] == \
        "post-cure-crosscheck"
    ex2 = set(sc2["exclusion_set"])
    assert {"v5/3/thru_8e93/regs/S1/s0", "v5/7/t8e20/s0/trig",
            "peek@v5/7/t8e20/s0/trig", TERMINUS5,
            "cure@v5/7/t8e20/s0/trig",
            "ctl/decay@v5/7/t8e20/s0/trig"} <= ex2
    assert "v5/7/t8e20/s0/post/e930_safe" not in ex2
    assert "v5/ctl/start/s0" not in ex2

    # BLOCKED rows fail LOUD at bench, never silently (hw-store law)
    bp = tmp / "journal5_blocked.jsonl"
    probe = {"id": "v5/tail/blocked-fixture/s0", "battery": "tail", "seed": 0,
             "words": [0x0C03, 0xFFE0, 0xC1F4],   # st r7 -> bank 6 (HW store)
             "read_off": 0x10, "read_words": 8,
             "expected": simulate4([0x0C03, 0xFFE0, 0xC1F4], all_seeds[0],
                                   0x10, 8),
             "meta": {"expectation": V5_EXPECT["tail"],
                      "battery_expect_q": V5_EXPECT["tail"],
                      "model_role": "baseline", "model_expect": "fail",
                      "pins": {"config_state": "S0"}}}
    assert hw_store_target5(probe["words"]), "the fixture IS hw-targeted"
    probe["blocked"] = "BLOCKED:hw-store-target ['c1f4']"
    assert run5(Fake5Adapter([probe], FakeProbe5([probe]), bp), bp,
                agenda=[probe]) == 0
    recs = [json.loads(l) for l in bp.read_text().splitlines()]
    assert any(r["status"] == "blocked" for r in recs), recs
    assert not journal_done(bp), "BLOCKED rows are never `done`"

    cure_margin = NSEED            # the 12 fresh-poke probes per cure cycle
    print(f"selftest5: {len(ag)} rows / {len(by_bat)} batteries certified — "
          f"exact §2 budgets (1,789 = {runnable} runnable + 144 BLOCKED "
          f"cat0/cat1 hw-store, amendment-recorded), cure margin 12 fresh-"
          f"poke probes/cycle, every row decodes/stages/predicts (dspref, "
          f"12 seeds) with RAW-hex lanes, expectation + config_state + "
          f"lens word/stability metadata on every row, 0 truncation "
          f"violations, agenda order per design §3, E0E0 = 0 rows, latch "
          f"band (wider 0x8Exx + 8f60 + ee00) ONLY in cure-window batteries "
          f"{{3,7}} + TAIL, v5-8 = 0 rows (parked list asserted by name), "
          f"§2-pinned predictions ASSERTED (ctl bit-exact, v5-6 LAW-S "
          f"quantize(E[-2]) per row, v5-5 model pair-consistency, lane-5 "
          f"matrix shape), open baselines RECORDED never asserted (v5-1 "
          f"separability, v5-3 zero-law/mirror, v5-4 shape, v5-7 armed), "
          f"match/mismatch-signature/inconclusive + cure-window-exclusion "
          f"report, phase (state@ tone) + peek-before-cure (armed-state-"
          f"evidence) + crash-pause/--skip/decay-cure/12-12-gate-resume/"
          f"BLOCKED-loud laws exercised, §1.9 sidecar derivation "
          f"(probe5_cure_windows) verified on latching-boot + in-window-"
          f"fixture journals")
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--build", action="store_true")
    ap.add_argument("--build2", action="store_true")
    ap.add_argument("--run", action="store_true")
    ap.add_argument("--run2", action="store_true")
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--report2", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--selftest2", action="store_true")
    ap.add_argument("--selftest3", action="store_true")
    ap.add_argument("--build3", action="store_true")
    ap.add_argument("--run3", action="store_true")
    ap.add_argument("--report3", action="store_true")
    ap.add_argument("--selftest4", action="store_true")
    ap.add_argument("--build4", action="store_true")
    ap.add_argument("--run4", action="store_true")
    ap.add_argument("--report4", action="store_true")
    ap.add_argument("--selftest5", action="store_true")
    ap.add_argument("--build5", action="store_true")
    ap.add_argument("--run5", action="store_true")
    ap.add_argument("--report5", action="store_true")
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--journal", type=Path, default=JOURNAL)
    ap.add_argument("--journal2", type=Path, default=JOURNAL2)
    ap.add_argument("--journal3", type=Path, default=JOURNAL3)
    ap.add_argument("--journal4", type=Path, default=JOURNAL4)
    ap.add_argument("--journal5", type=Path, default=JOURNAL5)
    ap.add_argument("--out", type=Path, default=REPORT)
    ap.add_argument("--out2", type=Path, default=REPORT2)
    ap.add_argument("--out3", type=Path, default=REPORT3)
    ap.add_argument("--out4", type=Path, default=REPORT4)
    ap.add_argument("--out5", type=Path, default=REPORT5)
    ap.add_argument("--limit", type=int, default=0,
                    help="v1 --run: seed-major slice (<=20 validation probes)")
    ap.add_argument("--stages", default="",
                    help="v1 --run: stage prefixes, e.g. a (encoding tier) "
                         "or b (law tier)")
    ap.add_argument("--only", default="", help="battery filter, e.g. B1,B2 or 1,10")
    ap.add_argument("--skip", default="", help="quarantined probe ids")
    args = ap.parse_args()
    if args.selftest:
        import tempfile
        sys.exit(selftest(Path(tempfile.mkdtemp())))
    if args.selftest2:
        import tempfile
        sys.exit(selftest2(Path(tempfile.mkdtemp())))
    if args.selftest3:
        import tempfile
        sys.exit(selftest3(Path(tempfile.mkdtemp())))
    if args.selftest4:
        import tempfile
        sys.exit(selftest4(Path(tempfile.mkdtemp())))
    if args.selftest5:
        import tempfile
        sys.exit(selftest5(Path(tempfile.mkdtemp())))
    if args.build5:
        ag = agenda5()
        json.dump(ag, sys.stdout, indent=1)
        print(f"\n# {len(ag)} v5 probes", file=sys.stderr)
        return
    if args.build4:
        ag = agenda4()
        json.dump(ag, sys.stdout, indent=1)
        print(f"\n# {len(ag)} v4 probes", file=sys.stderr)
        return
    if args.build:
        ag = agenda()
        json.dump(ag, sys.stdout, indent=1)
        print(f"\n# {len(ag)} probes", file=sys.stderr)
        return
    if args.build2:
        ag = agenda2()
        json.dump(ag, sys.stdout, indent=1)
        print(f"\n# {len(ag)} v2 probes", file=sys.stderr)
        return
    if args.build3:
        ag = agenda3()
        json.dump(ag, sys.stdout, indent=1)
        print(f"\n# {len(ag)} v3 probes", file=sys.stderr)
        return
    if args.report:
        sys.exit(report(args.journal, args.out))
    if args.report2:
        sys.exit(report2(args.journal2, args.out2))
    if args.report3:
        sys.exit(report3(args.journal3, args.out3))
    if args.report4:
        sys.exit(report4(args.journal4, args.out4))
    if args.report5:
        sys.exit(report5(args.journal5, args.out5))
    if args.run5:
        from probe_g9_5 import Mc101Probe
        sys.exit(run5(Mc101Probe(args.port), args.journal5,
                      only=args.only, skip=tuple(args.skip.split(","))))
    if args.run4:
        from probe_g9_5 import Mc101Probe
        sys.exit(run4(Mc101Probe(args.port), args.journal4,
                      only=args.only, skip=tuple(args.skip.split(","))))
    if args.run:
        from probe_g9_5 import Mc101Probe
        sys.exit(run(Mc101Probe(args.port), args.journal,
                     limit=args.limit,
                     stages=tuple(s for s in args.stages.split(",") if s)))
    if args.run2:
        from probe_g9_5 import Mc101Probe
        sys.exit(run2(Mc101Probe(args.port), args.journal2,
                      only=args.only, skip=tuple(args.skip.split(","))))
    if args.run3:
        from probe_g9_5 import Mc101Probe
        sys.exit(run3(Mc101Probe(args.port), args.journal3,
                      only=args.only, skip=tuple(args.skip.split(","))))
    ap.print_help()


if __name__ == "__main__":
    main()
