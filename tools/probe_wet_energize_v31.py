#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V31: mailbox port probe (s14 FUN_0112D664).

Vendor kernel service law (decoded): per-task kick =
  spin while 0x4110_0044 (port A cmd) int<0 (bit31 busy = DSP ack
  pending); write port A cmd = 0xC000_0000 | class<<28 | payload,
  port A index = param2; port B = 0x4110_0050/54 (when param_1==0
  both are written); completion = DSP clears busy -> ARM resets to
  0xC000_0000. So the ports are DSP-SERVICE-ACKED: a live DSP
  executor consumes commands (bit31 clears); an idle DSP leaves the
  busy bit set. mc1r1 boot values: 0x0040=0x10/0x0800_0000,
  0x0044=0x0800_0000 (bit31 CLEAR at boot).

V31 (read-mostly, self-restoring):
  A: snapshot 0x4110_0040..58 (16 words) + SRAM shadow (0x20085B9C
     flag) - boot states.
  B: write index port (0x0040 = 0), then cmd port class-kick shapes:
     0xC000_0000 (idle), 0xD000_0000 (class1), 0xC000_0001 - read
     back 20 ms later: bit31 cleared by DSP = executor alive; value
     unchanged = ARM-owned (nobody consumes).
  C: installed-lane witness in parallel: feed poke-loop relay sample
     (mailbox kick = per-frame service for the lane-5 program?).
Restore: ports back to snapshot; feed 0.
Run: `python3 tools/probe_wet_energize_v31.py` (live mc1r1 boot).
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
PORTS = [0x4110_0040 + i * 4 for i in range(6)]


def relay_track(h: H.Mc101Harness, n: float = 1.5) -> list[float]:
    seen = []
    t0 = time.time()
    while time.time() - t0 < n:
        h.poke(H.cell_arm_addr(5, 0x0300, True), H.f32_to_u32(1.25))
        seen.append(H.raw_to_float(
            h.peek(H.cell_arm_addr(5, 0x2008, True), 1)[0]))
    return seen


def main() -> int:
    h = H.Mc101Harness()
    res: dict = {}
    snap = {a: h.peek(a, 1)[0] for a in PORTS}
    res["snapshot"] = {hex(a): hex(v) for a, v in snap.items()}
    print("ports snap:", {hex(a): hex(v) for a, v in snap.items()})
    busy = [(a, "BUSY" if snap[a] >> 31 else "idle")
            for a in (0x4110_0044, 0x4110_0054)]
    print("cmd ports:", busy)
    try:
        # B: class-kick shapes; watch DSP consumption of the busy bit.
        acked = []
        for v in (0xC000_0000, 0xD000_0000, 0xC000_0001, 0xD000_0002):
            h.poke(0x4110_0040, 0)
            h.poke(0x4110_0044, v | 0x8000_0000)
            rb1 = h.peek(0x4110_0044, 1)[0]
            time.sleep(0.02)
            rb2 = h.peek(0x4110_0044, 1)[0]
            row = {"w": hex(v | 0x8000_0000), "t0": hex(rb1), "t20ms": hex(rb2)}
            acked.append((rb1 >> 31) == 1 and (rb2 >> 31) == 0)
            res.setdefault("kicks", []).append(row)
            print("kick:", row)
        res["acked"] = acked
        # C: relay witness during a sustained kick cadence.
        t0 = time.time()
        seen = []
        while time.time() - t0 < 1.5:
            h.poke(0x4110_0040, 0)
            h.poke(0x4110_0044, 0xD000_0001)
            h.poke(H.cell_arm_addr(5, 0x0300, True), H.f32_to_u32(1.25))
            seen.append(H.raw_to_float(
                h.peek(H.cell_arm_addr(5, 0x2008, True), 1)[0]))
        res["kick_relay"] = seen[:14]
        live = any(abs(v - 1.25) < 1e-6 for v in seen)
        print("kick-cadence relay:", [f"{v:g}" for v in seen[:14]],
              "TRACK" if live else "static")
        any_ack = any(acked)
        print("V31:", "MAILBOX EXECUTOR LIVE + SERVICED" if (any_ack and live)
              else ("MAILBOX EXECUTOR LIVE" if any_ack
                    else "ports ARM-owned (idle DSP) - executor program is "
                    "the remaining vendor leg"))
        return 0 if (any_ack and live) else 2
    finally:
        try:
            for a, v in snap.items():
                h.poke(a, v)
            h.poke(H.cell_arm_addr(5, 0x0300, True), 0)
            h.poke(H.cell_arm_addr(5, 0x0301, True), 0)
            print("restored: ports, feed 0")
        except Exception as e:  # noqa: BLE001
            print(f"restore skipped: {e}")
        with open(os.path.join(OUTDIR, "v31.json"), "w") as f:
            json.dump(res, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
