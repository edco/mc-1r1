#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-2b V8: registration energize (Manager-gated scope).

Phase-2 facts: engine connect HOLDS (F0000144); scheduler servicing is
master-program-driven (parked sys04=0x6D stable; running master rotates
sys04/+0x318 at audio rate) — an UNREGISTERED id-3 rotates default tasks.
Phase-2b adds the three registration levers (memo s8 proposal, Manager gate):
  (a) effect program resident at vendor slot 0x4020 ALONGSIDE the master
      scheduler — V4-V7 never had this: the id-3 dspload NOP-FILLED the slot,
      erasing 0x4020. V8 loads id-3 FIRST, task image SECOND at word_off
      0x4020 (offset path: word 0 untouched, no NOP fill, readback-verify).
  (b) consumer slot (DSP5) arms — E6 bit5 + prio 7 via dspslotctl.
  (c) flag-word mirror — dspslotctl 6 004 (DspFlagOrStore 0x0112C2F6):
      g_dwDspFlagWordBA0 = 0x2700_0004 (task-2-only = the morning convergence
      signature). Silicon fact (verified 2026-12-17): mirror takes; the
      0x4110_0004 readback is republished by the scan engine (vendor-identical:
      the register value binds at scan boundaries, so it is RE-ASSERTED in the
      monitor loop).

Acceptance (unchanged, Manager gate): master RUN-resident (id-3 at word 0 —
the V4 precedent, master-safe), liveness triple = wet-nz (P9 4014->4018 carry)
+ DT2 float non-zero, stable >= 3 consecutive rounds.

Sequence: k845 pre-gate -> M5 snapshot+rehearsal (Gate-1) -> id-3 load ->
task image @0x4020 -> dsprun(6,0,keep) -> master +0x318 = 7<<28|0x04 (task-2
mask cmd) -> DSP5 +0x318 E6 arm -> flag word 0x2700_0004 -> connect LAST
(0x3200_2010, mode2 addr 0x2010 = task word addr) -> E5 knobs (C001=1.0
C002=0.5 C004=0.5 on DSP4+5) -> W1 send-hammer -> monitor loop (re-arm wave
every 2s incl. flag-word re-assert, 24 waves) -> detector rounds x3.
Cleanup EVERY exit: park chan-6 (word-0 park word, halts master, Core1 side),
ENV restore, reg restore, k845 Control A/B.
Logs: /tmp/opencode/wet1458_p2/v8.json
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
import probe_wet_energize_v2 as E2  # noqa: E402
import probe_wet_m5_energize as M5  # noqa: E402
from probe_wet_fingerprint import dt2_scan, p9_state, task_masks  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
os.environ["MC1458_SKIP_B2ZERO"] = "1"

DSPM_RUN, DSPM_MASK = 0x4110_2310, 0x4110_2318
DSP5_MASK, SYS04 = 0x4110_9318, 0x4110_0004
FLAG_MIRROR = 0x2008_5BA0
K845_CMD = [
    sys.executable, os.path.join(HERE, "dsp_silicon_harness.py"), "compare",
    "--dsp", "4", "--prog-a", "stock:845",
    "--prog-b", "roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json",
    "--in-cells", "2030,2031", "--out-cells", "2032,2033",
    "--samples", "16", "--seed-bank6-auto",
]
PARK = [0x0A02, 0xFF70]
KNOBS = {0xC001: 1.0, 0xC002: 0.5, 0xC004: 0.5}
TASK_WORD = 0x2010            # word addr of slot 0x4020 (halfword adrs)
CONNECT = 0x3200_0000 | TASK_WORD  # refType 3, mode 2, addr 0x2010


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
        with open(os.path.join(OUTDIR, "v8.json"), "w") as f:
            json.dump(results, f, indent=1)

    if k845_gate("pre") != 0:
        print("ABORT: k845 pre-gate not bit-exact")
        return 3
    h = H.Mc101Harness()
    env_snap: dict = {}
    snap: dict = {}
    live = False
    try:
        print("Device:", h.ver())
        snap = M5.snapshot(h)
        if not M5.rehearse(h, snap):
            print("ABORT: rehearsal failed")
            return 3
        results["rehearsal_ok"] = True

        # (a) registration: master scheduler id-3, then task image at 0x4020.
        words3, _ = H.load_stock_segment(3)
        ld = h.dspload(6, words3, zero_dt=False)
        print(f"master id-3 load: {ld['resp']}")
        if st_of(ld["resp"]) != 0:
            return 3
        img = E2.task_image()
        ld2 = h.dspload(6, img, zero_dt=False, word_off=0x4020)
        print(f"task image @{0x4020:04X} ({len(img)} hw): {ld2['resp']}")
        results["load"] = [ld["resp"], ld2["resp"]]
        if st_of(ld2["resp"]) != 0:
            return 3
        w0 = h.peek(0x4126_0000, 1)[0]
        wt = h.peek(0x4126_0000 + TASK_WORD * 4, 1)[0]
        print(f"  word0=0x{w0:08X} (id-3 head, NOT park) task-word=0x{wt:08X}")
        results["word0"] = f"0x{w0:08X}"
        results["task_word"] = f"0x{wt:08X}"

        h.dsprun(6, 0, leave_running=True)

        # (b) consumer arm + master task-2 mask + (c) flag mirror; connect LAST.
        r_mask = h.dspslotctl(6, 0x318, (7 << 28) | 0x04)
        cur5 = h.peek(DSP5_MASK, 1)[0]
        r_5 = h.dspslotctl(5, 0x318, (7 << 28) | (cur5 & 0x7F) | (1 << 5))
        r_flag = h.dspslotctl(6, 0x004, 0x2700_0004)
        r_conn = h.dspslotctl(6, 0x310, CONNECT)
        print(f"arms: 318_6 {r_mask} | 318_5 {r_5} | flag {r_flag} | conn {r_conn}")
        results["arm_resps"] = [str(r_mask), str(r_5), str(r_flag), str(r_conn)]

        # E5 set-12 knobs (effect DMA clock gate) + W1 send-hammer.
        for ch in (4, 5):
            for knob in KNOBS:
                base = H.ENV_BASES[ch] + (knob & 0x3FF) * 16
                env_snap[(ch, knob)] = [h.peek(base + o, 1)[0] for o in (0x0, 0x8, 0xC)]
            for knob, v in KNOBS.items():
                H.write_bank6_cell(h, ch, knob, v)
        print("E5 knobs set")
        hammer_addr = H.cell_arm_addr(5, 0x200A, raw_view=False)
        w05 = struct.unpack("<I", struct.pack("<f", 0.5))[0]

        # Monitor: 24 waves x 2s; each wave re-asserts mask/flag/connect
        # (scan-boundary binding). Convergence = sys04 single-bit + stable 3x.
        samples, stable_run, converged_at, last = [], 0, None, None
        for i in range(24):
            h.dspslotctl(6, 0x318, (7 << 28) | 0x04)
            h.dspslotctl(6, 0x004, 0x2700_0004)
            h.dspslotctl(6, 0x310, CONNECT)
            for _ in range(120):
                h.poke(hammer_addr, w05)
                time.sleep(0.001)
            time.sleep(1.2)
            tm = task_masks(h)
            key = (tm["sys04"], tm["masks318"][6], tm["masks318"][5], tm["run310"][6])
            samples.append({
                "i": i, "sys04": f"0x{tm['sys04']:02X}",
                "m318_6": f"0x{tm['masks318'][6]:08X}", "m318_5": f"0x{tm['masks318'][5]:08X}",
                "run310_6": f"0x{tm['run310'][6]:08X}",
                "flag_mirror": f"0x{h.peek(FLAG_MIRROR, 1)[0]:08X}",
            })
            if key == last:
                stable_run += 1
            else:
                stable_run = 0
            last = key
            single_bit = tm["sys04"] and not (tm["sys04"] & (tm["sys04"] - 1))
            if stable_run >= 2 and single_bit:
                converged_at = i
            print(f"  wave {i:2d}: sys04=0x{tm['sys04']:02X} 318_6=0x{tm['masks318'][6]:08X} "
                  f"318_5=0x{tm['masks318'][5]:08X} 310_6=0x{tm['run310'][6]:08X} "
                  f"stable={stable_run}")
            if converged_at is not None:
                break
            save()
        results["samples"] = samples
        results["converged_at"] = converged_at

        print("Detector rounds x3 (P9 window-preserving + DT2):")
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
        print("V8:", "ENERGIZED" if live else "no liveness triple")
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
