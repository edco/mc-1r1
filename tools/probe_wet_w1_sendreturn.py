#!/usr/bin/env python3
"""W1: live wet send/return test on DSP5 (Rule 11 follow-up, 2026-12-17).

M4 bisection showed the master free-run is dominated by the live vendor OS
engine (V0 = M1-exact no longer reproduces; master +0x318 gets rewritten by
the OS). The remaining documented wet mechanism on this live rig: the OS
set-12 effect on master B (mode F connect, Vol. I §16) with the bank-1 pair
mailbox send/return (Vol. II: 2000/2002 -> 2001/2003; seg 1458's wet outlets
are 0x200A send / 0x200B return).

Test: run stock:1458 on DSP5 in free-run (its program writes 0 to 200A/200B
at frame tail - defuse-proven). ARM-poke 0.5 into the send 0x200A every ~5ms
and watch:
  A) DSP5 view of 0x200B (the return the program reads) for transients
     > 0 => the live OS effect consumes the send and returns audio.
  B) master-B (chan 6) bank-1 view of 0x200A/0x200B: if the pair mailbox is
     shared, DSP5's sends are visible to master B (0.0 = the program's tail
     writes, 0.5 = a send caught mid-frame).
No register pokes. Stock program loaded and parked; no master state touched.
"""
from __future__ import annotations

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng", "asm"))

import dsp_silicon_harness as H  # noqa: E402
import isa  # noqa: E402

TABLE = isa.Table.load(quarantine="off")
CHAN = 5
SEND, RET = 0x200A, 0x200B


def main() -> int:
    port = "/dev/ttyACM0"
    args = sys.argv[1:]
    if "--port" in args:
        port = args[args.index("--port") + 1]
    h = H.Mc101Harness(port)
    try:
        print(f"connected: {h.ver()}")
        words, _ = H.load_stock_segment(1458)
        img = H.wrap_for_standalone(words, [0x0300], strip_slot_gate=True)
        print(f"W1: stock 1458 wrapped {H.count_image_cycles(img)} cyc")
        H.zero_dt_cells_on_dsp(h, CHAN, [0x0300], list(range(0x4000, 0x406A)),
                               [SEND, RET])
        h.dspload(CHAN, img, zero_dt=False)
        h.dsprun(CHAN, 256, leave_running=True)
        send5 = H.cell_arm_addr(CHAN, SEND, raw_view=True)
        ret5 = H.cell_arm_addr(CHAN, RET, raw_view=True)
        send6 = H.cell_arm_addr(6, SEND, raw_view=True)
        ret6 = H.cell_arm_addr(6, RET, raw_view=True)
        enc = TABLE.raw_encode(0.5)
        nz_ret = 0
        nz_m6 = 0
        print("W1: hammering send 0x200A=0.5, sampling return + master view")
        for i in range(240):
            h.poke(send5, enc)
            time.sleep(0.005)
            r = H.raw_to_float(h.peek(ret5, 1)[0])
            m_s = H.raw_to_float(h.peek(send6, 1)[0])
            m_r = H.raw_to_float(h.peek(ret6, 1)[0])
            if abs(r) > 1e-9:
                nz_ret += 1
                if nz_ret <= 6:
                    print(f"  [{i:3d}] return 0x200B -> {r:+.4g}")
            if abs(m_s) > 1e-9:
                nz_m6 += 1
                if nz_m6 <= 6:
                    print(f"  [{i:3d}] master-B view 0x200A -> {m_s:+.4g}")
            if i % 60 == 0:
                print(f"  [{i:3d}] sample: ret {r:+.4g}  m6[200A] {m_s:+.4g} "
                      f"m6[200B] {m_r:+.4g}")
        print(f"W1: verdict nz_return_samples={nz_ret}/240 "
              f"nz_masterB_send_samples={nz_m6}/240")
        print("W1: wet path " + ("LIVE" if nz_ret > 0 else
                                 "silent (return stays 0 under forced send)"))
    finally:
        h.dspload(CHAN, [0x0A02, 0xFF70], zero_dt=False)  # park (unwedge)
        h.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
