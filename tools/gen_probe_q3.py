#!/usr/bin/env python3
"""P6-Q3 (NEXT-OP-6 Track 3): batch-adjudicate ALL 72 quarantined
variants with 3 orthogonal sweeps (pre-registered; every row carries a
prediction; determinism repeats on every probe row; ALL-ONES recorded,
never gated).

Construction (validated in the asm probe, 2026-12-14): the alu_b
b11_8 nibble carries X bit 2 in its bit 0 — so the k1 = b & 0xE twin
law is probed by the SAME program at X=r4 (nibble +1, effective
X-field = 0) vs X=r0 (nibble even); pairs are word-identical outside
the nibble. mac_*h = the corpus base word with the header D nibble
(bits 11-8) + 8 (alias dest r(D-8)). The D>=8 alu families (abs, shl,
shr, shrn, frexp, divseed, bnoop) carry D+8/e_family/b11_8 in the
unit word; inert claims get value predictions (passthrough).

Windows:
  q3a sweep 1 - alu_b (33): G-TWIN-B dest(probe)==dest(twin) (odd/
      even nibble pair); G-IMM dest(imm form)==dest(reg twin) at
      reg==imm value; G-VALUE exact f32 predictions: absx* -> |X|,
      absy* -> |Y|, shl1 -> X*2^3, shr1 -> X*2^-3, shrn1 ->
      X*2^-19, frexp1 -> frexp mantissa (m in [0.5,1)),
      divseed* -> X*sign(N)*2^-e (frexp |N| = m*2^e; N = regs[2*mode]
      for Y<8, rY for Y>=8).
  q3b sweep 2 - mac (36): G-H2 dest_h == f32(dest_base/2) (34
      mac_*h corpus-base pairs; base status recorded for the
      un-quarantine rule: only measured/exact bases promote).
      mac_noop/mac_hnoop: G-INERT passthrough (value pred seed[D],
      hnoop seed[D]/2 recorded).
  q3c sweep 3 - transfer + alu_a inert: tnop 17 corpus modes (12
      seeds on 0xa8/0x20/0x70/0x04, 3 on the rest): G-INERT dest ==
      nop-twin dest == seed passthrough; ldb5ds store->read-back
      chain: dest(r3) == seed[r0] exact (bare-read control recorded);
      nop3 (alu_a op-0 X=3 word from the nop word) + bnoop2/bnoop3
      (divseed unit + nibble 0x100 / e_family 3): passthrough value.

Promotion law (post-window): a quarantined variant UN-QUARANTINES to
measured iff every row passes its gate + G-DET, scoped by
status_by_length at the certified (class, body_len); mac_*h only
where the base is measured/exact. Refuted variants keep the tag with
a verdict note. promote_gate is the arbiter; zero weakening.

    python3 tools/gen_probe_q3.py            -> docs/kernels/p6_q3_probes.json
    python3 tools/gen_probe_q3.py --report   -> docs/kernels/p6_q3_verdict.json
"""
import argparse
import json
import math
import os
import re
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))
import asm                                                     # noqa: E402
import disasm                                                  # noqa: E402
import isa                                                     # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_q3_probes.json")
OUT_JSON = os.path.join(ROOT, "docs", "kernels", "p6_q3_verdict.json")
JOURNAL = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")
MW = os.path.join(ROOT, "docs", "kernels", "mac_variant_words.json")

SEEDS = [
    [-0.25, -0.75, 0.625, 0.5, -0.5, 1.5, 0.125, 0.25],
    [1.5, 0.75, 0.625, -0.625, -0.75, -0.125, -1.5, -0.375],
    [0.5, -0.625, -0.625, 1.5, 0.5, -0.375, -0.75, -0.25],
]
SEEDS12 = SEEDS * 4
ALLONES = 0xFFFFFFFF
IMM = -0.375


def f32(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


def frexp_e(v):
    """|v| = m * 2^e, m in [0.5,1) (standard frexp exponent)."""
    if v == 0 or not math.isfinite(v):
        return 0
    return math.floor(math.log2(abs(v))) + 1


def mant(v):
    if v == 0:
        return 0.0
    return float(np.float32(v) * np.float32(2.0 ** -frexp_e(v)))


def seedv(seed, i):
    return seed[i & 7]     # alias D>=8 -> r(D-8)


class Builder:
    def __init__(self, table):
        self.table = table
        self.ag = []
        self.refused = []
        self.asm = asm.Assembler(table, allow_inferred=True,
                                 synthesize=True)

    def enc(self, text):
        r = self.asm.assemble(text)
        if not r.ok:
            raise SystemExit("assembly failed %r: %s" % (text, r.errors[:2]))
        return r.words

    def enc_rt(self, text, mn):
        """assemble + assert the decode prints `mn` (construction gate)"""
        r = self.asm.assemble(text)
        if not r.ok:
            raise ConstructionRefused("assembly failed %r: %s"
                                      % (text, r.errors[:2]))
        w = r.words
        d = disasm.disassemble_insn(self.table, w)
        if (d.text or "").split()[0] != mn:
            raise ConstructionRefused("%s -> %r" % (text, d.text))
        return w

    def dest(self, words):
        d = disasm.disassemble_insn(self.table, words[:1])
        m = re.match(r"\S+\s+r(\d+)", d.text or "")
        return int(m.group(1)) if m else 0

    def rows(self, pid, words, seeds, D, preds, stage="p"):
        """preds: one dict per seed (kind value/word_eq/ref)."""
        for si, seed in enumerate(seeds):
            self.ag.append({"id": "q3/%s/seed%d" % (pid, si),
                            "kind": "q3", "words": list(words),
                            "read_off": 0, "read_words": 8,
                            "seed": si, "stage": stage, "D": D,
                            "regs": list(seed), "pred": preds[si]})

    def vrow(self, kind, v=None, ref=None):
        if kind == "value":
            return {"kind": "value", "v": float(v)}
        if kind == "word_eq":
            return {"kind": "word_eq", "ref": "q3:%s/seed%d" % (ref[0], ref[1])}
        return {"kind": "ref", "store": "q3:%s/s%d" % (ref[0], ref[1])}

    def probe_twin_rep(self, pid, probe_w, twin_w, D, dpred, tpred):
        """standard triple: probe rows (dpred), twin rows (tpred),
        rep rows (word_eq probe)."""
        self.rows(pid, probe_w, SEEDS, D, dpred)
        self.rows(pid + "/twin", twin_w, SEEDS, D, tpred, stage="t")
        self.rows(pid + "/rep", probe_w, SEEDS, D,
                  [self.vrow("word_eq", ref=(pid, si)) for si in range(3)],
                  stage="r")


class ConstructionRefused(Exception):
    pass


def build():
    table = isa.Table.load()      # quarantine ON: the claims' grammar
    B = Builder(table)
    refused = []

    def try_build(name, fn):
        try:
            fn()
        except ConstructionRefused as e:
            refused.append("%s: %s" % (name, e))

    # ---- sweep 1 (q3a): alu_b bitwise twins ----
    for op in ("and", "andn", "or", "orn", "xor", "xnor"):
        def go(op=op):
            p = B.enc_rt("%s1 r0, r4, r2" % op, "%s1" % op)
            t = B.enc_rt("%s r0, r0, r2" % op, op)
            assert p[:1] == t[:1] and (p[1] ^ t[1]) == 0x100, op
            B.probe_twin_rep(op + "1", p, t, 0,
                             [B.vrow("ref", ref=(op + "1", si)) for si in range(3)],
                             [B.vrow("word_eq", ref=(op + "1", si)) for si in range(3)])
        try_build(op + "1", go)
    # immediate-mode variants (probe texts validated RT-OK in the probe)
    for stem, xreg in (("andi", "r0"), ("and1i", "r4"),
                       ("andni", "r0"), ("andn1i", "r4"),
                       ("ori", "r0"), ("or1i", "r4"),
                       ("orni", "r0"), ("orn1i", "r4"),
                       ("xori", "r0"), ("xor1i", "r4"),
                       ("xnori", "r0"), ("xnor1i", "r4")):
        def go(stem=stem, xreg=xreg):
            p = B.enc_rt("%s r0, %s, #%g@0:16" % (stem, xreg, IMM), stem)
            twin = stem.replace("1i", "i") if stem.endswith("1i") else stem
            tw = B.enc_rt("%s r0, r0, #%g@0:16" % (twin, IMM), twin)
            odd = stem.endswith("1i")
            if odd:
                assert p[:1] == tw[:1] and (p[1] ^ tw[1]) == 0x100, stem
            B.probe_twin_rep(stem, p, tw, 0,
                             [B.vrow("ref", ref=(stem, si)) for si in range(3)],
                             [B.vrow("word_eq", ref=(stem, si)) for si in range(3)])
        try_build(stem, go)
    # G-IMM control: dest(opi imm) == dest(op reg) with reg seed == imm
    for op in ("and", "or", "xor"):
        def go(op=op):
            wr = B.enc_rt("%s r0, r0, r2" % op, op)
            wi = B.enc_rt("%si r0, r0, #%g@0:16" % (op, IMM), op + "i")
            B.rows(op + "i/reg", wr, SEEDS, 0,
                   [B.vrow("ref", ref=(op + "i/reg", si)) for si in range(3)])
            B.rows(op + "i/imm", wi, SEEDS, 0,
                   [B.vrow("word_eq", ref=(op + "i/reg", si))
                    for si in range(3)], stage="i")
        try_build(op + "i/immctl", go)

    # abs family (D>=8, alias text r0)
    def absxi_fam():
        px = B.enc_rt("absxi r0, r4, #%g@0:16" % IMM, "absxi")
        tx = B.enc_rt("absx r0, r0, r2", "absx")
        B.probe_twin_rep("absxi", px, tx, 0,
                         [{"kind": "value", "v": abs(seedv(s, 0))} for s in SEEDS],
                         [{"kind": "value", "v": abs(seedv(s, 0))} for s in SEEDS])
    try_build("absxi", absxi_fam)

    def absyi_fam():
        py = B.enc_rt("absyi r0, r4, #%g@0:16" % IMM, "absyi")
        ty = B.enc_rt("absy r0, r0, r2", "absy")
        B.probe_twin_rep("absyi", py, ty, 0,
                         [{"kind": "value", "v": abs(IMM)} for s in SEEDS],
                         [{"kind": "value", "v": abs(seedv(s, 2))} for s in SEEDS])
    try_build("absyi", absyi_fam)

    def absfam2():
        # word-identity claims: no dedicated encoding exists (the
        # assembler takes no D for these); probe = the base word (decode
        # prints the measured base), adjudicated by the value pair:
        #   absxf/absxif: Y-inert, result |X|  (absx/absxi words)
        #   absyf/absyif: X-inert, result |Y|  (absx word + Y=2 unit;
        #                  absxi imm word: |imm| = 0.375)
        tx = B.enc_rt("absx r0, r0, r2", "absx")
        ti = B.enc_rt("absxi r0, r4, #%g@0:16" % IMM, "absxi")
        for mn, w, vfn in (
                ("absxf", tx, lambda s: abs(seedv(s, 0))),
                ("absxif", ti, lambda s: abs(seedv(s, 0))),
                ("absyf", [tx[0], tx[1] | 2], lambda s: abs(seedv(s, 2))),
                ("absyif", ti, lambda s: abs(IMM))):
            B.rows(mn, w, SEEDS, 0,
                   [{"kind": "value", "v": vfn(s)} for s in SEEDS])
            B.rows(mn + "/rep", w, SEEDS, 0,
                   [B.vrow("word_eq", ref=(mn, si)) for si in range(3)],
                   stage="r")
    try_build("absxf/absxif/absyf/absyif", absfam2)

    # shift / frexp family (mode selector)
    for mn, twintx, f in (("shl1", "shl r0, r0, 3",
                           lambda s: f32(np.float32(seedv(s, 0)) * 8.0)),
                          ("shr1", "shr r0, r0, 3",
                           lambda s: f32(np.float32(seedv(s, 0)) * 0.125)),
                          ("shrn1", "shrn r0, r0, 3",
                           lambda s: f32(np.float32(seedv(s, 0))
                                         * np.float32(2.0 ** -19))),
                          ("frexp1", "frexp r0, r0, r2",
                           lambda s: mant(seedv(s, 0)))):
        def go(mn=mn, twintx=twintx, f=f):
            p = B.enc_rt("%s r0, r4, %s" % (mn, "r2" if mn == "frexp1" else "3"), mn)
            t = B.enc_rt(twintx, mn[:-1])
            B.probe_twin_rep(mn, p, t, 0,
                             [{"kind": "value", "v": f(s)} for s in SEEDS],
                             [{"kind": "value", "v": f(s)} for s in SEEDS])
        try_build(mn, go)

    # divseed trio (word-constructed from the divseed unit 0x8e82:
    # Y field bits 0-2 + bit3, mode = X bits [2,1] in unit bits 4-3)
    def divseed_fam():
        base = B.enc("divseed r0, r0, r2")   # X=r0: mode 0; decodes divseedf
        u = base[1]

        def nval(s, n):
            r = seedv(s, n)
            return f32(np.float32(seedv(s, 0)) * np.float32(math.copysign(1.0, r))
                       * np.float32(2.0 ** -frexp_e(r)))
        predN = lambda n: [{"kind": "value", "v": nval(s, n)} for s in SEEDS]
        # divseedf claim: N from mode (X bits), Y<8: probe at X=r4 (mode 2)
        pf = [base[0], u | 0x10]
        B.probe_twin_rep("divseedf", pf, base, 0, predN(4), predN(0))
        # divseedrf claim: Y bit3 (N = rY = r2), X bits inert
        prf = [base[0], u | 0x8]
        if (disasm.disassemble_insn(table, prf).text or "").split()[0] != "divseedrf":
            raise ConstructionRefused("divseedrf word decodes %r"
                                      % disasm.disassemble_insn(table, prf).text)
        B.probe_twin_rep("divseedrf", prf, base, 0, predN(2), predN(0))
        # divseedr claim: Y bit3 + mode bits: N = rY (r2), NOT regs[2*mode]
        pr = [base[0], u | 0x18]
        B.probe_twin_rep("divseedr", pr, pf, 0, predN(2), predN(4))
    try_build("divseed*", divseed_fam)

    # ---- sweep 2 (q3b): mac_*h corpus-base D+8 pairs ----
    mw = json.load(open(MW))
    base_by_mn = {}
    for fam, ents in mw.items():
        for e in ents:
            base_by_mn.setdefault(fam, e)           # first entry per family
    h_list = []
    for form in json.load(open(os.path.join(
            ROOT, os.pardir, "roland-plugout-reveng", "asm", "isa.json")))["instructions"]:
        if form["name"] != "mac":
            continue
        for v in form.get("variants", []):
            if v.get("quarantine") and v["mnemonic"].startswith("mac_p1") \
                    and v["mnemonic"].endswith("h"):
                h_list.append(v["mnemonic"])

    def mac_h():
        for mn in sorted(h_list):
            stem = mn[:-1]                          # mac_p1p2c2h -> mac_p1p2c2
            ent = base_by_mn.get(stem)
            if ent is None:
                refused.append("%s: no corpus base word" % mn)
                continue
            words = ent["words"]
            u = words[1]
            d = (u >> 12) & 0xF                      # mac D = unit bits 15-12
            pw = list(words)
            pw[1] = (u & 0x0FFF) | ((d + 8) << 12)
            dec = disasm.disassemble_insn(table, pw)
            if (dec.text or "").split()[0] != mn:
                refused.append("%s: D+8 word decodes %r" % (mn, dec.text))
                continue
            D = d                                   # alias dest r(D-8) == d
            B.probe_twin_rep(mn + "/h", pw, words, D,
                             [B.vrow("ref", ref=(mn + "/h", si)) for si in range(3)],
                             [B.vrow("ref", ref=(mn, si)) for si in range(3)])
    try_build("mac_*h", mac_h)

    def mac_noops():
        for tx, mn, vfn in (
                ("mac_noop r0, r1, #0@2:32, #0@2:32", "mac_noop",
                 lambda s: seedv(s, 0)),
                ("mac_hnoop r0, r1, #0@2:32, r2, r3", "mac_hnoop",
                 lambda s: f32(seedv(s, 0) / 2.0))):
            try:
                w = B.enc_rt(tx, mn)
            except SystemExit as e:
                refused.append("%s: %s" % (mn, e))
                continue
            except ConstructionRefused as e:
                refused.append("%s: %s" % (mn, e))
                continue
            B.rows(mn, w, SEEDS, 0,
                   [{"kind": "value", "v": vfn(s)} for s in SEEDS])
            B.rows(mn + "/rep", w, SEEDS, 0,
                   [B.vrow("word_eq", ref=(mn, si)) for si in range(3)],
                   stage="r")
    try_build("mac_noop/mac_hnoop", mac_noops)

    # ---- sweep 3 (q3c): tnop modes, ldb5ds chain, nop3, bnoop2/3 ----
    TNOP_MODES = [0xa8, 0x20, 0x70, 0x04, 0x9d, 0x68, 0x9c, 0xaa, 0xeb,
                  0xc8, 0x91, 0x90, 0x64, 0x94, 0x60, 0xf2, 0x95]

    def tnop_sweep():
        for mode in TNOP_MODES:
            seeds = SEEDS12 if mode in (0xa8, 0x20, 0x70, 0x04) else SEEDS
            n = len(seeds)
            pid = "tnop/%02x" % mode
            w = B.enc_rt("tnop r0, 4, 0x%02x" % mode, "tnop")
            # G-INERT: the passthrough value gate is the inert test (a
            # bare-nop header twin would need header length surgery on
            # the dispatch word: crash risk, not probed)
            B.rows(pid, w, seeds, 0,
                   [{"kind": "value", "v": seedv(s, 0)} for s in seeds])
            B.rows(pid + "/rep", w, seeds, 0,
                   [B.vrow("word_eq", ref=(pid, si)) for si in range(n)],
                   stage="r")
    try_build("tnop", tnop_sweep)

    def ldb5_chain():
        st = B.enc_rt("ldb5ds r0, 2, 1", "ldb5ds")
        rd = B.enc_rt("ldb5d r3, 2, 1", "ldb5d")
        chain = [st[:1][0] & ~0x1F | 3] + st[1:] + rd[1:]
        B.rows("ldb5ds/chain", chain, SEEDS, 3,
               [{"kind": "value", "v": seedv(s, 0)} for s in SEEDS])
        B.rows("ldb5ds/chain/rep", chain, SEEDS, 3,
               [B.vrow("word_eq", ref=("ldb5ds/chain", si)) for si in range(3)],
               stage="r")
        B.rows("ldb5d/ctl", rd, SEEDS, 3,
               [B.vrow("ref", ref=("ldb5d/ctl", si)) for si in range(3)],
               stage="c")
    try_build("ldb5ds", ldb5_chain)

    def nop3_bnoop():
        # nop3 (alu_a op-0 X=3): no text encoding (nop takes no operands,
        # the op-0 sub-code 3 word has no corpus instance): construction
        # refused, recorded
        raise ConstructionRefused("nop3: no constructible word "
                                  "(nop text needs D; no corpus word); "
                                  "bnoop runs in its own group")
    try_build("nop3", nop3_bnoop)

    def bnoop_fam():
        # bnoop2 = divseed unit + nibble bit 0 (probe 2026-12-14);
        # bnoop3 (e_family 3) has NO reachable bit assignment on the
        # unit (every 12-15 setting decodes bnoop2): construction
        # refused, recorded as a grammar finding
        base = B.enc("divseed r0, r0, r2")
        u = base[1]
        b2 = [base[0], u | 0x100]
        if (disasm.disassemble_insn(table, b2).text or "").split()[0] != "bnoop2":
            raise ConstructionRefused("bnoop2 word decodes %r"
                                      % disasm.disassemble_insn(table, b2).text)
        B.rows("bnoop2", b2, SEEDS, 0,
               [{"kind": "value", "v": seedv(s, 0)} for s in SEEDS])
        B.rows("bnoop2/rep", b2, SEEDS, 0,
               [B.vrow("word_eq", ref=("bnoop2", si)) for si in range(3)],
               stage="r")
        raise ConstructionRefused("bnoop3: e_family 3 unreachable "
                                  "(unit bits 12-15 all decode bnoop2)")
    try_build("bnoop2/bnoop3", bnoop_fam)

    ids = [e["id"] for e in B.ag]
    assert len(ids) == len(set(ids)), "probe id collision: %s" % (
        sorted({i for i in ids if ids.count(i) > 1})[:6])

    # ---- pass 2 (a2 ids): alias law from the pass-1 journal ----
    # D-field 8..15 aliases r(15 - D), NOT r(D-8): mac_p1wh (unit D
    # nibble 9) wrote r6 = 15-9 (seed-diff); alu_b D=8 families wrote
    # r7 = 15-8. Read the ALIAS index.
    def pass2():
        # D>=8 alu families (2-word programs: no slot array): dest =
        # alias r(15-8) = r7; operands read their FIELDS (X=r4 -> X
        # field 0 -> r0), so probe and twin must agree bit-for-bit in
        # result: probe rows gate word_eq -> twin; twin rows carry the
        # exact value model; rep = stability.
        fam2 = [
            ("shl1", "shl1 r0, r4, 3", "shl r0, r0, 3",
             lambda s: f32(np.float32(seedv(s, 0)) * 8.0),
             lambda s: f32(np.float32(seedv(s, 0)) * 8.0)),
            ("shr1", "shr1 r0, r4, 3", "shr r0, r0, 3",
             lambda s: f32(np.float32(seedv(s, 0)) * 0.125),
             lambda s: f32(np.float32(seedv(s, 0)) * 0.125)),
            ("shrn1", "shrn1 r0, r4, 3", "shrn r0, r0, 3",
             lambda s: f32(np.float32(seedv(s, 0)) * np.float32(2.0 ** -19)),
             lambda s: f32(np.float32(seedv(s, 0)) * np.float32(2.0 ** -19))),
            ("frexp1", "frexp1 r0, r4, r2", "frexp r0, r0, r2",
             lambda s: mant(seedv(s, 0)), lambda s: mant(seedv(s, 0))),
            ("absxf", "absx r0, r0, r2", "absx r0, r0, r2",
             lambda s: abs(seedv(s, 0)), lambda s: abs(seedv(s, 0))),
            ("absyf", "absx r0, r0, r2", "absx r0, r0, r2",
             lambda s: abs(seedv(s, 2)),   # X-inert claim: result |Y| (Y=r2)
             lambda s: abs(seedv(s, 0))),  # base word reading: |X|
        ]
        for mn, ptx, ttx, vp, vt in fam2:
            try:
                tx = B.enc_rt("absx r0, r0, r2", "absx")
                if mn == "absyf":
                    pw = [tx[0], tx[1] | 2]
                    tw = tx
                elif mn == "absxf":
                    pw = tx
                    tw = tx
                else:
                    pw = B.enc_rt(ptx, mn)
                    tw = B.enc_rt(ttx, ttx.split()[0])
                B.rows(mn + "/a2", pw, SEEDS, 7,
                       [{"kind": "value", "v": vp(s)} for s in SEEDS])
                B.rows(mn + "/a2/twin", tw, SEEDS, 7,
                       [{"kind": "value", "v": vt(s)} for s in SEEDS],
                       stage="t")
                B.rows(mn + "/a2/rep", pw, SEEDS, 7,
                       [B.vrow("word_eq", ref=(mn + "/a2", si))
                        for si in range(3)], stage="r")
            except ConstructionRefused as e:
                refused.append("pass2 %s: %s" % (mn, e))
        # divseed trio pass-2 (dest alias r7; X field = r0)
        def divseed2():
            base = B.enc("divseed r0, r0, r2")
            u = base[1]

            def nval(s, n):
                r = seedv(s, n)
                return f32(np.float32(seedv(s, 0))
                           * np.float32(math.copysign(1.0, r))
                           * np.float32(2.0 ** -frexp_e(r)))
            predN = lambda n: [{"kind": "value", "v": nval(s, n)}
                               for s in SEEDS]
            for pid, pw, tw, pn, tn in (
                    ("divseedf", [base[0], u | 0x10], base, 4, 0),
                    ("divseedrf", [base[0], u | 0x8], base, 2, 0),
                    ("divseedr", [base[0], u | 0x18], [base[0], u | 0x10],
                     2, 4)):
                B.rows(pid + "/a2", pw, SEEDS, 7, predN(pn))
                B.rows(pid + "/a2/twin", tw, SEEDS, 7, predN(tn), stage="t")
                B.rows(pid + "/a2/rep", pw, SEEDS, 7,
                       [B.vrow("word_eq", ref=(pid + "/a2", si))
                        for si in range(3)], stage="r")
        try_build("divseed*/a2", divseed2)
        # bnoop2 pass-2: passthrough at alias r7
        try:
            base = B.enc("divseed r0, r0, r2")
            b2 = [base[0], base[1] | 0x100]
            B.rows("bnoop2/a2", b2, SEEDS, 7,
                   [{"kind": "value", "v": seedv(s, 7)} for s in SEEDS])
            B.rows("bnoop2/a2/rep", b2, SEEDS, 7,
                   [B.vrow("word_eq", ref=("bnoop2/a2", si))
                    for si in range(3)], stage="r")
        except ConstructionRefused as e:
            refused.append("pass2 bnoop2: %s" % e)
        # mac_*h pass-2: read the true alias dest r(15-(d+8)) = r(7-d);
        # rows ref-store the h dest, rep = stability; the G-H2 /2 test
        # (h dest == base dest / 2) is computed report-side vs the
        # pass-1 twin rows
        for mn in sorted(h_list):
            ent = base_by_mn.get(mn[:-1])
            if ent is None:
                continue
            words = ent["words"]
            d = (words[1] >> 12) & 0xF
            if d > 7:
                continue
            pw = list(words)
            pw[1] = (words[1] & 0x0FFF) | ((d + 8) << 12)
            dec = disasm.disassemble_insn(table, pw)
            if (dec.text or "").split()[0] != mn:
                continue
            Da = 7 - d
            B.rows(mn + "/a2", pw, SEEDS, Da,
                   [B.vrow("ref", ref=(mn + "/a2", si)) for si in range(3)])
            B.rows(mn + "/a2/rep", pw, SEEDS, Da,
                   [B.vrow("word_eq", ref=(mn + "/a2", si))
                    for si in range(3)], stage="r")
    pass2()

    ids = [e["id"] for e in B.ag]
    assert len(ids) == len(set(ids)), "probe id collision (pass2): %s" % (
        sorted({i for i in ids if ids.count(i) > 1})[:6])
    for e in B.ag:
        assert len(e["words"]) <= 32, "stage cap %s" % e["id"]
    return B.ag, refused


def report(outpath=OUT_JSON):
    ag, _ = build()
    agb = {e["id"]: e for e in ag}
    want = set(agb)
    done = {}
    for line in open(JOURNAL):
        r = json.loads(line)
        if r.get("id", "") in want and r.get("status") == "done":
            done[r["id"]] = r

    def destw(rec, e):
        gi, _gr = rec["out"][e["D"]]
        return gi

    st = {}
    det = {"n": 0, "eq": 0}
    h2 = {}
    ones = 0
    value = {"n": 0, "eq": 0, "fails": []}
    for rid, e in sorted(agb.items()):
        rec = done.get(rid)
        if not rec:
            continue
        f = rid.split("/")[1]
        s = st.setdefault(f, {"rows": 0, "pass": 0, "fail": [], "ones": 0})
        s["rows"] += 1
        gi = destw(rec, e)
        if gi == ALLONES:
            s["ones"] += 1
            s["fail"].append(rid + " ALL-ONES(recorded)")
            ones += 1
            continue
        p = e.get("pred", {})
        kind = p.get("kind")
        ok = None
        if kind == "value":
            obs = struct.unpack("<f", struct.pack("<I", gi))[0]
            ok = (f32(p["v"]) == f32(obs))
            value["n"] += 1
            value["eq"] += bool(ok)
            if not ok:
                value["fails"].append(rid)
        elif kind == "word_eq":
            m = re.match(r"q3:(.+)/seed(\d+)$", p.get("ref", ""))
            r2 = done.get("q3/%s/seed%s" % (m.group(1), m.group(2))) if m else None
            ok = (r2 is not None
                  and r2["out"][e["D"]] == rec["out"][e["D"]])
            if "/rep" in rid:
                det["n"] += 1
                det["eq"] += bool(ok)
        if ok is False:
            s["fail"].append(rid)
        elif ok:
            s["pass"] += 1
    # G-H2: dest_h == f32(dest_base / 2)
    for mn in {rid.split("/")[1].rsplit("/h", 1)[0]
               for rid in agb if rid.startswith("q3/mac_") and "/h/seed" in rid}:
        eq = ne = 0
        for si in range(len(SEEDS)):
            rh = done.get("q3/%s/h/seed%d" % (mn, si))
            rb = done.get("q3/%s/h/twin/seed%d" % (mn, si))
            if not (rh and rb):
                continue
            eh = agb["q3/%s/h/seed%d" % (mn, si)]
            eb = agb["q3/%s/h/twin/seed%d" % (mn, si)]
            gh, gb = destw(rh, eh), destw(rb, eb)
            if gh == ALLONES or gb == ALLONES:
                continue
            vh = struct.unpack("<f", struct.pack("<I", gh))[0]
            vb = struct.unpack("<f", struct.pack("<I", gb))[0]
            eq += (vh == f32(vb / 2.0))
            ne += (vh != f32(vb / 2.0))
        h2[mn] = {"eq": eq, "ne": ne}
    # G-H2 pass-2: h dest at the TRUE alias r(7-d) == base dest / 2
    h2b = {}
    for mn in {rid.split("/")[1] for rid in agb
               if rid.startswith("q3/mac_") and rid.endswith("/a2/seed0")}:
        eq = ne = 0
        for si in range(len(SEEDS)):
            rh = done.get("q3/%s/a2/seed%d" % (mn, si))
            rb = done.get("q3/%s/h/twin/seed%d" % (mn, si))
            if not (rh and rb):
                continue
            gh = destw(rh, agb["q3/%s/a2/seed%d" % (mn, si)])
            gb = destw(rb, agb["q3/%s/h/twin/seed%d" % (mn, si)])
            if gh == ALLONES or gb == ALLONES:
                continue
            vh = struct.unpack("<f", struct.pack("<I", gh))[0]
            vb = struct.unpack("<f", struct.pack("<I", gb))[0]
            eq += (vh == f32(vb / 2.0))
            ne += (vh != f32(vb / 2.0))
        h2b[mn] = {"eq": eq, "ne": ne}
    benched = sorted({f for f in st})
    out = {"window": "P6-Q3", "date": "2026-12-14",
           "rows_agenda": len(ag), "rows_benched": len(done),
           "benched_groups": benched,
           "g_det": det, "value_gate": value,
           "h2_pairs": h2, "h2_alias_pairs": h2b, "all_ones_recorded": ones,
           "families": st,
           "verified": sorted(f for f, s in st.items()
                              if s["rows"] and not s["fail"])}
    json.dump(out, open(outpath, "w"), indent=1)
    print(json.dumps({"rows_benched": len(done), "g_det": det,
                      "value": value["eq"], "of": value["n"],
                      "h2": h2, "verified": out["verified"],
                      "fails": {k: v["fail"][:3] for k, v in st.items()
                                if v["fail"]}}, indent=1)[:6000])
    return 0


def split_windows(ag):
    """3 window agendas (sweeps 1/2/3 per NEXT-OP-6 Track 3)."""
    groups = {"a": [], "b": [], "c": []}
    for e in ag:
        g = e["id"].split("/")[1]
        if g.startswith("mac_"):
            groups["b"].append(e)
        elif g.startswith(("tnop", "ldb5", "bnoop")):
            groups["c"].append(e)
        else:
            groups["a"].append(e)
    for k, rows in groups.items():
        path = os.path.join(ROOT, "docs", "kernels", "p6_q3%s_probes.json" % k)
        json.dump(rows, open(path, "w"), indent=1)
        print("p6_q3%s: %d rows -> %s" % (k, len(rows), path))


def selftest():
    ag, refused = build()
    assert ag, "empty agenda"
    for e in ag:
        assert e.get("pred"), "row without prediction: %s" % e["id"]
        assert len(e["words"]) >= 1 and e["D"] < 8, e["id"]
    print("selftest: %d rows, %d construction refusals (recorded)"
          % (len(ag), len(refused)))
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--split", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if a.report:
        return report()
    ag, refused = build()
    json.dump(ag, open(AGENDA, "w"), indent=1)
    if a.split:
        split_windows(ag)
    groups = {}
    for e in ag:
        g = e["id"].split("/")[1].split("/")[0]
        groups[g] = groups.get(g, 0) + 1
    print("agenda: %d entries, %d groups -> %s" % (len(ag), len(groups), AGENDA))
    if refused:
        print("construction refusals (%d):" % len(refused))
        for r in refused:
            print("  ", r)
    return 0


if __name__ == "__main__":
    sys.exit(main())
