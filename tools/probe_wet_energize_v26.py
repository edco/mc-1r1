#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V26: control-rail feed-track (module scope gate).

V25 law set: passive boot arming = ONE-SHOT task pass (P9 stale after
re-feed). The m5 control rail (dsprun keep + DSPM_RUN connect
0x3200_0144) is the only per-frame task-execution law on mc1r1, but
its FEED-TRACKING was never tested (V25 tested tracking passive only).

V26 = control rail, then re-feed 0.5 -> 0.25 (no reload, no re-arm):
  TRACK (P9 follows): the connect rail sustains per-frame service ->
     the Phase-2c module = a small Core1 service command around this
     law (load + dsprun keep + connect), WET energize is in reach.
  STALE: even the connect rail serves once -> the sustained law is
     missing entirely; Phase-2c needs the full service-loop design
     (mailbox/EDM per spec s14).
Self-restoring (park + m5 restore_all); post k845 gate expected green.
Run: `python3 tools/probe_wet_energize_v26.py` (live mc1r1 boot).
"""
from __future__ import annotations

import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_m5_energize as M5  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
MIRRORS = {t: 0x60A0 + i for i, t in enumerate(M5.TAPS)}


def p9(h: H.Mc101Harness, tap: int) -> float:
    return H.raw_to_float(h.peek(
        H.cell_arm_addr(6, MIRRORS[tap], raw_view=True), 1)[0])


def main() -> int:
    h = H.Mc101Harness()
    img = M5.image()
    res: dict = {}
    snap = M5.snapshot(h)
    try:
        # Control rail, m5 mechanics verbatim.
        H.zero_dt_cells_on_dsp(h, 6, [0x0300],
                               list(range(0x4000, 0x406A)) + [M5.RING_IN],
                               sorted(MIRRORS.values()))
        h.dspload(6, img, zero_dt=False)
        h.dsprun(6, 64, leave_running=True)
        h.poke(M5.DSPM_RUN, M5.CONNECT3)
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.5))
        time.sleep(0.5)
        base = (p9(h, 0x4014), p9(h, 0x401a))
        res["feed05"] = base
        print(f"rail feed 0.5: P9[4014,401A] = {base}")

        # Re-feed 0.25 - no reload, no re-arm: does the rail track?
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.25))
        track = []
        for _ in range(6):
            time.sleep(2.0)
            track.append((p9(h, 0x4014), p9(h, 0x401a)))
        res["track"] = track
        tracked = any(abs(a - 0.25) < 1e-6 or abs(b - 0.25) < 1e-6
                      for a, b in track)
        res["tracked"] = tracked
        print("rail re-feed 0.25:", [(f"{a:g}", f"{b:g}") for a, b in track],
              "TRACK" if tracked else "STALE")

        # Third value for certainty: 0.75.
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.75))
        time.sleep(4.0)
        late = (p9(h, 0x4014), p9(h, 0x401a))
        res["feed075"] = late
        print("rail re-feed 0.75:", tuple(f"{v:g}" for v in late))

        # E: RE-POKE cadence - the minimal service-task hypothesis:
        # re-issue the tasking connect every ~5 ms (host-rate). If P9
        # now TRACKS the feed, the sustained law = periodic connect
        # re-issue (Phase-2c = a Core1 tick task, tiny); if stale,
        # the full mailbox/EDM protocol is required.
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.25))
        t0 = time.time()
        while time.time() - t0 < 10.0:
            h.poke(M5.DSPM_RUN, M5.CONNECT3)
            time.sleep(0.005)
        e = [(p9(h, 0x4014), p9(h, 0x401a))]
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.75))
        t0 = time.time()
        while time.time() - t0 < 6.0:
            h.poke(M5.DSPM_RUN, M5.CONNECT3)
            time.sleep(0.005)
        e.append((p9(h, 0x4014), p9(h, 0x401a)))
        res["repoke"] = e
        rep = abs(e[0][0] - 0.25) < 1e-6 or abs(e[0][1] - 0.25) < 1e-6 \
            or abs(e[1][0] - 0.75) < 1e-6 or abs(e[1][1] - 0.75) < 1e-6
        res["repoke_tracked"] = rep
        print("V26-REPOKE P9:", [(f"{a:g}", f"{b:g}") for a, b in e],
              "TRACK" if rep else "STALE")

        verdict = tracked or rep
        print("V26:", "SERVICE LAW = CONNECT RE-ISSUE (module = Core1 tick task)"
              if (rep and not tracked) else
              ("RAIL CONTINUOUS (module = small service cmd)" if tracked else
               "RAIL ONE-SHOT (module = full service loop)"))
        return 0 if verdict else 2
    finally:
        with open(os.path.join(OUTDIR, "v26.json"), "w") as f:
            json.dump(res, f, indent=1)
        try:
            h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)
            M5.restore_all(h, snap)
            print("restored: lane 6 parked, snapshot restored")
        except Exception as e:  # noqa: BLE001
            print(f"cleanup skipped: {e}")


if __name__ == "__main__":
    sys.exit(main())
