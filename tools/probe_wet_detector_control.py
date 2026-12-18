#!/usr/bin/env python3
"""seg 1458 WET-OBS detector POSITIVE CONTROL (2026-12-18).

The V10-V23 liveness triple (P9 taps / carries / dt2) has read static
across 14 probe generations. Before trusting those nulls, validate
the detectors against DEMONSTRATED execution: the k845 program on
lane 4 runs and transfers DT cells (the bit-exact `compare` proves
the transfer path). This control loads stock:845 on lane 4, runs it
continuously, and samples dt2_scan + p9_state idle / during / after.

Verdict lines:
  CONTROL: DETECTOR LIVE   -> dt2/p9 witnesses react to known
                              execution; V-series nulls trustworthy.
  CONTROL: DETECTOR BLIND  -> witnesses static through demonstrated
                              execution; liveness definition must be
                              rebuilt before any V-null is conclusive.

Self-restoring (park lane 4); final k845 compare gate expected green.
Run on a live mc1r1 boot: `python3 tools/probe_wet_detector_control.py`.
"""
from __future__ import annotations

import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
from probe_wet_fingerprint import dt2_scan, p9_state  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
PROG = os.path.join(HERE, "..", "..", "roland-plugout-reveng", "sdk",
                    "bmc_edsl", "target", "e2e", "k845_comp.asm.json")


def sample() -> dict:
    h = H.Mc101Harness()
    dt2 = dt2_scan(h)
    dt2_nz = {k: v for lane in dt2.values() for k, v in lane.items() if v}
    p9 = p9_state(h)
    return {"dt2_nz": dt2_nz, "p9": p9["state"],
            "taps": {k: v[-1] for k, v in p9["taps"].items()}}


def main() -> int:
    h = H.Mc101Harness()
    res = {}
    words, _ = H.load_program(PROG)
    lp = h.dspload(4, words, zero_dt=False)
    print("load k845 lane4:", lp)
    r1 = h.dspslotctl(4, 0x310, 0x3000_0000)
    r2 = h.dspslotctl(4, 0x318, 0x2000_3FFF)
    print("arms:", r1, "|", r2)
    try:
        idle = sample()
        print("idle   :", idle["dt2_nz"], idle["p9"])
        # Demonstrated execution: continuous k845 runs (the compare
        # mechanics prove each dsprun executes the program fully).
        for i in range(120):
            h.dsprun(4, 1, leave_running=True)
        during = sample()
        print("during :", during["dt2_nz"], during["p9"])
        for i in range(40):
            h.dsprun(4, 1, leave_running=True)
        after = sample()
        print("after  :", after["dt2_nz"], after["p9"])
        dt2_moves = bool(during["dt2_nz"]) or bool(after["dt2_nz"])
        taps_prev = set(idle["taps"].items())
        taps_move = (set(during["taps"].items()) - taps_prev) or \
                    (set(after["taps"].items()) - taps_prev)
        live = dt2_moves or bool(taps_move)
        res = {"idle": idle, "during": during, "after": after,
               "dt2_moves": dt2_moves, "taps_move": sorted(map(str, taps_move))}
        print("CONTROL:", "DETECTOR LIVE" if live else "DETECTOR BLIND",
              f"(dt2_moves={dt2_moves} taps_moves={len(taps_move)})")
        return 0 if live else 2
    finally:
        with open(os.path.join(OUTDIR, "detector_control.json"), "w") as f:
            json.dump(res, f, indent=1)
        try:
            h.dspload(4, [0x0A02, 0xFF70], zero_dt=False)
            print("lane4 parked")
        except Exception as e:  # noqa: BLE001
            print(f"park skipped: {e}")


if __name__ == "__main__":
    sys.exit(main())
