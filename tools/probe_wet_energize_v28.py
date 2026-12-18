#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V28: Phase-2c lane-5 decomposition.

V27 laws (measured): the Phase-2c program is INSTALLED (PRG5[0]
readback = prologue word0 0x0C03_5FE0 at boot) and passive (V27 B/C)
is STATIC. V28 decomposes the two remaining links on the production
Fx lane (chan 5), console-only:

  A PAYLOAD: feed poke 1.25/0.75, then `dsprun 5` ONE sample with
     leave_running (restore production run state): 0x2008/0x2009 must
     show 1.25/0.75 (relay prologue + chan maps good) and 0x6020/
     0x6021 non-zero (body + epilogue executed). Live rail = the
     program itself is good; V27's static is a SERVICE gap.
  B SERVICE STATE: lane-5 scheduler words: ctl 0x310 (connect/status
     - production law expected mode 0), task mask 0x318, global sys
     flags (0x4110_0004, SRAM DSP_FLAG_WORD), and the 0x6020/21
     producers' state; plus DSPM (chan 6) 0x310 for the scan owner.
  C PASSIVE: re-poke feed and poll 0x2008 for 10 s (fine 1 s cadence).

Interpretation: A live + C static = installed-not-serviced -> the
service law for lane 5 (production scan wave) is the single missing
mechanism; B's words locate it (mode-0 idle walk vs armed).
Run: `python3 tools/probe_wet_energize_v28.py` (live mc1r1 boot).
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
FEED = [0x0300, 0x0301]
RELAY = [0x2008, 0x2009]
OUT_CELLS = [0x200a, 0x200b]
BUS = [0x6020, 0x6021]


def rd(h: H.Mc101Harness, chan: int, cell: int) -> float:
    return H.raw_to_float(h.peek(
        H.cell_arm_addr(chan, cell, raw_view=True), 1)[0])


def poke_feed(h: H.Mc101Harness, a: float, b: float) -> None:
    h.poke(H.cell_arm_addr(5, FEED[0], raw_view=True), H.f32_to_u32(a))
    h.poke(H.cell_arm_addr(5, FEED[1], raw_view=True), H.f32_to_u32(b))


def main() -> int:
    h = H.Mc101Harness()
    res: dict = {}
    try:
        # A: payload rail via dsprun ONE sample (leave running).
        poke_feed(h, 1.25, 0.75)
        r = h.dsprun(5, 1, leave_running=True)
        time.sleep(0.2)
        relay = [rd(h, 5, c) for c in RELAY]
        outc = [rd(h, 5, c) for c in OUT_CELLS]
        bus = [rd(h, 5, c) for c in BUS]
        res["dsprun"] = r
        res["relay"] = relay
        res["out_cells"] = outc
        res["bus"] = bus
        payload = abs(relay[0] - 1.25) < 1e-6 and abs(relay[1] - 0.75) < 1e-6
        print(f"A dsprun(5,1): relay={relay} out={outc} bus={bus} "
              f"{'PAYLOAD LIVE' if payload else 'relay STALE'}")

        # B: scheduler state words (lane 5 + scan owner).
        state = {}
        for ch in (5, 6):
            hw = H.DSP_HW_MAPS[ch]
            state[f"ctl{ch}_310"] = hex(h.peek(hw.ctl_base + 0x310, 1)[0])
            state[f"ctl{ch}_318"] = hex(h.peek(hw.ctl_base + 0x318, 1)[0])
        state["sys_4110_0004"] = hex(h.peek(0x4110_0004, 1)[0])
        res["state"] = state
        print("B state:", state)

        # C: passive poll - does the bus cell follow a fresh feed?
        poke_feed(h, 0.5, 0.25)
        seen = []
        for _ in range(10):
            time.sleep(1.0)
            seen.append(rd(h, 5, RELAY[0]))
        res["passive"] = seen
        moved = any(abs(v - 0.5) < 1e-6 for v in seen)
        print("C passive 0x2008:", [f"{v:g}" for v in seen],
              "SERVICED" if moved else "NOT SERVICED")

        verdict = payload and moved
        print("V28:", "ENERGIZED+SERVICED" if verdict else
              ("INSTALLED, NOT SERVICED (service law = gap)"
               if payload else "PAYLOAD DEAD"))
        return 0 if verdict else 2
    finally:
        try:
            poke_feed(h, 0.0, 0.0)
            h.dsprun(5, 1, leave_running=True)
        except Exception as e:  # noqa: BLE001
            print(f"restore skipped: {e}")
        with open(os.path.join(OUTDIR, "v28.json"), "w") as f:
            json.dump(res, f, indent=1)
        print("restored: feed 0, lane 5 running")


if __name__ == "__main__":
    sys.exit(main())
