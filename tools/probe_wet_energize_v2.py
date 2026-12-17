#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase 2: engine-path energize (M5 successor; firmware 7f3d7ab).

The M-campaign proved ARM pokes to `+0x310/+0x318` are reclaimed by the engine
within milliseconds (M4 law) — the live engine IS mc1r1 (ruling 17c). Phase 2
made the engine itself write those registers through the IPC loop
(`dspslotctl`, validated per the vendor SetExeMode/SetDspFlag gates) and load a
task image at a slot offset WITHOUT the NOP fill that destroyed master programs
(`dspload 6 … @adrs`). This tool drives that path.

Task image (M2 structure, MC-101 NATIVE cells per WET_CONNECT_RECIPE §4, NOT
the S8 4300/4301 cells that made M2/M3 read zeros):
  feed 0.5 -> [4014]/[401a] (P9 pairing taps) + ring write st [400b]
  base insn f6c<-324 (1d06 4022 7fe0 c1fc 5100), r3=1.0, f6c += base
  dest 0b03 4050 400c   (results -> native 400c..4011)
  req  0c02 3a90        (tapreq, rd = 1.0 + 324)
  tail: results + taps 4014/4015/4018 -> IOMD mirrors (law-18 frame-tail reads)

Variants (each = load@adrs -> +0x318 task bit (peek|1<<t|refType3<<28) ->
dsprun(6,0,keep) -> connect LAST (E4 lesson: dsprun overwrites +0x310)):
  V1: adrs=0x288 (word 324) + connect 0x3200_0144 (M1-exact) + task bit 2
  V2: adrs=0x4020 (vendor slot word-adrs) + connect 0x3200_2010 + task bit 2
  V3: V1 + task mask = all bits (0x7F) (W2 full-energize pattern, engine-gated)

Detectors per round (MC1458_SKIP_B2ZERO=1 so the P9 probe READS window contents
instead of clearing them — Phase-1 finding: P9 = window-content presence; the
streamer liveness claim = P9 pairing 4014->4018 CARRIED + DT2 float non-zero):
  task_masks readback (connect holds), p9_state, dt2_scan, counter 0x4110_0030.
Success: live detectors in >= 3 consecutive rounds. Failed variant: park chan-6,
restore +0x310/+0x318 from snapshot, k845 Control A/B, next variant.
Pre-gate: k845 BIT-EXACT before touching anything; M5 snapshot+rehearsal
(Gate-1 discipline). Logs: /tmp/opencode/wet1458_p2/.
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
import probe_wet_gain as G  # noqa: E402
import probe_wet_m5_energize as M5  # noqa: E402
from probe_wet_fingerprint import dt2_scan, p9_state, task_masks  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
os.environ["MC1458_SKIP_B2ZERO"] = "1"

DSPM_RUN = 0x4110_2310
DSPM_MASK = 0x4110_2318
K845_CMD = [
    sys.executable, os.path.join(HERE, "dsp_silicon_harness.py"), "compare",
    "--dsp", "4", "--prog-a", "stock:845",
    "--prog-b", "roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k845_comp.asm.json",
    "--in-cells", "2030,2031", "--out-cells", "2032,2033",
    "--samples", "16", "--seed-bank6-auto",
]
PARK = [0x0A02, 0xFF70]

def task_image() -> list[int]:
    """M2 structure, MC-101 native cells (WET_CONNECT_RECIPE §4)."""
    nop = [0x0001, 0x0001]
    head = G.build("bic r0, r1, #0.5\nst r0, [4014]\nst r0, [401a]\nst r0, [400b]")
    base = [0x1D06, 0x4022, 0x7FE0, 0xC1FC, 0x5100, 0x0000]  # f6c base <- 324
    mv = G.build("bic r3, r1, #1.0")                          # r3 = 1.0
    f6c = [0x282, 0xBF6C] + nop                               # r3 += base
    dest = [0x0B03, 0x4050, 0x400C]                           # results -> native [400c..]
    req = [0x0C02, 0x3A90] + nop                              # tapreq at r3
    tail = G.build(
        "ld r1, [400c]\nst r1, [60A0]\nld r2, [400d]\nst r2, [60A1]\n"
        "ld r3, [400e]\nst r3, [60A2]\nld r4, [4014]\nst r4, [60A3]\n"
        "ld r5, [4015]\nst r5, [60A4]\nld r6, [4018]\nst r6, [60A5]")
    words = head + base + mv + f6c + dest + req + tail
    return H.wrap_for_standalone(words, [], strip_slot_gate=True)

VARIANTS = [
    {"name": "V1", "adrs": 0x288, "connect": 0x3200_0144, "bits": [2]},
    {"name": "V2", "adrs": 0x4020, "connect": 0x3200_2010, "bits": [2]},
    {"name": "V3", "adrs": 0x288, "connect": 0x3200_0144, "bits": list(range(7))},
    # V4/V5: the law of the streamer (mutable_memory 2026-11-03): tapreq is served
    # ONLY to the program at master word 0. MC-101's single chan-6 program (id 3,
    # adrs=0, 4813 words) IS the vendor master-B program — loading `stock:3` puts
    # the master's OWN code at 0x0 (not foreign code; the master-safety law's
    # letter and intent), connect+task on top. Recovery is pre-staged: the park
    # (`dspload 6 [0x0A02,0xFF70]`) replaces word 0 and halts the master from the
    # Core1 side (runs even if the DSP spins); console `reboot` + k845 gate (P11).
    {"name": "V4", "prog": 3, "connect": 0x3200_0144, "bits": [2]},
    {"name": "V5", "prog": 3, "connect": 0x3200_0144, "bits": list(range(7))},
]


def k845_gate(tag: str) -> tuple[int, str]:
    r = subprocess.run(K845_CMD, cwd=WS, capture_output=True, text=True, timeout=900)
    tail = (r.stdout + r.stderr).strip().splitlines()[-1] if r.stdout.strip() else "NO OUT"
    with open(os.path.join(OUTDIR, f"k845_{tag}.log"), "w") as f:
        f.write(" ".join(K845_CMD) + "\n" + r.stdout + r.stderr)
    print(f"  k845[{tag}]: rc={r.returncode} :: {tail[:110]}")
    return r.returncode, tail


def st_of(resp: str) -> int:
    m = re.search(r"st=(\d+)", resp)
    return int(m.group(1)) if m else -1


def detectors(h, rounds: int = 3, gap: float = 0.5) -> list[dict]:
    out = []
    for _ in range(rounds):
        time.sleep(gap)
        tm = task_masks(h)
        p9 = p9_state(h)
        dt2 = dt2_scan(h)
        carries = [t for t, vals in p9["taps"].items()
                   if t not in ("0x4014", "0x401A")
                   and any(abs(v - 0.5) < 1e-6 for v in vals)]
        dt2_nz = {k: v for lane in dt2.values() for k, v in lane.items() if v}
        out.append({
            "run310": [f"0x{w:08X}" for w in tm["run310"]],
            "mask318_6": f"0x{tm['masks318'][6]:08X}",
            "sys04": f"0x{tm['sys04']:02X}",
            "p9_state": p9["state"],
            "p9_taps": {k: v[-1] for k, v in p9["taps"].items()},
            "pairing_carries": carries,
            "dt2_nz": dt2_nz,
        })
        print(f"    round: sys04={out[-1]['sys04']} 2310={out[-1]['run310'][6]} "
              f"318=6:{out[-1]['mask318_6']} p9={p9['state']} carries={carries} "
              f"dt2={ {k: round(v, 4) for k, v in dt2_nz.items()} }")
    return out


def main() -> int:
    ts = datetime.datetime.now().isoformat(timespec="seconds")
    results: dict = {"ts": ts, "variants": []}

    def save() -> None:
        with open(os.path.join(OUTDIR, "energize.json"), "w") as f:
            json.dump(results, f, indent=1)

    rc, tail = k845_gate("pre")
    if rc != 0:
        print("ABORT: k845 pre-gate not bit-exact — rig state unsafe for mutation")
        return 3

    h = H.Mc101Harness()
    win = None
    try:
        print("Device:", h.ver())
        snap = M5.snapshot(h)
        ok_re = M5.rehearse(h, snap)
        print(f"Gate-1 snapshot+rehearsal: {'OK' if ok_re else 'FAIL'}")
        results["rehearsal_ok"] = bool(ok_re)
        if not ok_re:
            return 3
        save()

        # Gate: the vendor law is enforced engine-side (assert-0x5CE):
        rej = h.dspslotctl(5, 0x310, 0x3200_0144)
        print(f"gate test chan5 mode2 -> {rej}")
        if st_of(rej) != 4:
            print("ABORT: engine did not reject the illegal mode-2 connect on chan 5")
            return 3

        image = task_image()
        print(f"task image: {len(image)} hw, {H.count_image_cycles(image)} cyc")
        results["image_len_hw"] = len(image)

        for var in VARIANTS:
            rec = {"name": var["name"], "adrs": hex(var.get("adrs", 0)),
                   "connect": hex(var["connect"]), "bits": var["bits"]}
            if "prog" in var:
                words3, _ = H.load_stock_segment(var["prog"])
                rec["prog"] = f"stock:{var['prog']} ({len(words3)} hw at word 0)"
                print(f"== {var['name']}: MASTER-B vendor program stock:{var['prog']} "
                      f"({len(words3)} hw at word 0), connect 0x{var['connect']:08X}, "
                      f"task bits {var['bits']}")
                ld = h.dspload(6, words3, zero_dt=False)
            else:
                print(f"== {var['name']}: load @0x{var['adrs']:04X}, connect 0x{var['connect']:08X}, "
                      f"task bits {var['bits']}")
                ld = h.dspload(6, image, zero_dt=False, word_off=var["adrs"])
            rec["load_resp"] = ld["resp"]
            st = st_of(ld["resp"])
            print(f"  load st={st} (5 = readback verify FAIL)")
            if st != 0:
                rec["live"] = False
                results["variants"].append(rec)
                save()
                continue
            cur318 = h.peek(DSPM_MASK, 1)[0]
            flags = (cur318 & 0x7F) | (1 << var["bits"][0])
            if len(var["bits"]) > 1:
                flags = (cur318 & 0x7F) | 0x7F
            w318 = (3 << 28) | flags
            mresp = h.dspslotctl(6, 0x318, w318)
            rec["mask_resp"] = mresp
            print(f"  +0x318: 0x{cur318:08X} -> 0x{w318:08X} ({mresp})")
            h.dsprun(6, 0, leave_running=True)  # free-run first (overwrites +0x310)
            cresp = h.dspslotctl(6, 0x310, var["connect"])  # connect LAST
            rec["connect_resp"] = cresp
            print(f"  connect -> 0x{var['connect']:08X} ({cresp}) st={st_of(cresp)}")
            time.sleep(0.6)
            rec["rounds"] = detectors(h)
            live_rounds = sum(
                1 for r in rec["rounds"]
                if "0x4018" in r["pairing_carries"] and r["dt2_nz"]
            )
            rec["live_rounds"] = live_rounds
            rec["live"] = live_rounds >= 3
            results["variants"].append(rec)
            save()
            print(f"  {var['name']}: live_rounds={live_rounds}/3 -> "
                  f"{'ENERGIZED' if rec['live'] else 'no-go, next variant'}")
            if rec["live"]:
                win = var
                break
            # cleanup: park + restore master regs (proven restore path), re-gate
            h.dspload(6, PARK, zero_dt=False)
            h.poke(DSPM_RUN, snap[DSPM_RUN])
            h.poke(DSPM_MASK, snap[DSPM_MASK])
            rc, _ = k845_gate(var["name"])
            if rc != 0:
                print("ABORT: k845 gate failed after variant — restore rig, report")
                return 3

        if win:
            rc, _ = k845_gate("post")
            results["winner"] = win["name"]
            results["k845_post_rc"] = rc
            if rc != 0:
                print("ABORT: post k845 gate failed")
                save()
                return 3
            print(f"\nENERGIZED via {win['name']} — leaving connect + task live "
                  f"(park with: python3 probe_wet_energize_v2.py --park)")
            print("Next: Phase-1b decay probe (A batch decays, B batch stabilizes).")
        else:
            print("\nAll variants: no-go. Chan-6 parked, registers restored.")
        save()
        return 0 if win else 2
    finally:
        if "--park" in sys.argv:
            h.dspload(6, PARK, zero_dt=False)
            print("chan-6 parked.")
        h.close()


if __name__ == "__main__":
    sys.exit(main())
