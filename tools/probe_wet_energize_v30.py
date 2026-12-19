#!/usr/bin/env python3
"""WET-1458 Phase-1b V30: vendor vs eDSL WET-boot CAM compare.

v5.3 law: the WET energize witness on mc1r1 is the lane-5 DATA
banks (dt0/dt1 raw mirrors) - the production-bus IOMD window is
read-dead (returns PRG residue). v6 adds the swap boot: gate value
0x5652_3001 = vendor slot body (entry adrs 0xA220), 0x5652_3002 =
the certified eDSL WET build (entry word 0, adrs 0xA000) - same
graph, same placement address.

Per boot (A = vendor, B = eDSL), identical protocol:
  A1 state: ctl5 (expect 0xF000_A220 / 0xF000_A000), rails, heads.
  B  tone 440 ON, 60 s: 2 Hz series on the WET interface cells
     (feed 0x0300/1, in 0x2008/9, out 0x200A/B - dt1 readable) +
     the pair/audio band (dt0 0x5F-0x6E); CAM sweep at t=2.
  C  tone OFF, 40 s: same series (decay trajectory) + CAM 2/12/22.

Verdict surface: per-cell float trajectories, movement counts,
post-tone persistence. JSON: /tmp/opencode/wet1458_p2/v30.json

Usage: python3 tools/probe_wet_energize_v30.py [--seconds 60]
       [--tail 40] [--runs vendor,edsl]
"""
from __future__ import annotations

import argparse
import json
import os
import struct
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)

GATE = 0x602C_BFFC
MAGIC_VENDOR = 0x5652_3001
MAGIC_EDSL = 0x5652_3002
MAGIC_STRADDLE = 0x5652_3003
MAGIC_NEUT = 0x5652_3004
MAGIC = {"vendor": MAGIC_VENDOR, "edsl": MAGIC_EDSL,
         "straddle": MAGIC_STRADDLE, "neut": MAGIC_NEUT}
V5 = 0x4196_0000
L5 = 0x4187_8000
CTL5, CTL6 = 0x4110_9310, 0x4110_2310
KEEPER = 0x2008_8F08
STAMP = 0x2008_8F00
CELLS = {
    "feed0": 0x0300, "feed1": 0x0301,          # bank 0: FX bus in
    "relay0": 0x2008, "relay1": 0x2009,        # bank 1: WET in
    "wet_out0": 0x200A, "wet_out1": 0x200B,    # bank 1: WET out
}
BAND0 = [0x4190_017C + 4 * i for i in range(16)]   # pair/audio band
WETC = [0x4191_0020, 0x4191_0024, 0x4191_0028, 0x4191_002C]
BANKS = [("bank0", 0x4190_0000, 0x400, 16),   # v7.4: span 0x240->0x400
         # covers the energized surface: witness 0x0100/0x0101,
         # feed 0x0300/0x0301, body dry store 0x03BC/0x03BE
         ("bank1", 0x4191_0000, 0x100, 16),
         ("tank", 0x4191_0DE0, 0x40, 16)]


def f32(w: int) -> float:
    return struct.unpack("<f", struct.pack("<I", w))[0]


def dec(v: int):
    f = f32(v)
    if 1e-30 < abs(f) < 1e30:
        return round(f, 6)
    return f"0x{v:08X}"


def reconnect() -> H.Mc101Harness:
    for _ in range(8):
        try:
            return H.Mc101Harness()
        except Exception:
            time.sleep(8)
    raise RuntimeError("no console after reboot")


def cam(h: H.Mc101Harness) -> tuple:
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


def series_sample(h: H.Mc101Harness) -> dict:
    out = {}
    for k, c in CELLS.items():
        v = h.peek(H.cell_arm_addr(5, c, raw_view=True), 1)[0]
        if v:
            out[k] = v
    for a in BAND0 + WETC:
        v = h.peek(a, 1)[0]
        if v:
            out[f"@{a:08X}"] = v
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seconds", type=float, default=60.0)
    ap.add_argument("--tail", type=float, default=40.0)
    ap.add_argument("--runs", default="vendor,edsl")
    args = ap.parse_args()
    runs = [(r, MAGIC[r]) for r in args.runs.split(",")]
    log = {"protocol": {"seconds": args.seconds, "tail": args.tail},
           "boots": []}

    for name, magic in runs:
        h = H.Mc101Harness()
        h.poke(GATE, magic)
        h.ser.write(b"reboot\r\n")
        time.sleep(25)
        h = reconnect()
        rec = {"boot": name, "magic": hex(magic), "ver": h.ver()[:40],
               "ctl5": h.peek(CTL5, 1)[0], "ctl6": h.peek(CTL6, 1)[0],
               "keeper": h.peek(KEEPER, 1)[0],
               "v5_slot": h.peek(V5 + 0x5000 * 4, 1)[0],
               "v5_s15": h.peek(V5 + 0x5490 * 4, 1)[0],
               "l5_w16": h.peek(L5 + 0x40, 1)[0]}
        print(f"== BOOT {name}: ctl5={hex(rec['ctl5'])} "
              f"ctl6={hex(rec['ctl6'])} slot-head={hex(rec['v5_slot'])} "
              f"s15-head={hex(rec['v5_s15'])}")
        tone = h.cmd("tone 440", "OK tone")
        rec["tone"] = tone
        tone_rows = {}
        t0 = time.time()
        cam_at = [2.0]
        done = []
        while time.time() - t0 < args.seconds:
            t = round(time.time() - t0, 2)
            if len(done) < len(cam_at) and t >= cam_at[len(done)]:
                done.append(t)
                hits, skipped, h = cam(h)
                print(f"  tone cam t={t}: {len(hits)} hits, "
                      f"{len(skipped)} skips")
                for nm, addr, v in hits:
                    tone_rows.setdefault(f"{nm}@{addr:08X}", []).append((t, v))
            s = series_sample(h)
            for k, v in s.items():
                tone_rows.setdefault(k, []).append((t, v))
            time.sleep(0.4)
        rec["tone_off"] = h.cmd("tone off", "OK tone")
        tail_rows = {}
        t0 = time.time()
        cam_at = [2.0, 12.0, 22.0]
        done = []
        while time.time() - t0 < args.tail:
            t = round(time.time() - t0, 2)
            if len(done) < len(cam_at) and t >= cam_at[len(done)]:
                done.append(t)
                hits, skipped, h = cam(h)
                print(f"  tail cam t={t}: {len(hits)} hits")
                for nm, addr, v in hits:
                    tail_rows.setdefault(f"{nm}@{addr:08X}", []).append((t, v))
            s = series_sample(h)
            for k, v in s.items():
                tail_rows.setdefault(k, []).append((t, v))
            time.sleep(0.4)
        rec["tone_rows"] = {k: [(t, dec(v)) for t, v in vals[:40]]
                            for k, vals in tone_rows.items()}
        rec["tail_rows"] = {k: [(t, dec(v)) for t, v in vals[:40]]
                            for k, vals in tail_rows.items()}
        for k in ("feed0", "feed1", "relay0", "relay1", "wet_out0", "wet_out1"):
            print(f"  {k}: tone={rec['tone_rows'].get(k, 'silent')[:6]} "
                  f"tail={rec['tail_rows'].get(k, 'silent')[:6]}")
        moving = sum(1 for vals in tail_rows.values() if len(vals) > 1)
        print(f"  tail: {len(tail_rows)} live cells, {moving} with "
              f"trajectories")
        log["boots"].append(rec)

    h.poke(GATE, 0)
    h.ser.write(b"reboot\r\n")
    time.sleep(25)
    h = reconnect()
    log["plain_restore"] = {"gate": h.peek(GATE, 1)[0],
                            "l5_w0": h.peek(L5, 1)[0]}
    print("plain restore:", log["plain_restore"])
    path = os.path.join(OUTDIR, "v30.json")
    with open(path, "w") as f:
        json.dump(log, f)
    print("wrote", path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
