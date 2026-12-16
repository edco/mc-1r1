#!/usr/bin/env python3
"""M4 bisection: which master write stops the master program from running?

M1 baseline (P9 image, dsprun(6, keep), no register pokes): program ran, tap
0x4018 carried the 0x4014 write. M2 added connect mid-run: taps zero. M3 added
task-bit (prio 7) + mailbox pokes: even the plain [4014] mirror went zero.
This probe runs the M1 image three ways:
  V0 control: M1 exactly, no pokes.
  V1: + dsprun(6, keep) then poke master +0x310 = 0x3200_0144 (connect only).
  V2: + task bit 5 | prio 7 in +0x318, no connect.
  V3: task bit 5 (mask bits preserved, no prio), then connect.
All pokes restore; chan-6 parked. Read the mirrors over the ARM view per P12.
"""
from __future__ import annotations

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_gain as G  # noqa: E402

DSPM_RUN = 0x4110_2310
DSPM_TASK = 0x4110_2318
CONNECT3 = 0x3200_0144
TAPS = [0x4014, 0x4015, 0x4018, 0x401a, 0x4026]


def image() -> list[int]:
    taps = TAPS
    src = "ld r0, [0300]\nst r0, [4014]\nst r0, [401a]\n" + "\n".join(
        f"ld r1, [{t:04x}]\nst r1, [{0x60A0 + i:04x}]"
        for i, t in enumerate(taps))
    words = G.build(src)
    body = H.wrap_for_standalone(words, [0x0300], strip_slot_gate=True)
    pad = max(0, H.DEFUSE_TARGET_CYCLES - H.count_image_cycles(body))
    return body + [0x0001] * pad


def run_variant(h, tag, img, poke_connect, task_bit=None, prio=None):
    mirrors = {t: 0x60A0 + i for i, t in enumerate(TAPS)}
    r310 = h.peek(DSPM_RUN, 1)[0]
    r318 = h.peek(DSPM_TASK, 1)[0]
    H.zero_dt_cells_on_dsp(h, 6, [0x0300], list(range(0x4000, 0x406A)),
                           sorted(mirrors.values()))
    h.dspload(6, img, zero_dt=False)
    try:
        h.dsprun(6, 64, leave_running=True)
        if task_bit is not None:
            v = (r318 & 0x0F_FF) | task_bit
            v |= (prio << 28) if prio is not None else (r318 & 0xF000_0000)
            h.poke(DSPM_TASK, v)
            print(f"{tag}: +0x318 0x{r318:08X} -> 0x{v:08X}")
        if poke_connect:
            h.poke(DSPM_RUN, CONNECT3)
            print(f"{tag}: +0x310 -> 0x{CONNECT3:08X}")
        time.sleep(0.3)
        vals = {t: H.raw_to_float(h.peek(
            H.cell_arm_addr(6, mirrors[t], raw_view=True), 1)[0])
            for t in TAPS}
        print(f"{tag}: " + "  ".join(f"[{t:04X}]->{v:+.4g}"
                                     for t, v in vals.items()))
        running = any(abs(v) > 1e-9 for v in vals.values())
    finally:
        h.poke(DSPM_RUN, r310)
        h.poke(DSPM_TASK, r318)
        h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)
    return running


def main() -> int:
    port = "/dev/ttyACM0"
    args = sys.argv[1:]
    if "--port" in args:
        port = args[args.index("--port") + 1]
    h = H.Mc101Harness(port)
    try:
        print(f"connected: {h.ver()}")
        img = image()
        print(f"image {H.count_image_cycles(img)} cyc (defuse target "
              f"{H.DEFUSE_TARGET_CYCLES})")
        r = {}
        r["V0 control (M1 exact)"] = run_variant(h, "V0", img, False)
        r["V1 connect only"] = run_variant(h, "V1", img, True)
        r["V2 task5|prio7"] = run_variant(h, "V2", img, False, 1 << 5, 7)
        r["V3 task5 (keep prio)+connect"] = run_variant(h, "V3", img, True, 1 << 5)
        print("verdict:", r)
        print(f"post: 0x4110_2310 = 0x{h.peek(DSPM_RUN,1)[0]:08X} "
              f"0x4110_2318 = 0x{h.peek(DSPM_TASK,1)[0]:08X}")
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
