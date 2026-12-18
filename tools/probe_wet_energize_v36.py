#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V36: relay program via the PROVEN load path.

V35 law: raw-poke install @word0 + dsprun = both lanes static -
because it skips the bring-up path. The k845 gate executes reliably
via `dspload(word_off=0)`: cold_boot_init + ctl20 register-mode
(0x8400_0005) + init_dsp_chan_maps + NOP-fill, then dsprun kicks.
V36 installs the certified SEG1458_FX_MICROCODE (641 words) on lane
4 (k845-proven executor lane) with that EXACT path, feeds
0x0300/1 = 1.25/0.75, kicks dsprun(4,16), and reads the relay
mirrors 0x2008/9 (prologue: feed copies) + 0x200A/B (body) +
0x6020/1 (epilogue). Same on lane 5 (production lane). Witness =
0x2008/9 == 1.25/0.75 (unconditional prologue relay).

Note: word_off=0 = bring-up NOP-fill (documented); reboot restores
all lane state (V34 law) - that also re-installs the boot program.
Run: `python3 tools/probe_wet_energize_v36.py` (live mc1r1 boot).
"""
from __future__ import annotations

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
SRC = os.path.join(os.path.dirname(HERE), "core1", "src",
                   "dsp_gen_seg1458.rs")


def program_hw() -> list[int]:
    txt = open(SRC).read()
    body = txt.split("SEG1458_FX_MICROCODE: [u16; 1282] = [", 1)[1]
    body = body.split("];", 1)[0]
    hw = [int(x, 16) for x in re.findall(r"0x[0-9A-Fa-f]{4}", body)]
    assert len(hw) == 1282, f"got {len(hw)} halfwords"
    return hw


def run_lane(h: H.Mc101Harness, ch: int, hw: list[int]) -> dict:
    ld = h.dspload(ch, hw, zero_dt=False)
    print(f"lane{ch}: dspload {ld['resp']}")
    h.poke(H.cell_arm_addr(ch, 0x0300, True), H.f32_to_u32(1.25))
    h.poke(H.cell_arm_addr(ch, 0x0301, True), H.f32_to_u32(0.75))
    kr = h.dsprun(ch, 16, leave_running=False)
    print(f"lane{ch}: dsprun {kr}")
    out: dict = {"load": ld["resp"]}
    for cell in (0x2008, 0x2009, 0x200A, 0x200B, 0x6020, 0x6021):
        v = H.raw_to_float(h.peek(
            H.cell_arm_addr(ch, cell, True), 1)[0])
        out[f"c{cell:04X}"] = v
        print(f"lane{ch}: cell 0x{cell:04X} = {v:g}")
    h.poke(H.cell_arm_addr(ch, 0x0300, True), 0)
    h.poke(H.cell_arm_addr(ch, 0x0301, True), 0)
    out["track"] = (abs(out["c2008"] - 1.25) < 1e-6
                    and abs(out["c2009"] - 0.75) < 1e-6)
    print(f"lane{ch}: relay {'TRACK' if out['track'] else 'static'}")
    return out


def main() -> int:
    h = H.Mc101Harness()
    res: dict = {}
    hw = program_hw()
    print(f"program: {len(hw)} hw")
    try:
        res["lane4"] = run_lane(h, 4, hw)
        res["lane5"] = run_lane(h, 5, hw)
        t4, t5 = res["lane4"]["track"], res["lane5"]["track"]
        print("V36:",
              ("BOTH LANES EXECUTE" if t4 and t5 else
               "LANE-4 EXECUTES - energize = dsprun cadence, "
               "lane-5 service is the vendor-engine leg"
               if t4 else
               "BOTH STATIC on the proven k845 path - the relay "
               "program's yield-tail/frame law, not the lane, "
               "blocks kick execution; k845-comp-vs-seg1458 body "
               "diff is the next leg"))
        rc = 0 if t4 else 2
        with open(os.path.join(OUTDIR, "v36.json"), "w") as f:
            json.dump(res, f, indent=1)
        return rc
    finally:
        print("reboot to restore all lane state (V34 restore law)")
        try:
            h.cmd("reboot", timeout=5.0)
        except Exception as e:  # noqa: BLE001
            print(f"reboot skipped: {e}")


if __name__ == "__main__":
    sys.exit(main())
