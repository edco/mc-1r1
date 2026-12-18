#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V24: accumulator energize witness (m5 law).

Detector law (control 2026-12-18): the V10-V23 triple (P9/carries/
dt2) is BLIND - static through demonstrated k845 execution. The LIVE
observable: m5 mechanics (probe_wet_m5_energize, re-run green on
scan-pin build) - standalone image on lane 6, `dsprun` THEN poke
DSPM_RUN (0x4110_2310) = connect 0x3200_0144 (mode2, task address
0x144) = CONTINUOUS frame-executed program; cell/mirror reads via
ARM raw mirrors (+0.1/0.4/1.2 s) demonstrably move.

V24 payload: a provably incrementing program - word 0x144 starts
`ld r0,[4014]; add3 r0,r0,#1; st r0,[4014]; st r0,[60a0]` (NOP pad
to 0x144, production yield tail) - cell 0x4014 counts executions,
mirror 0x60A0 (bank 3) is the witness.
  A CONTROL: m5 sequence verbatim (dsprun + DSPM_RUN connect): the
     counter MUST climb. Certifies payload+witness as a pair.
  B PASSIVE: same image, NO dsprun, NO connect poke - only the V19
     boot arm set (master mode2 adrs 0): does the scan walk execute
     the program by itself? climbing = ENERGIZED (the arming goal).
Self-restoring (park 6, restore pins); post k845 gate expected green.
Run: `python3 tools/probe_wet_energize_v24.py` (live mc1r1 boot).
"""
from __future__ import annotations

import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_gain as G  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
CELL, MIRROR = 0x4014, 0x60A0
TASK_ADRS = 0x144               # m5 task address (word 324)
DSPM_RUN = 0x4110_2310
CONNECT3 = 0x3200_0144          # m5 law: ref3 | mode2 | adrs 0x144
PARK = [0x0A02, 0xFF70]
BOOT_ARMS = [(0, 0x3200_0000), (1, 0x3000_0000), (2, 0x3200_0000),
             (3, 0x3000_0000), (6, 0x3200_0000)]


def acc_image() -> list[int]:
    """m5 standalone shape: wrap_for_standalone + defuse pad (s: p9/m5
    proven); accumulate-once cell 0x4014 + mirror store 0x60A0."""
    # m5 shape: head (feed->P9 cells, sets up tapreq ring cell 0x4050)
    # + 24 native tapreq pairs (s9.1: >=24 requests/sample keeps the
    # scheduler servicing = continuous execution) + accumulator tail.
    head = G.build("ld r2, [0300]\nst r2, [4014]\nst r2, [401a]\nst r2, [4050]\n"
                   "st r2, [400a]\nst r2, [400b]\nbic r3, r1, #1.0")
    tapreq = [0x1D04, 0x4050, 0x0C02, 0x3A90]        # m5 verified encoding
    tail = G.build(f"ld r0, [{CELL:04x}]\nadd3 r0, r0, #1\n"
                   f"st r0, [{CELL:04x}]\nst r0, [{MIRROR:04x}]")
    prefix = head + tapreq * 24
    assert len(prefix) <= 324, len(prefix)
    prefix += [0x0001] * (324 - len(prefix))
    body = prefix + tail
    wrapped = H.wrap_for_standalone(body, [0x0300], strip_slot_gate=True)
    # m5 task law: standalone images execute at word 0x144; ensure the
    # padded image keeps a valid landing pad there (NOP pad does).
    pad = max(0, H.DEFUSE_TARGET_CYCLES - H.count_image_cycles(wrapped))
    return wrapped + [0x0001] * pad


def zero_cells(h: H.Mc101Harness) -> None:
    H.zero_dt_cells_on_dsp(h, 6, [0x0300], [CELL], [MIRROR])


def read_mirror(h: H.Mc101Harness) -> int:
    return h.peek(H.cell_arm_addr(6, MIRROR, raw_view=True), 1)[0]


def main() -> int:
    h = H.Mc101Harness()
    res: dict = {}
    img = acc_image()
    print(f"acc image: {len(img)} words, task @0x{TASK_ADRS:03X}")
    try:
        # A: m5 control - proven continuous-execution sequence.
        zero_cells(h)
        h.dspload(6, img, zero_dt=False)
        h.dsprun(6, 64, leave_running=True)
        h.poke(DSPM_RUN, CONNECT3)
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.5))
        a = [read_mirror(h)]
        for _ in range(3):
            time.sleep(1.0)
            a.append(read_mirror(h))
        res["control"] = a
        climbed = a[-1] > a[0]
        print("A CONTROL mirror:", [hex(v) for v in a],
              "CLIMB" if climbed else "flat")

        # B: passive - boot arms only, no dsprun, no connect poke.
        h.poke(DSPM_RUN, 0x2000_0000)          # park master connect
        time.sleep(0.2)
        zero_cells(h)
        h.dspload(6, img, zero_dt=False)
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.5))
        for ch, w in BOOT_ARMS:
            h.dspslotctl(ch, 0x310, w)
        b = []
        for _ in range(6):
            time.sleep(3.0)
            b.append(read_mirror(h))
        moved = any(v != b[0] for v in b[1:])
        res["passive"] = b
        res["passive_moved"] = moved
        print("B PASSIVE mirror:", [hex(v) for v in b],
              "ENERGIZED" if moved else "static")

        energized = moved and climbed
        print("V24:", "ENERGIZED" if energized else
              ("control dead - inconclusive" if not climbed else "null"))
        return 0 if energized else 2
    finally:
        with open(os.path.join(OUTDIR, "v24.json"), "w") as f:
            json.dump(res, f, indent=1)
        try:
            h.poke(DSPM_RUN, 0xF000_0000)
            for ch, w in BOOT_ARMS:
                h.dspslotctl(ch, 0x310, w)
            h.dspload(6, PARK, zero_dt=False)
            print("restored: master connect parked, boot arms re-issued")
        except Exception as e:  # noqa: BLE001
            print(f"cleanup skipped: {e}")


if __name__ == "__main__":
    sys.exit(main())
