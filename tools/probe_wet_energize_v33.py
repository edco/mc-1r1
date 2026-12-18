#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V33: vendor chainA slot table (real data).

V32 law: vendor executor stack (seg 42 @word 16, seg 1458 @slot
0xA000) on lane 5 is INERT under mode0 adrs-0x10 arm: the executor
needs its slot table. The vendor table = SLOTREC chainA records
(capture: 19 slots, ptr=VMA in sdram1.bin 0x610A28DC+0x101*i,
0x100 u32 words each, chainB 0x610A2974, chainC 0x610A27AC common)
and the DSP-side landing law = chainA {0x4020+0x700i} halfwords in
PRG (V20). V20 published SYNTHETIC values; V33 publishes the REAL
vendor chainA words (u32 LE -> [hi hw, lo hw] pair law).

Sequence (self-restoring): seg42@32 + seg1458@0xA000 + chainA slots
(dspload word_off=0x4020+0x700*i per slot) + chainC at a probed adrs
(0x6000 region is mirror bank3 - chainC published at 0x4C20+0x700i
probe-free: skipped, chainA first) + arm pin (5,0x310,0x3000_0010) +
feed loop + mirror diff + dsprun kick + mirror diff.
Movement = WET-lane service live. Restore: chainA zeroed, pin off,
lane parked. Run: `python3 tools/probe_wet_energize_v33.py`.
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
ARM16 = 0x3000_0010
CHA_VMA = 0x610A28DC
CHA_STRIDE_VMA = 0x101          # u32 words
CHA_SLOT_WORDS = 0x100
CHA_N = 19
CHA_BASE_HW = 0x4020            # DSP landing law (V20)
CHA_STRIDE_HW = 0x700
SDRAM1 = H.SDRAM1_BIN if hasattr(H, "SDRAM1_BIN") else \
    os.path.join(os.path.dirname(H.__file__), "..",
                 "dsp-model", "sdram1.bin")


def chaina_words() -> list[list[int]]:
    """Real vendor chainA slot contents (u32 words per slot)."""
    with open(SDRAM1, "rb") as f:
        f.seek(CHA_VMA - 0x6100_0000 + 0x20)
        slots = []
        for i in range(CHA_N):
            f.seek(CHA_VMA + CHA_STRIDE_VMA * i - 0x6100_0000 + 0x20)
            blob = f.read(CHA_SLOT_WORDS * 4)
            slots.append(list(int.from_bytes(blob[j:j + 4], "little")
                              for j in range(0, len(blob), 4)))
        return slots


def to_hw(words: list[int]) -> list[int]:
    out = []
    for w in words:
        out += [(w >> 16) & 0xFFFF, w & 0xFFFF]
    return out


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
    slots = chaina_words()
    nz = [i for i, s in enumerate(slots) if any(s)]
    print(f"chainA slots with content: {nz[:12]} "
          f"(slot0 nonzero words: {sum(1 for w in slots[0] if w)})")
    res["chaina_nonzero_slots"] = nz
    try:
        print("load seg42 @hw32:", h.dspload(5, seg42, zero_dt=False,
                                             word_off=32))
        print("load seg1458 @hw0xA000:",
              h.dspload(5, seg58, zero_dt=False, word_off=0xA000))
        for i in nz:
            lc = h.dspload(5, to_hw(slots[i]), zero_dt=False,
                           word_off=CHA_BASE_HW + CHA_STRIDE_HW * i)
            print(f"chainA slot {i} @hw{CHA_BASE_HW + CHA_STRIDE_HW*i:04X}: "
                  f"{lc['resp']}")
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
        print("V33:", "EXECUTOR LIVE" if moved
              else "inert - table format/context decode required")
        return 0 if moved else 2
    finally:
        try:
            h.dspscanpin(5, 0x310, ARM16, on=False)
            h.poke(H.cell_arm_addr(5, 0x0300, True), 0)
            h.poke(H.cell_arm_addr(5, 0x0301, True), 0)
            for i in nz:
                h.dspload(5, [0] * (CHA_SLOT_WORDS * 2), zero_dt=False,
                          word_off=CHA_BASE_HW + CHA_STRIDE_HW * i)
            h.dspload(5, [0x0A02, 0xFF70], zero_dt=False)
            print("restored: pins off, chainA cleared, lane parked")
        except Exception as e:  # noqa: BLE001
            print(f"restore skipped: {e}")
        with open(os.path.join(OUTDIR, "v33.json"), "w") as f:
            json.dump(res, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
