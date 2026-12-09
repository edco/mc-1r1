#!/usr/bin/env python3
"""Lift-ladder Rung 0: contract selftest for family 32 (Guitar Amp Simulator).

Proves the VERIFIED parameterization law of `docs/kernels/lift32_contract.json`
end-to-end at word level, with zero compiler involvement:

  1. substitution law: take the SEG_1054 vendor word stream and substitute each
     segment's window bases (variable_positions[].stride/base, per-segment
     bases lists); the result must equal every sibling's true vendor stream,
     word for word (19/19).
  2. rig law: feed each substituted per-instance stream through the lift rig
     (`lift_verify --words ... --segs SEG`) and replay that segment's golden
     (64 samples) bit-exact against the reference model (19/19).

Together: rig + contract + window law re-proved per instance; a wrong contract
position fails step 1; a rig regression fails step 2.

    python3 tools/lift32_contract_test.py [--skip-replay]
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
from gen_prog_golden import program_insns  # noqa: E402

CONTRACT = ROOT / "docs" / "kernels" / "lift32_contract.json"
OUTDIR = ROOT / "build" / "lift32"


def segments(contract):
    return sorted(int(s) for s in contract["segments"])


def substituted(words, contract, k):
    """the SEG_1054 word stream with segment index k's window bases baked in"""
    w = list(words)
    for vp in contract["variable_positions"]:
        w[vp["pos"]] = (vp["bases"][k] if vp["stride"] is None
                        else (vp["base"] + k * vp["stride"]) & 0xFFFF)
    return w


def substitution_law(contract):
    """step 1: substituted 1054 == true vendor stream, for every segment"""
    base = [w for x in program_insns(1054) for w in x]
    fails = []
    for k, seg in enumerate(segments(contract)):
        real = [w for x in program_insns(seg) for w in x]
        if real != substituted(base, contract, k):
            fails.append(seg)
    return len(base), fails


def replay_law(contract):
    """step 2: each per-instance stream passes its own golden via lift_verify"""
    base = [w for x in program_insns(1054) for w in x]
    OUTDIR.mkdir(parents=True, exist_ok=True)
    fails = []
    for k, seg in enumerate(segments(contract)):
        words = substituted(base, contract, k)
        f = OUTDIR / f"seg{seg:04d}.words"
        f.write_text(" ".join("%04x" % w for w in words) + "\n")
        p = subprocess.run([sys.executable, str(HERE / "lift_verify.py"),
                            "--words", str(f), "--segs", str(seg)],
                           capture_output=True, text=True)
        ok = p.returncode == 0 and "1 passed; 0 failed" in p.stdout + p.stderr
        print(f"seg{seg:04d}: {'PASS' if ok else 'FAIL'}")
        if not ok:
            fails.append(seg)
            print((p.stdout + p.stderr)[-500:])
        subprocess.run([sys.executable, str(HERE / "lift_verify.py"),
                        "--remove", str(seg)], capture_output=True)
    return fails


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--skip-replay", action="store_true",
                    help="run only the word-level substitution law (no cargo)")
    a = ap.parse_args()
    contract = json.load(open(CONTRACT))
    n, fails = substitution_law(contract)
    print(f"substitution law: {len(segments(contract)) - len(fails)}/{len(segments(contract))} "
          f"streams exact ({n} words each)")
    for seg in fails:
        print(f"  FAIL seg{seg:04d}: contract positions do not reproduce the vendor stream")
    ok = not fails
    if not a.skip_replay:
        rfails = replay_law(contract)
        print(f"rig replay: {len(segments(contract)) - len(rfails)}/{len(segments(contract))} goldens bit-exact")
        ok = ok and not rfails
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
