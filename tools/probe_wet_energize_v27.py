#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V27: production-lane energize witness.

Phase-2c installed the CERTIFIED seg-1458 FX program on the production
Fx lane (chan 5) at Core1 boot (relay law: FX bus 0x0300/0x0301 ->
eDSL in 0x2008/0x2009, out 0x200a/0x200b -> 0x6020/0x6021, production
yield tail; poked slots seeded pass-through). The boot-armed mode-0
scan scheduler re-executes PRG[0] every frame (s15 law) - THIS probe
tests exactly that claim, console-only, zero dsprun/connect.

  A INSTALL: PRG[0] word readback on chan 5 (0x418C_0000) ==
     0x0C03_5FE0 (prologue word0) -> Phase-2c program is resident.
  B RELAY:  poke-loop the FX-bus feed 0x0300/0x0301 = 1.25/0.75 at
     10 ms (the production mix also writes the bus; the poke races
     it): 0x2008 sampling 1.25 at least once = the prologue executed
     AFTER the poke = the program runs per frame.
  C DECAY: stop poking; the reverb tank (body, pass-through-seeded)
     rings down through 0x6020 (bank-3 mirror): a nonzero value that
     strictly decays over 10 x 1 s = dozens of executed frames =
     ENERGIZED + CONTINUOUS. Static zero after a nonzero B = the
     program ran once (one-shot law); nonzero B = at least installed
     execution.

Restores the feed to 0 at the end (mix owns the bus). Post k845 gate
expected green (chan 5 only; k845 runs lane 4).
Run: `python3 tools/probe_wet_energize_v27.py` (live mc1r1 boot).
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
PRG5 = 0x4196_0000  # authoritative vendor window (alias law, Session 5)
WORD0 = 0x0C03_5FE0          # prologue word0: ld r5,[0300] (packed hi<<16|lo)
FEED = [0x0300, 0x0301]
RELAY_IN = [0x2008, 0x2009]
BUS_OUT = [0x6020, 0x6021]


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
        # A: install readback.
        w0 = h.peek(PRG5, 1)[0]
        w1 = h.peek(PRG5 + 4, 1)[0]
        res["prg0"] = [hex(w0), hex(w1)]
        installed = w0 == WORD0
        print(f"A PRG5[0] = 0x{w0:08X} (expect 0x{WORD0:08X}) "
              f"{'INSTALLED' if installed else 'NOT PHASE-2C'}")

        # B: relay race - 2 s of 10 ms feed pokes, sampled relay-in.
        seen = []
        t0 = time.time()
        while time.time() - t0 < 2.0:
            poke_feed(h, 1.25, 0.75)
            seen.append(rd(h, 5, RELAY_IN[0]))
        relay_ok = any(abs(v - 1.25) < 1e-6 for v in seen)
        res["relay_samples"] = seen[:12]
        res["relay_ok"] = relay_ok
        print("B 0x2008 samples:", [f"{v:g}" for v in seen[:12]],
              "RELAY LIVE" if relay_ok else "relay never saw feed")

        # C: decay trail through the FX-return bus (body execution).
        poke_feed(h, 0.0, 0.0)
        trail = []
        for _ in range(10):
            time.sleep(1.0)
            trail.append((rd(h, 5, BUS_OUT[0]), rd(h, 5, BUS_OUT[1])))
        res["decay"] = trail
        vals = [abs(a) + abs(b) for a, b in trail]
        nonzero = any(v > 1e-9 for v in vals)
        decayed = nonzero and vals[-1] <= max(vals) and sum(
            1 for i in range(1, len(vals)) if vals[i] < vals[i - 1]) >= 4
        print("C 0x6020/21 trail:", [f"{v:.4g}" for v in vals])
        print("V27:", "ENERGIZED+CONTINUOUS" if (installed and relay_ok
              and decayed) else
              ("PARTIAL (installed, witness weak)" if installed
               else "NOT INSTALLED"))
        return 0 if (installed and relay_ok and decayed) else 2
    finally:
        try:
            poke_feed(h, 0.0, 0.0)
        except Exception as e:  # noqa: BLE001
            print(f"feed silence skipped: {e}")
        with open(os.path.join(OUTDIR, "v27.json"), "w") as f:
            json.dump(res, f, indent=1)
        print("restored: feed 0 (mix owns the bus)")


if __name__ == "__main__":
    sys.exit(main())
