#!/usr/bin/env python3
"""P6-MACNULL-WC3R probe generator (2026-12-12, SURVEY-1 15-16).

Targets the ONE inferred-floor word of seg 1458:
    mac_p1wc3r r4, r5, #0@8:32, #0@4, r1   (words 580d 4978, imm slots zero)

Context (SURVEY-1 15): inertness is REFUTED by dataflow (r4 is on the
lane-B path to audio out, used multiplicatively); the measured lane-A
twin `mac_p1wc3 r0, r1, #0@2:32, #0@6, r5` constrains the law to
dest = X*regcoef + Y + C. What is NOT decided offline: write-back,
immediates inclusion, rounding/quantization, register-field
generality. This generator emits the probes that decide all of it,
with OFFLINE PREDICTIONS for every candidate law so the bench step is
pure data collection and the fit is reproducible.

Stages (ids: macnull/<stage>/seed<n>):
  m1/p   Y=C=0; campaign seeds (r5=X, r1=K, r4=sentinel=seed[4]).
         Discriminates: overwrite-product vs INERT vs ACCUMULATE.
  m2/y, m2/c, m2/f  imm = -0.375 / 1.25 / both. Immediates inclusion
         and addition stage.
  m3/twin, m3/twinf  measured lane-A word 0807 0872 with the same
         seeds (X,K roles swapped) -> commutativity vs the measured
         family law; device is the arbiter.
  m4/round<n>  custom regs (LSB grid: f32 1+2^-23 products, half-way
         cases, negative parity) + (300,300) overflow pair -> rounding
         law (RNE chain / single-round / FMA / DSP-format quantized
         product) and saturation.
  m5/fam/<dkx> register-field sweep (D,X,K), X,K != D and alias cases
         (D==X, D==K -> aliasing/accumulate check).

Word layouts are NOT hand-claimed: every emitted probe word is
round-tripped through disasm and asserted to render exactly the
intended unit text (self-verifying; a layout error fails generation,
not the bench run).

Fit (after the bench window):
    python3 tools/gen_probe_macnull.py --report --journal PATH
  Compares journal RAW words bit-exactly against each law's
  prediction. Acceptance:
    measured (this word): m1+m2+m3, one law 12/12 seeds, inert and
      accumulate refuted, twin commutativity 12/12.
    exact (family law):   + m4 (rounding grid + saturation) and m5
      (field sweep, alias cases) 12/12 under the SAME law.
  Then isa.json promotion goes through the full protocol (census,
  partition selftest, collisions, asm suite, golden zero-diff).
"""
import argparse
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))
import isa                                   # noqa: E402
import disasm                                # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macnull_wc3r_probes.json")
NSEED = 12
WC3R = [0x580d, 0x1f00]                       # soft-floor w0 + slot-0 data (seg 1458 verbatim)
WC3 = [0x0807, 0x0872]                        # lane-A twin (measured floor)
IMM_Y, IMM_C = -0.375, 1.25                   # stage imm values (exact grid)


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def raw32(x):
    return struct.unpack("<I", struct.pack("<f", f32(x)))[0]


def raw_encode(v):
    """ISA spec-2 number format (isa.py raw_encode): sign|scale|mant."""
    if v == 0:
        return 0
    neg, m = (v < 0), abs(v)
    for s in (0, 1, 2, 3):
        mant = int(round(m * 2 ** (32 - 4 * s)))
        if mant < 2 ** 29:
            w = ((1 << 31) if neg else 0) | (s << 29) | mant
            return w
    raise ValueError("out of range: %r" % v)


def dspq(v):
    """Product quantized to the ISA number grid (encode round-trip);
    out-of-range saturates at the format max (512) — the saturation
    BEHAVIOR is what m4 tests; this keeps the law total."""
    try:
        w = raw_encode(f32(v))
    except ValueError:
        return 512.0 if v > 0 else -512.0
    s, mant, neg = (w >> 29) & 3, w & 0x1FFFFFFF, w >> 31
    val = mant / 2.0 ** (32 - 4 * s)
    return -val if neg else val


def words13(w0, wunit, wslot0, y, c):
    """Probe instruction: the wc3r unit VERBATIM from seg 1458 plus its
    co-units rewritten as harmless scratch stores (st r0 [0010]@1,
    st r1 [0011]@2, st r5 [0012]@3): preloaded r5=X, r1=K, r4=sentinel
    survive; side effects are writes to scratch slots. The unit needs
    slot-1/2/3 co-unit words present for the wc3r variant to decode
    (zeros decode as wc0 — verified). Data words follow the unit
    words; Y:32 (hi,lo) then C:32 (hi,lo) — every layout claim is
    checked against disasm in build(), never asserted by comment."""
    cw, yw = raw_encode(c), raw_encode(y)
    return [w0, wunit, 0x8fe2, 0x9fe4, 0xdfe6, wslot0,
            0x0010, 0x0011, 0x0012,
            yw >> 16, yw & 0xFFFF, cw >> 16, cw & 0xFFFF]


def words7_twin(w0, w1, y):
    """Lane-A wc3 unit VERBATIM from seg 1458 (0807 0872 5d80 = 7
    words: 3 unit + data Y:32 hi,lo + slot-4 + C:16@6)."""
    yw = raw_encode(y)
    return [w0, w1, 0x5D80, yw >> 16, yw & 0xFFFF, 0, 0]


def check(text, want):
    if text.split(" ; ")[0].strip() != want:
        raise SystemExit("layout assertion FAILED:\n  got  %r\n  want %r"
                         % (text.split(" ; ")[0].strip(), want))
    return text


# ---------------------------------------------------------------- laws
# law(regs, D, X, K, Y, C) -> predicted value of register D after the
# unit, IEEE f32. regs = preloaded r0..r7 (sentinel for inert/accum).
def L_mul_chain(r, D, X, K, Y, C):          # RNE mul, then RNE adds
    return f32(f32(f32(r[X] * r[K]) + Y) + C)


def L_mul_only(r, D, X, K, Y, C):           # immediates ignored
    return f32(r[X] * r[K])


def L_fma(r, D, X, K, Y, C):                # single-round (f64 exact)
    return f32(r[X] * r[K] + Y + C)


def L_inert(r, D, X, K, Y, C):              # dest untouched
    return r[D]


def L_accum(r, D, X, K, Y, C):              # accumulate into dest
    return f32(r[D] + f32(r[X] * r[K]) + Y + C)


def L_dspq(r, D, X, K, Y, C):               # DSP-grid-quantized product
    return f32(f32(dspq(r[X] * r[K]) + Y) + C)


def L_two_product(r, D, X, K, Y, C):       # DISCOVERED ON DEVICE 2026-12-12:
    return f32(f32(r[X] * Y) + f32(r[K] * C))   # two-product MAC: X*Y + K*C


LAWS = {"mul_chain_rne": L_mul_chain, "mul_only": L_mul_only,
        "fma_single": L_fma, "inert": L_inert, "accumulate": L_accum,
        "dsp_quant_product": L_dspq,
        "two_product_XY_KC": L_two_product}

# ------------------------------------------------------------- stages
# (name, base words, imm Y, imm C, D, X, K, custom regs or None)
def stages():
    st = [("m1/p", WC3R, 0.0, 0.0, 4, 5, 1, None),
          ("m2/y", WC3R, IMM_Y, 0.0, 4, 5, 1, None),
          ("m2/c", WC3R, 0.0, IMM_C, 4, 5, 1, None),
          ("m2/f", WC3R, IMM_Y, IMM_C, 4, 5, 1, None),
          ("m3/twin", WC3, 0.0, 0.0, 0, 1, 5, None),
          ("m3/twinf", WC3, IMM_Y, 0.0, 0, 1, 5, None)]
    # m4: LSB rounding grid (custom regs: r5=X, r1=K, r4=sentinel)
    g = [(1 + 2 ** -23, 1 + 2 ** -23), (1 + 2 ** -23, 3.0),
         (0.5 + 2 ** -23, 2.0), (1.5, 1 + 2 ** -23),
         (-(1 + 2 ** -23), 1.5), (-(1 + 2 ** -23), -(1 + 2 ** -23)),
         (300.0, 300.0), (300.0, -300.0)]
    for i, (x, k) in enumerate(g):
        regs = [0.0] * 8
        regs[5], regs[1], regs[4] = f32(x), f32(k), 7.0
        st.append(("m4/round%d" % i, WC3R, IMM_Y, IMM_C, 4, 5, 1, regs))
    # m5: register-field sweep, incl. alias cases D==X, D==K
    for (d, x, k) in [(0, 1, 3), (1, 3, 0), (2, 4, 6), (3, 5, 7),
                      (5, 0, 2), (6, 2, 7), (7, 6, 1),
                      (5, 5, 2), (5, 2, 5), (2, 2, 6)]:
        st.append(("m5/fam/d%d_x%d_k%d" % (d, x, k),
                   None, IMM_Y, IMM_C, d, x, k, None))
    return st


_DXMAP = {}


def dx_map(table):
    """(D,X) -> word[1] for every wc3r word: one 64K disasm sweep,
    mapping harvested from the verified listing text (K is added
    separately in the slot-0 data word, high nibble)."""
    if _DXMAP:
        return _DXMAP
    base = words13(0x580D, 0x4978, 0x1F00, 0.0, 0.0)
    for w1 in range(0x10000):
        w = list(base)
        w[1] = w1
        m = re.match(r"mac_p1wc3r r(\d), r(\d), #0@8:32, #0@4, r\d",
                     disasm.disassemble_insn(table, w).text)
        if m:
            _DXMAP.setdefault((int(m.group(1)), int(m.group(2))), w1)
    return _DXMAP


_DXMAP = {}


def dx_map(table):
    """(D,X) -> word[1] for every wc3r word: one 64K disasm sweep,
    mapping harvested from the verified listing text (K is added
    separately in the slot-0 data word, high nibble)."""
    if _DXMAP:
        return _DXMAP
    base = words13(0x580D, 0x4978, 0x1F00, 0.0, 0.0)
    for w1 in range(0x10000):
        w = list(base)
        w[1] = w1
        m = re.match(r"mac_p1wc3r r(\d), r(\d), #0@8:32, #0@4, r\d",
                     disasm.disassemble_insn(table, w).text)
        if m:
            _DXMAP.setdefault((int(m.group(1)), int(m.group(2))), w1)
    return _DXMAP


def fam_words(table, d, x, k):
    m = dx_map(table)
    if (d, x) not in m:
        raise SystemExit("no wc3r word decodes for (D,X)=(%d,%d)" % (d, x))
    return 0x580D, m[(d, x)], (k << 12) | 0x0F00


def build(table):
    agenda = []
    for name, wbase, y, c, d, x, k, regs in stages():
        if wbase is None:
            w0, wunit, wslot0 = fam_words(table, d, x, k)
            words = words13(w0, wunit, wslot0, y, c)
        else:
            words = (words13(wbase[0], 0x4978, wbase[1], y, c)
                     if wbase is not WC3 else words7_twin(wbase[0], wbase[1], y))
        # self-verifying layout: the probe word must render the intent
        want = ("mac_p1wc3r r%d, r%d, #%s@8:32, #%s@4, r%d"
                " | st r0, [0010]@1 | st r1, [0011]@2 | st r5, [0012]@3"
                % (d, x, fmt(y), fmt(c), k)) if wbase is not WC3 else \
            "mac_p1wc3 r%d, r%d, #%s@2:32, #0@6, r%d" % (d, x, fmt(y), k)
        dec = disasm.disassemble_insn(table, words)
        check(dec.text, want)
        nseed = 1 if regs else NSEED
        for si in range(nseed):
            ent = {"id": "macnull/%s/seed%d" % (name, si), "kind": "macnull",
                   "words": words, "read_off": 0x10, "read_words": 8,
                   "seed": si, "stage": name,
                   "D": d, "X": x, "K": k, "Y": y, "C": c}
            if regs:
                ent["regs"] = regs
            agenda.append(ent)
    return agenda


def fmt(v):
    return repr(v) if v else "0"


def report(journal_path):
    table = isa.Table.load()
    meta = {e["id"]: e for e in json.load(open(AGENDA))}
    stats = {}
    for line in open(journal_path):
        rec = json.loads(line)
        if not rec.get("id", "").startswith("macnull/"):
            continue
        if rec.get("status") != "done":
            continue
        m = meta.get(rec["id"])
        if not m:
            continue
        got = rec["out"][m["D"]][1]            # RAW u32 of register D
        regs = m.get("regs") or rec["seed"]
        s = stats.setdefault(m["stage"], {n: 0 for n in LAWS})
        s["n"] = s.get("n", 0) + 1
        for name, law in LAWS.items():
            if raw32(law(regs, m["D"], m["X"], m["K"], m["Y"], m["C"])) == got:
                s[name] += 1
    print("stage              n   " + "  ".join("%-17s" % n for n in LAWS))
    verdict = {}
    tot = {n: [0, 0] for n in LAWS}          # [hits, probes] per law, global
    for stage, s_ in sorted(stats.items()):
        n = s_.get("n", 0)
        hits = {k: v for k, v in s_.items() if k != "n"}
        verdict[stage] = {"n": n, "hits": hits}
        for k, v in hits.items():
            tot[k][0] += v
            tot[k][1] += n
        print("%-18s %3d   " % (stage, n)
              + "  ".join("%-17s" % ("%d/%d" % (v, n)) for k, v in hits.items()))
    winners = [k for k, (h, t) in tot.items() if t and h == t]
    print("\nglobal law fit (consistent on EVERY probe):",
          winners if winners else "none")
    json.dump({"stages": verdict,
               "global_law_consistent": winners,
               "global": {k: "%d/%d" % (h, t) for k, (h, t) in tot.items()}},
              open(os.path.join(ROOT, "docs", "kernels",
                                "p6_macnull_verdict.json"), "w"), indent=1)
    ms = [verdict.get(x) for x in ("m1/p", "m2/y", "m2/c", "m2/f",
                                   "m3/twin", "m3/twinf")]
    have = [x for x in ms if x and x["n"] >= NSEED]
    w_ms = [k for k in winners
            if all(st["hits"].get(k, 0) == st["n"] for st in have)
            and k not in ("inert", "accumulate")]
    print("measured gate (m1+m2+m3, 12/12 one non-inert law): %s"
          % ("PASS (%s) -> promote WORD floor to measured" % w_ms[0]
             if len(have) == 6 and len(w_ms) == 1
             else "open (need all 6 stages, one law, inert/accum refuted)"))
    ex = [verdict[x] for x in verdict if x.startswith(("m4/", "m5/"))]
    have_ex = [x for x in ex if x["n"] >= 1]
    w_ex = [k for k in w_ms
            if all(st["hits"].get(k, 0) == st["n"] for st in have_ex)]
    print("exact gate (m4 rounding+saturation, m5 field sweep under "
          "the SAME law): %s"
          % ("PASS -> promote FAMILY law to exact (then the isa.json "
             "promotion protocol)"
             if len(w_ex) == 1 and len(have_ex) == len(ex) and ex
             else "open"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--journal", default=os.path.join(ROOT, "docs", "kernels",
                                                      "probe_journal.jsonl"))
    a = ap.parse_args()
    if a.report:
        return report(a.journal)
    table = isa.Table.load()
    agenda = build(table)
    json.dump(agenda, open(AGENDA, "w"), indent=1)
    print("probe agenda entries:", len(agenda), "->", AGENDA)
    print("layout selftest: all probe words verified against disasm text")


if __name__ == "__main__":
    main()
