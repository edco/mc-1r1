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
import collections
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
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--journal", type=Path, default=JOURNAL)
    ap.add_argument("--journal2", type=Path, default=JOURNAL2)
    ap.add_argument("--out", type=Path, default=REPORT)
    ap.add_argument("--out2", type=Path, default=REPORT2)
    ap.add_argument("--only", default="", help="v2 batteries, e.g. B1,B2")
    ap.add_argument("--skip", default="", help="quarantined probe ids")
    args = ap.parse_args()
    if args.selftest:
        import tempfile
        sys.exit(selftest(Path(tempfile.mkdtemp())))
    if args.selftest2:
        import tempfile
        sys.exit(selftest2(Path(tempfile.mkdtemp())))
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
    if args.report:
        sys.exit(report(args.journal, args.out))
    if args.report2:
        sys.exit(report2(args.journal2, args.out2))
    if args.run:
        from probe_g9_5 import Mc101Probe
        sys.exit(run(Mc101Probe(args.port), args.journal))
    if args.run2:
        from probe_g9_5 import Mc101Probe
        sys.exit(run2(Mc101Probe(args.port), args.journal2,
                      only=args.only, skip=tuple(args.skip.split(","))))
    ap.print_help()


if __name__ == "__main__":
    main()
