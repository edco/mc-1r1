#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V29: lane-5 arm law (mode0 adrs0).

V27/V28 laws: Phase-2c program INSTALLED on lane 5 (PRG readback),
passive STATIC; V28 state: ctl5_310 = 0xF000_0000 = idle walk - lane 5
is NOT in the scan wave, while boot-armed lanes 0..3 carry
0x3000_0000 (refType3 | mode0 | adrs0 = the production service arm).
The vendor arms the FX lane when the effect graph boots (s14 FUN_
6101CACC -> SetExeMode); mc1r1 boots with the lane idle.

V29 (console-only): dspslotctl(5, 0x310, 0x3000_0000) (the HOLDing
path, V19 law), then a 3 s poke-loop of the FX feed 0x0300/0x0301 =
1.25/0.75 sampling the relay cell 0x2008 and the arm word:
  ARM HOLDS (0x310 stays armed) + relay tracks feed = lane 5 SERVICED
     per wave = the WET segment runs per frame on production boot;
     the Phase-2c module adds the boot arm + 1 ms publish.
  ARM RECLAIMED (0x310 back to 0xF0..) = the arm must be re-issued at
     frame rate = scan-pin 1 ms publish (module does that via the
     existing Core1 pin table).
  relay never tracks (both cases) = program execution gap.
Ends by re-issuing boot arms for lanes 0..3+6 (restores their arms);
lane 5 stays armed (FX content = WET reverb until reboot; k845/lane 4
untouched). Run: `python3 tools/probe_wet_energize_v29.py`.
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
ARM5 = 0x3000_0000
BOOT_ARMS = [(0, 0x3200_0000), (1, 0x3000_0000), (2, 0x3200_0000),
             (3, 0x3000_0000), (6, 0x3200_0000)]
FEED = [0x0300, 0x0301]


def rd(h: H.Mc101Harness, cell: int) -> float:
    return H.raw_to_float(h.peek(
        H.cell_arm_addr(5, cell, raw_view=True), 1)[0])


def poke_feed(h: H.Mc101Harness, a: float, b: float) -> None:
    h.poke(H.cell_arm_addr(5, FEED[0], raw_view=True), H.f32_to_u32(a))
    h.poke(H.cell_arm_addr(5, FEED[1], raw_view=True), H.f32_to_u32(b))


def main() -> int:
    h = H.Mc101Harness()
    res: dict = {}
    hw5 = H.DSP_HW_MAPS[5]
    try:
        # Baseline: idle state, no service (V27 law).
        r0 = h.peek(hw5.ctl_base + 0x310, 1)[0]
        print(f"pre arm5 0x310 = 0x{r0:08X}")

        r = h.dspslotctl(5, 0x310, ARM5)
        print("arm:", r)
        time.sleep(0.05)
        armed = h.peek(hw5.ctl_base + 0x310, 1)[0]
        print(f"post arm5 0x310 = 0x{armed:08X}")

        # Feed loop: poke + relay sample (the wave, if servicing lane 5,
        # copies the bus cell into 0x2008 between samples).
        seen = []
        state = []
        t0 = time.time()
        while time.time() - t0 < 3.0:
            poke_feed(h, 1.25, 0.75)
            seen.append(rd(h, 0x2008))
            state.append(hex(h.peek(hw5.ctl_base + 0x310, 1)[0]))
        res["relay"] = seen[:16]
        res["arm_states"] = state[:16]
        tracks = any(abs(v - 1.25) < 1e-6 for v in seen)
        holds = any(int(s, 16) == ARM5 for s in state)
        print("relay:", [f"{v:g}" for v in seen[:16]],
              "TRACKS" if tracks else "static")
        print("arm states:", state[:8], "HOLDS" if holds else "RECLAIMED")

        print("V29:", "LANE5 SERVICED (arm holds)" if (tracks and holds)
              else ("LANE5 SERVICED (1ms publish needed)" if tracks
                    else "relay static - service gap remains"))
        return 0 if tracks else 2
    finally:
        try:
            poke_feed(h, 0.0, 0.0)
            for ch, w in BOOT_ARMS:
                h.dspslotctl(ch, 0x310, w)
            print("restored: feed 0; boot arms re-issued (lane 5 stays armed)")
        except Exception as e:  # noqa: BLE001
            print(f"restore skipped: {e}")
        with open(os.path.join(OUTDIR, "v29.json"), "w") as f:
            json.dump(res, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
