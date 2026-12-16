#!/usr/bin/env python3
"""W2: OS task-energize test (Rule 11 follow-up, 2026-12-17).

W1 proved the wet send/return mailbox is silent on the live rig (return 0
under forced send). The live OS master task mask is SMALL and DRIFTS
(0x5F/0x1D/0x47 observed): not all tasks run at every moment. The
KernDataXfer tail leg (MC-101, 0x01121F2C) documents mask =
(mask & ~(1<<task)) | (1<<task) | prio<<28 -> +0x318. This probe sets the
master (+0x4110_2318) task mask to a full-energize pattern (bits 0..6,
prio 7), DSP5's own +0x318 likewise (non-destructive: read, OR, restore
exact), keeps sys+0x04 slots on, and re-runs the W1 send/return hammer:
if the OS effect DMA (set-12, master B) comes alive, the return 0x200B
goes non-zero. Registers are snapshotted and restored exactly; stock
program parked at the end. No +0x310 writes (the mode-F vendor connect is
left intact — bisection showed connect pokes kill master free-runs).
"""
from __future__ import annotations

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "..",
                                "roland-plugout-reveng", "asm"))

import dsp_silicon_harness as H  # noqa: E402
import isa  # noqa: E402

TABLE = isa.Table.load(quarantine="off")
CHAN = 5
SEND, RET = 0x200A, 0x200B
DSPM_TASK = 0x4110_2318
DSP5_TASK = 0x4110_9318
SYS4 = 0x4110_0004


def hammer(h, tag: str, n: int = 180) -> int:
    send5 = H.cell_arm_addr(CHAN, SEND, raw_view=True)
    ret5 = H.cell_arm_addr(CHAN, RET, raw_view=True)
    enc = TABLE.raw_encode(0.5)
    nz = 0
    for i in range(n):
        h.poke(send5, enc)
        time.sleep(0.005)
        r = H.raw_to_float(h.peek(ret5, 1)[0])
        if abs(r) > 1e-9:
            nz += 1
            if nz <= 6:
                print(f"  {tag} [{i:3d}] return 0x200B -> {r:+.4g}")
    print(f"  {tag}: nz_return_samples={nz}/{n}")
    return nz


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
        H.zero_dt_cells_on_dsp(h, CHAN, [0x0300], list(range(0x4000, 0x406A)),
                               [SEND, RET])
        h.dspload(CHAN, img, zero_dt=False)
        h.dsprun(CHAN, 256, leave_running=True)
        base = hammer(h, "W2/control")
        m = h.peek(DSPM_TASK, 1)[0]
        f = h.peek(DSP5_TASK, 1)[0]
        s4 = h.peek(SYS4, 1)[0]
        print(f"W2: master +0x318 = 0x{m:08X}, DSP5 +0x318 = 0x{f:08X}, "
              f"sys+0x04 = 0x{s4:08X}")
        try:
            h.poke(DSPM_TASK, (m & 0xF000_00FF) | 0x7F | (7 << 28))
            h.poke(DSP5_TASK, (f & 0xF000_00FF) | 0x7F | (7 << 28))
            h.poke(SYS4, s4 | 0x7F)
            print("W2: energized master+DSP5 task masks (bits 0..6, prio 7)")
            time.sleep(0.25)
            live = hammer(h, "W2/energized")
            print(f"W2: control {base}, energized {live} -> "
                  + ("WET PATH LIVE" if live > base else "no change"))
        finally:
            h.poke(DSPM_TASK, m)
            h.poke(DSP5_TASK, f)
            h.poke(SYS4, s4)
            print(f"W2: restored +0x318 master 0x{m:08X} DSP5 0x{f:08X} "
                  f"sys+0x04 0x{s4:08X}")
            print(f"W2: post-read master +0x318 = "
                  f"0x{h.peek(DSPM_TASK,1)[0]:08X} (OS rewrites expected)")
    finally:
        h.dspload(CHAN, [0x0A02, 0xFF70], zero_dt=False)  # park
        h.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
