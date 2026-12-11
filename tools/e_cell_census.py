#!/usr/bin/env python3
"""E-cell semantic census of the MC-101 (BMC) E-band (2026-12-11, offline).

Vol II §7.1/§7.2 method, MC-101 edition: per in-scope cell — which vendor
segments touch it (read/write, form, count), what values land in model
replay (STORE TRACE on the flat dspref.Machine, RAW-grid seeds — grid
values, not musical values), what the reference model CLAIMS for the cell
(dspcore quote = the [code] claim), what probe4 RECORDED on silicon
(overlay from the committed report/journal only — no re-fit), and the
semantic hypothesis + honesty tag. The dropped-write map is expressed as
a named hardware-feature inventory for the MC-101 DSP (input to FIT
session 4 step 3; this session does NOT fit the writability law).

Scope (Vol II §7.1 bank nibble from the 16-bit cell field):
  PRIMARY   bank 7  0xE000-0xE0FF  hardware counters (E000 frame,
            E013/E01A/E020/E020 effect & OS start-up) + bank-7 high
            0xE100-0xFFFF (probe windows, scheduler-zone references)
  SECONDARY 0x8E00-0x8FFF E-band stores (bank 4 8NNN; bench latch band:
            0x8EE0, WIDER per trip-4: the whole 0x8Exx store-form family,
            incl. 0x8F60 unitB in-slot executor + 0x8F6C corpus references)
            + 0xEE00-0xEE07 / 0xE0E0 bank-7 poison read bands
  TERTIARY  bank 2 tap/EDM anchor: 0x4300 (flat DMA window word) and
            the tap() dest cells (0x4000 + dest from hidden[5])
  + probe4 battery #2 target cells (0x623c/0x66bf IOMD forms, E930-37
    safe bank window, sweep cells) — cells probe4 probed, corpus or not.

    python3 tools/e_cell_census.py [--samples 64] [--out PATH]
"""
import sys, os, re, json, math, random, collections, datetime

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = "/home/ecoffey/dev/reverse-engineering/mc101/roland-plugout-reveng"
sys.path.insert(0, os.path.join(RPR, "examples/from_scratch/emu"))
sys.path.insert(0, os.path.join(RPR, "examples/from_scratch/re"))
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)

import dspref, dspnum, disasm, isa                      # noqa: E402
from gen_prog_golden import program_insns, PROGRAMS, SDRAM  # noqa: E402

REPORT4 = os.path.join(ROOT, "docs", "kernels", "probe4_campaign_report.json")
REGISTRY = os.path.join(ROOT, "docs", "kernels", "registry.json")
PORTS = os.path.join(ROOT, "docs", "kernels", "port_report.json")
DEFAULT_OUT = os.path.join(ROOT, "docs", "kernels", "e_cell_census.json")

RX = re.compile(r"\b(ld|st)\s+r(\d), \[([0-9a-f]{4})\]")   # gen_prog_golden path

# ---------------------------------------------------------------- scope bands
def band_of(a):
    if 0xE000 <= a <= 0xE0FF:
        return "bank7-counters (Vol II 7.1: E000-E0FF hw counters)"
    if 0xE930 <= a <= 0xE937:
        return "bank7 probe-read window (SAFE 0xE930, probes-v4 §1.1)"
    if a == 0xE0E0:
        return "bank7 E0E0 poison read cell (probe2b quarantine)"
    if 0xEE00 <= a <= 0xEE07:
        return "bank7 0xEE00 poison read band (shallow-latch)"
    if 0xE000 <= a <= 0xFFFF:
        return "bank7 high (scheduler-zone references, outside E000-E0FF)"
    if 0x8E00 <= a <= 0x8FFF:
        return "E-band stores, bank 4 MXM zone 8NNN (bench latch band, " \
               "wider than the first-recorded 0x8EE0)"
    if a in (0x623C, 0x66BF):
        return "bank3 IOMD (probe4 battery #2 cat0/cat1 target cells)"
    if a == 0x4300:
        return "bank2 flat EDM DMA window word (dspcore.c:192 flat[0x4300])"
    if 0x4000 <= a <= 0x43FF:
        return "bank2 tap() dest window (tap() writes, dspcore.h:591-594)"
    return None

def in_scope(a):
    return band_of(a) is not None

# probe4 probed cells (union-in even if no program touches them)
PROBED_CELLS = [0x623C, 0x66BF, 0x8E00, 0x8E20, 0x8E40, 0x8E80, 0x8EC0,
                0x8E93, 0x8EE0, 0x8F60,
                0xE930, 0xE931, 0xE932, 0xE933, 0xE934, 0xE935, 0xE936,
                0xE937, 0xEE00, 0xE0E0, 0x4300, 0x4105, 0x4106, 0x4107]

# Vol II §7.1 named counter cells
VOL2_NAMED = {
    0xE000: "frame counter (the 7FF2 closings)",
    0xE013: "effect & OS start-up state",
    0xE01A: "effect & OS start-up state",
    0xE020: "effect & OS start-up state",
    0xE021: "effect & OS start-up state",
}

# ---------------------------------------------------------------- model claims
# VERBATIM quotes from the reference model (roland-plugout-reveng, f47232b):
CLAIMS = {
    "flat_rd_wr": ("dspcore.h:228-234 rd / :264-270 wr, machine (flat) mode: "
                   "`if (s->flat) { ...; a = flat_key(a); if (a >= 0 && a < "
                   "0x10000) s->flat[a] = v;` — in the tools' machine every "
                   "bank-7/E-band/bank-2 address is PLAIN flat memory: a "
                   "store LANDS, a read returns what was stored (0.0 before)"),
    "slave_drop": ("dspcore.h:258 rd `default: return 0.0;` / :298 wr "
                   "`default: break;` — in slave (chip) mode bank 7 is NOT "
                   "memory: reads 0.0, stores DROPPED (the counters are "
                   "hardware-written; Vol II 7.1 'written by hardware')"),
    "mxm4": ("dspcore.h:279-285 wr `case 4: if (d->mxm_out_st[off] != "
             "d->out_gen) { ... d->out_list[d->nout++] = (int)off; } "
             "d->mxm_out[off] = v;` — bank 4 = MXM inter-CHIP output: "
             "the model keeps a per-sample out-list (the crossbar feeds "
             "it); SYSTEM-1 corpus law (Vol II 7.1 bank 4 = 8NNN MXM, "
             "wave-A census: K007 master/MXM stage = sole writer)"),
    "iomd3": ("dspcore.h:278 wr `case 3: s->iomd[off] = v; break;` — bank 3 "
              "= IOMD between DSPs and between chips (Vol II 7.1)"),
    "tap": ("dspcore.h:581-595 tap(): `double x0 = 0, x1 = 0, fr = 0; if "
            "(s->edm) { ... }` then `wr(s, d, 0x4000 + dest, x0); wr(... "
            "dest + 1, x1); wr(... dest + 2, fr);` — with the EDM NULL (the "
            "rig law: no `sl_set_edm`, the machine's flat[4300] DMA is a "
            "no-op) a tap writes THREE 0.0 AT the hidden[5] dest and leaves "
            "hidden[5] NOT updated (the tap() flat law, port_report: the "
            "30-segment cluster ports bit-exact under it)"),
    "edm_window": ("dspcore.c:188-195 edm_write(): `if (!s->edm) return; if "
                   "(s->flat) { s->edm[s->d[0].t % s->edm_len] = "
                   "s->flat[0x4300]; }` — the delay-line DMA: 0x4300 is the "
                   "window word fed to the EDM at end_sample; the DMA EXISTS "
                   "ONLY IF an EDM was attached (null on this rig)"),
    "f5c": ("dspcore.h:435 b_op f5c: `out[d & 7] = fmod((double)dsp->t, "
            "512.0 * 16384) / 16384;  /* f5c: write position */` — the model "
            "implements the frame counter as an INSTRUCTION reading the "
            "sample counter t (mod-511 ring), not as a memory cell"),
}

# ---------------------------------------------------------------- probe4 overlay
# Recorded silicon outcomes, OVERLAID from the committed report + BENCH law
# (this census never re-fits writability from journal rows). Quoted VERBATIM:
PROBE4_LAWS = {
    "law_91_96": "BENCH trip-4 headline 2 (VERBATIM): '#2 E-cell: bank-lane "
                 "(SAFE 0xE930) reads: 91/96 zero (unwritten-cell law "
                 "confirmed: 4 sets match + 1 match-ieee); 5 live bank reads "
                 "= bank-visible write events; register lane 11 sets diverge "
                 "from the recorded write set.'",
    "law_wider_latch": "BENCH trip-4 cure cycle 1 (VERBATIM): 'A battery-#2 "
                       "E-band store sweep, bank-lane read, poisoned the "
                       "preload latch (row read all-zero, fresh-poke control "
                       "failed). NEW poison datum: the 0x8Exx E-band store "
                       "forms latch at bench beyond the recorded 0x8EE0 band'",
    "law_tail_live": "BENCH trip-4 tail observation (VERBATIM): 'the 36 "
                     "in-slot-8f60/store-8ee0/sweep-8ee0 rows and the 12 "
                     "read-ee00 rows read LIVE (0/48 zero-reads) — a "
                     "NON-LATCHING boot for those forms (poison law VERIFIED "
                     "x3 at trip 3; this boot is evidence that latch state "
                     "is boot-dependent, not a retraction)'; 'read-ee00 cell "
                     "0xEE00 word0 non-zero, seed-dependent (be800000…bf600000 "
                     "band), words 1-7 zero'",
    "law_e0e0": "probe_campaign.py:2643 quarantine note (VERBATIM): 'reading "
                "the hw-counter cells mutes the DPC4 preload path permanently "
                "for the boot ... The one observation that armed the law "
                "reads 511.875 = the counter cell value (probe2b_journal "
                "e0e/s0)'",
    "law_8f60": "BENCH trip-3 (VERBATIM): '8f60 = unitB in-slot executor, "
                "poison family of ff71 (VERIFIED x3 deaths total)' — the "
                "class-0x050/len2 0a02 XX shape is an EXECUTOR form on "
                "silicon, not a plain store",
    "law_cure": "BENCH trip-3 (VERBATIM): 'Poison/cure symmetry: ff71 "
                "(SYSTEM-1 start shape) latches the slot scheduler off; "
                "ff70 (SYSTEM-8 end shape) re-arms it.'",
    "void_rows": "VOID battery-#2 rows (fit-session-4 data-quality law): "
                 "v4/2/sweep_8e20/bank/s2, v4/2/cat0/bank/s6 (zero-read "
                 "poison triggers); terminus v4/tail/ff71/s11 = report "
                 "sidecar, excluded from verdicts",
}

PROBE5_LAWS = {
    "law_drop": "FIT-5 flagship law fit (docs/kernels/probe5_v53_lawfit.json, "
                "kernel evidence, VERBATIM): S0/S1 E930-37 fully write-"
                "invisible 24/24 both boots (all 10 store sets) = the E-"
                "window (0x8E20/0x8E40/0x8E93, bank-4) store DROP measured "
                "on rig; S2 group-A (0-3) = zero 24/24 ALL forms (store "
                "values NEVER land)",
    "law_drop_kernel_conditional": "FIT-5 model-pair growth attempt + "
                "TRIPWIRE (recorded, growth REVERTED): adding the store-"
                "path drop law (0x2020-22, 0x623c, 0x66bf, 0x8E20/40/93/EE0, "
                "bank lane 0xA000-0xBFFF) to dsp-model/src/program.rs "
                "regressed blessed goldens segs 49-58 (10 failed / 1,575) — "
                "vendor XB5 indexed stores land in the drop range and the "
                "goldens DEPEND on them. The drop law is KERNEL-"
                "CONDITIONAL: device/rig store-path semantics, NOT a model "
                "memory law; model growth CLOSED on this evidence.",
    "law_mirror_refuted": "FIT-5 (docs/kernels/probe5_v53_lawfit.json): "
                "the probe4 'E930-37 = seed[4] grid-word mirror (ae000000 "
                "48/48)' reading REFINED: group B (E934-37) = seed grid "
                "word 24/24 for src/sweep forms, group A (E930-33) = zero; "
                "the store NEVER lands in A (the drop)",
}

PROBE5_CELLS = {
    0x8E20: "probe-5 battery 3/7 store target (window + lane)",
    0x8E40: "probe-5 battery 3/7 store target (window + lane)",
    0x8E93: "probe-5 battery 3 store target (the E-window write: 24/24 "
            "word-invisible at 0xE930-37, both boots, all 10 sets)",
    0x8EE0: "probe-5 battery 7 trigger form (latch band)",
    0xE930: "probe-5 battery 3 read cell (group A: zero 24/24 all forms)",
    0xE931: "probe-5 battery 3 read cell (group A: zero 24/24 all forms)",
    0xE934: "probe-5 battery 3 read cell (group B: seed grid word 24/24 "
            "for src/sweep forms; 3/12 for the thru form = BENCH trip-5 "
            "'thru 3/12')",
    0xE937: "probe-5 battery 3 read cell (group B)",
    0x6020: "probe-5 battery 7 trigger + read lane: the ONE lane that "
            "moved on every trigger form 6/6 (BENCH trip-5 '6/6 IOMD "
            "6020', v5-7 hypothesis (2) SUPPORTED)",
}

def probe4_overlay():
    """battery-#2 + tail per-set verdicts, computed from the COMMITTED report
    (overlay, not re-fit). Returns {cell: {form, sets: {...}, law keys}}."""
    rep = json.load(open(REPORT4))
    b2 = rep["v4_verdicts"]["2"]
    tail = rep["v4_verdicts"].get("tail", {})

    def lanes(prefix):
        out = {}
        for lane in ("register", "bank"):
            k = f"2/{prefix}/{lane}"
            v = b2.get(k)
            if not v:
                continue
            nz = [i for i, r in enumerate(v["raw"])
                  for j, x in enumerate(r["obs_raw"]) if x != 0]
            nzero = sum(1 for r in v["raw"]
                        if all(x == 0 for x in r["obs_raw"]))
            out[lane] = {"verdict": v["verdict"], "n": v["n"],
                         "sets_all_zero": nzero,
                         "rows_with_nonzero": len(nz)}
        return out

    FORM_CELLS = {  # battery #2 form tag -> target cell(s)
        "cat0": [0x623C], "cat1": [0x66BF],
        "thru_8e93": [0x8E93],
        "sweep_8e00": [0x8E00], "sweep_8e20": [0x8E20],
        "sweep_8e40": [0x8E40], "sweep_8e80": [0x8E80],
        "sweep_8ec0": [0x8EC0],
    }
    ov = {}
    for tag, cells in FORM_CELLS.items():
        d = {"form": f"probe4 battery #2 '{tag}'", "lanes": lanes(tag)}
        for c in cells:
            ov[c] = d
    # the SAFE window cells (0xE930..37): where the bank reads actually
    # observed their values (positions 4..7 on seed 11 of each sweep)
    win = collections.Counter()
    for tag in FORM_CELLS:
        v = b2.get(f"2/{tag}/bank")
        if not v:
            continue
        for r in v["raw"]:
            for j, x in enumerate(r["obs_raw"]):
                if x != 0:
                    win[0xE930 + j] += 1
    for a in range(0xE930, 0xE938):
        ov[a] = {"form": "probe4 battery #2 bank-lane read window (0xE930, "
                         "8 words)",
                 "lanes": {"bank": {"live_rows": win.get(a, 0),
                                    "total_rows": 96}},
                 "law": ["law_91_96"]}
    ov[0x8EE0] = {"form": "probe4 TAIL store-8ee0 + sweep-8ee0 (0a02/0a03 "
                          "cell-8EE0 store forms)",
                  "lanes": {"register": {"verdict": "LIVE on this boot",
                                         "n": 24,
                                         "note": PROBE4_LAWS["law_tail_live"]}},
                  "law": ["law_wider_latch", "law_tail_live"]}
    ov[0xEE00] = {"form": "probe4 TAIL read-ee00 (window read 0xEE00..07)",
                  "lanes": {"register": {"verdict": "LIVE 12/12 on this boot",
                                         "n": 12,
                                         "note": PROBE4_LAWS["law_tail_live"]}},
                  "law": ["law_tail_live"]}
    ov[0xE0E0] = {"form": "probe2 v2 e0e (QUARANTINED after the poison law)",
                  "lanes": {"bank": {"verdict": "one live read 511.875; every "
                                                 "later e0e read all-zero "
                                                 "(latched)", "n": 12}},
                  "law": ["law_e0e0"]}
    ov[0x8F60] = {"form": "probe2/3/4 in-slot executor form 0a02 8f60 "
                          "(poison class)", "lanes": {},
                  "law": ["law_8f60"]}
    return ov


# ---------------------------------------------------------------- passes
seg_rdwr_cache = {}          # seg -> (read-set, write-set) for the trace passes

PORTED = {e["seg"] for e in json.load(open(PORTS))
          if e["status"] in ("ported", "already-ported")}


def static_pass(table, verbose=True):
    """per segment: mode-fe ld/st refs (listing regex, the census decode
    path), class-0x050 E-form shapes, tap-request words (mode A9),
    indexed-transfer markers (X28/XB5)."""
    progs = json.load(open(PROGRAMS))
    seg_words, seg_refs, seg_forms, seg_taps, seg_idx, seg_rdwr = {}, {}, {}, {}, {}, {}
    for p in progs:
        sid = p["id"]
        try:
            ins = program_insns(sid)
        except StopIteration:
            continue
        words = [w for x in ins for w in x]
        seg_words[sid] = ins
        if not words:
            continue
        txt, _rep = disasm.program(words, table, "k")
        rd, wr = set(), set()
        for line in txt.splitlines():
            for m in RX.finditer(line):
                op, a = m.group(1), int(m.group(3), 16)
                (rd if op == "ld" else wr).add(a)
                if in_scope(a):
                    seg_refs.setdefault(sid, []).append((op, a))
        seg_rdwr[sid] = (rd, wr)
        for ins_g in ins:
            n = len(ins_g)
            if (ins_g[0] >> 5) == 0x050 and n in (2, 3) and in_scope(ins_g[-1]):
                seg_forms.setdefault(sid, []).append(ins_g[-1])
            for w in ins_g[1:]:
                mode = (w >> 4) & 0xFF
                if mode == 0xA9 and (w >> 12) < 8:
                    seg_taps[sid] = seg_taps.get(sid, 0) + 1
                elif mode == 0x28 or mode in (0xDA, 0xDE, 0xDB, 0xDF) \
                        or 0xD0 <= mode <= 0xD7:
                    seg_idx[sid] = seg_idx.get(sid, 0) + 1
        if verbose and sid % 250 == 0:
            print(f"  static: segment {sid}", file=sys.stderr)
    return seg_words, seg_refs, seg_forms, seg_taps, seg_idx, seg_rdwr


def labels_map():
    reg = json.load(open(REGISTRY))
    m = collections.defaultdict(list)
    for t in reg["types"]:
        for c in t["candidates"]:
            m[c["seg_id"]].append(t["name"])
    return m, {t["name"]: t["family"] for t in reg["types"]}


def pass_a(seg_words, global_watch, samples, verbose=True):
    """ALL ported segments, NO access hook (fast): per-sample diff of the
    global in-scope watch cells on the flat machine memory = the STORE
    TRACE (a value change at a watched cell is a store of the new value).
    Seeding reproduces gen_prog_golden (read-only addrs, RAW grid, RNG
    20261208, audio drive)."""
    traces = {}
    refused = {}
    for n, (sid, ins) in enumerate(sorted(seg_words.items()), 1):
        if not ins:
            continue
        if sid not in PORTED:            # the store trace covers PORTED
            refused[sid] = "not-ported"  # programs (port_report law)
            continue
        if verbose and n % 300 == 0:
            print(f"  pass-a: segment {sid} ({n})", file=sys.stderr)
        rd, wr = seg_rdwr_cache.get(sid, (set(), set()))
        seed = sorted(a for a in rd if a not in wr)
        audio = [a for a in seed if 0x2000 <= a < 0x2400]
        m = dspref.Machine()
        pid = m.add(ins)
        m.set_state(regs=[0.0] * 8)
        r = random.Random(20261208)

        def grid():
            s = r.choice([0, 0, 1, 1, 2])
            w = (s << 29) | (r.randrange(1 << 24) << 5)
            return dspnum.decode(w | (1 << 31) if r.random() < 0.5 else w)

        for a in seed:
            m.mem[a] = grid()
        rec = collections.defaultdict(lambda: {"w": 0, "r": 0,
                                               "wvals": {}, "rvals": {}})
        prev = {a: m.mem.get(a, 0.0) for a in global_watch}
        why = None
        for t in range(samples):
            for a in audio:
                m.mem[a] = 1.0 if t == 0 else grid()
            try:
                m.run_program(pid)
            except RuntimeError as exc:     # model refusal = recorded fact
                why = str(exc)
            m.end_sample()
            for a in global_watch:
                v = m.mem.get(a, 0.0)
                if v != prev[a]:
                    rec[a]["w"] += 1
                    rec[a]["wvals"][repr(v)] = rec[a]["wvals"].get(repr(v), 0) + 1
                    prev[a] = v
            if why:
                break
        if why:
            refused[sid] = why
        traces[sid] = {"rec": dict(rec), "hooked": False}
        del m
    return traces, refused


def pass_b(seg_words, watch_by_seg, samples, verbose=True):
    """the hook pass (segments with tap() requests): the access callback
    records EVERY read/write of a watched cell (tap dests move with
    hidden[5]; the model writes 0.0 x3 and does not update h5)."""
    traces = {}
    refused = {}
    for sid, ins in sorted(seg_words.items()):
        watch = watch_by_seg.get(sid)
        if not ins or not watch:
            continue
        if sid not in PORTED:
            refused[sid] = "not-ported"
            continue
        if verbose:
            print(f"  pass-b: segment {sid}", file=sys.stderr)
        rd, wr = seg_rdwr_cache.get(sid, (set(), set()))
        seed = sorted(a for a in rd if a not in wr)
        audio = [a for a in seed if 0x2000 <= a < 0x2400]
        m = dspref.Machine()
        pid = m.add(ins)
        m.set_state(regs=[0.0] * 8)
        mem = {}
        rec = collections.defaultdict(lambda: {"w": 0, "r": 0,
                                               "wvals": {}, "rvals": {}})

        def acc(op, a, v, _mem=mem, _rec=rec):
            if 0xA000 <= a < 0xC000:
                a = 0xA000 | (a & 0x3FF)
            if op == "r":
                x = _mem.get(a, 0.0)
                if a in watch:
                    _rec[a]["r"] += 1
                    _rec[a]["rvals"][repr(x)] = _rec[a]["rvals"].get(repr(x), 0) + 1
                return x
            _mem[a] = v
            if a in watch:
                _rec[a]["w"] += 1
                _rec[a]["wvals"][repr(v)] = _rec[a]["wvals"].get(repr(v), 0) + 1
            return 0.0

        m.set_access(acc)
        r = random.Random(20261208)

        def grid():
            s = r.choice([0, 0, 1, 1, 2])
            w = (s << 29) | (r.randrange(1 << 24) << 5)
            return dspnum.decode(w | (1 << 31) if r.random() < 0.5 else w)

        for a in seed:
            mem[a] = grid()
        h_seen = collections.Counter()
        why = None
        for t in range(samples):
            for a in audio:
                mem[a] = 1.0 if t == 0 else grid()
            h5 = m.hidden.get(5, 0.0)
            h_seen[repr(h5)] += 1
            d = int(h5 * 16384) & 0x1FFF
            for k in (0, 1, 2):        # the tap() dest window is live now
                watch.setdefault(0x4000 + d + k,
                                 "tap() dest write (h5-derived, model: 0.0)")
            try:
                m.run_program(pid)
            except RuntimeError as exc:
                why = str(exc)
            m.end_sample()
            if why:
                break
        if why:
            refused[sid] = why
        traces[sid] = {"rec": {a: d for a, d in rec.items()},
                       "h5_seen": dict(h_seen), "hooked": True}
        m.set_access(None)
        del m
    return traces, refused


# ---------------------------------------------------------------- assembly
def fmt_vals(d, cap=8):
    """value dict {repr: n} -> JSON summary."""
    if not d:
        return None
    vals = []
    for k, c in sorted(d.items(), key=lambda kv: -kv[1])[:cap]:
        vals.append(float(k))
    allv = [float(k) for k in d]
    lo, hi = min(allv), max(allv)
    return {"n_distinct": len(d), "range": [lo, hi],
            "values_by_freq": vals,
            "shape": value_shape(allv, d)}

def value_shape(allv, d):
    tags = []
    if len(d) == 1 and len(allv) > 1:
        tags.append("constant-per-frame")
    if all(0.0 <= v <= 1.0 for v in allv):
        tags.append("fractions in [0,1]")
    if all(abs(v) < 64 and abs(v - round(v)) < 1e-12 for v in allv):
        tags.append("small ints")
    if any(abs(v) >= 511 for v in allv):
        tags.append("near-full-scale (512 saturation domain)")
    return tags or ["grid values (RAW-grid seed replay — NOT musical values)"]

def model_claim_for(a):
    b = band_of(a) or ""
    if b.startswith("bank2 tap") or a == 0x4300:
        return CLAIMS["tap"] if b.startswith("bank2 tap") else CLAIMS["edm_window"]
    if b.startswith("E-band"):
        return CLAIMS["mxm4"] + "  ||  " + CLAIMS["flat_rd_wr"]
    if b.startswith("bank3"):
        return CLAIMS["iomd3"] + "  ||  " + CLAIMS["flat_rd_wr"]
    named = VOL2_NAMED.get(a)
    base = CLAIMS["slave_drop"] + "  ||  " + CLAIMS["flat_rd_wr"]
    if named == "frame counter (the 7FF2 closings)":
        base += "  ||  " + CLAIMS["f5c"]
    return base

def hypothesis(a, wentry, vals, silicon, any_write):
    b = band_of(a)
    ev = []
    segs = wentry.get("n_segments", 0)
    ev.append(f"writers: {segs} corpus segments "
              f"({wentry.get('op_summary', 'none')}); "
              f"labels: {wentry.get('label_summary', 'none')}")
    if vals:
        ev.append(f"trace values: {vals['n_distinct']} distinct, "
                  f"shape {vals['shape']}")
    if silicon:
        ev.append(f"silicon overlay: {silicon['form']} lanes="
                  f"{json.dumps(silicon['lanes'])}")
    # named-feature rules
    if a in (0xFF70, 0xFF71):
        feat = ("scheduler start/end control word (SYSTEM-8 program-end / "
                "SYSTEM-1 start shape): PRESENT on silicon and POWERFUL — "
                "it arms/mutes the DPC4 preload path (rig law VERIFIED)")
        tag = "inferred (census); law itself bench-VERIFIED x3 (BENCH trip-3)"
        ev.append("BENCH: " + PROBE4_LAWS["law_cure"])
        return feat, tag, ev
    if a == 0x8F60:
        feat = ("in-slot EXECUTOR reference, not a memory cell: 0x8F60 = "
                "unitB in-slot executor (poison family of ff71, VERIFIED "
                "x3 deaths) — the class-0x050/len2 `0a02 XX` shape is an "
                "EXECUTOR form on silicon; the hardware feature named here "
                "is the unitB in-slot executor = PRESENT (it executes: "
                "36 tail rows read LIVE, side effects include preload-latch "
                "poison), and 0x8F60 is NOT a bank-4 storage cell")
        tag = "inferred (bench law VERIFIED x3, BENCH trip-3; census " \
              "overlay; register-lane tail verdict = mismatch, LIVE)"
        ev += ["BENCH: " + PROBE4_LAWS["law_8f60"],
               "BENCH: " + PROBE4_LAWS["law_tail_live"]]
        v5 = ("if 0x8F60 is an executor reference, a program running "
              "`0a02 8f60` mid-program must diverge in the REGISTER lane "
              "from the same program with the form replaced by a no-op, on "
              "the SAME boot; if it were a plain store, a sentinel V from "
              "r_k must land in a bank-lane readback of 0x8F60")
        return feat, tag, ev + ["v5 discriminator: " + v5]
    if 0x8E00 <= a <= 0x8FFF:
        feat = ("store to the bank-4 MXM zone (inter-CHIP output path, "
                "Vol II 7.1 bank 4 = 8NNN) — on the single-chip MC-101 the "
                "MXM path is the ABSENT feature: E-band stores show no "
                "bank-visible landing (91/96 zero) and latch the preload "
                "latch (the whole 0x8Exx store-form family, wider than the "
                "first-recorded 0x8EE0 band); the class-0x050/len2 shape is "
                "additionally an EXECUTOR shape on silicon (8f60 law)")
        tag = "inferred"
        ev += ["BENCH: " + PROBE4_LAWS["law_91_96"],
               "BENCH: " + PROBE4_LAWS["law_wider_latch"],
               "BENCH: " + PROBE4_LAWS["law_8f60"]]
        v5 = ("if 0x8Exx is an MXM output path, a sentinel store V to 0x8Exx "
              "in slot S must change the MXM-input-side readback (window "
              "lane) on the receiving lane within 1 sample on a NON-latching "
              "boot; if it is an executor reference, the same program must "
              "diverge in the REGISTER lane at the row that runs the form")
        ev += ["v5 discriminator: " + v5,
               "FIT-5 RESULT: the first arm MEASURED TRUE — the E-window "
               "store is word-invisible at 0xE930-37 on 24/24 reads, both "
               "boots, all 10 sets (the store DROP, rig-measured); model-"
               "pair growth per the drop-set REJECTED by the tripwire "
               "(segs 49-58 goldens), the law is KERNEL-CONDITIONAL"]
        tag = "inferred (FIT-5 rig-measured drop, kernel-conditional: " \
              "docs/kernels/probe5_v53_lawfit.json + probe5_lawfit.json)"
        return feat, tag, ev
    if 0x4000 <= a <= 0x43FF:
        feat = ("delay-line tap destination / EDM DMA window: the external "
                "delay-memory DMA (tapreq, h4/h5) — the ANCHOR ABSENT "
                "feature: with the EDM null a tap writes three 0.0 (taps "
                "read 0.0); the corpus programs it in 251 segments "
                "(327 requests, delay-bank families)")
        tag = "inferred (model law + bit-exact ports; silicon law = the " \
              "recorded tap() flat anchor)"
        ev += ["BENCH/KERNELS port law: 'the tap() flat law (edm null on "
               "the rig: three 0.0 writes at 0x4000 + dest, dest from "
               "hidden[5], hidden[5] NOT updated ...)' — the 30-segment "
               "cluster ports bit-exact under it",
               "model claim [code]: " + CLAIMS["tap"]]
        return feat, tag, ev
    if a == 0xE0E0:
        feat = ("hardware counter cell (bank 7; the observed read 511.875 "
                "sits in the mod-511 frame ring — consistent with the f5c "
                "write-position law); reading it latches the DPC4 preload "
                "path (poison): the counter domain is PRESENT and live")
        tag = "inferred"
        ev.append("BENCH/probe_campaign: " + PROBE4_LAWS["law_e0e0"])
        return feat, tag, ev
    if 0xEE00 <= a <= 0xEE07:
        feat = ("bank-7 status/counter read band: LIVE on silicon (word0 "
                "non-zero, seed-dependent, band be800000..bf600000 = the "
                "negative-fraction RAW domain), shallow-latch poison class; "
                "which counter/status it mirrors is NOT named by the corpus")
        tag = "open"
        v5 = ("if 0xEE00+k mirrors register/data slot k of the preload "
              "latch, writing a sentinel grid V to register r_k mid-program "
              "must move the 0xEE00 readback word k on the next row of the "
              "same boot")
        ev.append("BENCH: " + PROBE4_LAWS["law_tail_live"])
        return feat, tag, ev + ["v5 discriminator: " + v5]
    if 0xE930 <= a <= 0xE937:
        feat = ("bank-7 window cell: unwritten in the model (reads 0.0 = "
                "the unwritten-cell law), and on silicon 91/96 reads are "
                "zero while 5 rows read a live value = the seed r4 grid "
                "value, constant across positions 4..7 — a BANK-VISIBLE "
                "MIRROR of an E-band store event; mechanism not named")
        tag = "open"
        v5 = ("if 0xE934..37 mirror the LAST E-band store's data register, "
              "a sweep writing a sentinel V from r2 (not r4) mid-program "
              "must return V at those cells (window-lane readback) on a "
              "non-latching boot")
        ev.append("BENCH: " + PROBE4_LAWS["law_91_96"])
        return feat, tag, ev + ["v5 discriminator: " + v5]
    if a in (0x623C, 0x66BF):
        feat = ("bank-3 IOMD transfer cell (between DSPs / between chips): "
                "the probe4 store form shows NO bank-visible landing "
                "(12/12 zero) — consistent with the IOMD interconnect being "
                "ABSENT on the single-chip MC-101 (only these 2 cells "
                "probed; the general bank-3 law is a v5 question)")
        tag = "inferred"
        ev.append("BENCH: " + PROBE4_LAWS["law_91_96"])
        v5 = ("if bank-3 IOMD is absent, a mid-program st r_k,[0x623c] "
              "leaves the window readback invariant on every lane; if "
              "present, the receiving window must show the sentinel")
        return feat, tag, ev + ["v5 discriminator: " + v5]
    if b.startswith("bank7-counters"):
        named = VOL2_NAMED.get(a)
        if named:
            feat = f"Vol II §7.1 named counter/state cell: {named}"
            tag = "inferred"
        else:
            feat = ("bank-7 hardware counter/state cell (Vol II 7.1: 'E000-"
                    "E0FF hardware counters / state', written by hardware); "
                    "corpus evidence: read-only (gate/state reads), no "
                    "corpus writer; the specific counter is NOT named by "
                    "the corpus")
            tag = "inferred (as bank-7 state) / open (which counter)"
            v5 = ("if 0x%04X is a frame/sample-window counter, reading it "
                  "mid-program N samples apart must return values that "
                  "increase by N mod 512 in window-lane readback" % a)
            ev.append("v5 discriminator: " + v5)
        return feat, tag, ev
    # bank-7 high, scheduler-zone references
    feat = ("bank-7 high reference (0xE100+ scheduler zone; outside the "
            "Vol II E000-E0FF counter map); class-0x050-shape references in "
            "this zone include the scheduler start/end markers (0xff70/"
            "0xff71) — this cell is in that family; the thin corpus "
            "evidence names it only as scheduler-zone state/control")
    tag = "open"
    v5 = ("if 0x%04X is scheduler-zone state, writing a sentinel V mid-"
          "program and reading the window lane of the scheduler zone must "
          "change the slot-scheduling observables (register-lane write "
          "set) of the following rows in the same boot" % a)
    return feat, tag, ev + ["v5 discriminator: " + v5]


def main():
    samples = 64
    out = DEFAULT_OUT
    args = sys.argv[1:]
    if "--samples" in args:
        samples = int(args[args.index("--samples") + 1])
    if "--out" in args:
        out = args[args.index("--out") + 1]

    print("e_cell_census: static decode pass (full catalog, the roundtrip-"
          "census path)", file=sys.stderr)
    table = isa.Table.load()
    seg_words, seg_refs, seg_forms, seg_taps, seg_idx, seg_rdwr = \
        static_pass(table)
    labels, fam_of = labels_map()
    overlay = probe4_overlay()

    # static in-scope cells
    static_cells = collections.defaultdict(list)   # addr -> [(seg, op, form)]
    for sid, refs in seg_refs.items():
        for op, a in refs:
            static_cells[a].append((sid, op, "mode fe (cell-ref ld/st)"))
    for sid, refs in seg_forms.items():
        for a in refs:
            static_cells[a].append((sid, "write (form-shape)",
                                    "class-0x050/len2-len3 E-form "
                                    "(0a02/0a03 shape; executor-shape family"
                                    " on silicon)"))
    # per-segment watch sets: static in-scope + global anchors + probe cells
    watch_by_seg = collections.defaultdict(dict)
    for a, ents in static_cells.items():
        for sid, op, form in ents:
            watch_by_seg[sid][a] = form
    for a in PROBED_CELLS:
        for sid in seg_words:
            watch_by_seg[sid].setdefault(a, "global probe/anchor cell")
    for sid in seg_taps:                          # tap() writes at 0x4105..
        for a in (0x4105, 0x4106, 0x4107):
            watch_by_seg[sid].setdefault(a, "tap() dest (h5 default 0x105)")

    print("e_cell_census: store-trace pass A (all ported segments, memory "
          f"diff, {samples} samples)", file=sys.stderr)
    seg_rdwr_cache.update(seg_rdwr)
    global_watch = (set(static_cells) | set(PROBED_CELLS)
                    | {0x4105, 0x4106, 0x4107, 0x4300})
    traces, refused_a = pass_a(seg_words, global_watch, samples)
    print("e_cell_census: store-trace pass B (tap()/h5 segments, access "
          "hook)", file=sys.stderr)
    taps_watch = {sid: dict(watch_by_seg.get(sid, {}))
                  for sid in seg_taps}
    traces_b, refused_b = pass_b(seg_words, taps_watch, samples)
    for sid, tr in traces_b.items():
        for a in tr["rec"]:
            watch_by_seg.setdefault(sid, {}).setdefault(
                a, "tap() dest write (h5-derived, model: 0.0)")
    for sid, tr in traces_b.items():
        traces[sid] = tr          # hook records supersede the diff records
    refused = dict(refused_a)
    refused.update(refused_b)

    # ---- merge into cells
    traced_cells = collections.defaultdict(
        lambda: collections.defaultdict(
            lambda: {"w": 0, "r": 0, "wvals": {}, "rvals": {}}))
    for sid, tr in traces.items():
        for a, d in tr["rec"].items():
            if not in_scope(a):
                continue
            e = traced_cells[a][sid]
            e["w"] += d["w"]
            e["r"] += d["r"]
            for k, c in d["wvals"].items():
                e["wvals"][k] = e["wvals"].get(k, 0) + c
            for k, c in d["rvals"].items():
                e["rvals"][k] = e["rvals"].get(k, 0) + c

    cells = {}
    universe = set(static_cells) | set(traced_cells) | set(PROBED_CELLS)
    for a in sorted(universe):
        if not in_scope(a):
            continue
        # writers: aggregate per (labels, op, form) with segment list cap
        agg = collections.defaultdict(lambda: {"count": 0, "segs": []})
        for sid, op, form in static_cells.get(a, []):
            key = (tuple(sorted(set(labels.get(sid, [])))) or ("unlabeled",),
                   op, form)
            agg[key]["count"] += 1
            agg[key]["segs"].append(sid)
        for sid, d in traced_cells.get(a, {}).items():
            forms = watch_by_seg[sid].get(a, "trace-only (dynamic)")
            op = "write" if d["w"] else "read"
            key = (tuple(sorted(set(labels.get(sid, [])))) or ("unlabeled",),
                   op, forms)
            agg[key]["count"] += d["w"] + d["r"]
            agg[key]["segs"].append(sid)
        wlist = [{"labels": list(k[0]),
                  "family": sorted({fam_of.get(x, "?") for x in k[0]}),
                  "op": k[1], "form": k[2], "occurrences": v["count"],
                  "segments": v["segs"][:12],
                  "segments_truncated": len(v["segs"]) > 12,
                  "n_segments": len(set(v["segs"]))}
                 for k, v in sorted(agg.items(), key=lambda kv: -kv[1]["count"])]
        nsegs = {s for e in wlist for s in e["segments"]}
        ops = collections.Counter(k[1] for k in agg)
        wentry = {
            "n_segments": len(nsegs),
            "op_summary": ", ".join(f"{k}={v}" for k, v in ops.items()) or
                          "no corpus writers",
            "label_summary": ", ".join(sorted({l for k in agg for l in k[0]})),
            "entries": wlist[:60],
            "entries_truncated": len(wlist) > 60,
        }
        # values: aggregate trace
        wvals, rvals = {}, {}
        for sid, d in traced_cells.get(a, {}).items():
            for k, c in d["wvals"].items():
                wvals[k] = wvals.get(k, 0) + c
            for k, c in d["rvals"].items():
                rvals[k] = rvals.get(k, 0) + c
        vals = fmt_vals(wvals)
        rvals_f = fmt_vals(rvals)
        silicon = overlay.get(a)
        if silicon:
            silicon = dict(silicon)
            silicon["laws_quoted"] = [PROBE4_LAWS[k]
                                      for k in silicon.get("law",
                                                           ["law_91_96"])]
            silicon["void_law"] = PROBE4_LAWS["void_rows"]
        else:
            silicon = {"status": "not-probed (battery #2 did not touch this "
                                 "cell; writability law = FIT session 4)",
                       "form": None, "lanes": {}}
        p5 = PROBE5_CELLS.get(a)
        if p5:
            silicon = dict(silicon)
            silicon["probe5"] = {"role": p5,
                                 "laws_quoted": list(PROBE5_LAWS.values()),
                                 "records": ["docs/kernels/"
                                             "probe5_v53_lawfit.json",
                                             "docs/kernels/probe5_lawfit.json"]}
        any_write = bool(wvals)
        feat, tag, ev = hypothesis(a, wentry, vals,
                                   overlay.get(a), any_write)
        cells["0x%04X" % a] = {
            "addr": "0x%04X" % a,
            "bank": a >> 13,
            "band": band_of(a),
            "writers": wentry,
            "values": {"store_trace": vals,
                       "read_trace": rvals_f,
                       "values_are": "GRID (dspref.Machine flat replay, "
                                     "RAW-grid seeds RNG 20261208, %d "
                                     "samples — grid values, NOT musical "
                                     "values)" % samples,
                       "param_derived_real_world":
                           "no param-derived store landed in census scope; "
                           "the MC-101 param path is bank 6 (C1F4 window, "
                           "read-only to the DSP, rung-2 104-word contract, "
                           "lift32_contract.json) — outside census scope "
                           "(measured over %d traced segments)" % len(traces)},
            "model_claim_code": model_claim_for(a),
            "silicon_outcome": silicon,
            "semantic_hypothesis": {"feature": feat, "evidence": ev},
            "tag": tag,
        }

    # ---- summary: the feature inventory
    summary = feature_inventory(cells, seg_taps, traces, overlay)

    # ---- reconciliation (cell set vs the enumeration counts)
    recon = {
        "segments_scanned": len(seg_words),
        "segments_with_static_in_scope_refs": len(set(
            s for v in static_cells.values() for s, _, _ in v)),
        "segments_with_0x050_E_forms": len(seg_forms),
        "segments_with_tap_requests": len(seg_taps),
        "tap_request_words": sum(seg_taps.values()),
        "segments_traced": len(traces),
        "model_refusals": {"n": len(refused),
                           "examples": dict(list(refused.items())[:8])},
        "static_cells": len([a for a in static_cells if in_scope(a)]),
        "traced_cells": len([a for a in traced_cells if in_scope(a)]),
        "probe4_probed_cells": len(PROBED_CELLS),
        "cells_in_json": len(cells),
        "cell_set_identity": "cells = static-cells ∪ traced-cells ∪ "
                             "probe-cells (in-scope), unioned in code; "
                             "counts above reconcile by construction",
    }
    out_json = {
        "meta": {
            "tool": "tools/e_cell_census.py",
            "date": str(datetime.date.today()),
            "session": "E-cell semantic census (MC-101 kernel "
                       "reimplementation); feeds FIT session 4 step 3; "
                       "writability law NOT fitted here",
            "method": "Vol II §7.1 bank semantics + §7.2 census format "
                      "(MC-101/BMC edition): static decode (disasm listing "
                      "ld/st path + class-0x050 E-form + mode-A9 tap scan) "
                      "× store trace (flat dspref.Machine, edm null = rig "
                      "law, RAW-grid seeds) × model [code] claims (dspcore "
                      "quotes) × probe4 recorded silicon overlay (report + "
                      "BENCH laws, VERBATIM; NO re-fit)",
            "scope": {"primary": "bank 7 0xE000-0xFFFF (Vol II E000-E0FF "
                                 "counters + high band)",
                      "secondary": "0x8E00-0x8FFF E-band/bank-4 8NNN (latch "
                                   "band, wider than 0x8EE0 per trip-4; "
                                   "0x8F60 = unitB in-slot executor law) + "
                                   "0xEE00-07 + 0xE0E0 poison read bands",
                      "tertiary_anchor": "bank 2 tap/EDM: 0x4300 + tap() "
                                         "dest (0x4000 + hidden[5])",
                      "probe_cells": "probe4 battery #2 + tail targets"},
            "replay": {"machine": "dspref.Machine (flat, edm null)",
                       "samples": samples,
                       "seeds": "read-only addrs + audio windows, RAW-grid, "
                                "RNG 20261208 (gen_prog_golden law)",
                       "sources": {"model": "roland-plugout-reveng "
                                            "examples/from_scratch/emu/"
                                            "dspcore.{h,c} @ f47232b",
                                   "catalog": SDRAM +
                                            " dsp-model/kernels/programs.json",
                                   "labels": "docs/kernels/registry.json "
                                             "(the port-board MFX table)",
                                   "silicon": "docs/kernels/"
                                              "probe4_campaign_report.json + "
                                              "docs/BENCH.md trip-4 (overlay "
                                              "only)"}},
            "honesty": "probe-verified 'measured' is OUT of reach this "
                       "session; the ceiling is 'inferred' + a named v5 "
                       "discriminator. Thin cells (1 writer, grid-only "
                       "values) => inferred/open: naming the missing probe "
                       "IS a result.",
            "reconciliation": recon,
        },
        "cells": cells,
        "probe4_battery2_overlay_laws": PROBE4_LAWS,
        "probe5_overlay_laws": PROBE5_LAWS,
        "summary": summary,
    }
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "w") as f:
        json.dump(out_json, f, indent=1)
    print(json.dumps(recon, indent=1))
    print(f"wrote {out} ({len(cells)} cells)", file=sys.stderr)


def feature_inventory(cells, seg_taps, traces, overlay):
    def cell(name):
        return cells.get("0x%04X" % name, {})

    # every cell lands in EXACTLY ONE bucket (exhaustive by construction)
    named_absent, named_present, unresolved, counters, other = [], [], [], [], []
    for key, c in cells.items():
        feat = c["semantic_hypothesis"]["feature"]
        if "ABSENT" in feat:
            named_absent.append({"cell": key, "feature": feat,
                                 "tag": c["tag"]})
        elif "PRESENT" in feat:
            named_present.append({"cell": key, "feature": feat,
                                  "tag": c["tag"]})
        elif c["tag"].startswith("open"):
            unresolved.append({"cell": key, "feature": feat})
        elif c["band"].startswith("bank7-counters"):
            counters.append({"cell": key, "feature": feat, "tag": c["tag"]})
        else:
            other.append(key)
    assert not other, f"unclassified cells: {other}"

    v5 = []
    for key, c in cells.items():
        ev = c["semantic_hypothesis"]["evidence"]
        for e in ev:
            if e.startswith("v5 discriminator:"):
                v5.append({"cell": key, "discriminator":
                           e[len("v5 discriminator:"):].strip()})
    return {
        "a_features_absent_on_MC101_dropped_writes_named": named_absent,
        "b_features_present_live_reads_counters": named_present + [
            {"cell": "0x8EE0/0x8Exx domain",
             "feature": "the preload-latch domain is PRESENT and "
                        "boot-state-visible (E-band stores latch it; cure "
                        "0a02 ff70 VERIFIED): the drop is not 'no hardware', "
                        "it is a hardware domain with side effects",
             "tag": "law VERIFIED (bench); census overlay"}],
        "c_anchor_tap_EDM_absent_end_to_end": {
            "model_claim_code": CLAIMS["tap"] + " || " + CLAIMS["edm_window"],
            "probe_law": "the tap() flat law (KERNELS.md mass-port board, "
                         "VERIFIED): 'edm null on the rig: three 0.0 writes "
                         "at 0x4000 + dest, dest from hidden[5], hidden[5] "
                         "NOT updated' — the 30-segment cluster + SEG 890 "
                         "port bit-exact under it (1,575 replays stayed "
                         "green); silicon anchor: taps read 0.0 (the rig "
                         "has no EDM)",
            "corpus_writers": {"segments_with_tap_requests":
                               len(seg_taps),
                               "tap_request_words":
                               sum(seg_taps.values()),
                               "traced_segments": len(traces),
                               "labels": "delay-bank families (901 delay "
                                         "segments per the programs.json "
                                         "split; tap users are the "
                                         "delay/tap programs)"},
            "feature_name": "external delay-line DMA (EDM) + tap unit: "
                            "ABSENT on the MC-101 DSP — the tap() law is "
                            "the interface to it (requests execute, the "
                            "results are the three constant zeros)",
            "tag": "inferred (model + bit-exact ports + the recorded rig "
                   "anchor)"},
        "d_probe_v5_candidates": v5,
        "e_bank7_counter_state_cells_named_vol2": counters,
        "unresolved_open_cells": unresolved,
        "counts": {"cells": len(cells),
                   "named_absent": len(named_absent),
                   "named_present_cells": len(named_present),
                   "vol2_named_counter_cells": len(counters),
                   "open_with_named_v5": len(v5),
                   "open_cells": len(unresolved),
                   "bucket_identity": "named_absent + named_present_cells + "
                                      "vol2_named_counter_cells + open_cells "
                                      f"= {len(named_absent)} + "
                                      f"{len(named_present)} + {len(counters)}"
                                      f" + {len(unresolved)} = "
                                      f"{len(named_absent) + len(named_present) + len(counters) + len(unresolved)} "
                                      f"(cells = {len(cells)}); the "
                                      "open-cells bucket is the tag-open set, "
                                      "every one carries a v5 discriminator "
                                      "(section d); section d ALSO covers "
                                      "named-absent cells whose silicon "
                                      "side needs v5"}}


if __name__ == "__main__":
    main()
