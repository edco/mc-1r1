#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V32: vendor executor stack on lane 5.

Asset map (this session, from the vendor QSPI archives + programs.json):
seg 3  = chan 6 (DSPM) master program, 19,523 words, adrs 0;
seg 42 = chan 5 FX-lane BASE program, adrs 32 hw (= word 16 - the
     V18 law: wave adrs field 0x10 = word 16), 15,683 words;
seg 1458 = chan 5 WET segment, adrs 0xA000 hw (= word 0x5000 slot),
     1,316 words, sig {delay:86, param:130}.
Every FX/Mix lane carries its base program at adrs 32; effect segs
live at slot adrs (chainA law {0x4020+0x700i}). mc1r1 boots lanes
EMPTY at word 16 = the walk (V18) has nothing to execute.

V32 (console-only, self-restoring): publish the REAL vendor stack on
lane 5 - seg 42 at word_off 32, seg 1458 at word_off 0xA000 - arm
(5, 0x310, 0x3000_0010) (mode0, adrs word 16) via 1 ms scan-pin,
feed-poke, then read:
  witness A: bank-3 mirror scan 0x6000..0x603F diff vs pre-load
     snapshot (executor cell traffic = executing);
  witness B: FX-return cells 0x6020/21 + P9-window taps (0x4013/14/1A
     via mirror cells is lane-6 law; here diff-scan only);
  witness C: dsprun(5,64) kick burst - diff scan again.
Static after kick = executor needs its chainA slot table / mailbox
context (engine task). Movement = WET-lane service live -> firmware.
Run: `python3 tools/probe_wet_energize_v32.py` (live mc1r1 boot).
"""
from __future__ import annotations

import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
MIRROR_BASE = 0x60A0
N_MIRROR = 16
ARM16 = 0x3000_0010         # ref3 | mode0 | adrs 0x010 (= word 16)


def mirror_scan(h: H.Mc101Harness) -> dict[int, int]:
    base = H.cell_arm_addr(5, MIRROR_BASE, raw_view=True)
    return dict(enumerate(h.peek(base, N_MIRROR)))



def diff(a: dict[int, int], b: dict[int, int]) -> list[str]:
    return [f"{i:02X}:{a[i]:08X}->{b[i]:08X}" for i in a
            if a[i] != b.get(i, 0)]


def main() -> int:
    h = H.Mc101Harness()
    res: dict = {}
    seg42, ch42 = H.load_program("stock:42")
    seg58, ch58 = H.load_program("stock:1458")
    print(f"stock seg42: {len(seg42)} words (chan {ch42}); "
          f"seg1458: {len(seg58)} words (chan {ch58})")
    assert ch42 == 5 and ch58 == 5
    try:
        s0 = mirror_scan(h)
        print("load seg42 @hw32:", h.dspload(5, seg42, zero_dt=False,
                                             word_off=32))
        print("load seg1458 @hw0xA000:",
              h.dspload(5, seg58, zero_dt=False, word_off=0xA000))
        s1 = mirror_scan(h)
        d1 = diff(s0, s1)
        print("post-load diff:", d1[:8])

        print("pin:", h.dspscanpin(5, 0x310, ARM16, on=True))
        # feed + poll: executor frames write mirror/cell traffic.
        t0 = time.time()
        seen = []
        while time.time() - t0 < 3.0:
            h.poke(H.cell_arm_addr(5, 0x0300, True), H.f32_to_u32(1.25))
            h.poke(H.cell_arm_addr(5, 0x0301, True), H.f32_to_u32(0.75))
            seen.append(mirror_scan(h))
        live_passive = [diff(s1, s) for s in seen]
        n_passive = max((len(d) for d in live_passive), default=0)
        print("passive max-diff:", n_passive,
              live_passive[-1][:6] if live_passive else [])

        s2 = seen[-1] if seen else s1
        print("dsprun kick:", h.dsprun(5, 64, leave_running=True))
        time.sleep(0.3)
        s3 = mirror_scan(h)
        d3 = diff(s2, s3)
        print("kick diff:", len(d3), d3[:8])

        # FX-return witness cells.
        bus = [H.raw_to_float(h.peek(
            H.cell_arm_addr(5, c, raw_view=True), 1)[0])
            for c in (0x6020, 0x6021)]
        res["bus"] = bus
        print("bus 0x6020/21:", [f"{v:g}" for v in bus])

        moved = n_passive > 0 or len(d3) > 0
        res["passive_diff"] = n_passive
        res["kick_diff"] = d3[:20]
        print("V32:", "EXECUTOR LIVE (cell traffic)" if moved
              else "executor inert - slot-table/mailbox context required")
        return 0 if moved else 2
    finally:
        try:
            h.dspscanpin(5, 0x310, ARM16, on=False)
            h.poke(H.cell_arm_addr(5, 0x0300, True), 0)
            h.poke(H.cell_arm_addr(5, 0x0301, True), 0)
            h.dspload(5, [0x0A02, 0xFF70], zero_dt=False)
            print("restored: pin off, feed 0, lane 5 parked")
        except Exception as e:  # noqa: BLE001
            print(f"restore skipped: {e}")
        with open(os.path.join(OUTDIR, "v32.json"), "w") as f:
            json.dump(res, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
