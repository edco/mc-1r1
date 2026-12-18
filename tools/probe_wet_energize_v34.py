#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V34: vendor DSPM executor on lane 6.

V33 law: full vendor FX-lane stack on lane 5 (seg42@word16,
seg1458@word0x5000, PRG-certified) + mode0 adrs-16 pin = inert.
V27-V31: every direct-MMIO leg is inert; mailbox ports (0x4110_0044)
stay unconsumed. Consolidated law: task service (0x310 connect,
0x318 masks, pair flags, mailbox) is executed by the vendor DSPM
master program = seg 3 (chan 6, 19,523 words, adrs 0) walking the
registry per frame. mc1r1 boots lane 6 = id-3 stub scan body (V18
walk only) = NO service program = nothing consumes tasks.

V34 (reboot-restore):
  1. lane 6 <- vendor seg3 via dspload(6, seg3, word_off=0)
     (bring-up path: chan maps + NOP-fill; word 0 = adrs 0 head).
  2. Kick rail: 0x310(6) = 0x3200_0144 (PROVEN: mode2 task adrs
     324, one-shot burst per write, P9[4013] saturates 511).
  3. Lane 5: seg42@adrs32 + seg1458@word0x5000 (raw pokes) +
     connect pin 0x310(5)=0x3000_0010 + 0x318(5) bit5 (0x20).
  4. Witness: feed-poke loop 0x0300/1=1.25/0.75 sampling relay
     mirror 0x2008 (TRACK = executing); bank3 0x60A0 diff; lane-6
     P9 tap burst (rail service evidence).
  5. `reboot` restores ALL lane state (Core1 boot re-installs;
     scan HW is hardware; QSPI/ini untouched).
Run: `python3 tools/probe_wet_energize_v34.py` (live mc1r1 boot).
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
PRG5 = 0x4196_0000             # authoritative lane-5 PRG view
ARM16 = 0x3000_0010            # lane-5 connect: ref3 mode0 adrs 16
RAIL6 = 0x3200_0144            # lane-6 proven rail: mode2 adrs 324


def relay_sample(h: H.Mc101Harness) -> float:
    return H.raw_to_float(h.peek(H.cell_arm_addr(5, 0x2008, True), 1)[0])


def mirror_scan(h: H.Mc101Harness) -> dict[int, int]:
    base = H.cell_arm_addr(5, 0x60A0, raw_view=True)
    return dict(enumerate(h.peek(base, 16)))


def main() -> int:
    h = H.Mc101Harness()
    res: dict = {}
    seg3, ch3 = H.load_program("stock:3")
    seg42, ch42 = H.load_program("stock:42")
    seg58, ch58 = H.load_program("stock:1458")
    print(f"seg3: {len(seg3)} hw chan{ch3}; seg42: {len(seg42)}; "
          f"seg1458: {len(seg58)}")
    assert ch3 == 6 and ch42 == 5 and ch58 == 5
    try:
        ld = h.dspload(6, seg3, zero_dt=False)
        print("lane6 seg3:", ld["resp"])
        res["seg3_load"] = ld["resp"]
        print("load seg42 @adrs32:", h.dspload(5, seg42,
                                               zero_dt=False, word_off=32))
        words58 = [(seg58[i] << 16) | seg58[i + 1]
                   for i in range(0, len(seg58) - 1, 2)]
        for i, w in enumerate(words58):
            h.poke(PRG5 + (0x5000 + i) * 4, w)
        print("pin lane5:", h.dspscanpin(5, 0x310, ARM16, on=True))
        print("mask lane5 0x318 bit5:", h.dspslotctl(5, 0x318, 0x20))
        print("rail lane6:", h.dspscanpin(6, 0x310, RAIL6, on=True))
        # Witness loop: feed poke + relay sample (V27-B law).
        t0 = time.time()
        seen = []
        while time.time() - t0 < 3.0:
            h.poke(H.cell_arm_addr(5, 0x0300, True), H.f32_to_u32(1.25))
            h.poke(H.cell_arm_addr(5, 0x0301, True), H.f32_to_u32(0.75))
            seen.append(relay_sample(h))
        track = any(abs(v - 1.25) < 1e-6 for v in seen)
        print("relay:", [f"{v:g}" for v in seen[:14]],
              "TRACK" if track else "static")
        m1 = mirror_scan(h)
        time.sleep(0.5)
        m2 = mirror_scan(h)
        dm = [f"{i:02X}:{m1[i]:08X}->{m2[i]:08X}" for i in m1
              if m1[i] != m2[i]]
        print("mirror drift:", len(dm), dm[:6])
        res["relay"] = seen[:30]
        res["mirror_drift"] = dm[:20]
        print("V34:", "DSPM EXECUTOR LIVE" if (track or dm)
              else "DSPM inert - registry arena (SDRAM) is the next leg")
        return 0 if (track or dm) else 2
    finally:
        print("reboot to restore all lane state (Core1 re-installs)")
        try:
            h.cmd("reboot", timeout=5.0)
        except Exception as e:  # noqa: BLE001
            print(f"reboot skipped: {e}")
        with open(os.path.join(OUTDIR, "v34.json"), "w") as f:
            json.dump(res, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
