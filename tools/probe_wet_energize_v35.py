#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V35: lane-family execution law.

Discrimination: the k845 gate PROVES dsprun executes word-0 programs
on lane 4 (3/3 non-zero output frames, BIT-EXACT gate). Every lane-5
witness (V27 B/C, V33, V34) is static. If the certified seg1458
relay program (prologue 0x0300/1 -> 0x2008/9, epilogue 0x200a/b ->
0x6020/1, yield tail) TRACKS feed 1.25/0.75 when installed at word 0
of LANE 4 and kicked, the energize path = dsprun cadence on a live
lane; if both lanes are static, dsprun-k845 execution is a
register-mode special path and the Core1 registry module is the only
remaining leg.

Sequence (self-restoring via reboot):
  lane4: poke-install SEG1458 program @word0 (0x4186_0000, 641 u32
  pokes); feed 0x0300/1 = 1.25/0.75; dsprun(4,16); read mirrors
  0x2008/9/10/a/b + 0x6020/1. Then same on lane 5 (0x4196_0000).
  `reboot` restores all lane state (V34 law).
Run: `python3 tools/probe_wet_energize_v35.py` (live mc1r1 boot).
"""
from __future__ import annotations

import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
PRG = {4: 0x4186_0000, 5: 0x4196_0000}
SRC = os.path.join(os.path.dirname(HERE), "core1", "src",
                   "dsp_gen_seg1458.rs")


def load_program_words() -> list[int]:
    """SEG1458_FX_MICROCODE packed as u32 (hi hw << 16 | lo hw)."""
    txt = open(SRC).read()
    body = txt.split("SEG1458_FX_MICROCODE: [u16; 1282] = [", 1)[1]
    body = body.split("];", 1)[0]
    hw = [int(x, 16) for x in re.findall(r"0x[0-9A-Fa-f]{4}", body)]
    assert len(hw) == 1282, f"got {len(hw)} halfwords"
    return [(hw[2 * i] << 16) | hw[2 * i + 1] for i in range(641)]


def install_and_kick(h: H.Mc101Harness, ch: int, words: list[int]) -> dict:
    base = PRG[ch]
    w0 = h.peek(base, 1)[0]
    if w0 != words[0]:
        for i, w in enumerate(words):
            h.poke(base + i * 4, w)
    rb = h.peek(base, 1)[0]
    print(f"lane{ch}: install word0 = {rb:08X} "
          f"(expect {words[0]:08X}) {'OK' if rb == words[0] else 'FAIL'}")
    h.poke(H.cell_arm_addr(ch, 0x0300, True), H.f32_to_u32(1.25))
    h.poke(H.cell_arm_addr(ch, 0x0301, True), H.f32_to_u32(0.75))
    kr = h.dsprun(ch, 16, leave_running=False)
    print(f"lane{ch}: dsprun {kr}")
    out = {"install_ok": rb == words[0]}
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
    words = load_program_words()
    print(f"program: {len(words)} u32 words, head {words[0]:08X}")
    try:
        res["lane4"] = install_and_kick(h, 4, words)
        res["lane5"] = install_and_kick(h, 5, words)
        t4, t5 = res["lane4"]["track"], res["lane5"]["track"]
        print("V35:",
              "LANE-4 EXECUTES - energize = dsprun cadence on live lane"
              if t4 and not t5 else
              ("BOTH LANES EXECUTE" if t4 and t5 else
               "BOTH STATIC - dsprun-k845 path is register-mode "
               "special; Core1 registry module remains the only leg"))
        rc = 0 if t4 else 2
        with open(os.path.join(OUTDIR, "v35.json"), "w") as f:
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
