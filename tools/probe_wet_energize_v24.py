#!/usr/bin/env python3
"""seg 1458 WET-OBS Phase-3 V24: accumulator energize witness.

Detector law (control 2026-12-18): the V-series triple (P9/carries/
dt2) is BLIND - static through demonstrated k845 execution (probe_
wet_detector_control: DETECTOR BLIND). The one cell observable that
WORKS is the ARM raw mirror of a DT cell (`cell_arm_addr(..,
raw_view=True)` peek, m5 mechanics: poke feed -> lane run -> peek).

V24 rebuilds the witness on a PROVABLY-INCREMENTING payload:
  acc = ld r0,[4014]; add3 r0,r0,#1; st r0,[4014]; st r0,[60a0] + prod tail
- Phase A POSITIVE CONTROL: one dsprun of acc on lane 5 MUST move
  cell 0x4014 (proves payload + witness live together).
- Phase B PASSIVE: acc loaded, V19 boot arms, NO dsprun: does the
  cell move by itself (frame-executed consumer = the energized
  state)? Moves => ENERGIZED; the mechanism is proven observable.
- Phase C FULL: chainA publication + pins + knobs, 6 x 3 s passive
  reads (full vendor-shape tasking).
Self-restoring: park 5, pins off, chainA cleared, boot arms re-issued;
post k845 compare expected BIT-EXACT.
Run: `python3 tools/probe_wet_energize_v24.py` (live mc1r1 boot).
"""
from __future__ import annotations

import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_gain as G  # noqa: E402

OUTDIR = "/tmp/opencode/wet1458_p2"
os.makedirs(OUTDIR, exist_ok=True)
CELL = 0x4014                    # P9 window cell (m5-proven ARM mirror)
MIRROR = 0x60A0                  # in-program mirror cell
PARK = [0x0A02, 0xFF70]
BOOT_ARMS = [(0, 0x3200_0000), (1, 0x3000_0000), (2, 0x3200_0000),
             (3, 0x3000_0000), (6, 0x3200_0000)]
CHA_BASE_HW, CHA_STRIDE_HW, CHA_N = 0x4020, 0x700, 19


def acc_program() -> list[int]:
    """Accumulate-once on CELL + production frame-yield tail (s15)."""
    words = G.build(f"ld r0, [{CELL:04x}]\nadd3 r0, r0, #1\n"
                    f"st r0, [{CELL:04x}]\nst r0, [{MIRROR:04x}]")
    return words + [0x0C03, 0x8FE0, 0x6020, 0x0C03, 0xEFE0, 0x6021]


def read_cell(h: H.Mc101Harness, chan: int) -> int:
    """Witness = ARM mirror of the bank-3 mirror cell (m5 law: bank-2
    P9 cells have no direct mirror; programs copy taps to 0x60Ax)."""
    return h.peek(H.cell_arm_addr(chan, MIRROR, raw_view=True), 1)[0]


def main() -> int:
    h = H.Mc101Harness()
    res: dict = {}
    pins_on: list[tuple[int, int, int]] = [
        (6, 0x310, 0x3200_2010), (6, 0x004, 0x2700_7FFF),
        (6, 0x318, 0x2000_3FFF), (4, 0x318, 0x2000_3FFF),
        (5, 0x318, 0x2000_3FFF), (4, 0x310, 0x3000_0000),
        (5, 0x310, 0x3000_0000)]
    try:
        # Phase A0 (debug): p9_state program verbatim through the SAME
        # trio (its build IS the proven shape) to certify the harness.
        lines = ["ld r0, [0300]", f"st r0, [{MIRROR:04x}]"]
        words = G.build("\n".join(lines))
        body = H.wrap_for_standalone(words, [0x0300], strip_slot_gate=True)
        pad = max(0, H.DEFUSE_TARGET_CYCLES - H.count_image_cycles(body))
        img = body + [0x0001] * pad
        H.zero_dt_cells_on_dsp(h, 6, [0x0300], None, [MIRROR])
        h.dspload(6, img, zero_dt=False)
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True), H.f32_to_u32(1.5))
        h.dsprun(6, 64, leave_running=True)
        time.sleep(0.5)
        a0 = read_cell(h, 6)
        res["a0"] = {"feed": 1.5, "mirror": a0,
                     "expect": H.f32_to_u32(1.5),
                     "ok": a0 == H.f32_to_u32(1.5)}
        print(f"A0 p9-shape control: mirror={a0:#x} expect "
              f"{H.f32_to_u32(1.5):#x} -> {'OK' if res['a0']['ok'] else 'FAIL'}")

        # Phase A: positive control on lane 6 = m5 standalone mechanics
        # (dspload + dsprun + IOMD mirror read: the proven trio).
        acc = acc_program()
        print("acc program:", len(acc), "words")
        H.zero_dt_cells_on_dsp(h, 6, [0x0300], [CELL], [MIRROR])
        lp = h.dspload(6, acc, zero_dt=False)
        print("load acc lane6:", lp)
        c0 = read_cell(h, 6)
        h.dsprun(6, 1)
        time.sleep(0.2)
        c1 = read_cell(h, 6)
        h.dsprun(6, 1)
        time.sleep(0.2)
        c2 = read_cell(h, 6)
        res["control"] = {"c0": c0, "c1": c1, "c2": c2,
                          "live": c1 != c0 and c2 != c1}
        print(f"CONTROL: cell {CELL:04X} {c0:#x} -> {c1:#x} -> {c2:#x}  "
              f"{'PAYLOAD+WITNESS LIVE' if res['control']['live'] else 'DEAD'}")
        if not res["control"]["live"]:
            print("V24: control failed - witness/payload dead, abort")
            return 3

        # Phase B: passive frame-executed consumer (no dsprun).
        H.zero_dt_cells_on_dsp(h, 5, [0x0300], [CELL], [MIRROR])
        h.dspload(5, acc, zero_dt=False)
        for ch, w in BOOT_ARMS:
            h.dspslotctl(ch, 0x310, w)
        b = []
        for i in range(6):
            time.sleep(3.0)
            b.append(read_cell(h, 5))
        res["passive"] = b
        moved = any(v != b[0] for v in b[1:])
        print("PASSIVE reads:", [hex(v) for v in b],
              "ENERGIZED" if moved else "static")
        res["passive_moved"] = moved

        # Phase C: full vendor shape (chainA + pins) passive.
        n_words = ((CHA_BASE_HW + CHA_STRIDE_HW * (CHA_N - 1)) // 2) - (CHA_BASE_HW // 2) + 1
        chaina = [0] * n_words
        for i in range(CHA_N):
            chaina[(CHA_BASE_HW + CHA_STRIDE_HW * i) // 2 - (CHA_BASE_HW // 2)] = 0x0700
        print("chainA:", h.dspload(6, chaina, zero_dt=False, word_off=CHA_BASE_HW))
        for ch, off, w in pins_on:
            h.dspscanpin(ch, off, w, True)
        print("pins ON")
        H.zero_dt_cells_on_dsp(h, 5, [0x0300], [CELL], [MIRROR])
        h.dspload(5, acc, zero_dt=False)
        for ch, w in BOOT_ARMS:
            h.dspslotctl(ch, 0x310, w)
        c = []
        for i in range(6):
            time.sleep(3.0)
            c.append(read_cell(h, 5))
        moved_c = any(v != c[0] for v in c[1:])
        res["full"] = c
        res["full_moved"] = moved_c
        print("FULL reads:", [hex(v) for v in c],
              "ENERGIZED" if moved_c else "static")

        energized = moved or moved_c
        print("V24:", "ENERGIZED" if energized else "no accumulator movement (null)")
        return 0 if energized else 2
    finally:
        with open(os.path.join(OUTDIR, "v24.json"), "w") as f:
            json.dump(res, f, indent=1)
        for ch, off, w in pins_on:
            try:
                h.dspscanpin(ch, off, w, False)
            except Exception as e:  # noqa: BLE001
                print(f"pin off {ch}/{off:03X} skipped: {e}")
        for (ch, off) in ((4, 0x310), (5, 0x310)):
            try:
                h.dspslotctl(ch, off, 0x3000_0000)
            except Exception as e:  # noqa: BLE001
                print(f"park lane{ch} skipped: {e}")
        try:
            if res.get("full"):
                h.dspload(6, [0] * n_words, zero_dt=False, word_off=CHA_BASE_HW)
            for ch, w in BOOT_ARMS:
                h.dspslotctl(ch, 0x310, w)
            h.dspload(5, PARK, zero_dt=False)
            h.dspload(4, PARK, zero_dt=False)
            print("restored: chainA cleared, boot arms re-issued, lanes 4/5 parked")
        except Exception as e:  # noqa: BLE001
            print(f"cleanup skipped: {e}")


if __name__ == "__main__":
    sys.exit(main())
