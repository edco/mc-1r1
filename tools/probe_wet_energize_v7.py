#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase 2 V7: full morning-energize recipe + periodic re-arm.

V6 (v6.json) facts: engine connect HOLDS (310_6 = F0000144 in every sample),
master id-3 resident + free-running, master/DSP5 task arms ACCEPTED (st=0),
W1 hammer ran — but sys04 locked at 0x41 and the +0x318 live state WALKS
(0x40/0x6C/0x3F): the scheduler overwrites the mask state continuously
(hardware aging, memo R2 / W2 "OS rewrites expected"). Morning-energized
regime = sys04 0x04 STABLE = task-2 (DCO1) service lock. Missing levers per
the morning sequence: E5 set-12 effect knobs (C001/C002/C004 — the effect DMA
clock is idle at zero knobs) and ARMING PERSISTENCE (single writes get aged
out; the morning arms survived because probes re-touched registers for ~30 min).

V7 = V6 + E5 knobs held on + a re-arm loop: every 5s re-write master +0x318
(via dspslotctl, engine path) + sys+0x04 |= 0x7F (engine-owned dynamic; the
DspLoad path re-asserts the same value), with a 1s W1 send-hammer, monitoring
for single-bit sys04 convergence (stable 3x) for up to 120s. On convergence:
P9 (window-preserving) + DT2 detector rounds x3; LIVE = 4014->4018 carry +
DT2 non-zero, 3 consecutive.
Cleanup on every exit: park, ENV restore, reg restore, k845 Control A/B.
Logs: /tmp/opencode/wet1458_p2/v7.json
"""
from __future__ import annotations

import datetime
import json
import os
import re
import struct
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
WS = os.path.dirname(ROOT)
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_m5_energize as M5  # noqa: E402
from probe_wet_fingerprint import dt2_scan, p9_state, task_masks  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
os.environ["MC1458_SKIP_B2ZERO"] = "1"

DSPM_RUN, DSPM_MASK = 0x4110_2310, 0x4110_2318
DSP5_MASK, SYS04 = 0x4110_9318, 0x4110_0004
K845_CMD = [
    sys.executable, os.path.join(HERE, "dsp_silicon_harness.py"), "compare",
    "--dsp", "4", "--prog-a", "stock:845",
    "--prog-b", "roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json",
    "--in-cells", "2030,2031", "--out-cells", "2032,2033",
    "--samples", "16", "--seed-bank6-auto",
]
PARK = [0x0A02, 0xFF70]
KNOBS = {0xC001: 1.0, 0xC002: 0.5, 0xC004: 0.5}


def k845_gate(tag: str) -> int:
    r = subprocess.run(K845_CMD, cwd=WS, capture_output=True, text=True, timeout=900)
    tail = (r.stdout + r.stderr).strip().splitlines()[-1] if r.stdout.strip() else "NO OUT"
    print(f"  k845[{tag}]: rc={r.returncode} :: {tail[:100]}")
    return r.returncode


def st_of(resp: str) -> int:
    m = re.search(r"st=(\d+)", resp)
    return int(m.group(1)) if m else -1


def main() -> int:
    results: dict = {"ts": datetime.datetime.now().isoformat(timespec="seconds")}

    def save() -> None:
        with open(os.path.join(OUTDIR, "v7.json"), "w") as f:
            json.dump(results, f, indent=1)

    if k845_gate("pre") != 0:
        print("ABORT: k845 pre-gate not bit-exact")
        return 3
    h = H.Mc101Harness()
    env_snap: dict = {}
    live = False
    snap = {}
    try:
        print("Device:", h.ver())
        snap = M5.snapshot(h)
        if not M5.rehearse(h, snap):
            return 3
        results["rehearsal_ok"] = True

        words3, _ = H.load_stock_segment(3)
        ld = h.dspload(6, words3, zero_dt=False)
        print(f"master id-3 load: {ld['resp']}")
        if st_of(ld["resp"]) != 0:
            return 3
        h.dsprun(6, 0, leave_running=True)

        # E5 set-12 effect knobs (the effect DMA clock gate).
        for ch in (4, 5):
            for knob in KNOBS:
                base = H.ENV_BASES[ch] + (knob & 0x3FF) * 16
                env_snap[(ch, knob)] = [h.peek(base + o, 1)[0] for o in (0x0, 0x8, 0xC)]
            for knob, v in KNOBS.items():
                H.write_bank6_cell(h, ch, knob, v)
        print("E5 knobs set (C001=1.0 C002=0.5 C004=0.5, DSP4+DSP5)")

        hammer_addr = H.cell_arm_addr(5, 0x200A, raw_view=False)
        w05 = struct.unpack("<I", struct.pack("<f", 0.5))[0]

        samples, stable_run, converged_at, last = [], 0, None, None
        t_end = time.time() + 120.0
        i = 0
        while time.time() < t_end and converged_at is None:
            # re-arm wave (engine path for +0x318; sys+0x04 = engine-owned dyn)
            cur = h.peek(DSPM_MASK, 1)[0]
            h.dspslotctl(6, 0x318, (7 << 28) | (cur & 0x7F) | 0x7F)
            cur5 = h.peek(DSP5_MASK, 1)[0]
            h.dspslotctl(5, 0x318, (7 << 28) | (cur5 & 0x7F) | (1 << 5))
            h.poke(SYS04, h.peek(SYS04, 1)[0] | 0x7F)
            h.dspslotctl(6, 0x310, 0x3200_0144)  # re-connect (in case aged out)
            for _ in range(120):
                h.poke(hammer_addr, w05)
                time.sleep(0.001)
            time.sleep(1.5)
            tm = task_masks(h)
            key = (tm["sys04"], tm["masks318"][6], tm["masks318"][5], tm["run310"][6])
            samples.append({
                "i": i, "sys04": f"0x{tm['sys04']:02X}",
                "m318_6": f"0x{tm['masks318'][6]:08X}", "m318_5": f"0x{tm['masks318'][5]:08X}",
                "run310_6": f"0x{tm['run310'][6]:08X}",
            })
            if key == last:
                stable_run += 1
            else:
                stable_run = 0
            last = key
            single_bit = tm["sys04"] and not (tm["sys04"] & (tm["sys04"] - 1))
            if stable_run >= 2 and single_bit:
                converged_at = i
            print(f"  wave {i}: sys04=0x{tm['sys04']:02X} 318_6=0x{tm['masks318'][6]:08X} "
                  f"318_5=0x{tm['masks318'][5]:08X} 310_6=0x{tm['run310'][6]:08X} "
                  f"stable={stable_run}")
            i += 1
            save()
        results["samples"] = samples
        results["converged_at"] = converged_at

        if converged_at is not None:
            print(f"CONVERGED at wave {converged_at} — detector rounds x3")
            rounds = []
            for _ in range(3):
                time.sleep(0.5)
                p9 = p9_state(h)
                dt2 = dt2_scan(h)
                carries = [t for t, vals in p9["taps"].items()
                           if t not in ("0x4014", "0x401A")
                           and any(abs(v - 0.5) < 1e-6 for v in vals)]
                dt2_nz = {k: v for lane in dt2.values() for k, v in lane.items() if v}
                rounds.append({"p9": p9["state"], "carries": carries, "dt2_nz": dt2_nz,
                               "taps": {k: v[-1] for k, v in p9["taps"].items()}})
                print(f"  round: p9={p9['state']} carries={carries} dt2={dt2_nz}")
            results["rounds"] = rounds
            live = all(r["carries"] and r["dt2_nz"] for r in rounds)
        results["live"] = live
        save()
        print("V7:", "ENERGIZED" if live else "no convergence / no live detectors")
        return 0 if live else 2
    finally:
        for (ch, knob), (cur, ctl, tgt) in env_snap.items():
            base = H.ENV_BASES[ch] + (knob & 0x3FF) * 16
            h.poke(base + 0x8, ctl)
            h.poke(base + 0xC, tgt)
            h.poke(base + 0x0, cur)
        print("E5 ENV knobs restored")
        h.dspload(6, PARK, zero_dt=False)
        h.poke(DSPM_RUN, snap.get(DSPM_RUN, 0x2000_0000))
        h.poke(DSPM_MASK, snap.get(DSPM_MASK, 0))
        h.poke(DSP5_MASK, snap.get(DSP5_MASK, 0))
        rc = k845_gate("post")
        results["k845_post_rc"] = rc
        save()
        h.close()


if __name__ == "__main__":
    sys.exit(main())
