#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V30: tasking SET completion (master mask).

Session-4 laws: Phase-2c program INSTALLED on lane 5 (PRG readback);
ALL lanes idle 0xF000_0000 (no owner re-issue); mode0-adrs0 connect
pin (1 ms, st=0, visible in wave gaps) does NOT execute; ref2 pins
gate-rejected. The service SET per s14 = connect 0x310 + lane task
mask 0x318 + MASTER task mask 0x4110_2318 (engine-owned: m5 restore
log shows 0x41102318 drifting 0x13/0x27/0x41/0x6C) + yield tail
(INSTALLED, present). The master mask is the ONE untested member.

V30 (console-only, self-restoring):
  A baseline: mode0-adrs0 pin on 5 (V29 shape) -> relay static law.
  B arm + lane 0x318 pin variants (0x7f is default; test 0xff, 0x11).
  C arm + MASTER 0x318 dspslotctl (0x27, 0x7f, 0x13) + lane pin.
  D full SET: lane pins + master mask + dsprun(5,64) kick
     (dsprun = the only proven executor: kick starts the walk).
Witness: relay cell 0x2008 tracks the feed poke-loop (V27 B shape,
proven discrimination). Any TRACK = the energize SET is found ->
wire into boot (module v3). All arms/masks restored (off pins,
master mask back to snapshot).
Run: `python3 tools/probe_wet_energize_v30.py` (live mc1r1 boot).
"""
from __future__ import annotations

import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
ARM0 = 0x3000_0000          # ref3 | mode0 | adrs 0 (st=0 accepted)
DSPM = H.DSP_HW_MAPS[6]
DSP5 = H.DSP_HW_MAPS[5]


def rd_feed_relay(h: H.Mc101Harness, n: float = 2.0) -> list[float]:
    seen = []
    t0 = time.time()
    while time.time() - t0 < n:
        h.poke(H.cell_arm_addr(5, 0x0300, True), H.f32_to_u32(1.25))
        h.poke(H.cell_arm_addr(5, 0x0301, True), H.f32_to_u32(0.75))
        seen.append(H.raw_to_float(
            h.peek(H.cell_arm_addr(5, 0x2008, True), 1)[0]))
    return seen


def main() -> int:
    h = H.Mc101Harness()
    res: dict = {}
    m318 = h.peek(DSPM.ctl_base + 0x318, 1)[0]
    res["master_318_snap"] = hex(m318)
    print(f"master 0x318 snap = 0x{m318:08X}")
    try:
        def trial(tag: str) -> bool:
            seen = rd_feed_relay(h)
            live = any(abs(v - 1.25) < 1e-6 for v in seen)
            res[tag] = [f"{v:g}" for v in seen[:10]]
            res[tag + "_live"] = live
            print(f"{tag}: relay {[f'{v:g}' for v in seen[:10]]} "
                  f"{'TRACK' if live else 'static'}")
            return live

        # A: connect pin baseline (V29 null law, witness re-verified).
        print("pin 310:", h.dspscanpin(5, 0x310, ARM0, on=True))
        a = trial("A_pin310")

        # B: + lane task mask variants.
        for m318v in (0xFF, 0x11):
            print("pin 318:", h.dspscanpin(5, 0x318, m318v, on=True))
            if trial(f"B_lane318_{m318v:02X}"):
                break
            h.dspscanpin(5, 0x318, m318v, on=False)

        # C: + master task mask (engine-owned register; slotctl path).
        for mv in (0x27, 0x7F, 0x13):
            print("master 318:", h.dspslotctl(6, 0x318, mv))
            if trial(f"C_master318_{mv:02X}"):
                break
            h.dspslotctl(6, 0x318, m318)

        # D: full SET + dsprun kick (walk-starter).
        print("dsprun kick:", h.dsprun(5, 64, leave_running=True))
        d = trial("D_kick")

        print("V30:", "TASKING SET FOUND" if (a or d) else
              "tasking SET incomplete - tkernel-loop decode is the path")
        return 0 if (a or d) else 2
    finally:
        try:
            h.dspscanpin(5, 0x310, ARM0, on=False)
            h.dspslotctl(6, 0x318, m318)
            h.poke(H.cell_arm_addr(5, 0x0300, True), 0)
            h.poke(H.cell_arm_addr(5, 0x0301, True), 0)
            print("restored: pins off, master mask restored, feed 0")
        except Exception as e:  # noqa: BLE001
            print(f"restore skipped: {e}")
        with open(os.path.join(OUTDIR, "v30.json"), "w") as f:
            json.dump(res, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
