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
    python3 tools/probe_campaign.py --selftest         # offline, no device
"""
import argparse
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


def run(pk, journal_path):
    done = journal_done(journal_path)
    probes = [p for p in agenda() if p["id"] not in done]
    jf = open(journal_path, "a")
    by_seed = {}
    for p in probes:
        by_seed.setdefault(p["seed"], []).append(p)
    all_seeds = seeds()
    ran = 0
    for si in sorted(by_seed):
        pk.set_regs(all_seeds[si])
        for p in by_seed[si]:
            try:
                out = pk.run_words(p["words"], p["read_off"], p["read_words"])
                if p["kind"] == "sanity":
                    v = _f32(out[3][0])
                    if abs(v - (all_seeds[si][0] + all_seeds[si][1])) > 1e-9:
                        raise RuntimeError(f"sanity probe mismatch: r3={v}")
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
        print(f"seed {si}: {ran} probes recorded "
              f"({len(done)} total done)", flush=True)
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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--build", action="store_true")
    ap.add_argument("--run", action="store_true")
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--journal", type=Path, default=JOURNAL)
    ap.add_argument("--out", type=Path, default=REPORT)
    args = ap.parse_args()
    if args.selftest:
        import tempfile
        sys.exit(selftest(Path(tempfile.mkdtemp())))
    if args.build:
        ag = agenda()
        json.dump(ag, sys.stdout, indent=1)
        print(f"\n# {len(ag)} probes", file=sys.stderr)
        return
    if args.report:
        sys.exit(report(args.journal, args.out))
    if args.run:
        from probe_g9_5 import Mc101Probe
        sys.exit(run(Mc101Probe(args.port), args.journal))
    ap.print_help()


if __name__ == "__main__":
    main()
