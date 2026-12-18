#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V25: passive-tasking test on the m5 rail.

V24 lesson (measured): hand-transcribed m5 mechanics stay flat while
m5_run (its snapshot + restore + read rails, green re-run today) is
live. V25 therefore rides m5_run's rails VERBATIM and changes only
the question asked:

  CONTROL run: m5_run(own image) = the proven energize witness
     (tapreq_h4 x24 at word 324 under connect 0x3200_0144 -> P9
     0x4013 counts ~511 => the scheduler services the task region).
  PASSIVE run: image = m5's image UNCHANGED, sequence = m5_run MINUS
     the dsprun and MINUS the DSPM_RUN connect poke (restored):
     load + feed + the V19 boot arm set (master mode2 adrs 0) and
     read P9/results at 0.1/0.4/1.2 s. P9 0x4013 climbing = the boot
     arming alone drives task service = ENERGIZED (the campaign
     goal); static = boot arms do not drive the task region.

Self-restoring via m5's restore_all; post k845 gate expected green.
Run: `python3 tools/probe_wet_energize_v25.py` (live mc1r1 boot).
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
BOOT_ARMS = [(0, 0x3200_0000), (1, 0x3000_0000), (2, 0x3200_0000),
             (3, 0x3000_0000), (6, 0x3200_0000)]
MIRRORS = {t: 0x60A0 + i for i, t in enumerate(M5.TAPS)}


def passive_run(h: H.Mc101Harness, img: list[int], tag: str) -> dict:
    """m5_run minus dsprun minus DSPM_RUN poke: boot arms only."""
    H.zero_dt_cells_on_dsp(h, 6, [0x0300],
                           list(range(0x4000, 0x406A)) + [M5.RING_IN],
                           sorted(MIRRORS.values()))
    h.dspload(6, img, zero_dt=False)
    for ch, w in BOOT_ARMS:
        h.dspslotctl(ch, 0x310, w)
    h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.5))
    row: dict = {}
    for settle in (0.1, 0.4, 1.2):
        time.sleep(settle)
        row = {t: H.raw_to_float(h.peek(
            H.cell_arm_addr(6, MIRRORS[t], raw_view=True), 1)[0])
            for t in M5.TAPS}
        print(f"{tag} +{settle}s: " + "  ".join(
            f"[{t:04X}]->{row[t]:+.4g}" for t in M5.TAPS))
    return row


def main() -> int:
    h = H.Mc101Harness()
    img = M5.image()
    res: dict = {}
    snap = M5.snapshot(h)
    try:
        ctl = M5.m5_run(h, snap, img, "V25-CTL")
        res["control"] = ctl
        ctl_live = "0x4013" in ctl["shifted"]
        print(f"CONTROL shifted={ctl['shifted']} live={ctl_live}")

        pas = passive_run(h, img, "V25-PAS")
        res["passive"] = {hex(k): v for k, v in pas.items()}
        moved = abs(pas.get(0x4013, 0.0)) > 1e-9 or abs(pas.get(0x4014, 0.0)) > 1e-9
        res["passive_moved"] = moved

        # C: CLIMB monitor - is passive service CONTINUOUS? re-zero,
        # keep the arms, feed, and watch the tapreq counter cell for
        # monotonic growth over 12 x 2 s (a climbing P9 0x4013 = live
        # per-frame service; a constant = one-shot store after load).
        H.zero_dt_cells_on_dsp(h, 6, [0x0300],
                               list(range(0x4000, 0x406A)) + [M5.RING_IN],
                               sorted(MIRRORS.values()))
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.5))
        climb = []
        for _ in range(12):
            time.sleep(2.0)
            climb.append(H.raw_to_float(h.peek(
                H.cell_arm_addr(6, MIRRORS[0x4013], raw_view=True), 1)[0]))
        res["climb"] = climb
        climbing = len(set(climb)) > 1
        res["climbing"] = climbing
        print("V25-CLIMB P9[4013]:", [f"{v:g}" for v in climb],
              "CLIMBING" if climbing else "constant (one-shot)")

        # D: FEED-TRACK - change the feed (0.25) with NO reload and NO
        # re-arm: if P9 0x4014/0x401A follow the new value, passive
        # service is LIVE and continuous (the WET parameter law runs
        # per-frame); if P9 keeps 0.5, the earlier stores were one-shot.
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(0.25))
        track = []
        for _ in range(6):
            time.sleep(2.0)
            track.append((
                H.raw_to_float(h.peek(
                    H.cell_arm_addr(6, MIRRORS[0x4014], raw_view=True), 1)[0]),
                H.raw_to_float(h.peek(
                    H.cell_arm_addr(6, MIRRORS[0x401A], raw_view=True), 1)[0])))
        res["feed_track"] = track
        tracked = any(abs(a - 0.25) < 1e-6 or abs(b - 0.25) < 1e-6
                      for a, b in track)
        res["feed_tracked"] = tracked
        print("V25-TRACK P9[4014,401A]:", [(f"{a:g}", f"{b:g}") for a, b in track],
              "FOLLOW FEED" if tracked else "stale (one-shot confirmed)")
        continuous = climbing or res.get("feed_tracked", False)
        print("V25:", "ENERGIZED+CONTINUOUS" if (ctl_live and continuous) else
              ("ENERGIZED (one-shot)" if (ctl_live and moved) else
               ("control dead - inconclusive" if not ctl_live else "null")))
        return 0 if (ctl_live and continuous) else 2
    finally:
        with open(os.path.join(OUTDIR, "v25.json"), "w") as f:
            json.dump(res, f, indent=1)
        try:
            h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)
            M5.restore_all(h, snap)
            print("restored: lane 6 parked, snapshot restored")
        except Exception as e:  # noqa: BLE001
            print(f"cleanup skipped: {e}")


if __name__ == "__main__":
    sys.exit(main())
