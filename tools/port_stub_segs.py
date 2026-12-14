#!/usr/bin/env python3
"""Dispatch-stub port driver for the 7 0x001F-barrier segments
(iteration 14, Track 3 integration; zero bench, zero isa.json touches).

tools/structural_segs.py adjudicated the 7 P8-KC1 structural rejects
(segs 1,2,3,4,25,28,42) as 16 dispatch stubs, each core-decodable and
core-runnable, split at the 0x001F sub-program delimiters. This driver
ports EVERY stub through the G9.3 rig pipeline (kernel transcription +
64-sample vendor-core golden + lib.rs mod + replay test):

  stub 0 keeps the plain names (kernels/segNNNN.rs, golden/segNNNN.csv,
  test golden_segNNNN) so the kernel_compile_census join counts the
  segment; stubs k>=1 use `_sK` suffixes (segNNNN_s1). A segment counts
  REPLAYABLE when at least one dispatched stub transcribes, goldens,
  and replays bit-exact; every stub verdict (ported / untranscribable
  with reason / rolled back) is recorded in stub_port_report.json.

Stub insns come from the core's own walk (chain.Program(words).ins) on
the dispatch slice - the walk that desyncs only on the CONCATENATED
stream (31-word header at the barrier). Failing ports are rolled back
(kernel, golden, lib.rs mod, test fn) exactly like port_segments.verify.

    python3 tools/port_stub_segs.py            # all 7 structural segs
    python3 tools/port_stub_segs.py SEG [SEG..]
"""
import contextlib
import io
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import structural_segs as ss                # noqa: E402  (installs emu paths)
import chain                                # noqa: E402
import port_segments as ps                  # noqa: E402

REPORT = os.path.join(ROOT, "docs", "kernels", "stub_port_report.json")


def suffix(k):
    return "" if k == 0 else "_s%d" % k


def stub_ins(seg, k):
    """The core's own instruction walk on dispatch slice k."""
    words = ss.seg_words(seg)
    stubs, _ = ss.stub_split(words)
    if k >= len(stubs):
        return None
    _, sw = stubs[k]
    P = chain.Program(sw, "SEG%04d%s" % (seg, suffix(k)), strict=False)
    return [list(i) for i in P.ins]


def port_stub(seg, k, nsamp=64):
    sfx = suffix(k)
    tag = "seg%04d%s" % (seg, sfx)
    const = "SEG_%04d%s" % (seg, sfx.upper())
    rec = {"seg": seg, "stub": k, "name": tag}
    kfile = os.path.join(ps.KERNELS, tag + ".rs")
    if os.path.exists(kfile):
        rec["status"] = "already-ported"
        return rec
    ins = stub_ins(seg, k)
    if ins is None:
        rec["status"] = "no-such-stub"
        return rec
    if not ins:
        rec["status"] = "empty-stub"
        return rec
    st = ps.probe_status(ps.classes_of(ins))
    rec["probe"] = st
    try:
        text = ps.gen_prog_kernel.transcribe(ins, const)
    except (SystemExit, Exception) as e:
        rec["status"] = "untranscribable: %s" % e
        return rec
    open(kfile, "w").write(text)
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            ps.gen_prog_golden.main(seg, ps.GOLDEN, nsamp, ins=ins,
                                    csv_suffix=sfx)
    except Exception as e:
        os.remove(kfile)
        rec["status"] = "golden-fail: %s: %s" % (type(e).__name__, e)
        return rec
    with open(ps.LIB, "a") as f:
        f.write('\npub mod %s {\n    include!("../kernels/%s.rs");\n}\n'
                % (tag, tag))
    with open(ps.TESTS, "a") as f:
        f.write('\n#[test]\n// %s stub%s-dispatched (0x001F boundary, '
                'structural_segs.json)\nfn golden_%s() '
                '{\n    replay(include_str!("../golden/%s.csv"), '
                '&mc1r1_dsp_model::%s::%s);\n}\n'
                % (st, k, tag, tag, tag, const))
    rec["status"] = "ported"
    return rec


def rollback(tag):
    for f in (os.path.join(ps.KERNELS, tag + ".rs"),
              os.path.join(ps.GOLDEN, tag + ".csv")):
        if os.path.exists(f):
            os.remove(f)
    lib = open(ps.LIB).read()
    lib = re.sub(r'\npub mod %s \{\n    include!\("../kernels/%s\.rs"\);\n\}\n'
                 % (re.escape(tag), re.escape(tag)), '', lib)
    open(ps.LIB, "w").write(lib)
    t = open(ps.TESTS).read()
    t = re.sub(r'\n#\[test\]\n//[^\n]*\nfn golden_%s\(\).*?\n\}\n'
               % re.escape(tag), '', t, flags=re.S)
    open(ps.TESTS, "w").write(t)


def verify(max_iter=30):
    rolled = []
    for _ in range(max_iter):
        p = subprocess.run(ps.CARGO, capture_output=True, text=True)
        out = p.stdout + p.stderr
        if p.returncode == 0:
            return rolled
        fails = set(re.findall(r'^\s+golden_(seg\d{4,}(?:_s\d+)?)$',
                               p.stdout, re.M))
        fails |= set("seg" + m for m in re.findall(
            r'error(?:\[[E0-9]+\])?:[^\n]*\n\s*--> [^\n]*kernels/seg(\d{4,}(?:_s\d+)?)\.rs',
            out))
        if not fails:
            raise RuntimeError("cargo test failed with no identifiable "
                               "stub port:\n" + out[-4000:])
        for s in sorted(fails):
            rollback(s)
            rolled.append(s)
    raise RuntimeError("verify did not converge")


def flush(recs):
    rep = {}
    if os.path.exists(REPORT):
        rep = {r["name"]: r for r in json.load(open(REPORT))}
    rep.update({r["name"]: r for r in recs})
    json.dump(sorted(rep.values(), key=lambda r: (r["seg"], r["stub"])),
              open(REPORT, "w"), indent=1)


def main():
    segs = [int(a) for a in sys.argv[1:]] if len(sys.argv) > 1 else list(ss.SEGS)
    recs = []
    for seg in segs:
        n = len(ss.stub_split(ss.seg_words(seg))[0])
        for k in range(n):
            recs.append(port_stub(seg, k))
    flush(recs)
    rolled = verify()
    for r in recs:
        if r["name"] in rolled:
            r["status"] = "test-fail: rolled back (not bit-exact)"
    flush(recs)
    by_seg = {}
    for r in recs:
        by_seg.setdefault(r["seg"], []).append(r)
    n_replay = sum(1 for s, rs in by_seg.items()
                   if any(x["status"] in ("ported", "already-ported")
                          and x["name"] not in rolled for x in rs))
    print("stub ports: %d segs, %d stubs, %d segs replayable "
          "(>=1 stub green), rolled back: %s"
          % (len(segs), len(recs), n_replay, sorted(rolled)))
    for r in recs:
        print(" ", r["name"], r["status"])
    print("report ->", REPORT)


if __name__ == "__main__":
    main()
