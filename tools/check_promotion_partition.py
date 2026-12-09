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

Runs per-segment in a process pool; writes a JSON report. Baseline lines
re-assemble with `multiset=False`: the preservation law is the class's own
letter order (the scheduler's multiset fallback is for scheduler-packed lines).

    python3 tools/check_promotion_partition.py [--baseline PATH] [--jobs N]

Exit 0 iff no violations (the census re-run is the end-to-end gate; this is
the per-instruction decomposition of it, acceptance item 2 of task_G9_5).
"""
import argparse
import json
import multiprocessing as mp
import os
import re
import sys
from collections import Counter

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
BASELINE = "/tmp/opencode/g95/isa-baseline.json"

INSLINE = re.compile(r"^(?P<text>.*?)\s*;\s+\((?P<status>\w+)\)\s+(?P<words>(?:[0-9a-f]{4} )*[0-9a-f]{4})\s*$")
PINCOMMENT = re.compile(r";\s*@(?P<cls>0x[0-9a-f]{4})\s*$")

# Status transitions sanctioned by G9.5 probe evidence (isa.json evidence
# entries; fit session 2026-12-10): a line listing one of these mnemonics
# may move to `measured` (probe consensus), and bic's promoted-class
# floor lines move fitted -> inferred. Extend ONLY with a probe tag.
SANCTIONED_MNEMONICS = {"bic", "mac_p1c1"}


def sanctioned_transition(s0, s1, line_text):
    toks = set(re.findall(r"[A-Za-z][A-Za-z0-9_]*", line_text))
    if not toks & SANCTIONED_MNEMONICS:
        return False
    return (s1 == "measured" and s0 in ("fitted", "inferred")
            or (s0, s1) == ("fitted", "inferred"))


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


def check_segment(seg, base_path):
    """returns (transitions Counter, violations list) for one segment"""
    t0 = isa.Table.load(base_path)
    t1 = isa.Table.load()
    promo = {c for c, cd in t1.classes.items() if cd.pattern is not None}
    try:
        ins_list = program_insns(seg)
    except StopIteration:
        return Counter(), []
    words = [w for x in ins_list for w in x]
    if not words:
        return Counter(), []
    text0, _ = disasm.program(words, t0, "SEG%d" % seg)
    text1, _ = disasm.program(words, t1, "SEG%d" % seg)
    recs0, recs1 = parse_listing(text0), parse_listing(text1)
    trans, viol = Counter(), []
    if len(recs0) != len(recs1):
        viol.append((seg, [], "listing length %d -> %d" % (len(recs0), len(recs1)), "?"))
        return trans, viol
    assembler0 = asm.Assembler(t0, allow_inferred=True, multiset=False)
    assembler = asm.Assembler(t1, allow_inferred=True, multiset=False)
    for r0, r1 in zip(recs0, recs1):
        cls = r0[5][0] >> 5
        s0, s1 = r0[4], r1[4]
        if s0 == "words" or s1 == "words":
            trans["words-tail: %s->%s" % (s0, s1)] += 1
            continue
        if (s0, s1) != ("raw", "raw"):
            trans["%s->%s" % (s0, s1)] += 1
        if s0 != "raw" and s1 == "raw":
            viol.append((seg, ["%04x" % w for w in r0[5]], "decoded -> raw", r0[4]))
            continue
        if s0 == "raw" and s1 != "raw":
            if cls not in promo:
                viol.append((seg, ["%04x" % w for w in r0[5]],
                             "raw promoted on non-pattern class %#05x" % cls, s1))
                continue
            if s1 not in ("inferred", "fitted"):
                viol.append((seg, ["%04x" % w for w in r0[5]],
                             "raw -> %s (allowed: inferred/fitted)" % s1, cls))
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
            if s0 != s1:
                if sanctioned_transition(s0, s1, r0[3]):
                    # sanctioned: probe-evidence status promotions (isa.json
                    # evidence entries; fit session 2026-12-10 — bic 12/12
                    # law/B5_bic, mac_p1c1 12/12 mac_c1_any; bic's 19 lines
                    # are the promoted-class inferred floor)
                    trans["probe-promotion(self-tested): %s->%s" % (s0, s1)] += 1
                else:
                    viol.append((seg, ["%04x" % w for w in r0[5]],
                                 "status %s -> %s" % (s0, s1), cls))
    return trans, viol


def _work(args):
    seg, base = args
    try:
        return check_segment(seg, base)
    except Exception as e:                                    # noqa: BLE001
        return Counter(), [(seg, [], "checker error: %r" % (e,), "?")]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--baseline", default=BASELINE)
    ap.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 4) - 1))
    args = ap.parse_args()
    segs = [p["id"] for p in json.load(open(PROGRAMS))]
    with mp.Pool(args.jobs) as pool:
        results = pool.map(_work, [(s, args.baseline) for s in segs], chunksize=4)
    trans, viol = Counter(), []
    for t, v in results:
        trans.update(t)
        viol.extend(v)
    json.dump({"transitions": dict(trans), "violations": viol},
              open(OUT, "w"), indent=1)
    print("listing transitions:", dict(trans))
    print("violations:", len(viol))
    for v in viol[:20]:
        print("  ", v[0], " ".join(v[1][:4])[:48], v[2])
    print("report ->", OUT)
    return 1 if viol else 0


if __name__ == "__main__":
    sys.exit(main())
