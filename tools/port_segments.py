#!/usr/bin/env python3
"""Mass-port loader segments to the dsp-model rig (G9.3 program ports).

For each segment: transcribe the kernel (gen_prog_kernel), produce the
vendor-core golden (gen_prog_golden), wire `pub mod` into dsp-model/src/lib.rs
and a `golden_segNNNN` test into dsp-model/tests/program.rs. Classifies each
port by G9.5 probe coverage of the VLIW classes it uses:

  trusted        only classes in the original (pre-G9.5) dsp_templates.txt
  probe_clean    uses inferred classes, all device-probed clean
  probe_pending  uses inferred classes with `?`-ambiguous or unprobed slots

Existing ports are skipped (idempotent). The rig refuses segments whose
streams it cannot transcribe (reason recorded). 0x001F streams port as
their AUDIO PROGRAM (stub 0, the insns before the first dispatch
barrier; iter-14 Track 3 — the barrier's post-blocks are separately
dispatched housekeeping, core-adjudicated + recorded in
docs/kernels/structural_segs.json; the concatenated stream desyncs the
core's dspdis walk, which is why they were deferred pre-iter-14).

After a batch, `cargo test --test program` runs; segments whose replay is not
bit-exact (or whose kernel does not compile) are rolled back (kernel, golden,
lib.rs mod, test fn removed) and reported as `test-fail`.

    python3 tools/port_segments.py --registry [N]   # top cand per MFX type
    python3 tools/port_segments.py --all            # every loader segment
    python3 tools/port_segments.py SEG [SEG ...]
"""
import sys, os, io, re, json, subprocess, contextlib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import gen_prog_kernel, gen_prog_golden

KERNELS = os.path.join(ROOT, "dsp-model", "kernels")
GOLDEN = os.path.join(ROOT, "dsp-model", "golden")
LIB = os.path.join(ROOT, "dsp-model", "src", "lib.rs")
TESTS = os.path.join(ROOT, "dsp-model", "tests", "program.rs")
PROBES = os.path.join(ROOT, "docs", "kernels", "g9_5_probes.json")
REGISTRY = os.path.join(ROOT, "docs", "kernels", "registry.json")
PROGRAMS = os.path.join(ROOT, "dsp-model", "kernels", "programs.json")
REPORT = os.path.join(ROOT, "docs", "kernels", "port_report.json")

CARGO = ["cargo", "test", "-p", "mc1r1-dsp-model",
         "--target", "x86_64-unknown-linux-gnu", "--test", "program"]


def probe_status(classes):
    """classes: set of insn class numbers used by a segment."""
    probes = json.load(open(PROBES))
    inferred = {int(p["class"], 16): p for p in probes}
    used = inferred.keys() & classes
    if not used:
        return "trusted"
    for c in used:
        ab = inferred[c].get("ab_probe") or {}
        if not ab or any(str(v).startswith("?") for v in ab.values()):
            return "probe_pending"
    return "probe_clean"


def classes_of(ins):
    return {iw[0] >> 5 for iw in ins if iw and iw[0] != 0x001F}


def port(seg, nsamp=64):
    rec = {"seg": seg}
    kfile = os.path.join(KERNELS, f"seg{seg:04d}.rs")
    if os.path.exists(kfile):
        rec["status"] = "already-ported"
        return rec
    try:
        ins = gen_prog_golden.program_insns(seg)
    except StopIteration:
        rec["status"] = "no-such-segment"
        return rec
    stub0 = any(iw[0] == 0x001F for iw in ins)
    if stub0:
        # Iter-14 Track 3 (was deferred-0x001F): dispatch-delimited
        # streams port as their audio program (stub 0: the insns before
        # the first 0x001F barrier). The post-barrier housekeeping stubs
        # are core-adjudicated + recorded with the dispatch boundary in
        # docs/kernels/structural_segs.json (tools/structural_segs.py).
        ins = gen_prog_golden.program_insns_stub0(seg)
        rec["stub0"] = True
    st = probe_status(classes_of(ins))
    rec["probe"] = st
    buf = io.StringIO()
    try:
        with contextlib.redirect_stdout(buf):
            gen_prog_kernel.main(seg, ins)
    except (SystemExit, Exception) as e:
        rec["status"] = f"untranscribable: {e}"
        return rec
    open(kfile, "w").write(buf.getvalue())
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            gen_prog_golden.main(seg, GOLDEN, nsamp, ins=ins)
    except Exception as e:
        os.remove(kfile)
        rec["status"] = f"golden-fail: {type(e).__name__}: {e}"
        return rec
    with open(LIB, "a") as f:
        f.write(f'\npub mod seg{seg:04d} {{\n    include!("../kernels/seg{seg:04d}.rs");\n}}\n')
    tag = f"{st} stub0-dispatched (0x001F boundary, structural_segs.json)" \
        if stub0 else st
    with open(TESTS, "a") as f:
        f.write(f'\n#[test]\n// {tag}\nfn golden_seg{seg:04d}() '
                f'{{\n    replay(include_str!("../golden/seg{seg:04d}.csv"), '
                f'&mc1r1_dsp_model::seg{seg:04d}::SEG_{seg:04d});\n}}\n')
    rec["status"] = "ported"
    return rec


def rollback(seg):
    """Remove a ported segment: kernel, golden, lib.rs mod block, test fn."""
    for f in (os.path.join(KERNELS, f"seg{seg:04d}.rs"),
              os.path.join(GOLDEN, f"seg{seg:04d}.csv")):
        if os.path.exists(f):
            os.remove(f)
    lib = open(LIB).read()
    lib = re.sub(rf'\npub mod seg{seg:04d} \{{\n    include!\("../kernels/seg{seg:04d}\.rs"\);\n\}}\n',
                 '', lib)
    open(LIB, "w").write(lib)
    t = open(TESTS).read()
    t = re.sub(rf'\n#\[test\]\n//[^\n]*\nfn golden_seg{seg:04d}\(\).*?\n\}}\n', '', t,
               flags=re.S)
    open(TESTS, "w").write(t)


def verify(max_iter=30):
    """Run the program suite; roll back failing segments. Returns rolled segs."""
    rolled = []
    for _ in range(max_iter):
        p = subprocess.run(CARGO, capture_output=True, text=True)
        out = p.stdout + p.stderr
        if p.returncode == 0:
            return rolled
        fails = set(int(m) for m in
                    re.findall(r'^\s+golden_seg(\d{4,})$', p.stdout, re.M))
        # compile ERROR diagnostics (not warnings: those name files in
        # `-->` lines too) attribute to the kernel file
        fails |= set(int(m) for m in re.findall(
            r'error(?:\[[E0-9]+\])?:[^\n]*\n\s*--> [^\n]*kernels/seg(\d{4,})\.rs', out))
        if not fails:
            raise RuntimeError("cargo test failed with no identifiable segment:\n"
                               + out[-4000:])
        for s in sorted(fails):
            rollback(s)
            rolled.append(s)
    raise RuntimeError("verify did not converge")


def registry_cands(limit):
    reg = json.load(open(REGISTRY))
    seen, out = set(), []
    for t in sorted(reg["types"], key=lambda t: t["id"]):
        for c in t["candidates"]:
            s = c["seg_id"]
            if s not in seen:
                seen.add(s)
                out.append(s)
                break
        if len(out) >= limit:
            break
    return out


def all_segs():
    progs = json.load(open(PROGRAMS))
    return sorted(p["id"] for p in progs)


def load_report():
    if os.path.exists(REPORT):
        return {r["seg"]: r for r in json.load(open(REPORT))}
    return {}


def flush(recs):
    rep = load_report()
    rep.update({r["seg"]: r for r in recs})
    json.dump(sorted(rep.values(), key=lambda r: r["seg"]),
              open(REPORT, "w"), indent=1)


if __name__ == "__main__":
    if sys.argv[1] == "--registry":
        segs = registry_cands(int(sys.argv[2]) if len(sys.argv) > 2 else 100)
    elif sys.argv[1] == "--all":
        segs = all_segs()
    else:
        segs = [int(a) for a in sys.argv[1:]]
    recs = []
    for s in segs:
        r = port(s)
        recs.append(r)
        flush(recs)
    rolled = verify()
    for r in recs:
        if r["seg"] in rolled:
            if r.get("probe") == "probe_pending":
                # classes with `?`-ambiguous/unprobed device semantics:
                # the C core agrees with our decode structurally, the slot
                # law is probe-bound (G8.3 rig session), not a rig bug
                r["status"] = "probe-bound: rolled back (G8.3 semantics tail)"
            else:
                r["status"] = "test-fail: rolled back (not bit-exact)"
            r.pop("probe", None)
    flush(recs)
    for r in recs:
        print(r)
    print("rolled back:", sorted(rolled))
    print("report ->", REPORT)
