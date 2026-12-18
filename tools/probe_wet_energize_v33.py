#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V33: vendor executor stack + certify.

Asset map: programs.json `adrs` is the PRG HALFWORD address - seg 42
adrs 32 = u32 word 16 (lane base, 0x310 adrs-field law); seg 1458
adrs 0xA000 = u32 word 0x5000 (WET slot). chainA law = slot
descriptors {0x4020+0x700i, cnt 0x700} (SLOTREC table, this
session) - content = effect segments published at their adrs.

Address law (core1 main.rs): console `word_off` = vendor slot
HALFWORD adrs; u32 word base = adrs/2. So seg42 (adrs 32) publishes
at word_off 32 = u32 word 16 = the 0x310 adrs-0x10 walk start - V32
addressing was consistent; V32 never CERTIFIED the install. V33
replays V32 exactly plus install readback: if word 16 != seg42 head,
the V32 null was a silent load failure, not context.

V33 (self-restoring): seg42 @adrs 32 + seg1458 @adrs 0xA000 on lane
5; arm pin (5, 0x310, 0x3000_0010); witness: (A) PRG u32-word-16
readback = seg42 first word (install certify); (B) feed-poke loop +
bank-3 mirror diff scan (0x60A0..15); (C) dsprun kick + diff;
(D) FX-return cells 0x6020/21. Movement = WET-lane executor live.
Run: `python3 tools/probe_wet_energize_v33.py` (live mc1r1 boot).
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
ARM16 = 0x3000_0010            # ref3 | mode0 | adrs 0x010 (word 16)
# Window law (measured this session): 0x4180+chan*0x18000 WRITES land
# in the lane PRG (peer-visible), self-READ returns DT0 data cells;
# 0x4196_0000 (DSP_HW_MAPS[5].prg_base) is the authoritative PRG view.
PRG5 = 0x4196_0000


def mirror_scan(h: H.Mc101Harness) -> dict[int, int]:
    base = H.cell_arm_addr(5, 0x60A0, raw_view=True)
    return dict(enumerate(h.peek(base, 16)))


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
        print("load seg42 @adrs32:", h.dspload(5, seg42, zero_dt=False,
                                               word_off=32))
        # seg1458 @adrs 0xA000 = u32 word 0x5000 is BEYOND the harness
        # PRG window guard (st=1, MAX_SEG_HALFWORDS): publish via raw
        # pokes into the authoritative window.
        words58 = [(seg58[i] << 16) | seg58[i + 1]
                   for i in range(0, len(seg58) - 1, 2)]
        for i, w in enumerate(words58):
            h.poke(PRG5 + (0x5000 + i) * 4, w)
        rb58 = h.peek(PRG5 + 0x5000 * 4, 1)[0]
        print(f"slot word0x5000 = {rb58:08X} "
              f"(expect {(seg58[0] << 16) | seg58[1]:08X})")
        w16 = h.peek(PRG5 + 16 * 4, 2)
        print(f"A PRG5 word16 = {w16[0]:08X} {w16[1]:08X} "
              f"(expect {seg42[0]:04X}{seg42[1]:04X})")
        res["install_ok"] = w16[0] == ((seg42[0] << 16) | seg42[1])
        s1 = mirror_scan(h)
        print("pin:", h.dspscanpin(5, 0x310, ARM16, on=True))
        t0 = time.time()
        seen = []
        while time.time() - t0 < 3.0:
            h.poke(H.cell_arm_addr(5, 0x0300, True), H.f32_to_u32(1.25))
            h.poke(H.cell_arm_addr(5, 0x0301, True), H.f32_to_u32(0.75))
            seen.append(mirror_scan(h))
        dpass = [diff(s1, s) for s in seen]
        n_passive = max((len(d) for d in dpass), default=0)
        print("passive max-diff:", n_passive,
              dpass[-1][:6] if dpass else [])
        print("dsprun kick:", h.dsprun(5, 64, leave_running=True))
        time.sleep(0.3)
        s3 = mirror_scan(h)
        d3 = diff(s1, s3)
        print("kick diff:", len(d3), d3[:8])
        bus = [H.raw_to_float(h.peek(
            H.cell_arm_addr(5, c, raw_view=True), 1)[0])
            for c in (0x6020, 0x6021)]
        print("bus:", [f"{v:g}" for v in bus])
        res["passive_diff"] = n_passive
        res["kick_diff"] = d3[:20]
        res["bus"] = bus
        moved = n_passive > 0 or len(d3) > 0
        print("V33:", "EXECUTOR LIVE (cell traffic)" if moved
              else "inert - chainA context / task kick required")
        return 0 if moved else 2
    finally:
        try:
            h.dspscanpin(5, 0x310, ARM16, on=False)
            h.poke(H.cell_arm_addr(5, 0x0300, True), 0)
            h.poke(H.cell_arm_addr(5, 0x0301, True), 0)
            # NO dspload park: word_off=0 is the bring-up path = full
            # NOP-fill (0x00010001) of the PRG window - V32's "park"
            # erased the vendor stack and produced its word-16 NOPs.
            print("restored: pin off, feed 0 (PRG keeps vendor stack)")
        except Exception as e:  # noqa: BLE001
            print(f"restore skipped: {e}")
        with open(os.path.join(OUTDIR, "v33.json"), "w") as f:
            json.dump(res, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
