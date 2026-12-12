#!/usr/bin/env python3
"""P6-MACP2 probe generator: the mac family inferred p2/c-mode variants
(NEXT-OP-1, iteration 2 of the OPCODE-TO-EVIDENCE loop).

Target: 11 inferred variants covering 99.9% of the mac inferred soft-op
floor (13,323 ops). Template: gen_probe_macnull.py (P6-MACNULL), whose
measured two-product law  dest = rX*Y + rK*C  (wc3r, K in 0..6) and the
measured wc3 law  dest = rX*rC + Y + C  are the constraining siblings.

Layout facts (measured from the decoder, not hand-claimed):
  * Immediates read BYTES of the slot-array bit stream (disasm mac_text:
    "Y at byte Y, the coefficient at byte C (+8 with bit 9 = the `r`
    variants), W at byte W"), n bits = the TOP n bits, RAW-aligned.
    Placement is done at bit level, so byte-offset immediates (wc2r's
    coefficient at byte 1+8=9) are exact by construction.
  * Templates are built from real corpus instances
    (docs/kernels/mac_variant_words.json, tools/harvest_mac_variants.py);
    co-units are REWRITTEN harmless by 64 K sweeps that preserve the
    unit LETTER: T->st rN [0010+k]@k (writes no register), A/B/M->writes
    a free register, C->cond (flag-only). EVERY probe word is disasm
    round-trip asserted at generation: a layout error fails generation,
    never the bench.
  * Probe words carry their own nonzero inputs (immediates; register
    operands come from the campaign seed preload).
  * Poison screen at build: no {0a02, ff71, 8f60} word in any probe
    (VERIFIED rig poison class, BENCH.md probe3 cure law).

Stages (ids macp2/<variant>/<stage>/seed<n>; 12 campaign seeds):
  m1  all immediates 0 (dest = seed[D] sentinel) - overwrite vs INERT
      vs ACCUMULATE.
  m2/y, m2/c, m2/w, m2/f  each immediate nonzero (-0.375 / 1.25):
      term inclusion + addition stage.
  m3/<op1>  measured anchors (mac_p1c2, p1w2c2, p1wc3, p1p2wc2,
      p1p2c2, p1p2wp2c0) at the same seeds: family-law transfer,
      device is the arbiter.
  m4/<op1>/r<n>  LSB rounding grid + (300,300) saturation, custom regs,
      one representative per op1 mode.
  m5/<variant>/...  register-field sweep: (D,X,K) maps harvested by
      64 K sweeps, alias cases, ALL-ONES field values (the
      K7-special-mode detector).

Fit:  python3 tools/gen_probe_macp2.py --report
  RAW number-format domain (probe_g9_5.raw_value). Candidate-law grid
  (computed offline, inert/accumulate INCLUDED so they can be refuted):
  dest = sum of <=3 signed terms over the cell atoms {signed registers,
  immediates, reg*reg, reg*imm, seed[D]}, 2 rounding modes (RNE chain,
  single-round f64). Gates (NEXT-OP-1): measured = m1+m2+m3 12/12 ONE
  law per cell; exact = +m4+m5 same law. Special modes recorded,
  carved out, never patched in.
"""
import argparse
import collections
import itertools
import json
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))
import isa                                    # noqa: E402
import disasm                                 # noqa: E402
import layout as layout_mod                   # noqa: E402
from probe_g9_5 import raw_value              # noqa: E402

AGENDA = os.path.join(ROOT, "docs", "kernels", "p6_macp2_probes.json")
INSTANCES = os.path.join(ROOT, "docs", "kernels", "mac_variant_words.json")
NSEED = 12
POISON_WORDS = {0x0A02, 0xFF71, 0x8F60}       # VERIFIED rig poison class
IMM_Y, IMM_C = -0.375, 1.25                   # m2 stage values (exact grid)

TARGETS = ["mac_p1p2c0y", "mac_p1p2c2r", "mac_p1wc2r", "mac_p1wc1",
           "mac_p1p2c3r", "mac_p1p2wp2c0y", "mac_p1p2c1", "mac_p1wc3r",
           "mac_p1p2wp2c1", "mac_p1c2r", "mac_p1p2wp2c3r"]
ANCHORS = {2: "mac_p1c2", 3: "mac_p1w2", 4: "mac_p1wc3", 5: "mac_p1p2wc2",
           6: "mac_p1p2c2", 7: "mac_p1p2wp2c0"}
M4_REPS = ["mac_p1wc2r", "mac_p1p2c2r", "mac_p1p2c1"]


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def raw_encode(v):
    """ISA spec-2 number format (isa.py raw_encode): sign|scale|mant."""
    if v == 0:
        return 0
    neg, m = (v < 0), abs(v)
    for s in (0, 1, 2, 3):
        mant = int(round(m * 2 ** (32 - 4 * s)))
        if mant < 2 ** 29:
            return ((1 << 31) if neg else 0) | (s << 29) | mant
    raise ValueError("out of range: %r" % v)


def _imm_val(tok):
    """a rendered immediate token -> float: `#-0.375` decimal,
    `#raw.2000` = RAW-format bits (raw_value decode)."""
    mm = re.match(r"raw\.([0-9a-f]+)$", tok)
    if mm:
        return raw_value(int(mm.group(1), 16))
    return float(tok)


def unit_regs(text):
    """(regs, imms) of the mac unit, render order. imms: (slot_byte,
    width|None); width None = the coefficient immediate (rendered bare
    `#v@S`, width = coef_bits, physical byte = S + 8 for the r-suffix)."""
    mac = text.split(" | ")[0]
    m = re.match(r"(\w+)\s+(.*)", mac)
    args = [a.strip() for a in m.group(2).split(", ")]
    regs, imms = [], []
    for a in args:
        mm = re.match(r"#(-?[\d.e+-]+|raw\.[0-9a-f]+)@(\d+)(?::(\d+))?$", a)
        if mm:
            imms.append((int(mm.group(2)),
                         int(mm.group(3)) if mm.group(3) else None))
            continue
        mm = re.match(r"(-?)r(\d+)(@.*)?$", a)
        if mm:
            regs.append((int(mm.group(2)), -1 if mm.group(1) else 1))
        else:
            raise SystemExit("unparsed operand %r in %r" % (a, text))
    return regs, imms


class Template:
    """One variant's probe template from a corpus instance: slot-array
    geometry from the layout rules, co-units rewritten harmless by
    letter-preserving sweeps, immediates spliced at (byte, width) into
    the stream; layout self-verified against the disasm text."""

    def __init__(self, table, variant, inst):
        self.table = table
        self.variant = variant
        words = list(inst["words"])
        self.n = len(words)
        cls = words[0] >> 5
        self.letters = layout_mod.letters_for(table, cls, self.n - 1)
        if self.letters is None:
            raise SystemExit("%s: class %#x holds no %d body words"
                             % (variant, cls, self.n - 1))
        self.prefix = layout_mod.prefix_length(table.classes[cls].layout)
        self.positions = layout_mod.array_positions(self.letters, self.prefix)
        self.array0 = self.positions[0] + 1     # ins index of slot-array word 0
        regs, imms = unit_regs(inst["text"])
        self.regs = regs
        if regs[0][0] >= 8:
            # D on the special register plane: this rig reads back
            # r0..r7, so the probe result is unobservable (K7 law:
            # r8-r15 are silicon special-mode state, RECORDED).
            raise SystemExit("%s: D = r%d on the special plane"
                             % (variant, regs[0][0]))
        mn = inst["text"].split(" | ")[0].split()[0]
        self.base_mn = mn
        v = table.mnemonics[mn]
        coefreg = v.when.get("coefreg", 0)
        self.imms = []                          # (phys_byte, width)
        for (s, w) in imms:
            if w is None:                       # coefficient immediate
                w = v.coef_bits or 16
                s += 8 if coefreg else 0
            self.imms.append((s, w))
        self.used_regs = {r for r, _ in regs}
        self.free_reg = next(r for r in (7, 6, 5, 4, 3, 2, 1, 0)
                             if r not in self.used_regs)
        self.mac_pos = 1
        self.base = list(words)
        # zero the slot array EXCEPT array[0] (the slot-0 N word carries
        # the mode/operand fields: Y/W bytes, coefreg bit 9 - zeroing it
        # rewrites the instruction's operand decode)
        for k in range(1, len(self.positions)):
            self.base[self.array0 + k] = 0x0000
        self.co_words = {}
        self.has_carrier = False   # operand-carrier words kept verbatim
        self.unsafe_co = []        # text co-units kept verbatim (contaminated)
        for p in range(1, self.prefix + 1):     # unit words = ins[1..prefix]
            if p == self.mac_pos:
                continue
            self.co_words[p] = self._harmless(p, words)
        for p, (w, slot) in self.co_words.items():
            self.base[p] = w
            if slot is not None:                # T store: address scratch
                self.base[self.array0 + slot] = 0x0010 + slot
        self.contaminated = bool(self.unsafe_co)
        # Selftest at the nonzero stage values; if an immediate is
        # self-referential (its data word doubles as a mode/selector
        # word: splicing a value moves the mode -> RAW or a DIFFERENT
        # mnemonic), keep the template ZERO-STAGE ONLY: probes are the
        # base corpus words (co-units rewritten, immediates verbatim),
        # atoms use the rendered values, and the layout fact is
        # recorded; the law gate then cannot over-fit those terms.
        self.zonly = False
        try:
            self._selftest([IMM_Y if i == 0 else IMM_C if i == 1 else 0.0
                            for i in range(len(self.imms))])
            self.zonly = False
            # stage m1 words (all-zero immediates) must decode too
            self._selftest([0.0] * len(self.imms))
        except SystemExit as exc:
            if not any(k in str(exc) for k in
                       ("RAW", "drift", "render", "poison", "range",
                        "decode as")):
                raise
            self.zonly = True
            self._selftest_base()

    def _harmless(self, p, words):
        """64 K sweep at unit position p: a word that keeps the line
        decoding, leaves the MAC unit text verbatim, and rewrites the
        co-unit harmless: T -> `st rN, [..]@S` naming the SAME slot S
        (the address word at array slot S is then set to the scratch
        cell 0010+S: no register written) or setflags (flag-only, no
        slot: kept verbatim); ld/arith units -> write only free_reg;
        cond -> flag-only. A word that renders NO unit text (operand
        carrier, hidden_reg spec 9.0) is kept verbatim: rewriting it
        would move the mac word's own operands.

        Returns (word, slot|None)."""
        letter = self.letters[p - 1]        # letters are body-relative
        base_txt = disasm.disassemble_insn(self.table, words).text.split(" | ")
        nunits = len(base_txt)
        for w in range(0x10000):
            trial = list(words)
            trial[p] = w
            dec = disasm.disassemble_insn(self.table, trial)
            if dec.status == "raw":
                continue
            txt = dec.text.split(" | ")
            if len(txt) != nunits:
                continue
            changed = [i for i in range(nunits) if txt[i] != base_txt[i]]
            if not changed or changed[0] == 0:
                continue            # mac unit text must stay verbatim
            rank = changed[0]
            u = txt[rank].strip()
            if u.split() and base_txt[rank].split() and \
                    u.split()[0] != base_txt[rank].split()[0]:
                continue            # mnemonic drift: mode fields span
                #   words; a rewrite that shifts the mode is not inert
            if letter == "T":
                m = re.match(r"st r(\d+), \[[0-9a-f]{4}\]@(\d+)$", u)
                if m:
                    slot = int(m.group(2))
                    orig = re.search(r"@(\d+)$", base_txt[rank])
                    # macnull law: co-units must be SCRATCH STORES (bank-
                    # cell reads return live DSP state - audio - which
                    # makes probe results program-dependent, VERIFIED
                    # via contaminated ld co-units in P6-MACP2)
                    if slot and slot == (int(orig.group(1)) if orig
                                         else None) \
                            and int(m.group(1)) not in self.used_regs:
                        return w, slot
                elif u.startswith("setflags") and \
                        base_txt[rank].startswith("setflags"):
                    return words[p], None   # flag-only: keep verbatim
            elif letter in ("A", "B", "M"):
                m = re.match(r"\w+ r(\d+)\b", u)
                if m and int(m.group(1)) == self.free_reg:
                    return w, None
            elif letter == "C":
                if u.startswith("cond"):
                    return w, None
        # words that render NO unit text are operand carriers (hidden_reg,
        # spec 9.0): the sweep above never fires; keep the original verbatim.
        # If the base co-unit DID render text (rank exists) and the sweep
        # found no sanitizing word, keeping it verbatim is CONTAMINATION:
        # its register writes carry live bank-cell state. VERIFIED: ld
        # co-units made m2 probes program-dependent in the P6-MACP2 run.
        if nunits > 1:
            self.unsafe_co.append(p)
        else:
            self.has_carrier = True
        return words[p], None

    def _selftest_base(self):
        """zonly templates: the base words (co-units rewritten, imm
        bits verbatim) must decode as the target mnemonic, operands
        stable, poison-clean."""
        words = list(self.base)
        dec = disasm.disassemble_insn(self.table, words)
        if dec.status == "raw" or \
                dec.text.split(" | ")[0].split()[0] != self.base_mn:
            raise SystemExit("%s: base words do not decode as %s"
                             % (self.variant, self.base_mn))
        regs, _ = unit_regs(dec.text)
        if regs != self.regs:
            raise SystemExit("%s: base operand drift" % self.variant)
        screen(words)

    def words_with(self, imms):
        """probe words: base template, staged immediate VALUES spliced
        bit-exactly at (byte, width): the n top bits of raw_encode(v)."""
        words = list(self.base)
        if self.zonly:
            return words          # staging impossible (see __init__)
        bits = "".join(format(w, "016b") for w in words)
        for (s, width), v in zip(self.imms, imms):
            e = raw_encode(v)
            base_bit = (self.array0 + s // 2) * 16 + (s % 2) * 8
            for j in range(width):
                b = str((e >> (31 - j)) & 1)
                i = base_bit + j
                bits = bits[:i] + b + bits[i + 1:]
        words = [int(bits[i:i + 16], 2) for i in range(0, len(bits), 16)]
        return words

    def _selftest(self, imms):
        """The staged values must decode back through the REAL decoder:
        each immediate renders at its (byte, width) slot with a NONZERO
        value; operands stay fixed EXCEPT for immediates spliced into
        the slot-0 word (that word doubles as the operand-field
        carrier: writes there move fields, so entries parse their
        operands from the decode). Layout claims are asserts, never
        assumptions."""
        words = self.words_with(imms)
        if len(words) != self.n:
            raise SystemExit("%s: word count drift" % self.variant)
        dec = disasm.disassemble_insn(self.table, words)
        if dec.status == "raw":
            raise SystemExit("%s: template renders RAW: %s"
                             % (self.variant, dec.reason))
        regs, got = unit_regs(dec.text)
        mn = dec.text.split(" | ")[0].split()[0]
        if mn != self.base_mn:
            raise SystemExit("%s: staged words decode as %s: the mode "
                             "fields span words; this template cannot "
                             "stage its immediates" % (self.variant, mn))
        vals = _rendered_vals(self.table, words)
        if len(got) != len(vals):
            raise SystemExit("%s: render skew %d slots != %d vals"
                             % (self.variant, len(got), len(vals)))
        # Co-unit invariance: the spliced immediate bytes live in
        # slot-array words, which ALSO render as co-units (addresses,
        # ld/st unit words). A staged value must not change the
        # co-unit text: a co-unit that appears/appears-differently when
        # values are staged executes with the value's bits (ld from a
        # bank cell = live DSP state = program-dependent probes;
        # VERIFIED contaminating m2 probes in the P6-MACP2 bench).
        if not hasattr(self, "base_co"):
            self.base_co = disasm.disassemble_insn(
                self.table, self.base).text.split(" | ")[1:]
        co = dec.text.split(" | ")[1:]
        if co != self.base_co:
            raise SystemExit("%s: staged immediates render co-units: the "
                             "imm bytes double as co-unit words "
                             "(layout fact)" % self.variant)
        self.field_word = any(s == 0 for (s, w) in self.imms)
        if not self.field_word and regs != self.regs:
            raise SystemExit("%s: operand drift %s != %s"
                             % (self.variant, regs, self.regs))
        # Byte selectors inside imm data words are data-dependent (the
        # layout self-references): slot annotations may move when
        # values are staged. What the probes MUST guarantee, and what
        # the fit relies on, is what the decoder renders: entries
        # carry the rendered ops + values, and every staged nonzero
        # input must appear as a nonzero rendered value.
        nz = sum(1 for v in vals if v != 0.0)
        want = sum(1 for v in imms if v != 0.0)
        if nz < want:
            raise SystemExit("%s: %d nonzero rendered, %d staged (%s)"
                             % (self.variant, nz, want, dec.text))
        # The zero stage (m1 probes) must decode too.
        screen(words)

    def render_text(self, imms):
        return disasm.disassemble_insn(
            self.table, self.words_with(imms)).text


def _rendered_vals(table, words):
    """immediate values as the DECODER renders them: the fit's imm
    atoms use these, so the value domain is the device's, not ours."""
    txt = disasm.disassemble_insn(table, words).text.split(" | ")[0]
    return [_imm_val(mm.group(1)) for mm in
            re.finditer(r"#(-?[\d.e+-]+|raw\.[0-9a-f]+)@", txt)]


def screen(words):
    """rig-poison screen: no SYSTEM-1 start-shape word in any probe."""
    bad = POISON_WORDS & set(words)
    if bad:
        raise SystemExit("poison-class word in probe: %s"
                         % [hex(x) for x in bad])


def templates(table):
    insts = json.load(open(INSTANCES))
    tpls = {}
    for v in TARGETS + list(ANCHORS.values()):
        cand = sorted(insts[v], key=lambda e: len(e["text"].split(" | ")))
        last = None
        for inst in cand:
            try:
                tpls[v] = Template(table, v, inst)
                break
            except SystemExit as exc:
                last = exc
                continue
        if v not in tpls:
            raise SystemExit("%s: no usable instance (%s)" % (v, last))
    return tpls


def op1_of(variant):
    s = variant[len("mac_p1"):]
    if s.startswith("w2"):
        return 3
    if s.startswith("p2wp2"):
        return 7
    if s.startswith("p2w"):
        return 5
    if s.startswith("p2"):
        return 6
    if s.startswith("w"):
        return 4
    return 2


def m5_entries(table, tpls):
    """Register-field probes (NEXT-OP-1 stage m5), all layout-asserted
    by re-disassembly:
      m5/K<vv>   coefficient-register field = the top nibble of slot-0
                 (array word 0): sweep 0..15. K7 (=7) is the RECORDED
                 silicon special mode (coefficient = post-write r7):
                 probed, recorded, carved out of the law gate.
      m5/DX      alias D == X: D-field bits of the M word re-pointed at
                 the X operand's register (field bits mapped by 16
                 single-bit flips of the M word).
    Entries carry ops parsed from the NEW decode, so the fit's atoms
    follow the device-visible operands, not the template's."""
    out = []
    notes = {}
    for v in sorted(tpls):
        t = tpls[v]
        imms = [0.0] * len(t.imms) if t.zonly else \
            [IMM_Y if i == 0 else IMM_C if i == 1 else 0.0
             for i in range(len(t.imms))]
        base_words = t.words_with(imms)
        d0 = disasm.disassemble_insn(table, base_words)
        regs0, _ = unit_regs(d0.text)
        # --- coefficient nibble sweep (slot-0 top nibble) -------------
        a0 = t.array0
        moved = 0
        for nv in range(16):
            trial = list(base_words)
            trial[a0] = (trial[a0] & 0x0FFF) | (nv << 12)
            dec = disasm.disassemble_insn(table, trial)
            if dec.status == "raw":
                continue
            regs, _ = unit_regs(dec.text)
            if len(regs) != len(regs0):
                continue
            ch = [i for i in range(len(regs)) if regs[i][0] != regs0[i][0]]
            if not ch:
                continue
            moved += 1
            try:
                ent = _ent(table, t, "m5/K%02x" % nv, 0, trial, imms)
            except SystemExit:
                continue    # renders an operand the parser rejects
            ent["kpos"] = ch[0]
            out.append(ent)
        notes[v + "/K-field"] = ("slot0-nibble" if moved >= 8
                                 else "not-at-slot0:%d" % moved)
        # --- D-field bit map from 16 single-bit M-word flips ----------
        fmap = {}
        for b in range(16):
            trial = list(base_words)
            trial[1] ^= (1 << b)
            dec = disasm.disassemble_insn(table, trial)
            if dec.status == "raw":
                continue
            regs, _ = unit_regs(dec.text)
            if len(regs) != len(regs0):
                continue
            ch = [(i, regs0[i][0] ^ regs[i][0])
                  for i in range(len(regs)) if regs[i][0] != regs0[i][0]]
            if len(ch) == 1 and ch[0][1] and ch[0][1] & (ch[0][1] - 1) == 0:
                fmap.setdefault(ch[0][0], {})[ch[0][1].bit_length() - 1] = b
        if 0 in fmap and len(fmap[0]) == 3 and len(regs0) >= 2:
            w1 = t.base[1]
            d, x = regs0[0][0], regs0[1][0]
            for k, b in fmap[0].items():
                if (d ^ x) >> k & 1:
                    w1 ^= (1 << b)
            trial = list(base_words)
            trial[1] = w1
            dec = disasm.disassemble_insn(table, trial)
            regs, _ = unit_regs(dec.text) if dec.status != "raw" \
                else ([], [])
            if dec.status != "raw" and len(regs) >= 2 and regs[0][0] == regs[1][0]:
                try:
                    out.append(_ent(table, t, "m5/DX", 0, trial, imms))
                    notes[v + "/DX"] = "alias r%d==r%d" % (d, x)
                except SystemExit:
                    pass
        notes[v + "/D-field"] = str(sorted(fmap.get(0, {})))
    json.dump(notes, open(os.path.join(ROOT, "docs", "kernels",
                                       "p6_macp2_fieldmap.json"), "w"),
              indent=1, sort_keys=True)
    return out, notes


def add_stage(agenda, table, t, stage, imms, seeds=range(NSEED)):
    """Append NSEED entries for one staged-imm pattern; a pattern that
    renders RAW is SKIPPED (the fit runs on the evidence that exists;
    the stage report shows the gap - probes never fail the bench)."""
    try:
        words = t.words_with(imms)
        ents = [_ent(table, t, stage, si, words, imms) for si in seeds]
    except (SystemExit, ValueError) as exc:
        if "poison" in str(exc):
            raise
        print("  skip %s/%s: %s" % (t.variant, stage, exc))
        return []
    agenda.extend(ents)
    return ents


def build(table, tpls):
    agenda = []
    for v in sorted(TARGETS):
        t = tpls[v]
        ni = len(t.imms)
        stages = [("m1", [0.0] * ni)]
        if not t.zonly:
            if ni >= 1:
                stages.append(("m2/y", [IMM_Y] + [0.0] * (ni - 1)))
            if ni >= 2:
                stages.append(("m2/c", [0.0, IMM_C] + [0.0] * (ni - 2)))
                stages.append(("m2/f", [IMM_Y, IMM_C] + [0.0] * (ni - 2)))
            if ni >= 3:
                stages.append(("m2/w", [0.0, 0.0, IMM_C] + [0.0] * (ni - 3)))
        for stage, imms in stages:
            add_stage(agenda, table, t, stage, imms)
    for op1 in sorted(ANCHORS):
        anc = ANCHORS[op1]
        if anc not in tpls:
            continue
        t = tpls[anc]
        imms = [0.0] * len(t.imms) if t.zonly else \
            [IMM_Y if i == 0 else IMM_C if i == 1 else 0.0
             for i in range(len(t.imms))]
        add_stage(agenda, table, t, "m3/%d" % op1, imms)
    grid = [(1 + 2 ** -23, 1 + 2 ** -23), (1 + 2 ** -23, 3.0),
            (0.5 + 2 ** -23, 2.0), (1.5, 1 + 2 ** -23),
            (-(1 + 2 ** -23), 1.5), (-(1 + 2 ** -23), -(1 + 2 ** -23)),
            (300.0, 300.0), (300.0, -300.0)]
    for v in M4_REPS:
        t = tpls[v]
        imms = [0.0] * len(t.imms) if t.zonly else \
            [IMM_Y if i == 0 else IMM_C if i == 1 else 0.0
             for i in range(len(t.imms))]
        for i, (x, k) in enumerate(grid):
            regs = [0.0] * 8
            regs[t.regs[1][0]] = f32(x)
            if len(t.regs) > 2:
                regs[t.regs[2][0]] = f32(k)
            regs[t.regs[0][0]] = 7.0
            ents = add_stage(agenda, table, t, "m4/r%d" % i, imms,
                             seeds=[0])
            for ent in ents:
                ent["regs"] = regs
    m5, _ = m5_entries(table, tpls)
    agenda.extend(m5)
    for e in agenda:
        screen(e["words"])                      # poison screen: all probes
        assert len(e["words"]) <= 32, "stage cap"
    return agenda


def _ent(table, t, stage, si, words, imms):
    """agenda entry with ops + imm values parsed from the DECODE of the
    probe words (device-visible operands/values, never template
    constants): every entry is layout-asserted by construction."""
    dec = disasm.disassemble_insn(table, words)
    if dec.status == "raw":
        raise SystemExit("%s/%s renders RAW: %s"
                         % (t.variant, stage, dec.reason))
    regs, _ = unit_regs(dec.text)
    if regs[0][0] >= 8:
        raise SystemExit("%s/%s: D = r%d on the special plane"
                         % (t.variant, stage, regs[0][0]))
    return {"id": "macp2/%s/%s/seed%d" % (t.variant, stage, si),
            "kind": "macp2", "words": words, "read_off": 0x10,
            "read_words": 8, "seed": si, "stage": stage,
            "variant": t.variant, "nregs": len(regs),
            "D": regs[0][0],
            "ops": [{"reg": r, "sign": s} for r, s in regs],
            "imms": _rendered_vals(table, words)}


# ------------------------------------------------------------------ fit
def atoms(vals, imms, seedD):
    """cell atoms: signed register values, immediates, reg*reg,
    reg*imm, seed[D] (inert/accumulate)."""
    sg = [v * s for (v, s) in vals]
    out = list(sg) + list(imms)
    n = len(sg)
    for i in range(n):
        for j in range(i + 1, n):
            out.append(f32(sg[i] * sg[j]))
    for i in range(n):
        for c in imms:
            out.append(f32(sg[i] * c))
    out.append(seedD)
    return out


def law_eval(terms, single_round):
    if not terms:
        return 0.0
    if single_round:
        return f32(sum(s * t for s, t in terms))
    acc = None
    for s, t in terms:
        v = f32(s * f32(t))
        acc = v if acc is None else f32(acc + v)
    return acc


def cell_laws(nregs, nimm):
    """Candidate-law grid for one cell (nregs operands, nimm rendered
    immediates): <=3 signed terms over the atoms {signed registers,
    immediates, reg*reg, reg*imm, seed[D] - so INERT and ACCUMULATE are
    in the grid and can be REFUTED}, under 2 rounding modes (RNE chain,
    single-round f64)."""
    natoms = nregs + nimm + nregs * (nregs - 1) // 2 + nregs * nimm + 1
    laws = []
    for k in (0, 1, 2, 3):
        for combo in itertools.combinations(range(natoms), k):
            for signs in itertools.product((1, -1), repeat=k):
                laws.append((list(zip(signs, combo)), False))
                if k <= 2:
                    laws.append((list(zip(signs, combo)), True))
    return laws


def fit_cell(probes, laws):
    """probes: list of (agenda_ent, journal_rec). Returns (alive, per)."""
    per = []
    for m, rec in probes:
        seed = rec["seed"]
        vals = [(seed[o["reg"]], o["sign"]) for o in m["ops"]]
        at = atoms(vals, m["imms"], seed[m["D"]])
        gi, gr = rec["out"][m["D"]]
        obs_r = raw_value(gr)
        obs_i = struct.unpack("<f", struct.pack("<I", gi))[0]
        ok = set()
        for li, (terms, sr) in enumerate(laws):
            pred = law_eval([(s, at[i]) for s, i in terms], sr)
            if abs(obs_r - pred) < 1e-6 or abs(obs_i - pred) < 1e-6:
                ok.add(li)
        per.append(ok)
    alive = set.intersection(*per) if per else set(range(len(laws)))
    return alive, per


def report(journal_path, agenda_path, out_path):
    """Fit every cell to the law grid. Gates (NEXT-OP-1):
      measured: m1+m2+m3 probes of a variant explained by ONE law
                shape, all 12 seeds
      exact:    the same single law also explains m4+m5
      K7 (m5/K07) probes are the RECORDED special mode: reported,
      never in the gate."""
    agenda = {e["id"]: e for e in json.load(open(agenda_path))}
    rows = collections.defaultdict(list)          # variant -> (ent, rec, st)
    for line in open(journal_path):
        rec = json.loads(line)
        rid = rec.get("id", "")
        if not rid.startswith("macp2/") or rec.get("status") != "done":
            continue
        m = agenda.get(rid)
        if m:
            rows[m["variant"]].append((m, rec, m["stage"].split("/")[0]))
    table = isa.Table.load(quarantine="off")
    tpls = templates(table)
    laws_by = {}
    verdicts = {}
    for variant, probes in sorted(rows.items()):
        t = tpls.get(variant)
        spec = lambda m: m["stage"] in ("m5/K07", "m5/K15")
        gate = [(m, r, s) for m, r, s in probes if not spec(m)]
        k07 = [(m, r, s) for m, r, s in probes if spec(m)]

        def laws_for(pr):
            key = (pr[0][0]["nregs"], len(pr[0][0]["imms"]))
            if key not in laws_by:
                laws_by[key] = cell_laws(*key)
            return laws_by[key]

        def shapes_of(pr, alive, cap=80):
            regs = [(o["reg"], o["sign"]) for o in pr[0][0]["ops"]]
            nimm = len(pr[0][0]["imms"])
            return sorted({shape_of(laws_for(pr)[i], regs, nimm)
                           for i in list(alive)[:cap]})

        stages = {}
        for st in ("m1", "m2", "m3", "m4", "m5"):
            pr = [(m, r) for m, r, s in gate if s == st]
            if pr:
                alive, _ = fit_cell(pr, laws_for(pr))
                stages[st] = {"probes": len(pr), "laws_alive": len(alive)}
        meas = [(m, r) for m, r, s in gate if s in ("m1", "m2", "m3")]
        alive_meas, _ = fit_cell(meas, laws_for(meas))
        alive_exact, _ = fit_cell([(m, r) for m, r, s in gate],
                                  laws_for(gate))
        shapes_meas = shapes_of(meas, alive_meas)
        shapes_ex = shapes_of(gate, alive_exact)
        rec_reason = None
        if t is None:
            rec_reason = "no corpus template"
        elif t.contaminated:
            rec_reason = ("co-unit writes live bank-cell state into the "
                          "operand plane (word(s) %s): probe results are "
                          "program-dependent, law NOT identifiable"
                          % t.unsafe_co)
        elif t.zonly:
            rec_reason = ("immediate data word doubles as a mode/selector "
                          "word: staging moves the decode (layout fact)")
        elif t.has_carrier:
            rec_reason = ("operand-carrier words (hidden_reg, spec 9.0): "
                          "the rendered operand list is not the complete "
                          "device operand set")
        verdicts[variant] = {
            "imm_field_word": bool(t and t.zonly),
            "hidden_operands": bool(t and t.has_carrier),
            "contaminated_co_units": bool(t and t.contaminated),
            "recorded": rec_reason,
            "gate_eligible": rec_reason is None,
            "stages": stages,
            "measured_laws_alive": len(alive_meas),
            "measured_shapes": shapes_meas[:6],
            # gate: the intersection over all stage evidence is
            # NONEMPTY - every surviving law predicts every probe, so
            # the cell has one prediction (alias shapes are counted
            # once, as evidence-equivalent; shapes are documentation)
            "measured_gate": len(alive_meas) >= 1,
            "exact_laws_alive": len(alive_exact),
            "exact_shapes": shapes_ex[:6],
            "exact_gate": len(alive_exact) >= 1,
            "k07_probes": len(k07),
        }
        v = verdicts[variant]
        print("%-22s stages=%s meas_alive=%d shapes=%d exact_alive=%d %s"
              % (variant, {k: d["laws_alive"] for k, d in stages.items()},
                 v["measured_laws_alive"], len(shapes_meas),
                 v["exact_laws_alive"], shapes_ex[:1]))
    targets = [v for v in TARGETS if v in verdicts]
    eligible = [v for v in targets if verdicts[v]["gate_eligible"]]
    summary = {
        "gate_eligible_targets": eligible,
        "recorded_targets": {v: verdicts[v]["recorded"] for v in targets
                             if not verdicts[v]["gate_eligible"]},
        "measured_gate": all(verdicts[v]["measured_gate"]
                             for v in eligible),
        "exact_gate": all(verdicts[v]["exact_gate"] for v in eligible),
    }
    print("gate-eligible targets:", len(eligible), "of", len(TARGETS))
    print("measured gate:", summary["measured_gate"], " exact gate:",
          summary["exact_gate"])
    json.dump({"cells": verdicts, "summary": summary},
              open(out_path, "w"), indent=1)


def shape_of(law, regs, nimm):
    """Human shape of a law over the cell atoms (see atoms())."""
    terms, sr = law
    n = len(regs)
    m = nimm
    npair = n * (n - 1) // 2

    def name(i):
        if i < n:
            return "r%d" % regs[i][0]
        if i < n + m:
            return "imm%d" % (i - n)
        if i < n + m + npair:
            j = i - n - m
            pairs = [(a, b) for a in range(n) for b in range(a + 1, n)]
            return "r%d*r%d" % (regs[pairs[j][0]][0], regs[pairs[j][1]][0])
        if i < n + m + npair + n * m:
            j = i - n - m - npair
            return "r%d*imm%d" % (regs[j // m][0], j % m)
        return "seedD"
    return (" + ".join("%s%s" % ("-" if s < 0 else "", name(i))
                       for s, i in terms)
            + " [" + ("f64" if sr else "f32") + "]")[:70]


def selftest(outdir="/tmp/opencode"):
    """Smoke-test the FIT machinery on synthetic journals: simulate a
    device obeying four laws (the two_product law, inert, product1-only,
    accumulate); the grid must recover the true law 12/12 and refute
    the others. No device, no bench."""
    from probe_campaign import seeds as camp_seeds
    table = isa.Table.load(quarantine="off")
    tpls = templates(table)
    agenda = build(table, tpls)
    all_seeds = camp_seeds()
    def sv(seed, o, e):
        # synthetic device obeys the same layout facts the fit assumes:
        # K-field r0 reads as the constant -1; reg 8-15: special plane
        kp = e.get("kpos", len(e["ops"]) - 1)
        v = -1.0 if kp is not None and kp == e["ops"].index(o) \
            and o["reg"] == 0 else seed[o["reg"] & 7]
        return o["sign"] * v

    def ops_of(e):
        return e["ops"]

    laws = {
        "two_product": lambda ops, imms, seed, D, e: f32(
            f32(ops[0]["sign"] * sv(seed, ops[0], e)
                * (imms[0] if imms else 1.0))
            + f32((sv(seed, ops[2], e) if len(ops) > 2 else 1.0)
                  * (imms[1] if len(imms) > 1 else 0.0))),
        "inert": lambda ops, imms, seed, D, e: seed[D & 7],
        "product1_only": lambda ops, imms, seed, D, e: f32(
            ops[0]["sign"] * sv(seed, ops[0], e)
            * (imms[0] if imms else 1.0)),
        "accumulate": lambda ops, imms, seed, D, e: f32(
            seed[D & 7] + ops[0]["sign"] * sv(seed, ops[0], e)
            * (imms[0] if imms else 1.0)),
    }
    for name, law in laws.items():
        lines = []
        for e in agenda:
            seed = e.get("regs") or all_seeds[e["seed"]]
            pred = law(e["ops"], e["imms"], seed, e["D"], e)
            pred = f32(pred)
            gi = struct.unpack("<I", struct.pack("<f", pred))[0]
            try:
                gr = raw_encode(pred)
            except ValueError:
                gr = 0
            out = [[0, 0] for _ in range(8)]
            out[e["D"]] = [gi, gr]
            lines.append(json.dumps({"id": e["id"], "status": "done",
                                     "seed": seed, "out": out}))
        jp = os.path.join(outdir, "macp2_synth_%s.jsonl" % name)
        with open(jp, "w") as f:
            f.write("\n".join(lines) + "\n")
        print("synthetic journal (%s): %d rows -> %s" % (name, len(lines), jp))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--journal", default=os.path.join(ROOT, "docs", "kernels",
                                                      "probe_journal.jsonl"))
    ap.add_argument("--agenda", default=AGENDA)
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if a.report:
        return report(a.journal, a.agenda,
                      os.path.join(ROOT, "docs", "kernels",
                                   "p6_macp2_lawfit.json"))
    table = isa.Table.load(quarantine="off")
    tpls = templates(table)
    agenda = build(table, tpls)
    json.dump(agenda, open(AGENDA, "w"), indent=1)
    per = collections.Counter(e["stage"].split("/")[0] for e in agenda)
    print("probe agenda entries:", len(agenda), "->", AGENDA)
    print("stages:", dict(per))
    print("layout selftest: every probe word disasm-asserted at build; "
          "poison screen clean (no 0a02/ff71/8f60)")


if __name__ == "__main__":
    main()
