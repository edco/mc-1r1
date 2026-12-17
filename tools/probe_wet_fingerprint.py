#!/usr/bin/env python3
"""seg 1458 wet-leg: streamer FINGERPRINT per capture (Gate-4 attribution, Step 1).

The Phase-2 wet A/B is captured against the LIVE engine streamer state, which is
engine-owned and non-seedable (M4 law). Every wet capture is therefore tagged
with the streamer fingerprint set (Manager 2026-12-17):

  F1 engine task mask: sys 0x4110_0004 + all seven `+0x318` task-mask registers
     (the streamer walked 0x4F->0x80->0x2B->0x04; Phase 2 captured wet at 0x04)
  F2 DT2 floats: lane A kick sys 0x4110_0040/0x44 -> float 0x4115_8000,
     lane B kick sys 0x4110_0050/0x54 -> float 0x4115_8010
     (MC-101 DT2 service, idm1 0x0112D868 / WET_CONNECT_RECIPE.md section 3)
  F3 P9 bank-2 tap map on DSP5 (law-18 frame-tail IOMD mirrors): the window
     shift state — `static` (store-forward +0 only, law 19 boot state),
     `pair+4` (the 4014->4018 stock pairing carries: window shifts +4, law 17
     pairing / M1), `live` (other taps carry non-zero: streamer content flows)
  F4 44.1 kHz counter 0x4110_0030 value + delta, IDM/EDM monitor
     0x4110_0048 / 0x4110_0058 values (IDM mon +0x48, EDM mon +0x58)

A capture whose stock wet reads 0 (streamer dropped, e.g. mask left 0x04) is
INVALID for the wet leg (Rule 2) — the fingerprint is what proves that.

Rig safety (Phase-2 discipline, gate 1): snapshot `+0x310`/`+0x318` (7 slots) +
sys 0x04/0x30/0x40/0x44/0x48/0x50/0x54/0x58 on connect; restore after every run
with STRICT post-verify of the static +0x310 set (engine-owned dynamics are
reported, not failed); park chan-6 with the [0x0A02,0xFF70] end-marker.
Mode `full` (first run of a session) also performs the gate-1 REHEARSAL: a full
poke-restore cycle over the snapshot set + a run-shaped DSPM_RUN mutation + the
chan-6 park, post-verified before any probe proceeds.

Usage:
  python3 mc-1r1/tools/probe_wet_fingerprint.py [full|light] [--port /dev/ttyACM0]

Emits one machine-readable line: `FINGERPRINT {json}` (light skips F3: no DSP5
image load, mask/DT2/counters only).
"""
from __future__ import annotations

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_gain as G  # noqa: E402
import probe_wet_m5_energize as M5  # noqa: E402

TAPS = [0x4013, 0x4014, 0x4015, 0x4018, 0x401a, 0x4026]  # M5 P9 set: +4 pairing visible
DT2_ADDR_SCAN = (0x0, 0x144, 0x145, 0x146, 0x1000, 0x2000, 0x8000, 0x400b)


def task_masks(h: H.Mc101Harness) -> dict:
    out = {}
    out["sys04"] = h.peek(0x4110_0004, 1)[0]
    out["masks318"] = [h.peek(hw.ctl_base + 0x318, 1)[0] for hw in H.DSP_HW_MAPS]
    out["run310"] = [h.peek(hw.ctl_base + 0x310, 1)[0] for hw in H.DSP_HW_MAPS]
    return out


def dt2_scan(h: H.Mc101Harness) -> dict:
    lane_a = {hex(a): M5.dt2_read(h, a) for a in DT2_ADDR_SCAN}
    # lane B: kick sys 0x4110_0050 = word addr, 0x0054 = 0xA000_0000, float @ +0x10
    import time
    lane_b = {}
    for a in (0x0, 0x144, 0x145, 0x146):
        h.poke(0x4110_0050, a)
        h.poke(0x4110_0054, 0xA000_0000)
        for _ in range(60):
            if not (h.peek(0x4110_0054, 1)[0] & 0x8000_0000):
                break
            time.sleep(0.005)
        else:
            lane_b[hex(a)] = None
            continue
        w = h.peek(M5.DT2_B, 1)[0]
        import struct
        lane_b[hex(a)] = struct.unpack("<f", struct.pack("<I", w))[0]
    return {"A": lane_a, "B": lane_b}


def p9_state(h: H.Mc101Harness) -> dict:
    """P9 tap map (probe_wet_gain.p9 framing) with the 4018 pairing tap included.
    Classifies the window shift state; never mutates master/ARM state (DSP5
    program RAM + window + mirrors only; the next capture_run re-zeros)."""
    c0 = h.peek(0x4110_0030, 1)[0] & 0x7F_FFFF
    c1 = h.peek(0x4110_0030, 1)[0] & 0x7F_FFFF
    lines = ["ld r0, [0300]", "st r0, [4014]", "st r0, [401a]"]
    mirrors = {}
    for i, tap in enumerate(TAPS):
        lines.append(f"ld r1, [{tap:04x}]")
        lines.append(f"st r1, [{0x60A0 + i:04x}]")
        mirrors[tap] = 0x60A0 + i
    words = G.build("\n".join(lines))
    body = H.wrap_for_standalone(words, [0x0300], strip_slot_gate=True)
    pad = max(0, H.DEFUSE_TARGET_CYCLES - H.count_image_cycles(body))
    image = body + [0x0001] * pad
    out_cells = [mirrors[t] for t in TAPS]
    in_stream = [[G.TABLE.raw_encode(0.5)]] * 16
    dt = [0x0300] + out_cells
    # Phase-1 decay attribution (probe_wet_decay_probe): MC1458_SKIP_B2ZERO=1 defers
    # the bank-2 window clear so the probe can READ window contents untouched
    # (decay-hygiene isolation; default = prior behavior, byte-identical).
    b2 = None if os.environ.get("MC1458_SKIP_B2ZERO") == "1" else list(range(0x4000, 0x406A))
    H.zero_dt_cells_on_dsp(h, G.CHAN, [0x0300], b2, out_cells)
    trace = H.capture_run(h, G.CHAN, image, [0x0300], out_cells, 16, {},
                          in_stream, dt, None, [], None)
    steady = {}
    for i, t in enumerate(TAPS):
        vals = [H.raw_to_float(row[i]) for row in trace[-4:]]
        steady[f"0x{t:04X}"] = [round(v, 6) for v in vals]
    def carried(t):
        return all(abs(v - 0.5) < 1e-6 for v in steady[f"0x{t:04X}"])
    def zero(t):
        return all(abs(v) < 1e-9 for v in steady[f"0x{t:04X}"])
    state = "static"
    if carried(0x4018):
        state = "pair+4"
    else:
        others = [t for t in TAPS if t not in (0x4014, 0x401a)]
        if any(not zero(t) for t in others):
            state = "live"
    return {"counter0030": [c0, c1], "taps": steady, "state": state}


def main() -> int:
    argv = sys.argv[1:]
    port = "/dev/ttyACM0"
    if "--port" in argv:
        port = argv[argv.index("--port") + 1]
    mode = argv[0] if argv and argv[0] in ("full", "light") else "light"
    h = H.Mc101Harness(port)
    fp: dict = {"mode": mode}
    try:
        fp["ver"] = h.ver()
        snap = M5.snapshot(h)
        if mode == "full":
            fp["rehearsal"] = M5.rehearse(h, snap)
        fp["masks"] = task_masks(h)
        fp["dt2"] = dt2_scan(h)
        if mode == "full":
            fp["p9"] = p9_state(h)
            fp["masks_after_p9"] = task_masks(h)
        # counters after (delta over the run)
        fp["idm_mon_0048"] = h.peek(0x4110_0048, 1)[0]
        fp["edm_mon_0058"] = h.peek(0x4110_0058, 1)[0]
        fp["counter_0030_end"] = h.peek(0x4110_0030, 1)[0]
    finally:
        if os.environ.get("MC1458_SKIP_PARK") == "1":
            # Phase-1 decay attribution: the chan-6 park end-marker is the R1a
            # suspect (DspLoad halts the master + NOP-fills/overwrites its PRG,
            # core1/src/main.rs:403-439). Deferral keeps the master program
            # resident between probes. Default off = prior behavior.
            fp["park_deferred"] = True
        else:
            h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)  # park chan-6 (end-marker)
        fp["restore_ok"] = M5.restore_all(h, snap)
        h.close()
    print("FINGERPRINT " + json.dumps(fp))
    return 0 if fp.get("restore_ok") else 2


if __name__ == "__main__":
    sys.exit(main())
