#!/usr/bin/env python3
"""WET-1458 Phase-3 V28: vendor-graph energize witness (armed boot).

Session-8b law: on a console-armed vendor boot (gate 0x602C_BFFC =
0x56523001) the scheduler (seg 3, lane 6) runs, the listed-memcpy
service places seg 42 (BASE) at word 16 + seg 1458 (WET) at word
0x5000, the CONNECT adrs survives (ctl5 = 0xF000_0010), lane 5
executes the BASE program per wave, and `tone 440` streams REAL
signal on the FX bus (feed cells 0x0300 live in SD31). Open: does
the WET slot body execute - do the WET out cells (0x200A/B) and the
bus mirror (0x6020/1) go live and decay?

Witness legs:
  A STATE: ctl/mask rails, dsl keeper cell, placement heads
     (V5/L5 word 16 = 0x3604FF75, word 0x5000 = 0x0A02FF71).
  B TONE: `tone 440` (real audio through the graph); sample the WET
     relay cells (0x2008/9), WET out (0x200A/B), bus (0x6020/1),
     bank-3 tail (0x60A0+i), and sweep the three data-bank windows
     for ANY nonzero cell (the discovery leg).
  C DECAY: tone off; WET out + bus sampled 5 s - nonzero-then-decay
     = reverb tank executing = ENERGIZE CERTIFIED.

Ends disarmed: gate poked to 0, reboot, plain-boot sanity
(relay word 0 resident). JSON log: /tmp/opencode/wet1458_p2/v28.json

Usage: python3 tools/probe_wet_energize_v28.py [--tone 440]
       [--seconds 6] [--runs 1]
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)

GATE = 0x602C_BFFC
MAGIC = 0x5652_3001
V5 = 0x4196_0000            # vendor PRG view, chan 5
L5 = 0x4187_8000           # legacy executor PRG window, chan 5
HEAD42 = 0x3604_FF75        # seg-42 word 16 head (V33-certified)
HEAD1458 = 0x0A02_FF71      # seg-1458 slot head
CTL5, CTL6 = 0x4110_9310, 0x4110_2310
MASK5, MASK6 = 0x4110_9318, 0x4110_2318
KEEPER = 0x2008_8F08        # dsl result cell (0xA301 acked / A300)
STAMP = 0x2008_8F00         # Core1 1 ms liveness stamp

# Witness cells (harness cell law: bank<<13 | off, chan 5)
CELLS = {
    "feed0": 0x0300, "feed1": 0x0301,          # bank 0: FX bus in
    "relay0": 0x2008, "relay1": 0x2009,        # bank 1: program in
    "wet_out0": 0x200A, "wet_out1": 0x200B,    # bank 1: WET out
    "bus0": 0x6020, "bus1": 0x6021,            # bank 3: production bus
    "tail0": 0x60A0, "tail1": 0x60A1, "tail2": 0x60A2, "tail3": 0x60A3,
}
SCAN_WINDOWS = [("bank0", 0x4190_0000, 0x800),
                ("bank1", 0x4191_0000, 0x800),
                ("bank3", 0x4113_E000, 0x2000)]


def arm(h: H.Mc101Harness) -> None:
    h.poke(GATE, MAGIC)
    h.ser.write(b"reboot\r\n")
    time.sleep(25)


def reconnect() -> H.Mc101Harness:
    for _ in range(8):
        try:
            return H.Mc101Harness()
        except Exception:
            time.sleep(8)
    raise RuntimeError("no console after reboot")


def state(h: H.Mc101Harness) -> dict:
    s = {
        "ctl5": h.peek(CTL5, 1)[0], "ctl6": h.peek(CTL6, 1)[0],
        "mask5": h.peek(MASK5, 1)[0], "mask6": h.peek(MASK6, 1)[0],
        "keeper": h.peek(KEEPER, 1)[0],
        "v5_w16": h.peek(V5 + 0x40, 1)[0], "l5_w16": h.peek(L5 + 0x40, 1)[0],
        "v5_slot": h.peek(V5 + 0x5000 * 4, 1)[0],
        "l5_slot": h.peek(L5 + 0x5000 * 4, 1)[0],
    }
    s["stamp"] = h.peek(STAMP, 1)[0]
    return s


def cell_sample(h: H.Mc101Harness) -> dict:
    return {k: h.peek(H.cell_arm_addr(5, c, raw_view=True), 1)[0]
            for k, c in CELLS.items()}


def bank_scan(h: H.Mc101Harness) -> dict:
    """Sweep the ARM-mirrored data banks; report nonzero (addr, val).

    PEEK LAW: the console peek takes at most 64 words - the v28
    0x100-word peeks all raised and were swallowed = fake zero-hit
    scans; chunk at 64.
    """
    hits = {}
    for _, base, words in SCAN_WINDOWS:
        for off in range(0, words, 64):
            n = min(64, words - off)
            vals = h.peek(base + off * 4, n)
            for i, v in enumerate(vals):
                if v:
                    hits[hex(base + (off + i) * 4)] = v
    return hits


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--tone", type=int, default=440)
    ap.add_argument("--seconds", type=float, default=100.0)
    ap.add_argument("--runs", type=int, default=1)
    args = ap.parse_args()
    log = {"tone_hz": args.tone, "runs": []}

    for run in range(args.runs):
        h = H.Mc101Harness()
        arm(h)
        h = reconnect()
        rec = {"run": run, "ver": h.ver()[:40], "state0": state(h)}
        h.cmd("tone 440", "OK tone")
        t0 = time.time()
        samples, scans = [], []
        # scheduler settle law (v5.3): the graph can come alive
        # MINUTES into the same boot - sample the full timeline:
        # 2 Hz cell samples, bank sweeps at 10/30/60/90 s.
        next_scan = 0
        scan_at = [10.0, 30.0, 60.0, 90.0]
        while time.time() - t0 < args.seconds:
            t = time.time() - t0
            samples.append({"t": round(t, 2), **cell_sample(h)})
            if next_scan < len(scan_at) and t >= scan_at[next_scan]:
                next_scan += 1
                scans.append({"t": round(t, 2), "nonzero": bank_scan(h)})
            time.sleep(0.45)
        rec["state1"] = state(h)
        rec["samples"] = samples
        rec["scans"] = scans
        h.cmd("tone off", "OK tone")
        decay = []
        t0 = time.time()
        while time.time() - t0 < 5.0:
            decay.append({"t": round(time.time() - t0, 2), **cell_sample(h)})
            time.sleep(0.25)
        rec["decay"] = decay
        log["runs"].append(rec)
        print(f"run {run}: state0={rec['state0']}")
        nzlines = [s for s in samples
                   if any(v for k, v in s.items() if k != "t")]
        print(f"  tone samples: {len(nzlines)} nonzero of {len(samples)}")
        for s in nzlines[:16]:
            print(f"  t={s['t']}: "
                  f"{ {k: hex(v) for k, v in s.items() if k != 't' and v} }")
        for sc in scans:
            print(f"  scan t={sc['t']}: {len(sc['nonzero'])} hits")
        for d in decay:
            nz = {k: hex(v) for k, v in d.items() if k != "t" and v}
            if nz:
                print(f"  decay t={d['t']}: {nz}")

    # restore: disarm + plain boot sanity
    h.poke(GATE, 0)
    h.ser.write(b"reboot\r\n")
    time.sleep(25)
    h = reconnect()
    plain = {"ver": h.ver()[:40], "gate": h.peek(GATE, 1)[0],
             "l5_w0": h.peek(L5, 1)[0]}
    log["plain_restore"] = plain
    print("plain restore:", plain)

    path = os.path.join(OUTDIR, "v28.json")
    with open(path, "w") as f:
        json.dump(log, f)
    print("wrote", path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
