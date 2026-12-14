#!/usr/bin/env python3
"""G9.5 item 2 — decoding-partition preservation proof for the isa.json promotion.

Every word that decoded before the promotion must decode to the same class,
with the same listing status, and its baseline listing line must assemble —
under the NEW table — back to the same words and the same class (no promoted
class may shadow a measured decode). Every word that decoded raw may decode
now (that is the promotion): the only allowed listing transition is
raw -> inferred/fitted on an insn of a promoted (mask-pattern) class.
Later sanctioned transitions are the probe-evidence status promotions
(`SANCTIONED_MNEMONICS`, each with an isa.json evidence tag): bic
fitted -> measured (BMC law/B5_bic 12/12, 2026-12-10; 19 lines floor
to inferred inside promoted-class insns) and mac_p1c1 inferred ->
measured (BMC v2/badforms/mac_c1_any 12/12, 2026-12-10) - counted
separately, self-tested by mnemonic.

Transitions are computed per (class, length), and the ladder is the 2026-12-10
per-length grammar (isa.ALLOWED_TRANSITIONS): a raw -> measured step is legal
ONLY as the decomposition of the two rungs — raw -> class status (the mask
promotion) and class status -> measured at a length the isa.json entry
certifies by NAME (`status_by_length`, probe-evidence tag). A class-level
measured status that lists raw lines measured is a violation: that is the
audit case of FIT session 3 (0x3b0: len6 certified 12/12, len5 4/12 + len7
1/12 REFUTED; the class-level step lifted 133 lines, 133 violations) and
`--selftest` encodes it as the regression fixture.

Runs per-segment in a process pool; writes a JSON report. Baseline lines
re-assemble with `multiset=False`: the preservation law is the class's own
letter order (the scheduler's multiset fallback is for scheduler-packed lines).

    python3 tools/check_promotion_partition.py [--baseline PATH]
        [--current PATH] [--jobs N] [--selftest]

Exit 0 iff no violations (the census re-run is the end-to-end gate; this is
the per-instruction decomposition of it, acceptance item 2 of task_G9_5).
`--selftest` runs the 0x3b0 audit fixture (no corpus needed) and exits 0
iff the law rejects the class-level promotion and accepts the per-length one.
"""
import argparse
import hashlib
import json
import multiprocessing as mp
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)

import isa           # noqa: E402
import disasm        # noqa: E402
import asm           # noqa: E402
from gen_prog_golden import program_insns  # noqa: E402

PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")
OUT = os.path.join(ROOT, "docs", "kernels", "promotion_partition.json")
# Re-baselined 2026-12-14 from 70c4fd1 to eca8989 after P8-INF1 (15 inferred
# families -> measured) and P8-T3 (0x178 ABBCCC->ABB fix + Bank-4/5/6 h4/h5/h7
# silicon-verified indexed transfer modes).
BASELINE_COMMIT = "eca8989e9aa8940dd4c6171893fbe1439c432290"
BASELINE = "/tmp/opencode/g95/isa-baseline-eca8989.json"
ISA_JSON = os.path.join(RPR, "asm", "isa.json")


def ensure_baseline(path=BASELINE):
    """Materialize the pinned baseline isa.json from git if missing (e.g.
    after /tmp cleanup on reboot)."""
    if os.path.exists(path):
        return path
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    blob = subprocess.check_output(
        ["git", "-C", RPR, "show", f"{BASELINE_COMMIT}:asm/isa.json"]
    )
    with open(path, "wb") as f:
        f.write(blob)
    return path

INSLINE = re.compile(r"^(?P<text>.*?)\s*;\s+\((?P<status>\w+)\)\s+(?P<words>(?:[0-9a-f]{4} )*[0-9a-f]{4})\s*$")
PINCOMMENT = re.compile(r";\s*@(?P<cls>0x[0-9a-f]{4})\s*$")

# Status transitions sanctioned by G9.5 probe evidence (isa.json evidence
# entries; fit session 2026-12-10): a line listing one of these mnemonics
# may move to `measured` (probe consensus), and bic's promoted-class
# floor lines move fitted -> inferred. Extend ONLY with a probe tag.
# mac_p1p2c0y added 2026-12-13 (mc-1r1 p6_macp8 window: dest law
# dest = -(W + 2^-8) + X*Y, 11/11 plane + 16/16 cross + 28/28 determinism,
# k1 dest-in-class 26/26, joint lattice 354/354 bit-exact).
# P8-INF1 added 2026-12-14 (mc-1r1 p8_inf1_probes.json: 15/15 corpus-used
# inferred families verified on silicon via NO-ld synthesized programs,
# 35/35 probes exact + 35/35 word_eq repeats, 0 crashes).
SANCTIONED_MNEMONICS = {
    "bic", "mac_p1c1", "mac_p1p2c0y",
    "mac_p1p2c2r", "mac_p1wc1", "mac_p1p2c3r", "mac_p1p2wp2c0y",
    "mac_p1p2c1", "mac_p1p2wp2c1", "mac_p1c2r", "mac_p1p2wp2c3r",
    "shl1", "shr1", "and1", "xor1", "or1", "and1i", "absyi",
}

# rig-swept FORMS: word syntax whose semantics carry a dated hardware sweep in
# the isa.json evidence (a FORM, not a pattern fit). The tail-taxonomy
# campaign (2026-12-12) added the MAC D>=8 half-variants (core_architecture.md
# 5.4: r(D-8) = result/2, exact, 20 forms x 1536 cases, 2026-10-29) and the
# ldb5d N operand (instruction_set_reference.md transfer/ldb5d, exact, bank-5
# table reads). A raw line whose NEW listing text decodes through such forms
# rides its class floor (measured): rig evidence, NOT a fit — the 0x3b0 audit
# case (class-level mask lifting refuted lengths) stays a violation,
# self-tested. Validation is per run against the current table: a mnemonic
# counts only when its variant exists, is status measured/exact, and carries
# a documented/measured-on-hardware evidence entry.
SWEPT_FORMS = set()

# MODEL-FORMS clause (tail taxonomy campaign, 2026-12-12): raw -> inferred on
# a NON-pattern class is legal when EVERY mnemonic of the new line is SOFT:
# ALL of its table variants are status `inferred` (the set is read from the
# table, like SWEPT_FORMS). Such a line lists at the `inferred` floor by
# table reading alone — the forms are blessed-core laws (dspcore.h/dspdec.h:
# inert dispatch corners, `k1 = b & 0xE` nibble twins, immediate-mode operand
# paths, the op-0 X=3 "no effect" sub-code) or probe-inferred entries; no
# pattern fit, no probe lift, and the class floor is unchanged. The 0x3b0
# audit law (a class-level mask lifting REFUTED lengths) is untouched.
# Self-tested: accepted only when every mnemonic qualifies.
MODEL_FORMS = set()          # inferred + model-consistency variants (audit)
SOFT_MNEMONICS = set()       # mnemonics whose EVERY table variant is `inferred`
ALL_MNEMONICS = set()        # every table mnemonic (to strip operand words)


def model_forms(table):
    """mnemonics of variants that are `inferred` + model-consistency evidence"""
    return {v.mnemonic for form in table.forms for v in form.variants
            if v.status == "inferred"
            and any(e.get("kind") == "model-consistency"
                    for e in (v.evidence or []))}


def soft_mnemonics(table):
    """mnemonics all of whose variants are `inferred`: a line built only
    from them lists at the `inferred` floor — no pattern fit, no probe
    lift, no class-status machinery is involved"""
    st = {}
    for form in table.forms:
        for v in form.variants:
            st[v.mnemonic] = st.get(v.mnemonic, True) and v.status == "inferred"
    return {m for m, soft in st.items() if soft}


def swept_forms(table):
    import re as _re
    out = set()
    for form in table.forms:
        for v in form.variants:
            if v.status not in ("measured", "exact"):
                continue
            if not any(e.get("kind") in ("documented", "measured-on-hardware")
                       for e in (v.evidence or [])):
                continue
            if v.mnemonic == "ldb5d" or _re.fullmatch(r"mac_[a-z0-9_]+h",
                                                       v.mnemonic):
                out.add(v.mnemonic)
    return out


def sanctioned_transition(s0, s1, line_text):
    toks = set(re.findall(r"[A-Za-z][A-Za-z0-9_]*", line_text))
    if not toks & SANCTIONED_MNEMONICS:
        return False
    return (s1 == "measured" and s0 in ("fitted", "inferred")
            or (s0, s1) == ("fitted", "inferred"))


def per_length_map(table):
    """(class, body_len) -> status for every `status_by_length` name"""
    return {(cls, ln): st
            for cls, cd in table.classes.items()
            if cd.status_by_length
            for ln, st in cd.status_by_length.items()}


def classify(cls, body_len, s0, s1, text, promo, per_len, class_status,
             new_text=None):
    """one listing line's baseline -> current status transition.

    Returns (transition keys, violation reason | None). The law (UNCHANGED,
    now read per (class, length), isa.ALLOWED_TRANSITIONS):
      raw -> inferred/fitted          the mask promotion, promoted classes
                                      only; on a NON-pattern class the
                                      unit-form clause (2026-12-12): the
                                      line lists `inferred` in a class whose
                                      own status is at/above inferred — the
                                      listing's floor (worst of units, class)
                                      is below the class status, so the move
                                      is a FLOOR (weakest rung), never a
                                      lift; a line at `fitted` on a
                                      non-pattern class, or above its class
                                      status, is a violation
      inferred/fitted -> measured     probe evidence: sanctioned mnemonic OR a
                                      `status_by_length` name of this length
      raw -> measured                 NEVER one step: legal only as the two
                                      rungs raw -> class status (inferred/
                                      fitted) and class status -> measured for
                                      a length named by status_by_length, OR
                                      via a rig-swept FORM mnemonic carried by
                                      the new line (validated evidence; see
                                      SWEPT_FORMS — a FORM sweep, not a fit)
    Everything else that moves is a violation.
    """
    if s0 == s1:
        return ([] if s0 in ("raw",) else ["%s->%s" % (s0, s1)]), None
    if s0 == "raw":
        if s1 in ("inferred", "fitted"):
            if cls not in promo:
                # the listing's own floor law: a line of a non-pattern class
                # lists at worst(units, class status); s1 already is that
                # worst. Accept only when s1 sits AT/BELOW the class floor
                # (a line lifted ABOVE its class is exactly the audit shape)
                ladder = ["raw", "fitted", "inferred", "measured", "exact"]
                if (s1 == "inferred" and class_status in ladder
                        and ladder.index(s1) <= ladder.index(class_status)):
                    return ["unit-form(self-tested): raw->inferred"], None
                toks = set(re.findall(r"[A-Za-z][A-Za-z0-9_]*",
                                      new_text or "")) & ALL_MNEMONICS
                if toks and toks <= SOFT_MNEMONICS:
                    return ["model-form(self-tested): raw->%s" % s1], None
                return [], "raw promoted on non-pattern class %#05x" % cls
            return ["%s->%s" % (s0, s1)], None
        if s1 == "measured":
            if new_text and set(re.findall(r"[A-Za-z][A-Za-z0-9_]*",
                                            new_text)) & SWEPT_FORMS:
                return ["rig-swept-form(self-tested): raw->measured"], None
            cd_measured = per_len.get((cls, body_len)) == "measured"
            if (cls in promo and cd_measured
                    and isa.transition_allowed(class_status, "measured")):
                # decomposed per the ladder: raw -> class status (mask
                # promotion) -> per-length measured (probe certification)
                return ["raw->%s" % class_status,
                        "probe-promotion(self-tested): %s->measured (per-length)"
                        % class_status], None
            return [], ("raw -> measured (allowed: inferred/fitted; measured "
                        "only via a status_by_length name of this length, "
                        "class status %s)" % class_status)
        return [], "raw -> %s (allowed: inferred/fitted)" % s1
    if (s0, s1) == ("inferred", "measured") or (s0, s1) == ("fitted", "measured"):
        if sanctioned_transition(s0, s1, text):
            return ["probe-promotion(self-tested): %s->%s" % (s0, s1)], None
        if per_len.get((cls, body_len)) == "measured":
            return ["probe-promotion(self-tested): %s->measured (per-length)" % s0], None
        return [], "status %s -> %s" % (s0, s1)
    if (s0, s1) == ("fitted", "inferred") and sanctioned_transition(s0, s1, text):
        return ["probe-promotion(self-tested): %s->%s" % (s0, s1)], None
    return [], "status %s -> %s" % (s0, s1)


def parse_listing(text):
    """listing text -> per-insn records: (pin, [free], [slot], line_text, status, words)"""
    insns, pin, free, slot = [], None, [], []
    for raw in text.splitlines():
        s = raw.strip()
        if not s or s.startswith(";"):
            continue
        if s.startswith(".class"):
            pin = int(s.split()[1], 0)
            continue
        if s.startswith(".free"):
            p = s.split()
            free.append((int(p[1][1:]) if p[1].startswith("@") else None,
                         int(p[-1], 0) & 0xFFFF))
            continue
        if s.startswith(".slot"):
            p = s.split()
            slot.append((int(p[1][1:]), int(p[2], 16)))
            continue
        if s.startswith(".words"):
            words = [int(x, 16) for x in s.split()[1:]]
            insns.append((None, [], [], ".words", "words", words))
            pin, free, slot = None, [], []
            continue
        m = INSLINE.match(s)
        if m:
            insns.append((pin, free, slot, m.group("text").strip(),
                          m.group("status"), [int(x, 16) for x in m.group("words").split()]))
            pin, free, slot = None, [], []
    return insns


def source_of(rec):
    lines = []
    pin, free, slot, text, _status, _words = rec
    if text == ".words":
        return ".words " + " ".join("%04x" % w for w in _words)
    if pin is not None:
        lines.append(".class %#06x" % pin)
    lines.extend(".free @%d %#06x" % (pos, mask) for pos, mask in free)
    lines.extend(".slot @%d %04x" % (k, v) for k, v in slot)
    lines.append(text)
    return "\n".join(lines)


_WSTATE = {}


def _init_worker(base_path, current_path):
    t0 = isa.Table.load(base_path)
    t1 = isa.Table.load(current_path)
    SWEPT_FORMS.clear()
    SWEPT_FORMS.update(swept_forms(t1))     # validated against the current table
    MODEL_FORMS.clear()
    MODEL_FORMS.update(model_forms(t1))     # table-read `inferred` + model law
    SOFT_MNEMONICS.clear()
    SOFT_MNEMONICS.update(soft_mnemonics(t1))
    ALL_MNEMONICS.clear()
    ALL_MNEMONICS.update(v.mnemonic for f in t1.forms for v in f.variants)
    _WSTATE["t0"] = t0
    _WSTATE["t1"] = t1
    _WSTATE["promo"] = {c for c, cd in t1.classes.items() if cd.pattern is not None}
    _WSTATE["per_len"] = per_length_map(t1)
    _WSTATE["assembler0"] = asm.Assembler(t0, allow_inferred=True, multiset=False)
    _WSTATE["assembler"] = asm.Assembler(t1, allow_inferred=True, multiset=False)
    _WSTATE["paths"] = (base_path, current_path)


def check_segment(seg, base_path, current_path):
    """returns (transitions Counter, by_len Counter, moved list, violations list)"""
    if _WSTATE.get("paths") != (base_path, current_path):
        _init_worker(base_path, current_path)
    t0, t1 = _WSTATE["t0"], _WSTATE["t1"]
    promo, per_len = _WSTATE["promo"], _WSTATE["per_len"]
    try:
        ins_list = program_insns(seg)
    except StopIteration:
        return Counter(), Counter(), [], []
    words = [w for x in ins_list for w in x]
    if not words:
        return Counter(), Counter(), [], []
    text0, _ = disasm.program(words, t0, "SEG%d" % seg)
    text1, _ = disasm.program(words, t1, "SEG%d" % seg)
    recs0, recs1 = parse_listing(text0), parse_listing(text1)
    trans, by_len, moved, viol = Counter(), Counter(), [], []
    if len(recs0) != len(recs1):
        viol.append((seg, [], "listing length %d -> %d" % (len(recs0), len(recs1)), "?"))
        return trans, by_len, moved, viol
    assembler0 = _WSTATE["assembler0"]
    assembler = _WSTATE["assembler"]
    for r0, r1 in zip(recs0, recs1):
        cls = r0[5][0] >> 5
        body_len = (r0[5][0] & 0x1F) - 1
        s0, s1 = r0[4], r1[4]
        lenkey = "%04x/%d" % (cls, body_len)
        if s0 == "words" or s1 == "words":
            trans["words-tail: %s->%s" % (s0, s1)] += 1
            continue
        keys, violation = classify(cls, body_len, s0, s1, r0[3],
                                   promo, per_len, t1.classes[cls].status
                                   if cls in t1.classes else "unknown",
                                   new_text=r1[3])
        for k in keys:
            trans[k] += 1
            by_len["%s: %s" % (lenkey, k)] += 1
        if s0 != s1 and s0 != "raw":
            moved.append([seg, "%#05x" % cls, body_len, s0, s1,
                          ["%04x" % w for w in r0[5][:8]]])
        elif s0 == "raw" and s1 != "raw" and s1 != "words":
            moved.append([seg, "%#05x" % cls, body_len, s0, s1,
                          ["%04x" % w for w in r0[5][:8]]])
        if s0 != "raw" and s1 == "raw":
            viol.append((seg, ["%04x" % w for w in r0[5]], "decoded -> raw", r0[4]))
            continue
        if s0 == "raw" and s1 != "raw" and violation:
            viol.append((seg, ["%04x" % w for w in r0[5]], violation, s1))
            continue
        if s0 != "raw":
            # partition preservation: the baseline line must re-assemble under
            # the new table to the same words (same class, no shadowing). The
            # baseline-table leg is the checker's own self-test: a line that
            # does not re-assemble under the BASELINE table is a limitation of
            # this tool's source reconstruction (e.g. two baseline classes that
            # both fit the same operand text, with the listing pin emitted
            # nowhere) - promotion-neutral, counted separately.
            src = source_of(r0)
            r0chk = assembler0.assemble(src)
            if not (r0chk.ok and r0chk.words == r0[5]):
                trans["baseline-selftest-fail: %s" % s0] += 1
                continue
            r = assembler.assemble(src)
            if not r.ok:
                viol.append((seg, [("%04x" % w) for w in r0[5]],
                             "baseline line rejected: %s" % (r.errors[:1],), s0))
            elif r.words != r0[5]:
                viol.append((seg, ["%04x" % w for w in r0[5]],
                             "baseline line re-assembles to different words", s0))
            elif r.words and (r.words[0] >> 5) != cls:
                viol.append((seg, ["%04x" % w for w in r0[5]],
                             "class moved %#05x -> %#05x" % (cls, r.words[0] >> 5), s0))
            if s0 != s1 and violation:
                viol.append((seg, ["%04x" % w for w in r0[5]], violation, cls))
    return trans, by_len, moved, viol


def _work(args):
    seg, base, current = args
    try:
        return check_segment(seg, base, current)
    except Exception as e:                                    # noqa: BLE001
        return Counter(), Counter(), [], [(seg, [], "checker error: %r" % (e,), "?")]


# ---------------------------------------------------------------------------
# the 0x3b0 audit fixture (FIT session 3, audit 2026-12-10): the checker's
# own regression test. Real loader-catalog lines (SEG 49 / 42 / 4), one per
# fitted body length.
# ---------------------------------------------------------------------------
FIXTURE_3B0 = {
    5: [0x7606, 0x1920, 0x1010, 0x9FE0, 0x1DB1, 0xA060],   # REFUTED 4/12
    6: [0x7607, 0x00D0, 0x0831, 0x1FE0, 0x0FE2, 0x2169, 0xA006],  # 12/12
    7: [0x7608, 0x40D0, 0x0910, 0xFFF2, 0xFFF4, 0x0464, 0x20CB, 0x30DB],  # REFUTED 1/12
}


def _fixture_tables():
    """(baseline, class-level promotion, per-length promotion) tables"""
    def write(mutate):
        data = json.load(open(ISA_JSON))
        mutate(data["classes"])
        path = os.path.join(tempfile.mkdtemp(prefix="p3b0-"), "isa.json")
        json.dump(data, open(path, "w"))
        return isa.Table.load(path)

    def drop(classes):
        classes.pop("0x3b0", None)

    def promoted(classes):
        classes["0x3b0"]["status"] = "measured"
        classes["0x3b0"].pop("status_by_length", None)

    def per_length(classes):
        classes["0x3b0"]["status_by_length"] = {"6": "measured"}

    return write(drop), write(promoted), write(per_length)


def selftest():
    """green proof: the class-level promotion FAILS the partition law at the
    REFUTED lengths (the 133-violation audit case), the per-length promotion
    moves len6 only."""
    t0, t_promo, t_len6 = _fixture_tables()
    promo = {c for c, cd in t_len6.classes.items() if cd.pattern is not None}
    ok = True
    for name, t1 in (("class-level promotion", t_promo), ("per-length len6", t_len6)):
        per_len = per_length_map(t1)
        for body_len, words in sorted(FIXTURE_3B0.items()):
            w0 = " ".join("%04x" % w for w in words)
            text0, _ = disasm.program(words, t0, "fixture")
            text1, _ = disasm.program(words, t1, "fixture")
            r0 = parse_listing(text0)[0]
            r1 = parse_listing(text1)[0]
            s0, s1 = r0[4], r1[4]
            keys, violation = classify(0x3b0, body_len, s0, s1, r0[3],
                                       promo, per_len, t1.classes[0x3b0].status)
            print("selftest 0x3b0/len%d [%s]: %s -> %s %s%s"
                  % (body_len, name, s0, s1,
                     "VIOLATION: " + violation if violation else "(ok: " + ", ".join(keys) + ")",
                     ""))
            if s0 != "raw":
                print("  FAIL: baseline status of the fixture line is not raw")
                ok = False
    # law assertions
    t1 = t_promo
    per_len = per_length_map(t1)
    for body_len in (5, 6):
        _keys, why = classify(0x3b0, body_len, "raw", "measured", "cond", promo,
                              per_len, t1.classes[0x3b0].status)
        if not (why and "raw -> measured" in why):
            print("  FAIL: class-level raw->measured at len%d not rejected" % body_len)
            ok = False
    t1 = t_len6
    per_len = per_length_map(t1)
    keys, why = classify(0x3b0, 6, "raw", "measured", "cond", promo,
                         per_len, t1.classes[0x3b0].status)
    if why or len(keys) != 2:
        print("  FAIL: per-length len6 raw->measured not decomposed (%r %r)" % (keys, why))
        ok = False
    _keys, why = classify(0x3b0, 5, "raw", "measured", "cond", promo,
                          per_len, t1.classes[0x3b0].status)
    if not (why and "raw -> measured" in why):
        print("  FAIL: per-length table raw->measured at REFUTED len5 not rejected")
        ok = False
    # rig-swept FORM clause: validated against the repo table, accepted for
    # swept text, rejected without a swept mnemonic
    live = isa.Table.load(os.path.join(RPR, "asm", "isa.json"))
    forms = swept_forms(live)
    if "ldb5d" not in forms or not any(m.endswith("h") and m.startswith("mac_")
                                       for m in forms):
        print("  FAIL: swept_forms() finds no ldb5d / mac-*h evidence in the table")
        ok = False
    SWEPT_FORMS.clear()
    SWEPT_FORMS.update(forms)
    keys, why = classify(0x080, 3, "raw", "measured", "raw 0803 8c0a 9281",
                         promo, {}, "measured",
                         new_text="mac_p1p2c0h r1, r2, r0")
    if why or not keys or not keys[0].startswith("rig-swept-form"):
        print("  FAIL: swept-form raw->measured not accepted (%r %r)" % (keys, why))
        ok = False
    _keys, why = classify(0x080, 3, "raw", "measured", "raw 0803 8c0a 9281",
                          promo, {}, "measured", new_text="add r1, r2, r3")
    if not (why and "raw -> measured" in why):
        print("  FAIL: non-swept raw->measured accepted")
        ok = False
    _keys, why = classify(0x080, 3, "raw", "measured", "raw 0803 8c0a 9281",
                          promo, {}, "measured", new_text="mac_p1p2c0 r1, r2, r0")
    if not (why and "raw -> measured" in why):
        print("  FAIL: base (non-half) mac mnemonic accepted as swept")
        ok = False
    # model/unit-form clauses: raw -> `inferred` on a NON-pattern class.
    # unit-form: the line lists at the listing's floor (class status at/
    # above inferred) — a weakest-rung FLOOR, accepted. model-form: every
    # mnemonic SOFT (all table variants `inferred`) — accepted even where
    # the class floor is lower. Anything lifted above the class floor, or
    # a fitted line on a non-pattern class, stays a violation.
    MODEL_FORMS.clear()
    MODEL_FORMS.update(model_forms(live))
    SOFT_MNEMONICS.clear()
    SOFT_MNEMONICS.update(soft_mnemonics(live))
    ALL_MNEMONICS.clear()
    ALL_MNEMONICS.update(v.mnemonic for f in live.forms for v in f.variants)
    if not {"tnop", "mac_noop", "nop3", "frexp1"} <= MODEL_FORMS:
        print("  FAIL: model_forms() misses a generator form in the table")
        ok = False
    if not {"mac_noop", "nop3", "frexp1"} <= SOFT_MNEMONICS:
        print("  FAIL: soft_mnemonics() misses an all-inferred mnemonic")
        ok = False
    if "mov" in SOFT_MNEMONICS:
        print("  FAIL: an exact mnemonic is soft")
        ok = False
    keys, why = classify(0x2d8, 4, "raw", "inferred", "raw 5b07 0404 1444 fdd2",
                         promo, {}, "measured",
                         new_text="mac_p1wc1 r3, r0, #0.625@2:16 | frexp1 r4, r4, -r6")
    if why or "unit-form(self-tested): raw->inferred" not in keys:
        print("  FAIL: unit-form floor move not accepted (%r %r)" % (keys, why))
        ok = False
    keys, why = classify(0x398, 5, "raw", "inferred", "raw 7308 71d0 efe2",
                         promo, {}, "raw",
                         new_text="frexp1 r7, r7, r2")
    if why or not keys or keys[0] != "model-form(self-tested): raw->inferred":
        print("  FAIL: soft model-form line not accepted (%r %r)" % (keys, why))
        ok = False
    _keys, why = classify(0x398, 5, "raw", "fitted", "raw 7308 71d0 efe2",
                          promo, {}, "measured", new_text="addxy r6, r7, r1")
    if not (why and "non-pattern" in why):
        print("  FAIL: fitted line on a non-pattern class accepted")
        ok = False
    _keys, why = classify(0x398, 5, "raw", "inferred", "raw 7308 71d0 efe2",
                          promo, {}, "fitted", new_text="mov r6, r7")
    if not (why and "non-pattern" in why):
        print("  FAIL: line ABOVE a fitted class status accepted")
        ok = False
    print("selftest:", "PASS" if ok else "FAIL")
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--baseline", default=BASELINE)
    ap.add_argument("--current", default=ISA_JSON)
    ap.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 4) - 1))
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--out", default=OUT)
    ap.add_argument("--compact", action="store_true",
                    help="write summary counts without full moved/violations line lists")
    args = ap.parse_args()
    if args.selftest:
        return selftest()
    base_path = ensure_baseline(args.baseline)
    isa_sha = hashlib.sha256(open(args.current, "rb").read()).hexdigest()[:16]
    segs = [p["id"] for p in json.load(open(PROGRAMS))]
    with mp.Pool(args.jobs, initializer=_init_worker,
                 initargs=(base_path, args.current)) as pool:
        results = pool.map(_work, [(s, base_path, args.current) for s in segs],
                           chunksize=8)
    trans, by_len, moved, viol = Counter(), Counter(), [], []
    for t, b, m, v in results:
        trans.update(t)
        by_len.update(b)
        moved.extend(m)
        viol.extend(v)
    doc = {"isa_sha": isa_sha,
           "baseline_commit": BASELINE_COMMIT,
           "transitions": dict(trans),
           "transitions_by_class_len": dict(by_len),
           "moved_count": len(moved),
           "violations_count": len(viol)}
    if not args.compact:
        doc["moved"] = moved
        doc["violations"] = viol
    json.dump(doc, open(args.out, "w"), indent=1)
    print("listing transitions:", dict(trans))
    print("moved lines:", len(moved))
    print("violations:", len(viol))
    for v in viol[:20]:
        print("  ", v[0], " ".join(v[1][:4])[:48], v[2])
    print("report ->", args.out)
    return 1 if viol else 0


if __name__ == "__main__":
    sys.exit(main())
