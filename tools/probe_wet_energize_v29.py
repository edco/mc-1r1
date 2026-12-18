#!/usr/bin/env python3
"""WET-1458 Phase-3 V29: production-bus activity CAM (armed boot).

V28 law: WET out cell 0x200A read 0x16000000 at one 2 Hz sample and
0 elsewhere = the graph writes the production bus in FRAME-BURSTS
(microsecond-scale waves, console-rate sampling aliases them to
zero). This probe is the fine comb: it sweeps the three ARM-mirrored
data banks (bank0 dt0, bank1 dt1, bank3 IOMD-RAW) as fast as the
console allows and keeps a per-cell TIME SERIES, so a cell written
even once during the run is reported with its sample timestamps and
its trajectory (transient vs decaying = the reverb-tank law).

Legs:
  A arm + reboot (gate 0x602C_BFFC = 0x56523001), verify placement
    heads + rails.
  B tone 440 ON; CAM sweep for `--seconds`, collecting every
    nonzero (addr, value) per sample index.
  C tone OFF; CAM sweep `--tail` seconds: WET decay = nonzero cells
    that shrink over time = energize certified.
  D disarm + plain-boot sanity.

JSON: /tmp/opencode/wet1458_p2/v29.json

Usage: python3 tools/probe_wet_energize_v29.py [--seconds 60]
       [--tail 10] [--words 0x1000]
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
V5 = 0x4196_0000
L5 = 0x4187_8000
CTL5, CTL6 = 0x4110_9310, 0x4110_2310
KEEPER = 0x2008_8F08
STAMP = 0x2008_8F00
# Witness cells (cell_arm_addr law): feed, relay in, WET out, bus, tail
CELLS = {
    "feed0": 0x0300, "feed1": 0x0301,          # bank 0: FX bus in
    "relay0": 0x2008, "relay1": 0x2009,        # bank 1: program in
    "wet_out0": 0x200A, "wet_out1": 0x200B,    # bank 1: WET out
    "bus0": 0x6020, "bus1": 0x6021,            # bank 3: production bus
    "tail0": 0x60A0, "tail1": 0x60A1,
    "tail2": 0x60A2, "tail3": 0x60A3,
}
# CAM bands, chunked at 16 words (multi-word IOMD peeks can stall the
# console: TimeoutError - the sweep skips the chunk and resyncs).
# PEEK LAWS (measured v5.3): console peek max 64 words; dt-bank
# window peeks are safe ONLY at 16-word chunks (64-word peeks stall
# the console readline = every chunk skipped + resync); IOMD (bank3)
# window reads return PRG transaction residue (slot-head words) -
# single-word peeks of specific cells are the reliable shape.
BANKS = [("bank0", 0x4190_0000, 0x240, 16),
         ("bank1", 0x4191_0000, 0x100, 16),
         ("tank", 0x4191_0DE0, 0x40, 16)]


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


def cells(h: H.Mc101Harness) -> dict:
    """Fast witness-cell sample (single-word peeks = proven-safe)."""
    return {k: h.peek(H.cell_arm_addr(5, c, raw_view=True), 1)[0]
            for k, c in CELLS.items()}


def cam(h: H.Mc101Harness) -> tuple:
    """One coarse CAM sweep: (hits, harness). Chunk peeks of 16; a
    stalled chunk (serial timeout) is skipped and the console
    reconnected."""
    hits, skipped = [], []
    for name, base, span, chunk in BANKS:
        off = 0
        while off < span:
            n = min(chunk, span - off)
            try:
                vals = h.peek(base + off * 4, n)
            except Exception:
                skipped.append(hex(base + off * 4))
                h = reconnect()
                off += n
                continue
            for i, v in enumerate(vals):
                if v:
                    hits.append((name, base + (off + i) * 4, v))
            off += n
    return hits, skipped, h


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seconds", type=float, default=60.0)
    ap.add_argument("--tail", type=float, default=10.0)
    args = ap.parse_args()
    log = {}

    h = H.Mc101Harness()
    arm(h)
    h = reconnect()
    log["state"] = {
        "ctl5": h.peek(CTL5, 1)[0], "ctl6": h.peek(CTL6, 1)[0],
        "keeper": h.peek(KEEPER, 1)[0],
        "v5_w16": h.peek(V5 + 0x40, 1)[0],
        "v5_slot": h.peek(V5 + 0x5000 * 4, 1)[0],
        "stamp": h.peek(STAMP, 1)[0],
    }
    print("state:", {k: hex(v) for k, v in log["state"].items()})
    tone = h.cmd("tone 440", "OK tone")
    log["tone"] = tone
    print("tone:", tone)

    series = {}
    t0 = time.time()
    sweep = 0
    skipped = []
    cam_at = []
    scan_at = [2.0]
    BAND0 = [0x4190_017C + 4 * i for i in range(16)]
    while time.time() - t0 < args.seconds:
        t = round(time.time() - t0, 2)
        s = cells(h)
        for k, v in s.items():
            if v:
                series.setdefault(k, []).append((t, v))
        for a in BAND0:
            v = h.peek(a, 1)[0]
            if v:
                series.setdefault(f"band0@{hex(a)}", []).append((t, v))
        if len(cam_at) < len(scan_at) and t >= scan_at[len(cam_at)]:
            cam_at.append(t)
            hits, skipped, h = cam(h)
            sweep += 1
            print(f"  cam t={t}: {len(hits)} hits, {len(skipped)} skipped"
                  f" {skipped[:4]}")
            for name, addr, v in hits:
                series.setdefault(f"{name}@{hex(addr)}", []).append((t, v))
        time.sleep(0.4)
    log["tone_sweeps"] = sweep
    log["tone_cam_skips"] = skipped
    print("tone off:", h.cmd("tone off", "OK tone"))

    tail_series = {}
    # DECAY WITNESS (v5.3 law: production-bus IOMD mirror is read-dead
    # on mc1r1 = PRG residue; the FX lane DATA banks are the witness):
    # sample the dt0 pair/audio band (cells 0x5C-0x90) at 2 Hz for
    # tail seconds after tone-off + CAM snapshots at 2/12/22 s.
    BAND0 = [0x4190_017C + 4 * i for i in range(16)]
    t0 = time.time()
    tail_cams = [2.0, 12.0, 22.0]
    done_cams = []
    while time.time() - t0 < args.tail:
        t = round(time.time() - t0, 2)
        if len(done_cams) < len(tail_cams) and t >= tail_cams[len(done_cams)]:
            done_cams.append(t)
            hits, skipped, h = cam(h)
            print(f"  tail cam t={t}: {len(hits)} hits")
            for name, addr, v in hits:
                tail_series.setdefault(f"{name}@{hex(addr)}", []).append((t, v))
        for a in BAND0:
            v = h.peek(a, 1)[0]
            if v:
                tail_series.setdefault(f"band0@{hex(a)}", []).append((t, v))
        time.sleep(0.45)
    log["tail_sweeps"] = sweep

    def ser(s: dict) -> dict:
        return {k: vals[:12] for k, vals in s.items()}

    log["tone_cells"] = ser(series)
    log["tail_cells"] = ser(tail_series)
    print(f"\nTONE cells ({len(series)} distinct, {sweep} sweeps):")
    for k, vals in ser(series).items():
        print(f"  {k}: {vals}")
    print(f"TAIL cells ({len(tail_series)} distinct):")
    for k, vals in ser(tail_series).items():
        print(f"  {k}: {vals}")

    h.poke(GATE, 0)
    h.ser.write(b"reboot\r\n")
    time.sleep(25)
    h = reconnect()
    log["plain_restore"] = {"gate": h.peek(GATE, 1)[0],
                            "l5_w0": h.peek(L5, 1)[0]}
    print("plain restore:", log["plain_restore"])

    path = os.path.join(OUTDIR, "v29.json")
    with open(path, "w") as f:
        json.dump(log, f)
    print("wrote", path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
