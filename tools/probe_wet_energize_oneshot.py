#!/usr/bin/env python3
"""One-shot WET energize wrapper: register seg1458 as a chan-5 slot consumer +
connect (owner IPC-loop sustained) + task mask/flag arm, then sample the
LIVENESS TRIPLE (P9 tap map / DT2 floats / ring counter) before any drive.

This packages the task-A Step-1 energize sequence (SEGMENT-ENERGIZE-PLAYBOOK §0/§4,
WET_TASKREG_SPEC registration = direct slot-table writes, WET_CONNECT_RECIPE
connect) into ONE snapshot->arm->probe->restore pass so a chain readout is only
interpreted AFTER dispatch is confirmed live.

Rig discipline (PLAYBOOK §0.5 / WET_CONNECT_RECIPE §5):
  - snapshot +0x310/+0x318 (7 slots) + sys set on entry; REHEARSAL the restore
    path first (gate 1); STRICT static post-verify + chan-6 park in `finally`.
  - scheduler registers ONLY via the harness owner ops (dspslotctl / dspscanpin /
    dspbringup / dspload(6)); no raw scheduler poke under a running scheduler.
  - load order: id-3 (slot scheduler, chan6) FIRST, seg1458 offset path SECOND
    (a later full-slot dspload destroys slot content).
  - recovery = console `reboot` (power-cycle only if recovery fails -> owner).

Usage: python3 tools/probe_wet_energize_oneshot.py [--port /dev/ttyACM0]
Emits `ENERGIZE {json}` (the liveness triple + connect/mask states).
"""
from __future__ import annotations

import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_fingerprint as FP  # noqa: E402
import probe_wet_m5_energize as M5  # noqa: E402

# seg1458 native slot word-address (programs.json adrs=0xA000), chan 5 (WET lane).
SEG1458_WORDOFF = 0xA000
CH = 5
PRIO2 = 2 << 28            # vendor enablement priority nibble (DspFlagBitStore)
MODE0_CONSUMER = 0         # consumer lane mode (mode2 illegal on chan4/5, law 0x5CE)
REF3 = 3 << 28


def energize(h: H.Mc101Harness, wave_loops: int = 6) -> dict:
    out: dict = {}
    # --- registration: id-3 (slot scheduler, master chan6) FIRST, offset path SECOND
    id3, _ = H.load_stock_segment(3)
    r_id3 = h.dspload(6, id3, zero_dt=True)
    seg, _ = H.load_stock_segment(1458)
    # @word_off is a standalone PRG-RAM load mode; it never pairs with zero/stage
    # (shared/src/console.rs:320). Word 0 + chan maps are left intact.
    r_seg = h.dspload(CH, seg, zero_dt=False, word_off=SEG1458_WORDOFF)
    out["load_id3"] = r_id3["resp"]
    out["load_seg1458"] = r_seg["resp"]

    # --- lane bring-up (owner, vendor FUN_6103293E)
    out["bringup"] = h.dspbringup(CH)

    # --- connect: owner IPC-loop write, sustained at frame rate by scanpin
    # (ref is scheduler-owned and decays within one ~5.8 ms frame; adrs is write-through)
    connect = REF3 | (MODE0_CONSUMER << 24) | SEG1458_WORDOFF
    out["connect_w"] = h.dspslotctl(CH, 0x310, connect)
    out["connect_pin"] = h.dspscanpin(CH, 0x310, connect, on=True)

    # --- task mask (DspFlagBitStore prio-2 ON) + sys flag slot bit
    mask = (0x58 & ~(1 << 5)) | (1 << 5) | PRIO2
    out["mask_w"] = h.dspslotctl(CH, 0x318, mask)
    out["sysflag_w"] = h.dspslotctl(6, 0x004, PRIO2 | 0x58)

    # --- run the consumer, re-asserting arms per wave (master republishes 0x4110_0004)
    h.dsprun(CH, 64, leave_running=True)
    ring = []
    for w in range(wave_loops):
        h.dspslotctl(CH, 0x318, mask)          # re-assert consumer task bit per wave
        h.dspslotctl(6, 0x004, PRIO2 | 0x58)   # re-assert sys slot bit (master republishes)
        ring.append(h.peek(0x4110_0030, 1)[0] & 0x7F_FFFF)
        time.sleep(0.4)
    out["ring_counter_waves"] = ring
    out["ring_advancing"] = len(set(ring)) > 1

    # --- LIVENESS TRIPLE (the gate) ---
    out["masks"] = FP.task_masks(h)
    out["dt2"] = FP.dt2_scan(h)
    out["p9"] = FP.p9_state(h)
    return out


def main() -> int:
    argv = sys.argv[1:]
    port = "/dev/ttyACM0"
    if "--port" in argv:
        port = argv[argv.index("--port") + 1]
    h = H.Mc101Harness(port)
    res: dict = {"port": port}
    try:
        res["ver"] = h.ver()
        snap = M5.snapshot(h)
        res["rehearsal"] = M5.rehearse(h, snap)   # gate 1: prove restore path first
        res["energize"] = energize(h)
    finally:
        h.dspscanpin(CH, 0x310, 0, on=False)      # drop the connect pin
        h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)  # park chan-6
        res["restore_ok"] = M5.restore_all(h, snap)
        h.close()
    triple = res.get("energize", {})
    p9 = triple.get("p9", {})
    dt2 = triple.get("dt2", {})
    dispatch_live = (
        p9.get("state") in ("pair+4", "live")
        and any(v not in (None, 0.0) for lane in dt2.values() for v in lane.values())
    )
    res["dispatch_confirmed"] = bool(dispatch_live)
    print("ENERGIZE " + json.dumps(res))
    return 0


if __name__ == "__main__":
    sys.exit(main())
