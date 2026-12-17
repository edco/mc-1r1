#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase 2 V6: the full morning-energize recipe through the
ENGINE path, with convergence monitoring.

v2 (V1-V5) proved the engine connect HOLDS (live readback F000_0144/F000_2010)
and every k845 gate green, but 3x0.5s detector rounds are too short: the
energized regime of the morning campaign converged over MINUTES
(mask walk 0x4F->0x80->0x2B->0x04, task-2 service lock). The arrival condition
(WET_OBS_PHASE0_MEMO §2) = latched task arms on MASTER and on the CONSUMER
(DSP5, E6 arm = bit 5 + prio 7 on 0x4110_9318) + resident master program
(id-3 at word 0, V4) + slot clocks (sys+0x04) + ring traffic (W1 send-hammer).

V6 recipe (all register writes through dspslotctl where legal; sys+0x04 is an
engine-owned dynamic the DspLoad path already re-asserts = 0x2700_7FFF):
  1. stock:3 -> master word 0; dsprun(6,0,keep); master +0x318 = 7<<28|0x7F;
     master +0x310 = 0x3200_0144 (connect LAST);
  2. DSP5 +0x318 = 7<<28 | (flags | 1<<5)   (E6 arm via the engine, not a poke);
  3. W1 send-hammer: 120 pokes of chan5 0x200A = 0.5 (IEEE arm addr);
  4. convergence monitor: 30 x 2s samples of sys+0x04 / master+DSP5 +0x318 /
     master +0x310 / counter 0x30 delta; convergence = sys04==0x04 (or any
     stable single-bit value) across 3 consecutive samples;
  5. on convergence: detector rounds x3 (P9 with SKIP_B2ZERO, DT2 scan);
     LIVE = 4014->4018 pairing carry + DT2 float non-zero, 3 consecutive.
Cleanup on every exit: park chan-6, restore snapshot regs, k845 Control A/B.
Logs: /tmp/opencode/wet1458_p2/v6.json
"""
from __future__ import annotations

import datetime
import json
import os
import re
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
DSP5_MASK = 0x4110_9318
K845_CMD = [
    sys.executable, os.path.join(HERE, "dsp_silicon_harness.py"), "compare",
    "--dsp", "4", "--prog-a", "stock:845",
    "--prog-b", "roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json",
    "--in-cells", "2030,2031", "--out-cells", "2032,2033",
    "--samples", "16", "--seed-bank6-auto",
]
PARK = [0x0A02, 0xFF70]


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
        with open(os.path.join(OUTDIR, "v6.json"), "w") as f:
            json.dump(results, f, indent=1)

    if k845_gate("pre") != 0:
        print("ABORT: k845 pre-gate not bit-exact")
        return 3
    h = H.Mc101Harness()
    live = False
    try:
        print("Device:", h.ver())
        snap = M5.snapshot(h)
        if not M5.rehearse(h, snap):
            print("ABORT: rehearsal failed")
            return 3
        results["rehearsal_ok"] = True

        words3, _ = H.load_stock_segment(3)
        ld = h.dspload(6, words3, zero_dt=False)
        print(f"master id-3 load: {ld['resp']}")
        if st_of(ld["resp"]) != 0:
            return 3
        h.dsprun(6, 0, leave_running=True)
        cur = h.peek(DSPM_MASK, 1)[0]
        r = h.dspslotctl(6, 0x318, (7 << 28) | (cur & 0x7F) | 0x7F)
        print(f"master 318 arm: {r}")
        cur5 = h.peek(DSP5_MASK, 1)[0]
        r = h.dspslotctl(5, 0x318, (7 << 28) | (cur5 & 0x7F) | (1 << 5))
        print(f"DSP5 318 arm (E6 bit5): {r}")
        r = h.dspslotctl(6, 0x310, 0x3200_0144)
        print(f"master connect: {r}")
        results["arm_resps"] = [str(r)]

        # W1 send-hammer: drive the wet send cell on the consumer.
        addr = H.cell_arm_addr(5, 0x200A, raw_view=False)
        import struct
        w05 = struct.unpack("<I", struct.pack("<f", 0.5))[0]
        for _ in range(120):
            h.poke(addr, w05)
            time.sleep(0.001)

        # Convergence monitor: 30 x 2s.
        samples, stable_run, converged_at = [], 0, None
        last = None
        for i in range(30):
            time.sleep(2.0)
            tm = task_masks(h)
            c0 = h.peek(0x4110_0030, 1)[0] & 0x7F_FFFF
            key = (tm["sys04"], tm["masks318"][6], tm["masks318"][5], tm["run310"][6])
            samples.append({
                "i": i, "sys04": f"0x{tm['sys04']:02X}",
                "m318_6": f"0x{tm['masks318'][6]:08X}",
                "m318_5": f"0x{tm['masks318'][5]:08X}",
                "run310_6": f"0x{tm['run310'][6]:08X}",
                "ctr0030": c0,
            })
            if key == last:
                stable_run += 1
            else:
                stable_run = 0
            last = key
            if stable_run >= 2 and (tm["sys04"] & (tm["sys04"] - 1)) == 0 and tm["sys04"] != 0:
                converged_at = i
            if i % 5 == 0 or converged_at is not None:
                print(f"  t+{(i + 1) * 2:3d}s sys04=0x{tm['sys04']:02X} "
                      f"318_6=0x{tm['masks318'][6]:08X} 318_5=0x{tm['masks318'][5]:08X} "
                      f"310_6=0x{tm['run310'][6]:08X} stable={stable_run}")
            if converged_at is not None:
                break
        results["samples"] = samples
        results["converged_at"] = converged_at
        save()

        if converged_at is not None:
            print(f"CONVERGED at sample {converged_at} — detector rounds x3")
            rounds = []
            for _ in range(3):
                time.sleep(0.5)
                p9 = p9_state(h)
                dt2 = dt2_scan(h)
                carries = [t for t, vals in p9["taps"].items()
                           if t not in ("0x4014", "0x401A")
                           and any(abs(v - 0.5) < 1e-6 for v in vals)]
                dt2_nz = {k: v for lane in dt2.values() for k, v in lane.items() if v}
                rounds.append({"p9": p9["state"], "carries": carries,
                               "dt2_nz": dt2_nz,
                               "taps": {k: v[-1] for k, v in p9["taps"].items()}})
                print(f"  round: p9={p9['state']} carries={carries} dt2={dt2_nz}")
            results["rounds"] = rounds
            live = all(r["carries"] and r["dt2_nz"] for r in rounds)
        save()
        results["live"] = live
        print("V6:", "ENERGIZED" if live else "no convergence / no live detectors")
        return 0 if live else 2
    finally:
        h.dspload(6, PARK, zero_dt=False)
        h.poke(DSPM_RUN, snap[DSPM_RUN])
        h.poke(DSPM_MASK, snap[DSPM_MASK])
        h.poke(DSP5_MASK, snap[DSP5_MASK])
        rc = k845_gate("post")
        results["k845_post_rc"] = rc
        save()
        h.close()


if __name__ == "__main__":
    sys.exit(main())
