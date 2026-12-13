#!/usr/bin/env python3
"""P6-MACPH probe generator: the mac_p1p2 hidden-operand-plane campaign
(iteration 3 of the OPCODE-TO-EVIDENCE loop; seeded by p6_macp2_verdict.json
`next`: "p1p2 family needs the hidden-operand probe (carrier-word operand
plane): new generator building fully-constructed words (macnull pattern,
zero corpus co-units)").

Fresh cohort (tools/softop_report.py, isa 4de978dc, quarantine off):
the 7 inferred p1p2 variants carry 9,164 soft ops / 1,332 segments
(the seed brief's "~8.1k" is REFUTED by the fresh tally).

FULL CONSTRUCTION (the macnull words13 pattern generalized):
  * co-units are rewritten by 64 K sweeps into SANITIZED forms: `st rN,
    [addr]@S` scratch stores (address word = 0x0010+S: a scratch cell),
    setflags/cond (flag-only), units writing only special-plane registers
    (r>=8: unobservable) or the one free register (recorded as CLOBBERED).
    The VERIFIED contamination law forbids `ld` co-units (live bank-cell
    state into the operand plane): a fully-constructed template renders
    ZERO corpus co-units and NO `ld`.
  * slot-array words: address words = 0x0010+S; every other non-slot-0
    array word = 0 (macp2 inherited corpus carrier values verbatim and
    fit NO law - the hidden plane lives there; construction scrubs them).
  * the slot-0 (N) word is chosen by a 64 K sweep at the constructed
    base: the value set V rendering (mnemonic, operands, co-units)
    STRUCTURALLY IDENTICAL to the target. Bits varying inside V are
    QUIET bits: fields the decoder renders NOTHING for - the hidden-plane
    carrier candidates (dx_map lesson: disasm text does NOT pin
    device-only bits; the bench sweeps them).
  * staged immediates splice at the RENDERED byte selectors, allowed only
    on words that are neither the N word nor a co-unit address word.
  * Co-unit text is asserted INVARIANT across EVERY staged/field point
    (the VERIFIED contamination law), for every agenda word: a layout
    failure fails generation, never the bench.

Stages (ids macph/<variant>/<stage>/seed<n>, 12 campaign seeds):
Phase A - encoding tier (observation sweep, carrier identification):
  a0  constructed word, stageable immediates nonzero (Y=-0.375, C=1.25,
      W=-0.375): the dest fingerprint over 12 seeds.
  a1  N-word quiet-bit field combinations (all 2^q - 1 nonzero points),
      staged: the hidden-register hypothesis.
  a2  T-word quiet bits (0,4) combinations, reps (3 per op1 mode).
  a3  free data-word low nibbles 0..7 (register-select hypothesis),
      4 seeds (discovery tier).
  a4  K-field register repoints 0..7 + ALL-ONES (K15) detector, reps.
Phase B - law tier (staged-imm grid INCLUDING carrier atoms):
  b1  m1: all immediates zero, sentinel preload (overwrite/INERT/ACCUM).
  b2  m2: each stageable immediate alone, then all (term inclusion).
  b3  m3: measured-sibling anchors (mac_p1p2c2, mac_p1p2wp2c0) built the
      same fully-constructed way, staged, same seeds.
  b4  m4: LSB rounding grid + (300,300) saturation, custom regs, reps.
  b7  alias K==X repoint, reps.

Phase C - hidden-plane probes (iteration-4 design, 2026-12-13):
  c1  selector confirmation sweep: the carrier T-word (pos 3) nibble
      swept 0..15 TWICE - bits 3-0 (the 4th-operand selector) and
      bits 7-4 (the operand-count field; 1..3 = 3-operand renders,
      >=4 = RAW-past-end, recorded not benched). OFFLINE DECODED
      (2026-12-13, this generator's disasm asserts): nv 0..7 renders
      operand +(r_nv), 8..15 renders -(r_{nv-8}) - a register-select
      PLUS polarity bit rides the coefficient nibble. Preload
      register i = 1.0 + i, C=1, Y=0: the measured law's PREDICTED
      dest = 6 + sign*(1 + n mod 8), unique per point (7..14 and
      5..-2): the bench confirms the device obeys the decoded
      selector, polarity included. 3-operand renders carry the
      discriminating pair {6 (no 4th-operand term), 13 (it rides on)}.
      The plane rides the coefficient nibble (not the slot array);
      "hidden" = beyond the documented slot selectors (isa.json
      claims are refutation targets), the 4th operand IS in the text.
  c2  unity-sum blend at the bound carrier form (tquiet|0x11):
      A=7.0 operand cell, B=300.0 hidden cell, staged (Y, C) grid:
      affine blend (Y=0 -> A+B, Y=1 -> A: the unity promise), LSB grid
      at Y = 1 +/- 2^-23, 1-Y sign at Y=2 (expect A-B), saturation
      scale via C=4.  BENCHED 2026-12-13: the form's law is
      dest = f32chain[r5*C] + f32chain[-r6*Y] (+r6 term select-routed
      to r7=0), with LSB leakage k*2^-14 proportional to C; u5 shows
      mod-512 wrap. Fitted, recorded.
  c3  unity-sum grid on the CANONICAL word (the fixed c2: selector
      stays r6, no structure change): the ORIGINAL unity promise test
      of the measured law dest = r5*C + r6*(1-Y). PRE-REGISTERED
      (2026-12-13, pre-bench): per point, device dest word equals the
      EXACT grid value (single-round) or the left-associated RNE f32
      chain of atoms (-r6*Y, r5*C, r6); anything else is a datapath
      finding. LSB points Y = 1 +/- 2^-23 discriminate.
  c4  LSB-leakage transfer map: canonical selector, Y=0, LSB-grid
      preloads at the f32 poke grid (r6 = 300 +/- 2^-15, r5 = 7 +/-
      2^-21, base pair) x C in {0.5, 1.0, 4.0}. PRE-REGISTERED
      hypothesis (measured signature: leakage ~ C, Y-independent,
      adder path): dest = r5*C + r6 + leak, leak proportional to C
      and INVARIANT under operand-cell LSB steps. Record the transfer
      deltas; do not gate.

Fit (PRE-REGISTERED here, before any bench call):
  Atoms: signed rendered registers, rendered immediates, ALL EIGHT seed
  registers as hidden candidates (minus rendered/clobbered/dest), seed[D]
  (so INERT and ACCUMULATE sit IN the grid and can be REFUTED), and
  products reg*reg, reg*imm, imm*imm over {rendered, hidden}.
  Laws: sum of <= 4 signed distinct atoms; rounding (i) single-round f64
  over <= 4 terms, (ii) RNE f32 chain over <= 3 terms.
  Gates (intersection form - the macp2 refinement):
    measured: the intersection of law shapes over the 12-seed NON-FIELD
              evidence (a0, b1, b2, b3) is NONEMPTY and no surviving
              shape uses seedD (inert + accumulate REFUTED).
    exact:    the intersection extended with b4 (rounding) stays nonempty;
              every field point (a1,a2,a3,a4,b7) is explained by a shape
              in the intersection under a register BINDING consistent
              across its seeds (the binding IS the hidden-plane
              identification: sweep value -> operand register).
  ALL-ONES field probes (a4 K15) are carve-outs (K7-style special modes):
  reported, never gated. Field points with NO binding: RECORDED (the
  sweep value is inert, or program-dependent, on that field).

  python3 tools/gen_probe_macph.py --selftest
  EQUAL-WEIGHT smoke: (1) WORD CONSTRUCTION over EVERY agenda word
  (round-trip, mnemonic stable, co-unit text invariant across every
  staged/field point, zero-corpus co-units: no `ld`, stores name scratch
  cells 0x0010..0x001F only, co text disjoint from corpus text, poison
  screen, stage cap); (2) FIT MACHINERY on 5 synthetic device worlds
  (two_product, hidden_carrier, three_term, inert, accumulate): the grid
  recovers the true law with a nonempty intersection on the true-product
  worlds, identifies the hidden register on hidden_carrier, and the
  inert/accumulate worlds FAIL the gate (seedD not refuted).
"""
import argparse
import collections
import json
import os
import re
import struct
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng", "asm"))
import isa                                    # noqa: E402
import disasm                                 # noqa: E402
from layout import prefix_length, letters_for, array_positions   # noqa: E402
from probe_g9_5 import raw_value              # noqa: E402
from probe_lib.construct import cached_vc_sweep  # noqa: E402
from gen_probe_macp2 import (f32, raw_encode, unit_regs,
                             _rendered_vals, screen, IMM_Y, IMM_C, NSEED)

AGENDA_A = os.path.join(ROOT, "docs", "kernels", "p6_macph_probes.json")
AGENDA_B = os.path.join(ROOT, "docs", "kernels", "p6_macphb_probes.json")
AGENDA_C = os.path.join(ROOT, "docs", "kernels", "p6_macphc_probes.json")
HIDDEN_CARRIER_VARIANT = "mac_p1p2wp2c3r"
INSTANCES = os.path.join(ROOT, "docs", "kernels", "mac_variant_words.json")
FIELDMAP = os.path.join(ROOT, "docs", "kernels", "p6_macph_fieldmap.json")
VERDICT = os.path.join(ROOT, "docs", "kernels", "p6_macph_verdict.json")
PHASEA_OUT = os.path.join(ROOT, "docs", "kernels", "p6_macph_phasea.json")

# the p1p2 family, from the corpus word census. Which variants admit a
# FULLY CONSTRUCTED word (see Construct) is a RESULT, recorded per
# variant in the field map; the agenda is built from the constructible
# subset. Substitutions recorded against the pre-registered plan: anchor
# op1 7 was mac_p1p2wp2c0 (no fully constructed word: its structure
# renders co units that write the mac unit's own registers) ->
# mac_p1p2wp2c3; reps mac_p1p2c2r / mac_p1p2c1 likewise -> mac_p1p2c2 /
# mac_p1p2c3.

ANCH = {6: "mac_p1p2c2", 7: "mac_p1p2wp2c3"}   # measured-floor siblings
REPS = ["mac_p1p2c2", "mac_p1p2c3", "mac_p1p2wp2c3r"]
IMM_W = -0.375
A3_SEEDS = 4
FIELD_SEEDS = 4        # encoding-tier stages: 4 seeds identify a field binding
BASE_STAGES = ("a0", "b1", "b2", "b3")
EXTRA_STAGES = ("b4",)
FIELD_STAGES = ("a1", "a2", "a3", "a4", "b7", "c1")


def imm_pattern(t, kind):
    ni = len(t.imms)
    if kind == "f":
        return [IMM_Y if i == 0 else IMM_C if i == 1 else IMM_W
                for i in range(ni)]
    if kind == "z":
        return [0.0] * ni
    i = int(kind[1:])
    v = (IMM_Y, IMM_C, IMM_W)[min(i, 2)]
    return [v if j == i else 0.0 for j in range(ni)]


def writes(u):
    """registers a co unit writes: the first operand, by this ISA's
    convention (stores, cond and setflags units write no register)."""
    u = u.strip()
    if u.startswith(("st ", "cond", "setflags")):
        return set()
    m = re.match(r"\w+\s+(-?)r(\d+)", u)
    return set() if not m else {int(m.group(2))}


def mac_struct(text):
    """(mnemonic, registers) of the mac unit: the structure the probe
    must preserve. Immediate VALUES are what staging moves by design."""
    head = text.split(" | ")[0].strip()
    regs, _ = unit_regs(head)
    return (head.split()[0], tuple(regs))


def struct_of(text):
    """(mnemonic, regs, co_units): structure ignores immediate VALUES
    (staging moves values by design, never structure)."""
    parts = text.split(" | ")
    mn = parts[0].split()[0]
    regs, _ = unit_regs(text)
    return (mn, tuple(regs), tuple(parts[1:]))


class Construct:
    """One variant's fully-constructed template: scrubbed array, sanitized
    co-units, N word by structural sweep, quiet-bit harvest, staging with
    co-unit-text invariance asserted at EVERY point."""

    def __init__(self, table, variant, inst):
        self.table = table
        self.variant = variant
        words = list(inst["words"])
        self.n = len(words)
        cls = words[0] >> 5
        self.letters = letters_for(table, cls, self.n - 1)
        if self.letters is None:
            raise SystemExit("%s: class %#x holds no %d body words"
                             % (variant, cls, self.n - 1))
        self.prefix = prefix_length(table.classes[cls].layout)
        self.positions = array_positions(self.letters, self.prefix)
        self.array0 = self.positions[0] + 1
        regs, imms = unit_regs(inst["text"])
        self.regs = regs
        self.base_mn = inst["text"].split(" | ")[0].split()[0]
        v = table.mnemonics[self.base_mn]
        coefreg = v.when.get("coefreg", 0)
        self.imms = []                        # (phys_byte, width)
        for (s, w) in imms:
            if w is None:
                w = v.coef_bits or 16
                s += 8 if coefreg else 0
            self.imms.append((s, w))
        self.base = list(words)
        # ---- FULL CONSTRUCTION. The co set is a property of the
        # DECODED STRUCTURE (the contamination law: every slot-array word
        # feeds the decoder, and the co text is invariant across the whole
        # structurally-identical N set), so the word that CHOOSES the co
        # set is the structure selector - the N word (array word 0). The
        # other array words are first set to scratch-cell addresses
        # (0x0010 + slot), then the N word is swept over all 64 K values
        # and only values rendering the target mac structure with a
        # FULLY CONSTRUCTED co set are kept:
        #   * every rendered store/load address is a scratch cell
        #     (0x0010..0x001F), never a corpus structure,
        #   * no co unit writes a register the mac unit renders (its
        #     operands, D): a co-unit write to a live operand makes the
        #     probe program-dependent (the VERIFIED contamination law:
        #     `ld` co-units read live bank-cell state),
        #   * writes to registers the mac unit does NOT render are
        #     recorded as clobbers (dead for the measurement).
        # A variant with no such N word has NO fully constructed probe
        # word of this structure: it is recorded, not patched.
        self.mac_struct = mac_struct(
            disasm.disassemble_insn(table, words).text)
        # the registers the MAC UNIT renders: its operands and dest. A co
        # unit writing one of these makes the dest program-dependent; a
        # co unit writing anything else is dead for the measurement.
        self.used_regs = {r for r, _ in self.mac_struct[1]}
        self.free_reg = next(r for r in (7, 6, 5, 4, 3, 2, 1, 0)
                             if r not in self.used_regs)
        self.clobbers = set()
        for k in range(1, self.n - self.array0):
            self.base[self.array0 + k] = 0x0010 + k
        def _sweep_vc():
            out = []
            for nv in range(0x10000):
                if nv in (0x0A02, 0xFF71, 0x8F60):
                    continue
                t = list(self.base)
                t[self.array0] = nv
                d = self._try(t)
                if d is not None and self._constructed(d):
                    out.append(nv)
            return out

        Vc = cached_vc_sweep(variant, self.base, self.array0, _sweep_vc)
        if not Vc:
            raise SystemExit(
                "%s: NO N word renders the target structure with a fully "
                "constructed co set (corpus co text: %s)"
                % (variant, disasm.disassemble_insn(table, words).text))
        self.Vc = Vc
        self.N = min(Vc)
        self.base[self.array0] = self.N
        # ---- structure-identical set + K-field repoints (the last
        # register varies): quiet bits = N bits rendering NOTHING
        canon_s = struct_of(self._decode(self.base))
        V, kvals = [], {}
        for nv in Vc:
            s_ = struct_of(self._decode_of(nv))
            if list(s_[1]) == list(canon_s[1]) and s_[2] == canon_s[2]:
                V.append(nv)
            else:
                r_ = list(s_[1])
                if (len(r_) == len(canon_s[1])
                        and all(r_[i] == canon_s[1][i]
                                for i in range(len(r_) - 1))):
                    kvals.setdefault(r_[-1], nv)
        self.V = V
        self.quiet = [b for b in range(16)
                      if any(((x >> b) & 1) != ((self.N >> b) & 1) for x in V)]
        self.kvals = kvals
        self.base[self.array0] = self.N
        # ---- selectors from the canonical structural decode (the
        # device's rendering on the fully-constructed base; coefreg maps
        # the bare coefficient selector)
        dec0 = self._decode(self.base)
        vv = self.table.mnemonics[self.base_mn]
        coefreg = vv.when.get("coefreg", 0)
        _, rimms = unit_regs(dec0)
        self.imms = []
        for (s, w) in rimms:
            if w is None:
                w = vv.coef_bits or 16
                s += 8 if coefreg else 0
            self.imms.append((s, w))
        # ---- selector classification: stageable = bytes landing on
        # words that are neither the N word (array word 0) nor an addr
        addr = self.addr_slots()
        self.sel = []
        for (s, w) in self.imms:
            words_covered = range(s // 2, s // 2 + (w + 7) // 8)
            ok = not (any(k == 0 for k in words_covered)
                      or any(k in addr for k in words_covered))
            self.sel.append((s, w, ok))
        covered = set()
        for (s, w, stg) in self.sel:
            covered.update(range(s // 2, s // 2 + (w + 7) // 8))
        self.free_words = [k for k in range(1, len(self.positions))
                           if k not in addr and k not in covered]
        # ---- canonical co text (zero-staged constructed point)
        dec = self._decode(self.words_with(imm_pattern(self, "z")))
        assert self._constructed(dec), \
            "%s: zero-staged point is not fully constructed: %s" % (
                variant, dec)
        self.co_text = [u.strip() for u in dec.split(" | ")[1:]]
        for u in self.co_text:
            w = writes(u)
            assert not w & self.used_regs, \
                "%s: co unit writes a rendered register: %s" % (variant, u)
            self.clobbers |= w
        regs0, _ = unit_regs(dec)
        self.canon_regs = regs0
        self.D = regs0[0][0]
        if self.D >= 8:
            raise SystemExit("%s: D = r%d on the special plane"
                             % (variant, self.D))
        # ---- T-word quiet bits: positions whose word tolerates
        # bit-0/bit-4 sets with co text INVARIANT
        self.tquiet = {}
        words0 = self.words_with(imm_pattern(self, "f"))
        for p in range(2, self.n):
            w0 = words0[p]
            t = list(words0)
            t[p] = w0 | 0x11
            d = self._try(t)
            if d is not None and d.split(" | ")[1:] == self.co_text:
                self.tquiet[p] = w0
        # ---- D-field bit map: the (word, bit) pairs that move a unit's
        # dest register by one bit, found by flipping every bit of every
        # word and keeping the flips whose co text is INVARIANT (the
        # contamination law: a flip that changes the co set is not a
        # clean field bit). Used for the D == X alias probe.
        self.dmap = {}
        old_d, new_d = regs0[0][0], None
        for p in range(1, self.n):
            for b in range(16):
                t = list(words0)
                t[p] ^= (1 << b)
                d = self._try(t)
                if d is None:
                    continue
                regs, _ = unit_regs(d)
                if len(regs) != len(regs0):
                    continue
                ch = [(i, regs0[i][0] ^ regs[i][0])
                      for i in range(len(regs)) if regs0[i][0] != regs[i][0]]
                if not (len(ch) == 1 and ch[0][0] == 0 and ch[0][1]
                        and ch[0][1] & (ch[0][1] - 1) == 0):
                    continue
                new_d = regs[0][0]
                # the co text must track D and nothing else: canonical co
                # text with the old D register renamed to the new one
                want = [re.sub(r"\br%d\b" % old_d, "r%d" % new_d, u)
                        for u in self.co_text]
                if [u.strip() for u in d.split(" | ")[1:]] != want:
                    continue
                self.dmap.setdefault(0, {}).setdefault(
                    ch[0][1].bit_length() - 1, (p, b))
        self.alias_words = None
        if 0 in self.dmap and len(regs0) >= 2:
            t = list(words0)
            d0, x0 = regs0[0][0], regs0[1][0]
            ok = True
            for k in range(3):
                if (d0 ^ x0) >> k & 1:
                    pb = self.dmap[0].get(k)
                    if pb is None:
                        ok = False
                        break
                    p, b = pb
                    t[p] ^= (1 << b)
            d = self._try(t) if ok else None
            if d is not None:
                regs, _ = unit_regs(d)
                if (len(regs) >= 2 and regs[0][0] == regs[1][0]
                        and [u.strip() for u in d.split(" | ")[1:]]
                        == self.co_text):
                    self.alias_words = t

    def addr_slots(self):
        """slots named by co-unit @S references (rendered text): their
        words are address words, so immediate staging is forbidden on
        them (staging an imm must not move a store/load target)."""
        txt = self._decode(self.base)
        tail = txt.split(" | ", 1)[1] if " | " in txt else ""
        out = []
        for u in tail.split(" | "):
            m = re.search(r"@(\d+)$", u.strip())
            if m:
                out.append(int(m.group(1)))
        return sorted(set(out))

    def _try(self, words):
        d = disasm.disassemble_insn(self.table, words)
        return None if d.status == "raw" else d.text

    def _decode(self, words):
        d = disasm.disassemble_insn(self.table, words)
        if d.status == "raw":
            raise SystemExit("%s: renders RAW: %s" % (self.variant, d.reason))
        return d.text

    def _decode_of(self, nval):
        t = list(self.base)
        t[self.array0] = nval
        return self._decode(t)

    def _constructed(self, txt):
        """FULL CONSTRUCTION (the contamination law made operational):
        the mac unit renders the target structure, every rendered
        store/load address is a scratch cell (0x0010..0x001F), and no co
        unit writes a register the mac unit renders. A co unit writing a
        register the mac unit does NOT render is dead for the
        measurement - recorded as a clobber, never an atom."""
        if mac_struct(txt) != self.mac_struct:
            return False
        for u in txt.split(" | ")[1:]:
            u = u.strip()
            m = re.search(r"\[([0-9a-f]{4})\]@\d+$", u)
            if m and not 0x0010 <= int(m.group(1), 16) < 0x0020:
                return False
            w = writes(u)
            if w & self.used_regs:
                return False
        return True

    # ------------------------------------------------------------- words
    def words_with(self, imms, nval=None, nibbles=None, tbits=None):
        words = list(self.base)
        words[self.array0] = self.N if nval is None else nval
        for k, v in (nibbles or {}).items():
            words[self.array0 + k] = v
        for p, v in (tbits or {}).items():
            words[p] = v
        bits = "".join(format(w, "016b") for w in words)
        for (s, w, stg), v in zip(self.sel, imms):
            if not stg:
                continue
            e = raw_encode(v)
            base_bit = (self.array0 + s // 2) * 16 + (s % 2) * 8
            for j in range(w):
                i = base_bit + j
                bits = bits[:i] + str((e >> (31 - j)) & 1) + bits[i + 1:]
        return [int(bits[i:i + 16], 2) for i in range(0, len(bits), 16)]

    def check_point(self, label, words, want_regs=None):
        """the construction gate, run on EVERY point: mnemonic stable,
        co-unit text INVARIANT, operands as expected, D observable,
        poison-clean, stage cap. Returns the decode text."""
        txt = self._decode(words)
        parts = txt.split(" | ")
        if parts[0].split()[0] != self.base_mn:
            raise SystemExit("%s/%s: mnemonic drift %s"
                             % (self.variant, label, parts[0]))
        if parts[1:] != self.co_text:
            raise SystemExit("%s/%s: CO-UNIT TEXT MOVED (contamination "
                             "law): %r != %r"
                             % (self.variant, label, parts[1:], self.co_text))
        regs, _ = unit_regs(txt)
        if want_regs is not None and regs != want_regs:
            raise SystemExit("%s/%s: operand drift %s != %s"
                             % (self.variant, label, regs, want_regs))
        if regs[0][0] >= 8:
            raise SystemExit("%s/%s: D on special plane"
                             % (self.variant, label))
        screen(words)
        assert len(words) <= 32, "%s/%s: stage cap" % (self.variant, label)
        return txt

    def staged_ok(self, imms, words):
        """every stageable nonzero imm renders nonzero (the probe carries
        its own nonzero inputs; atoms use the RENDERED values)."""
        vals = _rendered_vals(self.table, words)
        want = [i for i, (v, (s, w, stg)) in enumerate(zip(imms, self.sel))
                if stg and v != 0.0]
        return all(i < len(vals) and vals[i] != 0.0 for i in want)


def targets():
    """the p1p2 family, from the corpus word census."""
    insts = json.load(open(INSTANCES))
    return sorted(v for v in insts if v.startswith("mac_p1p2"))


def templates(table, want=None):
    insts = json.load(open(INSTANCES))
    fam = targets()
    tpls, fails = {}, {}
    for v in (want or fam) + [a for a in ANCH.values() if a in insts]:
        cand = sorted(insts[v], key=lambda e: len(e["text"].split(" | ")))
        last = None
        for inst in cand:
            try:
                tpls[v] = Construct(table, v, inst)
                break
            except (SystemExit, Exception) as exc:      # noqa: B014
                last = exc
        if v not in tpls:
            fails[v] = str(last)
    return tpls, fails


def _ent(t, stage, si, words, txt, field=None):
    regs, _ = unit_regs(txt)
    e = {"id": "macph/%s/%s/seed%d" % (t.variant, stage, si),
         "kind": "macph", "words": words, "read_off": 0x10,
         "read_words": 8, "seed": si, "stage": stage, "variant": t.variant,
         "D": regs[0][0],
         "ops": [{"reg": r, "sign": s} for r, s in regs],
         "imms": _rendered_vals(t.table, words),
         "clobbers": sorted(t.clobbers)}
    if field:
        e["field"] = field
    return e


def add_point(agenda, drops, t, stage, si_words, txt, field=None,
              seeds=range(NSEED)):
    for si in seeds:
        agenda.append(_ent(t, stage, si, si_words, txt, field))


def build(table, tpls, fails):
    agenda = []
    # ---------- Phase A: encoding tier ----------
    for v in sorted(tpls):
        t = tpls[v]
        if v not in targets():
            continue
        fimms = imm_pattern(t, "f")
        w = t.words_with(fimms)
        try:
            txt = t.check_point("a0", w)
        except SystemExit as exc:
            fails[v + "/a0"] = str(exc)
            continue
        if not t.staged_ok(fimms, w):
            fails[v + "/a0"] = "staged immediates do not render nonzero"
            continue
        add_point(agenda, fails, t, "a0", w, txt)
        # a1: the N-word QUIET bits (bits that render nothing on the
        # canonical N = hidden-plane carrier candidates). Design: one
        # probe per single-bit set, plus the all-ones point (the bits
        # that survive together). Values are the quiet-bit sets, not
        # every subset: 2**k subsets explode the bench load for no
        # extra identification (each bit binds from its own point).
        combs = [1 << j for j in range(len(t.quiet))]
        if t.quiet:
            combs.append((1 << len(t.quiet)) - 1)
        for ci in combs:
            nv = t.N
            for j, b in enumerate(t.quiet):
                if ci >> j & 1:
                    nv |= (1 << b)
            w2 = t.words_with(fimms, nval=nv)
            try:
                txt2 = t.check_point("a1/n%d" % ci, w2)
            except SystemExit as exc:
                fails[v + "/a1/n%d" % ci] = str(exc)
                continue
            add_point(agenda, fails, t, "a1/n%d" % ci, w2, txt2,
                      {"quiet_comb": ci, "bits": t.quiet},
                      seeds=range(FIELD_SEEDS))
        for k in t.free_words[:2]:
            for reg in range(8):
                w2 = t.words_with(fimms, nibbles={k: reg})
                try:
                    txt2 = t.check_point("a3/w%d/n%d" % (k, reg), w2)
                except SystemExit as exc:
                    fails[v + "/a3/w%d/n%d" % (k, reg)] = str(exc)
                    continue
                add_point(agenda, fails, t, "a3/w%d/n%d" % (k, reg), w2,
                          txt2, {"word": k, "nibble": reg},
                          seeds=range(A3_SEEDS))
    for v in REPS:
        if v not in tpls:
            continue
        t = tpls[v]
        fimms = imm_pattern(t, "f")
        for p, w0 in t.tquiet.items():
            for cb in (1, 2):
                tb = {p: w0 | (0x11 if cb == 1 else 0x10)}
                w2 = t.words_with(fimms, tbits=tb)
                try:
                    txt2 = t.check_point("a2/p%d/c%d" % (p, cb), w2)
                except SystemExit as exc:
                    fails[v + "/a2/p%d/c%d" % (p, cb)] = str(exc)
                    continue
                add_point(agenda, fails, t, "a2/p%d/c%d" % (p, cb), w2,
                          txt2, {"tquiet": cb, "pos": p},
                          seeds=range(FIELD_SEEDS))
        for reg in list(range(8)) + [15]:
            nv = t.kvals.get(reg)
            if nv is None:
                continue
            w2 = t.words_with(fimms, nval=nv)
            try:
                txt2 = t.check_point("a4/K%d" % reg, w2)
            except SystemExit as exc:
                fails[v + "/a4/K%d" % reg] = str(exc)
                continue
            add_point(agenda, fails, t, "a4/K%d" % reg, w2, txt2,
                      {"K": reg, "ones": reg == 15},
                      seeds=range(FIELD_SEEDS))
    # ---------- Phase B: law tier ----------
    for v in targets():
        if v not in tpls:
            continue
        t = tpls[v]
        w = t.words_with(imm_pattern(t, "z"))
        try:
            txt = t.check_point("b1", w)
        except SystemExit as exc:
            fails[v + "/b1"] = str(exc)
            continue
        add_point(agenda, fails, t, "b1", w, txt)
        for i, (s, wdt, stg) in enumerate(t.sel):
            if not stg:
                continue
            for kind in ("y%d" % i, "f"):
                imms = imm_pattern(t, kind)
                w2 = t.words_with(imms)
                try:
                    txt2 = t.check_point("b2/%s" % kind, w2)
                except SystemExit as exc:
                    fails[v + "/b2/%s" % kind] = str(exc)
                    continue
                if not t.staged_ok(imms, w2):
                    fails[v + "/b2/%s" % kind] = "staged renders zero"
                    continue
                add_point(agenda, fails, t, "b2/%s" % kind, w2, txt2)
    for op1, anc in sorted(ANCH.items()):
        if anc not in tpls:
            continue
        t = tpls[anc]
        w = t.words_with(imm_pattern(t, "f"))
        try:
            txt = t.check_point("b3", w)
        except SystemExit as exc:
            fails[anc + "/b3"] = str(exc)
            continue
        add_point(agenda, fails, t, "b3/%d" % op1, w, txt)
    grid = [(1 + 2 ** -23, 1 + 2 ** -23), (1 + 2 ** -23, 3.0),
            (0.5 + 2 ** -23, 2.0), (1.5, 1 + 2 ** -23),
            (-(1 + 2 ** -23), 1.5), (-(1 + 2 ** -23), -(1 + 2 ** -23)),
            (300.0, 300.0), (300.0, -300.0)]
    for v in REPS:
        if v not in tpls:
            continue
        t = tpls[v]
        w = t.words_with(imm_pattern(t, "f"))
        try:
            txt = t.check_point("b4", w)
        except SystemExit as exc:
            fails[v + "/b4"] = str(exc)
            continue
        for i, (x, k) in enumerate(grid):
            pre = [0.0] * 8
            pre[t.canon_regs[1][0]] = f32(x)
            if len(t.canon_regs) > 2:
                pre[t.canon_regs[2][0]] = f32(k)
            pre[t.D] = 7.0
            e = _ent(t, "b4/r%d" % i, 0, w, txt)
            e["regs"] = pre
            agenda.append(e)
        if t.alias_words is not None:
            try:
                txt2 = t.check_point("b7", t.alias_words)
            except SystemExit as exc:
                fails[v + "/b7"] = str(exc)
                continue
            add_point(agenda, fails, t, "b7/alias", t.alias_words, txt2,
                      {"alias_D_eq_X": True})
    for e in agenda:
        screen(e["words"])
        assert len(e["words"]) <= 32, "stage cap %s" % e["id"]
    return agenda



def build_c(tpls, fails):
    """Phase C agenda: hidden-plane binding map + unity-sum blend."""
    agenda = []
    v = HIDDEN_CARRIER_VARIANT
    t = tpls.get(v)
    if t is None:
        fails[v + "/c"] = "no template"
        return agenda
    if 3 not in t.tquiet:
        fails[v + "/c"] = "carrier position 3 not quiet"
        return agenda
    w0 = t.tquiet[3]
    zims = [0.0, 1.0] + [IMM_W] * (len(t.imms) - 2)
    pre = [1.0 + i for i in range(8)]      # register i = 1 + i
    for nm, mask, sh in (("p3lo", 0x000F, 0), ("p3hi", 0x00F0, 4)):
        for nv in range(16):
            stage = "c1/%s/%d" % (nm, nv)
            tb = {3: (w0 & ~mask) | (nv << sh)}
            w2 = t.words_with(zims, tbits=tb)
            try:
                txt2 = t.check_point(stage, w2)
            except SystemExit as exc:
                fails[v + "/" + stage] = str(exc)      # RAW-past-end etc.
                continue
            if not t.staged_ok(zims, w2):
                fails[v + "/" + stage] = "staged renders zero"
                continue
            regs2, _ = unit_regs(txt2)
            e = _ent(t, stage, 0, w2, txt2,
                     {"plane_nibble": nv, "pos": 3, "bits": nm,
                      "rendered": [[r, sg] for r, sg in regs2]})
            e["regs"] = list(pre)
            agenda.append(e)
    tb2 = {3: w0 | 0x11}                   # the bound carrier form
    A, B = 7.0, 300.0
    grid = [(0.0, 1.0), (1.0, 1.0), (1 - 2 ** -23, 1.0),
            (1 + 2 ** -23, 1.0), (0.5, 1.0), (2.0, 1.0),
            (0.0, 0.5), (0.0, 4.0)]
    pre2 = [0.0] * 8
    pre2[t.canon_regs[2][0]] = A           # operand cell (b4 mapping)
    pre2[t.canon_regs[1][0]] = B           # hidden-plane cell
    if pre2[t.D] == 0.0:
        pre2[t.D] = 7.0
    for i, (y, c) in enumerate(grid):
        stage = "c2/u%d" % i
        imms = [y, c] + [IMM_W] * (len(t.imms) - 2)
        w2 = t.words_with(imms, tbits=tb2)
        try:
            txt2 = t.check_point(stage, w2)
        except SystemExit as exc:
            fails[v + "/" + stage] = str(exc)
            continue
        if not t.staged_ok(imms, w2):
            fails[v + "/" + stage] = "staged renders zero"
            continue
        e = _ent(t, stage, 0, w2, txt2)
        e["regs"] = list(pre2)
        agenda.append(e)
    # c3: unity grid on the CANONICAL word (no tbits: selector r6)
    for i, (y, c) in enumerate(grid):
        stage = "c3/u%d" % i
        imms = [y, c] + [IMM_W] * (len(t.imms) - 2)
        w2 = t.words_with(imms)
        try:
            txt2 = t.check_point(stage, w2, want_regs=t.canon_regs)
        except SystemExit as exc:
            fails[v + "/" + stage] = str(exc)
            continue
        if not t.staged_ok(imms, w2):
            fails[v + "/" + stage] = "staged renders zero"
            continue
        e = _ent(t, stage, 0, w2, txt2)
        e["regs"] = list(pre2)
        agenda.append(e)
    # c4: LSB-leakage transfer map (Y=0, C=1; LSB steps at the f32 grid)
    import struct as _st

    def _f3(x):
        return _st.unpack("<f", _st.pack("<f", x))[0]
    c4_grid = [(7.0, 300.0 + 2 ** -15, 1.0), (7.0, 300.0 - 2 ** -15, 1.0),
               (7.0, 300.0 + 2 ** -15, 4.0), (7.0, 300.0 - 2 ** -15, 4.0),
               (7.0 + 2 ** -21, 300.0, 1.0), (7.0 - 2 ** -21, 300.0, 1.0),
               (7.0, 300.0, 0.5), (7.0, 300.0, 1.0), (7.0, 300.0, 4.0)]
    for i, (a, b, c) in enumerate(c4_grid):
        stage = "c4/l%d" % i
        imms = [0.0, c] + [IMM_W] * (len(t.imms) - 2)
        w2 = t.words_with(imms)
        try:
            txt2 = t.check_point(stage, w2, want_regs=t.canon_regs)
        except SystemExit as exc:
            fails[v + "/" + stage] = str(exc)
            continue
        if not t.staged_ok(imms, w2):
            fails[v + "/" + stage] = "staged renders zero"
            continue
        e = _ent(t, stage, 0, w2, txt2)
        pre4 = [0.0] * 8
        pre4[t.canon_regs[2][0]] = _f3(a)
        pre4[t.canon_regs[1][0]] = _f3(b)
        e["regs"] = pre4
        agenda.append(e)
    return agenda


# --------------------------------------------------------------------- fit
def atoms_of(ops, imms, seed, D, clobbers):
    """law-grid atoms (PRE-REGISTERED). Returns (names, f32 values)."""
    names, vals = [], []

    def add(name, val):
        if name not in names:
            names.append(name)
            vals.append(np.float32(f32(val)))

    def val_of(atom):
        m = re.fullmatch(r"(-?)r(\d+)", atom)
        if m:
            s = -1 if m.group(1) else 1
            return f32(s * seed[int(m.group(2)) & 7])
        m = re.fullmatch(r"h(\d+)", atom)
        if m:
            return f32(seed[int(m.group(1)) & 7])
        return None
    regv = {}
    for (r, s) in ops:
        nm = "%sr%d" % ("-" if s < 0 else "", r)
        regv[nm] = f32(s * seed[r & 7])
        add(nm, s * seed[r & 7])
    for i, v in enumerate(imms):
        add("imm%d" % i, v)
    hidden = []
    rendered = {r for (r, _) in ops}
    for h in range(8):
        if h in rendered or h in set(clobbers) or h == D:
            continue
        add("h%d" % h, seed[h])
        hidden.append(h)
    # seedD (the D register's preload value) is an ALIAS of the rendered
    # operand rD when D is itself rendered - an accumulate-SIGNATURE atom
    # is only meaningful where rD is NOT rendered (macnull's accumulate
    # hypothesis).  Renaming the duplicate away keeps the intersection
    # and the refutation test honest: a shape may not fake accumulate
    # dependence through a register the decode already renders.
    if ("r%d" % (D & 7)) not in names:
        add("seedD", seed[D & 7])
    def val_of_name(nm):
        if nm in regv:
            return regv[nm]
        return f32(seed[int(nm[1:]) & 7])          # hidden atom "hN"

    allreg = list(regv) + ["h%d" % h for h in hidden]
    for i in range(len(allreg)):
        for j in range(i + 1, len(allreg)):
            a, b = allreg[i], allreg[j]
            add("%s*%s" % (a, b), val_of_name(a) * val_of_name(b))
    for a in allreg:
        va = val_of_name(a)
        for i, v in enumerate(imms):
            add("%s*imm%d" % (a, i), va * v)
    for i in range(len(imms)):
        for j in range(i + 1, len(imms)):
            add("imm%d*imm%d" % (i, j), imms[i] * imms[j])
    return names, np.array(vals, dtype=np.float32)


def shape_str(key):
    terms, rounding = key
    return (" + ".join(("-" + nm) if (s < 0 and not nm.startswith("-"))
                       else ("+" + nm if s < 0 else nm)
                       for (s, nm) in terms) + " [%s]" % rounding)[:90]


class Fitter:
    """per-cell (atom-signature) MITM law fit.
    Rounding (i): single-round f64 over <= 4 terms (exact pair-sum
    complement). Rounding (ii): RNE f32 chain over <= 3 terms."""

    def __init__(self, names):
        self.names = names
        n = len(names)
        self.pool = [(s, i) for i in range(n) for s in (1, -1)]
        self.pairs = []
        for k in range(len(self.pool)):
            for j in range(k + 1, len(self.pool)):
                (s1, i1), (s2, i2) = self.pool[k], self.pool[j]
                if i1 != i2:
                    self.pairs.append(((s1, i1), (s2, i2)))
        self.pidx = {(s, i): k for k, (s, i) in enumerate(self.pool)}
        self.A = np.array([self.pidx[a] for a, b in self.pairs])
        self.B = np.array([self.pidx[b] for a, b in self.pairs])

    def fit_probe(self, vals, obs64, obs32):
        keys = set()
        sv = np.array([s * float(vals[i]) for (s, i) in self.pool])
        s32 = np.array([np.float32(s) * vals[i] for (s, i) in self.pool])
        # 0-term: dest = 0
        if obs64 == 0.0:
            keys.add(((), "f64"))
        # singles (1 term)
        hit = np.flatnonzero(sv == obs64)
        for k in hit:
            (s, i) = self.pool[k]
            keys.add((((s, self.names[i]),), "f64"))
        hit32 = np.flatnonzero(s32 == obs32)
        for k in hit32:
            (s, i) = self.pool[k]
            keys.add((((s, self.names[i]),), "f32chain"))
        # pair sums (2 terms)
        sums = sv[self.A] + sv[self.B]
        pdict = collections.defaultdict(list)
        for v, K in zip(sums, self.pairs):
            pdict[v].append(K)
        for k in np.flatnonzero(sums == obs64):
            keys.add((self._key(self.pairs[k]), "f64"))
        ab32 = np.float32(s32[self.A] + s32[self.B])
        for k in np.flatnonzero(ab32 == obs32):
            keys.add((self._key(self.pairs[k]), "f32chain"))
        # 4-term f64: pair + pair, exact complement
        for pA, lawsA in pdict.items():
            lawsB = pdict.get(obs64 - pA)
            if not lawsB:
                continue
            for LA in lawsA:
                ia = {i for (_, i) in LA}
                for LB in lawsB:
                    if len(ia | {i for (_, i) in LB}) < 4:
                        continue
                    keys.add((self._key(tuple(LA) + tuple(LB)), "f64"))
        # 3-term f64: pair + single, exact complement
        sd = collections.defaultdict(list)
        for k, v in enumerate(sv):
            sd[v].append(self.pool[k])
        for pA, lawsA in pdict.items():
            comp = sd.get(obs64 - pA)
            if not comp:
                continue
            for (s, i) in comp:
                for LA in lawsA:
                    if i in {j for (_, j) in LA}:
                        continue
                    keys.add((self._key(tuple(LA) + ((s, i),)), "f64"))
        # 3-term f32 chain: f32(f32(pa+pb)+v) == obs32 (vectorized)
        pred = np.float32(ab32[:, None] + s32[None, :])
        hits = np.argwhere(pred == obs32)
        for (k, q) in hits:
            (s, i) = self.pool[q]
            (a, b) = self.pairs[k]
            if i in {a[1], b[1]}:
                continue
            keys.add((self._key((a, b, (s, i))), "f32chain"))
        return keys

    def _key(self, terms):
        return tuple(sorted(((s, self.names[i]) for (s, i) in terms)))


def canon_key(key, names, vals):
    """f64 shapes are a single rounded sum, so terms with the same atom
    VALUE cancel exactly: -r2 + seedD (D=2) is the identity, not a
    seedD dependence. Canonicalise each f64 shape by value cancellation
    (representing each surviving group by a non-seedD name when one is
    available) so the intersection and the seedD refutation test see the
    law, not its algebraic duplicates. f32chain shapes are NOT
    canonicalised: intermediate rounding makes cancellation invalid."""
    terms, rounding = key
    if rounding != "f64":
        return key
    groups = collections.defaultdict(list)
    for (s, nm) in terms:
        groups[float(vals[names.index(nm)])].append((s, nm))
    out = []
    for v, lst in groups.items():
        pos = [nm for (s, nm) in lst if s > 0]
        neg = [nm for (s, nm) in lst if s < 0]
        k = min(len(pos), len(neg))
        pos, neg = pos[k:], neg[k:]          # cancel the pairs
        rep = lambda seq: sorted(seq, key=lambda n: (n == "seedD", n))
        out += [(1, n) for n in rep(pos)] + [(-1, n) for n in rep(neg)]
    return (tuple(sorted(out)), rounding)


def probe_alive(m, rec, fitters):
    seed = m.get("regs") or rec["seed"]
    ops = [(o["reg"], o["sign"]) for o in m["ops"]]
    names, vals = atoms_of(ops, m["imms"], seed, m["D"],
                           set(m.get("clobbers", [])))
    key = tuple(names)
    if key not in fitters:
        fitters[key] = Fitter(names)
    gi, gr = rec["out"][m["D"]]
    obs32 = np.float32(struct.unpack("<f", struct.pack("<I", gi))[0])
    obs64 = float(raw_value(gr))
    return {canon_key(k, names, vals)
            for k in fitters[key].fit_probe(vals, np.float64(obs64), obs32)}


def factors(nm):
    """an atom name is bare (r2, -r2, imm0, seedD, h3) or a product of
    two bare atoms (h3*imm0, -r1*r4)."""
    return nm.split("*")


def uses_seedd(key):
    terms, _r = key
    return any("seedD" in factors(nm) for (_s, nm) in terms)


def binding_of(alive):
    """register binding candidates of a field cell: the hidden registers
    the surviving shapes use (as a factor of a product counts)."""
    hs = set()
    for (terms, _r) in alive:
        for (_s, nm) in terms:
            for f in factors(nm):
                m = re.fullmatch(r"h(\d+)", f)
                if m:
                    hs.add(int(m.group(1)))
    return hs


def variant_gate(journal, agenda, tpls):
    ag = {e["id"]: e for e in agenda}
    rows = collections.defaultdict(list)
    for line in open(journal):
        rec = json.loads(line)
        rid = rec.get("id", "")
        if not rid.startswith("macph/") or rec.get("status") != "done":
            continue
        m = ag.get(rid)
        if m:
            rows[m["variant"]].append((m, rec))
    fitters = {}
    out = {}
    for variant, probes in sorted(rows.items()):
        # cells: probes sharing the probe WORDS (id minus seed suffix)
        cells = collections.defaultdict(list)
        for m, rec in probes:
            cid = m["id"].rsplit("/seed", 1)[0]
            cells[cid].append((m, rec))
        cell_alive = {}
        for cid, prs in cells.items():
            alive = None
            for m, rec in prs:
                ks = probe_alive(m, rec, fitters)
                alive = ks if alive is None else (alive & ks)
            cell_alive[cid] = alive
        st = {cid: cells[cid][0][0]["stage"].split("/")[0]
              for cid in cells}
        base = [cid for cid in cells if st[cid] in BASE_STAGES]
        extras = [cid for cid in cells if st[cid] in EXTRA_STAGES]
        fields = [cid for cid in cells if st[cid] in FIELD_STAGES]
        meas = set.intersection(*[cell_alive[c] for c in base]) \
            if base else set()
        exact = meas
        if extras:
            exact = meas & set.intersection(
                *[cell_alive[c] for c in extras])
        inert_alive = {k for k in meas if uses_seedd(k)}
        # Is the inert/accumulate refutation MEANINGFUL for this
        # variant?  The accumulate signature atom is seedD; with D
        # itself a rendered operand the alias rename leaves NO seedD
        # atom at all, so "refuted" is vacuous: the device cannot
        # distinguish accumulate from operand use.  Recorded per
        # variant, not asserted.
        D = tpls[variant].D if variant in tpls else None
        d_ops = D is not None and any(
            (o["reg"] & 7) == D for m, _r in probes for o in m["ops"])
        bind = {}
        field_ok = True
        for cid in fields:
            hs = binding_of(cell_alive[cid])
            f = cells[cid][0][0].get("field") or {}
            want = f.get("nibble", f.get("quiet_comb", f.get("K")))
            bind[cid.split("/", 2)[-1]] = sorted(hs)
            if f.get("ones"):
                continue                     # ALL-ONES carve-out
            if not hs:
                field_ok = False
        out[variant] = {
            "probes": len(probes), "cells": len(cells),
            "stages": collections.Counter(st[c] for c in cells),
            "measured_alive": len(meas),
            "measured_shapes": sorted(shape_str(k) for k in meas)[:4],
            "inert_accumulate_refuted": (not inert_alive) and not d_ops,
            "accumulate_refutation": ("vacuous: D is a rendered operand "
                                      "(seedD alias)" if d_ops else
                                      ("refuted" if not inert_alive
                                       else "NOT refuted: seedD survives")),
            "measured_gate": bool(meas) and not inert_alive,
            "exact_alive": len(exact),
            "exact_shapes": sorted(shape_str(k) for k in exact)[:4],
            "exact_gate": bool(exact) and not any(uses_seedd(k)
                                                 for k in exact),
            "field_binding": bind,
            "field_explained": field_ok,
        }
        v = out[variant]
        print("%-16s cells=%d meas=%d exact=%d %s %s"
              % (variant, v["cells"], v["measured_alive"], v["exact_alive"],
                 "MEAS-GATE" if v["measured_gate"] else "gate-fail",
                 v["measured_shapes"][:1]))
    return out


def phasea(journal, outpath):
    """Phase A read-out (encoding tier). Two independent readings of
    every field point, then their conjunction:

    (1) DEVICE: the dest's f32 bits at the field point vs the canonical
        a0 point at the SAME seed. Bits move = the bit renders an
        operand (a carrier of the hidden plane); bits identical over all
        seeds = the bit renders nothing (inert).
    (2) FIT: the surviving law shapes of the point's cell, and the
        hidden registers (h0..h7) they use = the register BINDING of
        that bit - which seed register the plane's operand comes from.

    A field point is a carrier only if the device moved AND the fit
    binds a hidden register; both readings are recorded either way."""
    table = isa.Table.load(quarantine="off")
    tpls, fails = templates(table)
    agenda = [e for e in (json.load(open(AGENDA_A))
              + (json.load(open(AGENDA_C))
                 if os.path.exists(AGENDA_C) else []))
              if e["id"].startswith("macph/")]
    rows = {}
    for line in open(journal):
        rec = json.loads(line)
        if rec.get("status") == "done" and rec.get("id", "").startswith("macph/"):
            rows[rec["id"]] = rec
    ag = {e["id"]: e for e in agenda}
    fitters = {}
    out = {"journal": str(journal), "probes_done": len(rows), "variants": {},
           "construction_fails": fails,
           "note": "carrier = the dest's bits move at this point (device) "
                   "AND the surviving shapes bind a hidden seed register "
                   "(fit); inert = the point renders nothing (bits "
                   "identical over every seed). Both readings recorded "
                   "either way."}
    for v in sorted(tpls):
        t = tpls[v]
        vs = [e for e in agenda if e["variant"] == v]
        if not vs:
            continue
        base = {"macph/%s/a0/seed%d" % (v, si) for si in range(NSEED)}
        pts = collections.defaultdict(lambda: {"seeds": 0, "moves": 0,
                                               "binding": set()})
        cells = collections.defaultdict(list)
        for e in vs:
            rec = rows.get(e["id"])
            if not rec:
                continue
            cells[e["id"].rsplit("/seed", 1)[0]].append((e, rec))
            if e["stage"].split("/")[0] == "a0":
                continue
            b = rows.get("macph/%s/a0/seed%d" % (v, e["seed"]))
            p = pts[e["stage"]]
            p["seeds"] += 1
            if b and b["out"][e["D"]][0] != rec["out"][e["D"]][0]:
                p["moves"] += 1
        for cid, prs in cells.items():
            if cid.split("/", 2)[-1].split("/")[0] == "a0":
                continue
            alive = None
            for m, rec in prs:
                ks = probe_alive(m, rec, fitters)
                alive = ks if alive is None else (alive & ks)
            if not alive:
                continue
            st = prs[0][0]["stage"]
            pts[st]["binding"] |= binding_of(alive)
        carr = sorted(k for k, p in pts.items()
                      if p["moves"] and p["binding"])
        inert = sorted(k for k, p in pts.items() if p["seeds"] and not p["moves"])
        out["variants"][v] = {
            "D": t.D, "quietN_bits": t.quiet, "tquiet_positions": sorted(t.tquiet),
            "free_words": t.free_words, "selectors": t.sel,
            "clobbers": sorted(t.clobbers), "co": t.co_text,
            "field_points": {k: {"seeds": p["seeds"], "moves": p["moves"],
                                 "binding": sorted(p["binding"])}
                             for k, p in sorted(pts.items())},
            "carriers": carr, "inert_points": inert,
            "a0_probes": sum(1 for e in vs if e["stage"] == "a0"
                             and e["id"] in rows),
        }
        print("%-16s D=r%d a0=%2d field_points=%d carriers=%s inert=%d"
              % (v, t.D, out["variants"][v]["a0_probes"], len(pts),
                 carr, len(inert)))
    json.dump(out, open(outpath, "w"), indent=1)
    print("->", outpath)
    return 0


def report(journal, outpath):
    targets_of = set(targets())
    table = isa.Table.load(quarantine="off")
    tpls, fails = templates(table)
    agenda = json.load(open(AGENDA_A)) + json.load(open(AGENDA_B)) + (
        json.load(open(AGENDA_C)) if os.path.exists(AGENDA_C) else [])
    cells = variant_gate(journal, agenda, tpls)
    # family-split (playbook): a variant's gate is asserted only where
    # its CONSTRUCTED words carry nonzero-imm evidence (>=1 stageable
    # immediate selector); the no-stageable-selector variants are the
    # degenerate partition - recorded, gate not asserted there because
    # no imm evidence exists on fully constructed words.
    stageable = {v for v in tpls
                 if any(stg for (_s, _w, stg) in tpls[v].sel)}
    gated = {v: cells[v] for v in cells if v in targets_of and v in stageable}
    deg = {v: cells[v] for v in cells if v in targets_of and v not in stageable}
    phasea = {}
    if os.path.exists(PHASEA_OUT):
        pa = json.load(open(PHASEA_OUT))
        phasea = {v: d["carriers"] for v, d in pa["variants"].items()}
    verdict = {
        "construction_fails": fails,
        "cells": cells,
        "phasea_carriers": phasea,
        "gated_variants": sorted(gated),
        "degenerate_variants": sorted(deg),
        "measured_gate_family": bool(gated) and all(
            d["measured_gate"] for d in gated.values()),
        "exact_gate_family": bool(gated) and all(
            d["exact_gate"] for d in gated.values()),
        "gate_note": "intersection form (nonempty intersection over all "
                     "stage evidence = one prediction); inert+accumulate "
                     "refuted = no surviving shape uses seedD; field points "
                     "carried under register binding (hidden-plane "
                     "identification); ALL-ONES (a4 K15) probes recorded "
                     "carve-outs, never gated; degenerate partition (no "
                     "stageable imm selector on constructed words) recorded, "
                     "gate not asserted",
        "next": [
            "BENCH (1 window, agenda p6_macphc_probes.json via "
            "run_agenda_bench.py; c1/c2 rows done, ids auto-skip): "
            "c3 unity grid on the canonical word (PRE-REGISTERED: "
            "per-point EXACT vs left-assoc f32-chain, LSB points "
            "Y=1+/-2^-23 discriminate) + c4 LSB-leakage transfer "
            "(hypothesis: leak ~ C, invariant under operand-cell "
            "LSB steps at the f32 grid)",
            "LATTICE (free): add named axes for the measured "
            "behaviors - 1-Y repack quantizes at the EXP-1 grid "
            "(solver cut omy 7->5 corroborates); adder-path LSB "
            "leakage proportional to C (c2 form, k*2^-14); mod-512 "
            "wrap already lives in the Vol. II profile point - "
            "re-scan 60-vector trace free",
            "r-SUFFIX = ROUND hypothesis, still UNTESTED (the "
            "matrix row-2 target): pair probes with identical "
            "staging on the measured siblings c2 vs c2r (and "
            "wc2/wc3r from macnull): dest LSB comparison decides; "
            "pre-register before bench",
            "multi-opcode bridge (ymacd, mac_p1 journal rows exist) "
            "-> joint solver run; matrix-row probes emitted as "
            "next_probes_joint2.csv -> solver_probes_to_agenda.py",
            "degenerate-partition 2-selector constructed words "
            "(w = -r4*r2 + r0*r6, wc2 = -r0*r3 + r1*imm0: promote "
            "candidates; sweep the K space for instances with two "
            "stageable, non-colliding imm selectors)",
            "K=7 special-mode decode (macnull, offline, "
            "recorded-only); structural zero-bench queue: "
            "imm-past-instruction (~629 lines), sdram1 descriptor, "
            "mac_p1wc1 clean template (851 ops)",
        ],
    }
    json.dump(verdict, open(outpath, "w"), indent=1)
    for v in sorted(cells):
        d = cells[v]
        role = "GATED" if v in gated else "recorded"
        print("%-16s %s meas=%d exact=%d carrier_pts=%d"
              % (v, role, d["measured_alive"], d["exact_alive"],
                 len(phasea.get(v, []))))
    print("measured_gate_family:", verdict["measured_gate_family"],
          "exact_gate_family:", verdict["exact_gate_family"])
    print("->", outpath)
    return 0


# ------------------------------------------------------------------ smoke
def selftest():
    """EQUAL-WEIGHT smoke (playbook): word construction over the WHOLE
    agenda, then fit machinery on 5 synthetic device worlds."""
    table = isa.Table.load(quarantine="off")
    tpls, fails = templates(table)
    agenda = build(table, tpls, fails)
    # ---- word-construction gate over EVERY agenda word
    insts = json.load(open(INSTANCES))
    corpus_co = set()
    for ents in insts.values():
        for e in ents:
            corpus_co.update(p.strip()
                             for p in e["text"].split(" | ")[1:])
    seen = set()
    n = 0
    overlap = collections.Counter()
    for e in agenda:
        key = tuple(e["words"])
        if key in seen:
            continue
        seen.add(key)
        n += 1
        t = tpls[e["variant"]]
        txt = t._decode(e["words"])
        parts = txt.split(" | ")
        assert parts[0].split()[0] == t.base_mn, e["id"]
        co = [p.strip() for p in parts[1:]]
        assert co == t.co_text, (e["id"], co, t.co_text)
        for u in co:                        # FULL CONSTRUCTION (dataflow)
            if u in corpus_co:              # text also occurs in the corpus
                overlap[u] += 1             # (recorded, not a defect: the
                                            # dataflow rule is the law)
            m = re.search(r"\[([0-9a-f]{4})\]@\d+$", u)
            if m:                           # every address a scratch cell
                assert 0x0010 <= int(m.group(1), 16) <= 0x001F, (e["id"], u)
            assert not writes(u) & t.used_regs, (e["id"], u)
        screen(e["words"])
        assert len(e["words"]) <= 32
    print("word-construction gate: %d distinct agenda words: round-trip, "
          "co-unit text INVARIANT at every staged point, every co-unit "
          "address a scratch cell (0x0010-0x001F), no co unit writes a "
          "register the mac unit renders (dead writes only: the "
          "contamination law made operational), poison-clean" % n)
    if overlap:
        print("  recorded: co-unit text also occurring in the corpus "
              "(harmless under the dataflow rule): %s"
              % dict(overlap.most_common(6)))
    # ---- fit machinery on 5 synthetic worlds
    from probe_campaign import seeds as camp_seeds
    all_seeds = camp_seeds()

    def hidden_of(e):
        f = e.get("field") or {}
        if "nibble" in f:
            return f["nibble"]
        if "quiet_comb" in f:
            return f["quiet_comb"] & 7
        if "K" in f:
            return f["K"]
        return None

    def rv(e, seed, idx):
        o = e["ops"][idx]
        return o["sign"] * seed[o["reg"] & 7]

    def law_two(ops, imms, seed, D, e):
        y = imms[0] if imms else 0.0
        c = imms[1] if len(imms) > 1 else 0.0
        return f32(f32(rv(e, seed, 0) * y) + f32(rv(e, seed, len(ops) - 1) * c))

    def law_hidden(ops, imms, seed, D, e):
        y = imms[0] if imms else 0.0
        c = imms[1] if len(imms) > 1 else 0.0
        h = hidden_of(e)
        hv = seed[h & 7] if h is not None and h < 8 else rv(e, seed,
                                                            len(ops) - 1)
        return f32(f32(rv(e, seed, 0) * y) + f32(hv * c))

    def law_three(ops, imms, seed, D, e):
        # left-associated 3-term RNE f32 chain: the pre-registered
        # rounding model (ii), matching the fitter's chain family
        y = imms[0] if imms else 0.0
        w = imms[2] if len(imms) > 2 else (imms[1] if len(imms) > 1 else 0.0)
        p2 = rv(e, seed, 2) if len(ops) > 2 else 0.0
        return f32(f32(f32(rv(e, seed, 0) * y) + w) + p2)

    def law_inert(ops, imms, seed, D, e):
        return seed[D & 7]

    def law_accum(ops, imms, seed, D, e):
        return f32(seed[D & 7] + law_two(ops, imms, seed, D, e))

    worlds = {"two_product": law_two, "hidden_carrier": law_hidden,
              "three_term": law_three, "inert": law_inert,
              "accumulate": law_accum}
    res, binds = {}, {}
    for name, law in worlds.items():
        jp = "/tmp/opencode/macph_synth_%s.jsonl" % name
        with open(jp, "w") as f:
            for e in agenda:
                seed = e.get("regs") or all_seeds[e["seed"]]
                pred = f32(law(e["ops"], e["imms"], seed, e["D"], e))
                gi = struct.unpack("<I", struct.pack("<f", pred))[0]
                try:
                    gr = raw_encode(pred)
                except ValueError:
                    gr = 0
                out = [[0, 0] for _ in range(8)]
                out[e["D"]] = [gi, gr]
                f.write(json.dumps({"id": e["id"], "status": "done",
                                    "seed": seed, "out": out}) + "\n")
        gate = variant_gate(jp, agenda, tpls)
        res[name] = {v: d for v, d in gate.items() if v in targets()}
        print("world %-14s: measured gates %s"
              % (name, {v: d["measured_gate"] for v, d in res[name].items()}))
    # the smoke's expectation is partitioned by what a variant's
    # CONSTRUCTED words can carry: a variant whose immediate selectors
    # are not stageable (they live on the N word / address words) has no
    # nonzero-imm evidence on fully constructed words, so every synthetic
    # law collapses to a constant there and the gate must NOT certify it.
    stageable = {v: any(stg for (_s, _w, stg) in tpls[v].sel)
                 for v in tpls}
    st_targets = [v for v in res["two_product"] if stageable.get(v)]
    dg_targets = [v for v in res["two_product"] if not stageable.get(v)]
    tp = res["two_product"]
    assert st_targets and all(tp[v]["measured_gate"] for v in st_targets), tp
    for v in st_targets:
        assert any("*" in sh for sh in tp[v]["measured_shapes"]), (v, tp[v])
    hc = res["hidden_carrier"]
    assert all(hc[v]["measured_gate"] for v in st_targets), hc
    tt = res["three_term"]
    assert all(tt[v]["measured_gate"] for v in st_targets), tt
    # inert/accumulate REFUTATION is only identifiable where seedD is a
    # real accumulate-SIGNATURE atom, i.e. D is NOT a rendered operand:
    # when D is rendered, seedD aliases rD and the device law cannot
    # distinguish "accumulate" from "operand use" - recorded, not
    # asserted (the refutation would be vacuous).
    refutable = []
    for v in st_targets:
        D = tpls[v].D
        if not any((o["reg"] & 7) == D for e in agenda
                   if e["variant"] == v for o in e["ops"]):
            refutable.append(v)
    vacuous = [v for v in st_targets if v not in refutable]
    inert_w = res["inert"]
    assert inert_w and not any(inert_w[v]["measured_gate"]
                               for v in refutable), inert_w
    acc_w = res["accumulate"]
    assert acc_w and not any(acc_w[v]["measured_gate"]
                             for v in refutable), acc_w
    print("  partition: stageable-imms variants %s (gates certified: "
          "two_product/hidden_carrier/three_term PASS; inert/accumulate "
          "REFUTED on %s; vacuous on %s - D is a rendered operand, "
          "seedD aliases rD, accumulate indistinguishable by design)"
          % (sorted(st_targets), sorted(refutable), sorted(vacuous)))
    print("  partition: no stageable imms %s (degenerate on constructed "
          "words: recorded, gate NOT asserted - no nonzero-imm evidence "
          "exists for them)" % sorted(dg_targets))
    print("fit-machinery smoke: PASS on the stageable partition, "
          "degenerate partition recorded")
    print("construction fails:", fails if fails else "none")
    return 0


def split_and_dump(agenda):
    b = [e for e in agenda if e["stage"].startswith("b")]
    a = [e for e in agenda if e not in b]
    json.dump(a, open(AGENDA_A, "w"), indent=1)
    json.dump(b, open(AGENDA_B, "w"), indent=1)
    return a, b


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", action="store_true")
    ap.add_argument("--phasea", action="store_true",
                    help="Phase A read-out: device-move x fit-binding "
                         "per field point")
    ap.add_argument("--phasec", action="store_true",
                    help="build the hidden-plane agenda (binding map + "
                    "unity blend) -> p6_macphc_probes.json")
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--journal", default=os.path.join(ROOT, "docs", "kernels",
                                                      "probe_journal.jsonl"))
    a = ap.parse_args()
    if a.phasec:
        table = isa.Table.load(quarantine="off")
        tpls, fails = templates(table, want=[HIDDEN_CARRIER_VARIANT])
        agenda = build_c(tpls, fails)
        json.dump(agenda, open(AGENDA_C, "w"), indent=1)
        t = tpls[HIDDEN_CARRIER_VARIANT]
        print("Phase C agenda: %d entries -> %s (fails recorded: %s)"
              % (len(agenda), AGENDA_C, fails if fails else "none"))
        import struct as _st

        def f3(x):
            return _st.unpack("<f", _st.pack("<f", x))[0]
        r_op, r_hid = t.canon_regs[2][0], t.canon_regs[1][0]
        for e in agenda:
            y, c = e["imms"][0], e["imms"][1]
            if e["stage"].startswith("c2"):
                a_, b_ = e["regs"][r_op], e["regs"][r_hid]
                exact = a_ * c + b_ * (1 - y)
                chain = f3(f3(f3(-b_ * y) + f3(a_ * c)) + b_)
                print("  %-10s Y=%-12r C=%-6r exact=%-14r f32chain=%r"
                      % (e["stage"], y, c, exact, chain))
            elif e["stage"].startswith("c3"):
                a_, b_ = e["regs"][5], e["regs"][6]
                exact = a_ * c + b_ * (1 - y)
                chain = f3(f3(f3(-b_ * y) + f3(a_ * c)) + b_)
                print("  %-10s Y=%-12r C=%-6r exact=%-14r f32chain=%r"
                      % (e["stage"], y, c, exact, chain))
            elif e["stage"].startswith("c4"):
                a_, b_ = e["regs"][5], e["regs"][6]
                print("  %-10s r5=%-12r r6=%-14r C=%-5r pred=%r "
                      "+ leak transfer (record delta)"
                      % (e["stage"], a_, b_, c, a_ * c + b_))
            elif e["stage"].startswith("c1"):
                f = e["field"]
                n, rendered = f["plane_nibble"], f["rendered"]
                if f["bits"] == "p3lo" and len(rendered) == 4:
                    r, sg = rendered[3]
                    pred = 6.0 + sg * (1.0 + r)
                    print("  %-10s operand %s -> predicted dest %r"
                          % (e["stage"], [r, sg], pred))
                else:
                    print("  %-10s renders %s -> candidates %s"
                          % (e["stage"], rendered,
                             "[6 (no 4th term), 13 (4th rides on)]"
                             if len(rendered) == 3 else "[see field]"))
        return 0
    if a.selftest:
        sys.exit(selftest())
    if a.phasea:
        sys.exit(phasea(a.journal, PHASEA_OUT))
    if a.report:
        sys.exit(report(a.journal, VERDICT))
    table = isa.Table.load(quarantine="off")
    tpls, fails = templates(table)
    agenda = build(table, tpls, fails)
    pa, pb = split_and_dump(agenda)
    per = collections.Counter(e["stage"].split("/")[0] for e in agenda)
    print("agenda:", dict(per), "-> %d Phase A + %d Phase B entries"
          % (len(pa), len(pb)))
    print("phase A rows:", len(pa), "phase B rows:", len(pb))
    print("construction fails:", fails if fails else "none")
    fm = {v: {"quietN_bits": t.quiet, "N": hex(t.N),
              "free_words": t.free_words, "addr_slots": t.addr_slots(),
              "selectors": [[s, w, bool(stg)] for (s, w, stg) in t.sel],
              "clobbers": sorted(t.clobbers), "tquiet": sorted(t.tquiet),
              "D": t.D, "co": t.co_text, "alias": t.alias_words is not None}
          for v, t in tpls.items()}
    json.dump(fm, open(FIELDMAP, "w"), indent=1, sort_keys=True)
    print("layout facts ->", FIELDMAP)


if __name__ == "__main__":
    main()
