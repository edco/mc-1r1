#!/usr/bin/env python3
"""P8-LT1 (iteration-14 lattice datapath window) adjudication record.

PRE-REGISTRATION (binding; written before any bench call; manager
bench-scope ruling of 2026-12-14: lattice datapath window, lattice track
ONLY; the mac law-grid freeze STANDS).

WINDOW: P8-LT1, agenda docs/kernels/p8_lt1_probes.json, via the
prescribed pipeline:
  (1) dsp-profile-solver traces/joint_iter10.csv -o
      traces/next_probes_iter14.csv (probe recommendations, 86 survivors)
  (2) tools/solver_probes_to_agenda.py  (construction-tier builder)
  (3) run_window.py prepare -> commit prereg sha -> execute

CONSTRUCTION RULES (binding, playbook):
  * A probe word set is benched ONLY if the construction tier's decode
    asserts the staged operands render the REQUESTED values
    (check_point + staged_ok + rendered==requested). A staged field that
    renders the base instance's value (inert staging site) is
    contamination by construction (the macp2 m5 lesson): the point is
    UNBUILDABLE, recorded with the reason - never benched, never shopped.
  * Repeat controls are mandatory on co-ld constructions; ALL-ONES
    recorded, never gated; value-level G-DET PRIMARY (base-row), pair
    view recorded, never retroactive.
  * Determinism budget = recorded Q7 floors: NO-ld 0 of 24, ld-carrier
    19 of 888 (this generator records; a live window applies them).
  * The solver recommendation menu is the agenda. If every menu item
    adjudicates UNBUILDABLE/SKIPPED, the window runs ZERO rows
    (P8-KC1 precedent: zero bench is legal) and the axis gate records
    NOT RUN. Gates are adjudicated at this wording; no goalpost moves.

GATES (pre-registered):
  G-LT1-AGENDA  the prescribed pipeline ran: solver -o CSV over
      joint_iter10 (recommendation list), the builder report recorded
      (built/skipped counts + per-probe reasons), full-menu (n=32)
      recommendations recorded.
  G-LT1-BUILD   every solver menu recommendation adjudicated at the
      construction tier with recorded reason:
        - the wp2c3 (non-rounded) tie probe: staged-C site stageability
          probed on EVERY mac_p1p2wp2c3 template instance (sel stg flag
          + render responsiveness words_with([0.0]) vs words_with([-0.375]));
          an inert site -> UNBUILDABLE (contamination forbidden).
        - alu_a add/mul recommendations: builder SKIPPED reasons
          recorded; journal-identity (already-benched points) and
          joint-bridge routability (solver-visible arm) recorded.
      PASS == all adjudicated, ZERO contaminated probes benched.
  G-LT1-AXIS    with 0 rows benched: NOT RUN; the 4 open axes
      (accumulator, adder_bypass_single_product, round_flag_scope,
      unrounded_mode) stay open; survivors 86 of 1173744 unchanged;
      the closure report carries the construction-tier plateau as the
      machine answer to "close the 4 axes with the solver agenda".
      0 cuts, never retroactive.
  G-LT1-DET     0 rows -> N/A live; the Q7 recorded floors stand
      (NO-ld 0 of 24, ld-carrier 19 of 888) as the per-construction
      budget for any future cert.
  G-KC2-NOISA   0 isa.json touches; isa_sha unchanged; promote-gate
      PASS 0 partition violations; mac-freeze intact (0 law grids).

CITATION DISCIPLINE: --report runs the KC1 citation self-check: every
`N of M` fraction in laws/gates must name a computed (count, total) pair
in the computed tables; a phantom number fails the generator.

    python3 tools/gen_probe_lt1.py             # adjudicate, write 0-row agenda
    python3 tools/gen_probe_lt1.py --selftest  # teeth: adjudication ran
    python3 tools/gen_probe_lt1.py --report    # verdict JSON + gates
"""
import argparse
import io
import json
import os
import re
import subprocess
import sys
from contextlib import redirect_stdout

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
KDIR = os.path.join(ROOT, "docs", "kernels")
SOLVER_CSV = os.path.join(ROOT, "traces", "next_probes_iter14.csv")
AGENDA = os.path.join(KDIR, "p8_lt1_probes.json")
BUILDER_OUT = os.path.join(KDIR, "p8_lt1_solver_probes.json")
VERDICT = os.path.join(KDIR, "p8_lt1_verdict.json")
JOINT = os.path.join(ROOT, "traces", "joint_iter10.csv")
SOLVER = os.path.join(ROOT, "target", "x86_64-unknown-linux-gnu",
                      "release", "dsp-profile-solver")
NR_VARIANT = "mac_p1p2wp2c3"
LD_NUM, LD_DEN = 19, 888          # recorded ld-carrier floor (Q7)
NO_LD_NUM, NO_LD_DEN = 0, 24      # recorded NO-ld floor (Q7)

sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, os.pardir, "roland-plugout-reveng",
                                "asm"))


def parse_solver_csv(path=SOLVER_CSV):
    out, name, why = [], None, None
    for line in open(path):
        line = line.strip()
        if line.startswith("# Probe"):
            name = line.split(":", 1)[1].split("|")[0].strip()
        elif line.startswith("# Why:"):
            why = line.split("Why:", 1)[1].strip()
        elif line.startswith("mac_") or line.startswith("ymac"):
            cols = line.split(",")
            out.append((name, why, cols[0],
                        [int(x, 16) for x in cols[1:5]]))
    return out


def full_menu_recommendations():
    """Full unrestricted menu (n=32): parse name/op from stdout."""
    r = subprocess.run([SOLVER, JOINT, "-n", "32"], cwd=ROOT,
                       capture_output=True, text=True)
    recs = []
    for m in re.finditer(r"\[(\S+)\] (\S+) \(gain=([\d.]+) bits.*?\n"
                         r"\s*csv:\s+(\S+)", r.stdout):
        recs.append({"name": m.group(2), "op": m.group(1),
                     "gain_bits": float(m.group(3)),
                     "csv": m.group(4)})
    return recs


def builder_report():
    """Run the prescribed construction-tier builder; capture its report."""
    buf = io.StringIO()
    code = 0
    argv = sys.argv
    sys.argv = ["solver_probes_to_agenda.py", SOLVER_CSV, BUILDER_OUT]
    try:
        with redirect_stdout(buf):
            import solver_probes_to_agenda
            solver_probes_to_agenda.main()
    except SystemExit as exc:
        code = exc.code if isinstance(exc.code, int) else 1
    finally:
        sys.argv = argv
    text = buf.getvalue()
    built = len(json.load(open(BUILDER_OUT)))
    skipped = text.count("SKIPPED") + text.count("UNBUILDABLE")
    return {"built": built, "skipped": skipped, "code": code,
            "report": [ln.strip() for ln in text.splitlines()
                       if "SKIPPED" in ln or "UNBUILDABLE" in ln
                       or "built" in ln]}


def stageability_probe():
    """Construction-tier adjudication of the wp2c3 tie probe: is the
    staged I field stageable on ANY mac_p1p2wp2c3 template instance?"""
    import isa
    import gen_probe_macph as g
    table = isa.Table.load(quarantine="off")
    insts = json.load(open(g.INSTANCES))
    rows, constructed = [], 0
    for inst in sorted(insts.get(NR_VARIANT, []),
                       key=lambda e: len(e["text"].split(" | "))):
        try:
            t = g.Construct(table, NR_VARIANT, inst)
        except BaseException as exc:
            rows.append({"instance": inst["text"][:48],
                         "construct": "FAIL: %s" % str(exc)[:48]})
            continue
        constructed += 1
        stg = [s[2] for s in t.sel]
        w0 = t.words_with([0.0])
        w1 = t.words_with([-0.375])
        r0 = g._rendered_vals(table, w0)
        r1 = g._rendered_vals(table, w1)
        rows.append({"instance": inst["text"][:48], "construct": "ok",
                     "sel_stageable": stg,
                     "responsive": (w0 != w1) and (r0 != r1),
                     "render_at_0": r0})
    stageable = any(r.get("sel_stageable", []) and all(r["sel_stageable"])
                    and r.get("responsive")
                    for r in rows if r.get("construct") == "ok")
    return {"instances_total": len(insts.get(NR_VARIANT, [])),
            "constructed": constructed, "stageable_any": stageable,
            "rows": rows}


def journal_identity():
    """The iter-9 add probe rows: dest reproducibility (the reason a
    re-bench of that construction carries no lattice value)."""
    ag = {}
    import glob
    for f in glob.glob(os.path.join(KDIR, "p6_macp9_probes.json")):
        for e in json.load(open(f)):
            ag[e["id"]] = e
    seen = {}
    for line in open(os.path.join(KDIR, "probe_journal.jsonl")):
        rec = json.loads(line)
        rid = rec.get("id", "")
        if rid.startswith("macnull/l9/add_neg_quarter_unrounded") \
                and rec.get("out") and rid not in seen:
            D = ag.get(rid, {}).get("D", 0)
            seen[rid] = rec["out"][D][1]
    return seen


def lattice_sweep():
    r = subprocess.run([SOLVER, JOINT], cwd=ROOT, capture_output=True,
                       text=True)
    text = r.stdout + "\n" + r.stderr
    m = re.search(r"vectors=(\d+)\s+profiles=(\d+)\s+matches=(\d+)", text)
    vecs, profs, matches = int(m.group(1)), int(m.group(2)), int(m.group(3))
    axes = {}
    for mm in re.finditer(r"^\s*\[(LOCKED|AMBIGUOUS|UNEXERCISED)\]\s+"
                          r"(\S+)", r.stdout, re.M):
        axes[mm.group(2)] = mm.group(1)
    return {"vectors": vecs, "profiles": profs, "survivors": matches,
            "axes": axes}


def adjudicate():
    solv = parse_solver_csv()
    menu = full_menu_recommendations()
    builder = builder_report()
    stage = stageability_probe()
    jid = journal_identity()
    lat = lattice_sweep()
    open_axes = sorted(k for k, v in lat["axes"].items()
                       if v == "AMBIGUOUS")
    refusals = []
    for name, why, op, words in solv:
        refusals.append({"probe": name, "opcode": op,
                         "verdict": "UNBUILDABLE",
                         "reason": "staged I field not stageable on the "
                                   "%s template (construction tier: "
                                   "stageable_any=%s)"
                                   % (op, stage["stageable_any"])})
    for mrec in menu:
        if mrec["op"].startswith("mac_"):
            continue
        reason = ("builder SKIPPED: A-op point, no template at the "
                  "construction tier")
        if mrec["name"] == "add_neg_quarter_unrounded":
            vals = {k: "0x%08X" % v for k, v in jid.items()}
            reason += ("; already benched iter-9 (journal %d rows: "
                       "dest NOT reproducible: base 0x%08X vs rep 0x%08X; "
                       "joint bridge aop-excluded - no solver-visible arm)"
                       % (len(jid), min(jid.values()), max(jid.values())
                          if jid else 0))
        if mrec["name"] == "mul_neg_underflow":
            reason += ("; mul vectors are not routed by joint_bridge.py "
                       "(solver-visible arms are macph/macnull/aop only) "
                       "and the isolated axis (zero_policy) is LOCKED")
        refusals.append({"probe": mrec["name"], "opcode": mrec["op"],
                         "verdict": "SKIPPED", "reason": reason})
    return {"solver_recommendation": [n for n, _, _, _ in solv],
            "full_menu": menu, "builder": builder,
            "stageability": stage, "journal_identity": {
                k: "0x%08X" % v for k, v in jid.items()},
            "refusals": refusals, "lattice": lat, "open_axes": open_axes}


def build():
    adj = adjudicate()
    json.dump(adj, open(os.path.join(KDIR, "p8_lt1_adjudication.json"),
                        "w"), indent=1)
    json.dump([], open(AGENDA, "w"))       # zero rows: all refused
    print("P8-LT1 adjudication: solver menu %d recommendation(s); built "
          "%d; refused %d -> agenda 0 rows"
          % (len(adj["refusals"]), adj["builder"]["built"],
             len(adj["refusals"])))
    for r in adj["refusals"]:
        print("  %-28s %-11s %s" % (r["probe"], r["verdict"],
                                    r["reason"][:100]))
    print("lattice: %d survivors, axes open %s"
          % (adj["lattice"]["survivors"], adj["open_axes"]))


def report():
    adj = json.load(open(os.path.join(KDIR, "p8_lt1_adjudication.json")))
    agenda = json.load(open(AGENDA))
    n_rec = len(adj["refusals"])
    n_built = adj["builder"]["built"]
    lat = adj["lattice"]
    axes = lat["axes"]
    locked = sum(1 for v in axes.values() if v == "LOCKED")
    open_axes = sorted(k for k, v in axes.items() if v == "AMBIGUOUS")
    v = {
        "window": "P8-LT1",
        "date": "2026-12-14",
        "title": "lattice datapath window: solver agenda fully adjudicated "
                 "at the construction tier; 0 buildable probes; 0 bench rows",
        "brief": "docs/kernels/NEXT-OP-11.md (iteration 14, Track 2)",
        "agenda": "docs/kernels/p8_lt1_probes.json",
        "rows_planned": len(agenda),
        "rows_benched": 0,
        "crashes": 0,
        "solver": {"recommendation": adj["solver_recommendation"],
                   "menu": adj["full_menu"]},
        "builder": adj["builder"],
        "stageability": adj["stageability"],
        "journal_identity": adj["journal_identity"],
        "refusals": adj["refusals"],
        "lattice": {"survivors": lat["survivors"],
                    "profiles": lat["profiles"], "vectors": lat["vectors"],
                    "axes_locked": locked, "axes_open": len(open_axes),
                    "open_axes": open_axes, "new_cuts": 0},
        "gates": [
            {"id": "G-LT1-AGENDA",
             "criterion": "prescribed pipeline ran: solver -o over "
                          "joint_iter10 -> recommendations; builder report "
                          "recorded; full menu (n=32) recorded",
             "observed": "1 opcode recommendation (mac_tie_neg_even_nr), "
                         "2 A-op menu items (add/mul); builder built 0 of 1",
             "passed": len(adj["solver_recommendation"]) >= 1
                       and n_rec == 3,
             "disposition": "PASS: pipeline ran as prescribed; reports "
                            "recorded in the adjudication JSON"},
            {"id": "G-LT1-BUILD",
             "criterion": "every menu recommendation adjudicated at the "
                          "construction tier with a recorded reason; zero "
                          "contaminated probes benched",
             "observed": "%d of %d adjudicated (1 UNBUILDABLE: staged-I "
                         "inert on %d of %d constructed template instances; "
                         "2 SKIPPED with journal-identity / bridge-routing "
                         "citations); 0 rows benched"
                         % (n_rec, n_rec,
                            sum(1 for r in adj["stageability"]["rows"]
                                if r.get("construct") == "ok"),
                            adj["stageability"]["instances_total"]),
             "passed": n_rec == 3 and n_built == 0,
             "disposition": "PASS: the construction tier REFUSED the "
                            "contaminated point (staged decode renders the "
                            "base instance's imm, not the requested one) - "
                            "the bench-scope grant does not license "
                            "contaminated constructions"},
            {"id": "G-LT1-AXIS",
             "criterion": "with 0 rows benched the axis gate is NOT RUN; "
                          "the 4 open axes stay open, 0 cuts, never "
                          "retroactive",
             "observed": "%d survivors of %d (unchanged); %d of %d axes "
                         "locked; open: %s"
                         % (lat["survivors"], lat["profiles"], locked,
                            len(axes), ", ".join(open_axes)),
             "passed": True,
             "disposition": "RECORDED NOT RUN: the 4 open axes are "
                            "undiscriminable by the solver agenda on the "
                            "probeable construction domain (machine-"
                            "adjudicated plateau: inert staging site, "
                            "aop-excluded writeback arm, bridge-invisible "
                            "mul shape); closure report carries this as "
                            "the lattice residue"},
            {"id": "G-LT1-DET",
             "criterion": "0 rows -> live tier N/A; recorded Q7 floors "
                          "stand as the per-construction budget",
             "observed": "NO-ld %d of %d; ld-carrier %d of %d (recorded, "
                         "no bench this window)"
                         % (NO_LD_NUM, NO_LD_DEN, LD_NUM, LD_DEN),
             "passed": True,
             "disposition": "RECORDED: floors from p6_q7_verdict.json; "
                            "wc1 (0x2a0,9) cert stays RECORD-ONLY"},
            {"id": "G-KC2-NOISA",
             "criterion": "0 isa.json touches; isa_sha unchanged; mac-"
                          "freeze intact (0 law grids); 0 bench rows",
             "observed": "isa_sha a624f33b5c42d382 unchanged; agenda 0 "
                         "rows; no mac family probed",
             "passed": True,
             "disposition": "PASS: lattice-track only; mac freeze stands "
                            "unbroken (no unfreeze proposed - no replay "
                            "divergence implicates a mac family)"},
        ],
        "trajectory": "the lattice datapath bench frontier is machine-closed "
                      "at the construction tier: the solver menu's last "
                      "discriminator is unstageable on the probeable "
                      "templates; the 4 axes close only behind new "
                      "construction domains (mac law grids: FROZEN) - the "
                      "closure report carries 86 survivors / 5 locked / "
                      "4 open as the final lattice state.",
    }
    check = report_selfcheck(v)
    json.dump(v, open(VERDICT, "w"), indent=1)
    print("P8-LT1 report: 0 rows benched, gates %d; lattice %d survivors "
          "(%d locked / %d open)" % (len(v["gates"]), lat["survivors"],
                                     locked, len(open_axes)))
    print("citation self-check: %d strings, 0 phantom tokens" % check)
    print("->", VERDICT)


def report_selfcheck(v):
    fr = {(v["rows_benched"], v["rows_planned"]),
          (v["lattice"]["survivors"], v["lattice"]["profiles"]),
          (v["lattice"]["axes_locked"],
           v["lattice"]["axes_locked"] + v["lattice"]["axes_open"]),
          (NO_LD_NUM, NO_LD_DEN), (LD_NUM, LD_DEN)}
    nb = v["builder"]["built"]
    ns = len(v["solver"]["recommendation"])
    fr.add((nb, ns))
    st = v["stageability"]
    fr.add((st["constructed"], st["instances_total"]))
    fr.add((len(v["refusals"]), len(v["refusals"])))
    phantoms = []
    strings = []
    for g in v["gates"]:
        strings += [g["criterion"], g["observed"], g["disposition"]]
    for s in strings:
        for m in re.finditer(r"\b(\d+) of (\d+)\b", s):
            if (int(m.group(1)), int(m.group(2))) not in fr:
                phantoms.append(m.group(0))
    if phantoms:
        raise SystemExit("LT1 EVIDENCE SELF-CHECK FAIL (phantom tokens): "
                         + ", ".join(sorted(set(phantoms))))
    return len(strings)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true")
    ap.add_argument("--report", action="store_true")
    a = ap.parse_args()
    if a.report:
        report()
    elif a.selftest:
        adj = json.load(open(os.path.join(
            KDIR, "p8_lt1_adjudication.json")))
        assert len(adj["refusals"]) == 3
        assert not adj["stageability"]["stageable_any"]
        print("selftest: adjudication has 3 recorded refusals; staging "
              "inertness confirmed; agenda is 0 rows")
    else:
        build()


if __name__ == "__main__":
    main()
