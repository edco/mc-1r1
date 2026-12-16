#!/usr/bin/env python3
"""Wet-connect probes for seg 1458 (DSP5) — the bank-2 DMA-window energize leg.

Rule 11 follow-up to probe_wet_gain.py: P9 established the bank-2 window is
STATIC (writes land at +0, taps see no ring shift; law 19), P10/P11/P12 (clock
toggle, reboot, free-run) did not shift it. The documented energizer is the
ARM-side connect (Vol. II memory_banks_dma.md +0x310 table + instruction_set_
reference.md §9.1, MC-101 firmware authority App1_Main_decrypted.bin
KernDataXfer01121eac @0x01121EAC):

    +0x310 = mode<<28 | bank<<24 | addr   (addr even; DSP5 gets the full
                                            2-bit bank field, unlike DSP4/DSPM)
    DSP5   -> 0x4110_9310, master/DSPM -> 0x4110_2310
    §9.1 master precedent: connect window 4300, ARM-fixed ring entry addr 324,
    base insn `1d06 4022 7fe0 c1fc 5100 0000` REQUIRED for ring writes,
    `0b03 4050 <a>` destination REQUIRED for tap requests, results [a..a+2].
    Vendor DSPEnable master value 0x3200_0000 = mode3 | bank2 | addr0.

Probes (detector = P9 tap map, probe_wet_gain.p9; aligned = tap 0x4015
carries the 0x4014 write = ring shifts by +1/frame):

  S0  snapshot: every +0x310/+0x318 (DSP0..5 + DSPM), sys 0x0004/0x0030/
      0x0048/0x0058. Printed and used for restore.
  E1  DSP5 connect: 0x4110_9310 = 0x2200_0144 (mode2, bank2, addr 324) ->
      P9 -> restore snapshot value.
  E2  same with mode3 (run/connect, matches vendor master 0x3200_0000 field):
      0x3200_0144 -> P9 -> restore.
  E4  connect + full §9.1 tap program (base insn, 4050 dest, 3a90 request,
      results [4301..4303]) in P12-style free-run: dsprun keep, THEN poke the
      connect (dspcapture/dsprun rewrite +0x310 themselves — E1/E2's flaw).
  M1  master/DSPM leg: connect 0x4110_2310 = 0x3200_0144, run the P9 image on
      chan 6 (dspload/dsprun 6), read the same tap mirrors, then restore
      0x4110_2310 to the snapshot (expect vendor 0x3200_0000) and park chan 6.
      Master safety: no raw WMEM peeks (known master hang), restore in finally,
      console `reboot` (P11 precedent) is the recovery path if the master stops
      answering.

Master program area (B 0x0 set-12 effect load) is NOT touched by this probe:
the history says own code at 0x0 hangs/switches off the master; that step is
staged separately after this probe shows a live window.

Usage: python3 mc-1r1/tools/probe_wet_connect.py [--port /dev/ttyACM0] [S0|E1|E2|E4|M1|all]
"""

from __future__ import annotations

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_gain as G  # noqa: E402  (build, p9, isa/asm paths already set)

DSP5_RUN = 0x4110_9310
DSPM_RUN = 0x4110_2310
SYS_REGS = (0x4110_0004, 0x4110_0030, 0x4110_0048, 0x4110_0058)
# §9.1: mode2 connect with ARM-fixed ring entry addr 324 (0x144, even);
# mode3 variant mirrors the vendor DSPM boot field 0x3200_0000.
CONNECT2 = 0x2200_0144
CONNECT3 = 0x3200_0144
TAPS = [0x4013, 0x4014, 0x4015, 0x4018, 0x401a, 0x4026]


def snapshot(h: H.Mc101Harness) -> dict[int, int]:
    snap: dict[int, int] = {}
    print("S0: per-DSP control registers")
    for hw in H.DSP_HW_MAPS:  # chan 0..6, +0x310 run reg
        for off in (0x310, 0x318):
            a = hw.ctl_base + off
            v = h.peek(a, 1)[0]
            snap[a] = v
            print(f"  chan{hw.chan} +0x{off:03X} @0x{a:08X} = 0x{v:08X}")
    print("S0: system registers")
    for a in SYS_REGS:
        v = h.peek(a, 1)[0]
        snap[a] = v
        print(f"  sys @0x{a:08X} = 0x{v:08X}")
    return snap


def restore(h: H.Mc101Harness, snap: dict[int, int], addrs: list[int]) -> None:
    for a in addrs:
        if a in snap:
            h.poke(a, snap[a])
            print(f"restore: 0x{a:08X} = 0x{snap[a]:08X}")


def e4(h: H.Mc101Harness, snap: dict[int, int]) -> bool:
    """E4: connect + full §9.1 tap program in free-run. The P9/E1/E2 lesson:
    dspcapture/dsprun rewrite +0x310 (=0x3000_0000 standalone run), so the
    connect must be poked AFTER the run starts (dsprun keep). The program is
    the dsptap.py structure: write [4300] <- 0.5/frame, base insn f6c<-324,
    dest 0b03 4050 4301, request 3a90 (rd = 1.0 + 324 -> k = 16384), read
    results [4301..4303] into IOMD mirrors. Ring live => mirror[4301] = 0.5."""
    nop = [0x0001, 0x0001]
    head = G.build("bic r0, r1, #0.5\nst r0, [4300]\nst r0, [4014]\nst r0, [401a]")
    base = [0x1D06, 0x4022, 0x7FE0, 0xC1FC, 0x5100, 0x0000]  # f6c base <- 324
    mv = G.build("bic r3, r1, #1.0")                          # r3 = 1.0
    f6c = [0x282, 0xBF6C] + nop                               # r3 += base
    dest = [0x0B03, 0x4050, 0x4301]                           # results -> [4301..]
    req = [0x0C02, 0x3A90] + nop                              # tapreq at r3
    tail = G.build(
        "ld r1, [4301]\nst r1, [60A0]\nld r2, [4302]\nst r2, [60A1]\n"
        "ld r3, [4303]\nst r3, [60A2]\nld r4, [4014]\nst r4, [60A3]\n"
        "ld r5, [4015]\nst r5, [60A4]")
    words = head + base + mv + f6c + dest + req + tail
    image = H.wrap_for_standalone(words, [], strip_slot_gate=True)
    print(f"E4: free-run image {H.count_image_cycles(image)} cyc")
    mirrors = {"4301": 0x60A0, "4302": 0x60A1, "4303": 0x60A2,
               "4014": 0x60A3, "4015": 0x60A4}
    H.zero_dt_cells_on_dsp(h, 5, [], list(range(0x4000, 0x406A))
                           + list(range(0x4300, 0x4310)), sorted(mirrors.values()))
    h.dspload(5, image, zero_dt=False)
    try:
        h.dsprun(5, 64, leave_running=True)
        h.poke(DSP5_RUN, CONNECT3)
        print(f"E4: connect poked mid-free-run: 0x4110_9310 = 0x{CONNECT3:08X}")
        for settle in (0.1, 0.5, 1.5):
            time.sleep(settle)
            row = {k: H.raw_to_float(h.peek(
                H.cell_arm_addr(5, v, raw_view=True), 1)[0])
                for k, v in mirrors.items()}
            print(f"  +{settle}s: " + "  ".join(
                f"[{k}]->{row[k]:+.4g}" for k in mirrors))
        live = abs(row["4301"] - 0.5) < 1e-6 and abs(row["4303"]) < 1e-6
    finally:
        restore(h, snap, [DSP5_RUN])
        h.dspload(5, [0x0A02, 0xFF70], zero_dt=False)  # park (unwedge)
    print(f"E4: live={live} (tap [4301] reads the ring, frac [4303] = 0)")
    return live


def e12(h: H.Mc101Harness, snap: dict[int, int], val: int, tag: str) -> bool:
    print(f"{tag}: 0x4110_9310 = 0x{snap[DSP5_RUN]:08X} -> 0x{val:08X}")
    h.poke(DSP5_RUN, val)
    time.sleep(0.2)
    aligned = G.p9(h, taps=TAPS, quiet=True)
    restore(h, snap, [DSP5_RUN])
    print(f"{tag}: aligned={aligned} (tap 0x4015 carries the 0x4014 write)")
    return aligned


def m1(h: H.Mc101Harness, snap: dict[int, int]) -> bool:
    """Master/DSPM connect: P9 image on chan 6 under 0x3200_0144, restore."""
    taps = TAPS
    mirrors = {t: 0x60A0 + i for i, t in enumerate(taps)}
    src = "ld r0, [0300]\nst r0, [4014]\nst r0, [401a]\n" + "\n".join(
        f"ld r1, [{t:04x}]\nst r1, [{0x60A0 + i:04x}]" for i, t in enumerate(taps)
    )
    words = G.build(src)
    body = H.wrap_for_standalone(words, [0x0300], strip_slot_gate=True)
    pad = max(0, H.DEFUSE_TARGET_CYCLES - H.count_image_cycles(body))
    image = body + [0x0001] * pad
    print(f"M1: master image {H.count_image_cycles(image)} cyc (defuse target "
          f"{H.DEFUSE_TARGET_CYCLES})")
    h.poke(DSPM_RUN, CONNECT3)
    try:
        H.zero_dt_cells_on_dsp(h, 6, [0x0300], list(range(0x4000, 0x406A)),
                               sorted(mirrors.values()))
        h.dspload(6, image, zero_dt=False)
        h.dsprun(6, 64, leave_running=True)
        time.sleep(0.1)
        aligned = False
        for t in taps:
            w = h.peek(H.cell_arm_addr(6, mirrors[t], raw_view=True), 1)[0]
            v = H.raw_to_float(w)
            print(f"    master tap 0x{t:04X} (offset {t - 0x4014:+d}) -> {v:+.4g}")
            if t == 0x4015 and abs(v - 0.5) < 1e-6:
                aligned = True
    finally:
        h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)  # park end-marker (unwedge)
        restore(h, snap, [DSPM_RUN, 0x4110_2318])
    print(f"M1: aligned={aligned}")
    return aligned


def m2(h: H.Mc101Harness, snap: dict[int, int]) -> bool:
    """M2: the E4 §9.1 tap program (base insn 324, dest 4301, 3a90 request)
    in master/DSPM free-run under connect 0x3200_0144. M1 discovery: the
    master window SHIFTS +4/frame (tap 0x4018 carries the 0x4014 write) —
    the ring index runs on the master. Tests whether 4300 stores enter the
    physical delay memory (results [4301..4303] non-zero)."""
    nop = [0x0001, 0x0001]
    head = G.build("bic r0, r1, #0.5\nst r0, [4300]\nst r0, [4014]\nst r0, [401a]")
    base = [0x1D06, 0x4022, 0x7FE0, 0xC1FC, 0x5100, 0x0000]
    mv = G.build("bic r3, r1, #1.0")
    f6c = [0x282, 0xBF6C] + nop
    dest = [0x0B03, 0x4050, 0x4301]
    req = [0x0C02, 0x3A90] + nop
    tail = G.build(
        "ld r1, [4301]\nst r1, [60A0]\nld r2, [4302]\nst r2, [60A1]\n"
        "ld r3, [4303]\nst r3, [60A2]\nld r4, [4014]\nst r4, [60A3]\n"
        "ld r5, [4015]\nst r5, [60A4]\nld r6, [4018]\nst r6, [60A5]")
    words = head + base + mv + f6c + dest + req + tail
    image = H.wrap_for_standalone(words, [], strip_slot_gate=True)
    print(f"M2: master free-run image {H.count_image_cycles(image)} cyc")
    mirrors = {"4301": 0x60A0, "4302": 0x60A1, "4303": 0x60A2,
               "4014": 0x60A3, "4015": 0x60A4, "4018": 0x60A5}
    H.zero_dt_cells_on_dsp(h, 6, [], list(range(0x4000, 0x406A))
                           + list(range(0x4300, 0x4310)), sorted(mirrors.values()))
    h.dspload(6, image, zero_dt=False)
    try:
        h.dsprun(6, 64, leave_running=True)
        h.poke(DSPM_RUN, CONNECT3)
        print(f"M2: connect poked mid-free-run: 0x4110_2310 = 0x{CONNECT3:08X}")
        for settle in (0.1, 0.5, 1.5):
            time.sleep(settle)
            row = {k: H.raw_to_float(h.peek(
                H.cell_arm_addr(6, v, raw_view=True), 1)[0])
                for k, v in mirrors.items()}
            print(f"  +{settle}s: " + "  ".join(f"[{k}]->{row[k]:+.4g}"
                                                for k in mirrors))
        live = abs(row["4301"] - 0.5) < 1e-6
    finally:
        restore(h, snap, [DSPM_RUN])
        h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)  # park (unwedge)
    print(f"M2: live={live} (tap [4301] carries the ring)")
    return live


def e5(h: H.Mc101Harness, snap: dict[int, int]) -> bool:
    """E5: OS patch-knob energize (Vol. I ch.3 §16: the set-12 effect is
    gated by C001 = on, levelled by C002, and C004 = feedback). If the
    effect DMA is idle because the knobs are at 0, setting them live on the
    patch-global DSP (SYSTEM-8: the effect runs for the DSP4/5 pair) starts
    the DMA clock that advances the bank-2 ring ("the OS effect on master B,
    the slave's counter" — Vol. II bank-2 row). Non-destructive: ENV cell
    snapshot (cur/ctl/target) + restore, no master touching."""
    taps = TAPS
    # Snapshot the three ENV cells on chan 4 and 5.
    snaps = {}
    for ch in (4, 5):
        for knob in (0xC001, 0xC002, 0xC004):
            base = H.ENV_BASES[ch] + (knob & 0x3FF) * 16
            snaps[(ch, knob)] = [h.peek(base + o, 1)[0] for o in (0x0, 0x8, 0xC)]
            print(f"E5: chan{ch} C{knob & 0xFFF:03X} = "
                  f"{[f'{v:08X}' for v in snaps[(ch, knob)]]}")
    vals = {0xC001: 1.0, 0xC002: 0.5, 0xC004: 0.5}
    try:
        for ch in (4, 5):
            for knob, v in vals.items():
                H.write_bank6_cell(h, ch, knob, v)
        print("E5: knobs set C001=1.0 C002=0.5 C004=0.5 on DSP4+DSP5, settling")
        time.sleep(0.3)
        aligned = G.p9(h, taps=taps, quiet=True)
        wet = [H.raw_to_float(h.peek(H.cell_arm_addr(5, c, raw_view=True), 1)[0])
               for c in (0x200A, 0x200B)]
        print(f"E5: wet outlets 200A/200B = {wet}")
    finally:
        for (ch, knob), (cur, ctl, tgt) in snaps.items():
            base = H.ENV_BASES[ch] + (knob & 0x3FF) * 16
            h.poke(base + 0x8, ctl)
            h.poke(base + 0xC, tgt)
            h.poke(base + 0x0, cur)
        print("E5: ENV cells restored")
    print(f"E5: aligned={aligned}")
    return aligned


def e6(h: H.Mc101Harness, snap: dict[int, int]) -> bool:
    """E6: task-bit energize on DSP5. KernDataXfer tail leg (MC-101,
    0x01121F2C): mask = (obj[+0x30] & ~(1<<task)) | (1<<task) | (prio<<28),
    store +0x318. S0 snapshots show the live OS mask DRIFTS (0x5F/0x30/0x1D)
    — bit 5 is OFF whenever the DSP5 test program runs. Vol. III: "a slot
    runs only with its task bit set" — the bank-2 DMA partner task
    (DCO1=2, DCO2=3, effect-of-DSP4=3) may be gated off. Raise the DSP5
    task bit (prio 7) + sys slot-5 run bit, P9, restore both exactly."""
    task5 = h.peek(0x4110_5318, 1)[0] & 0xF  # peer task bits as prio template
    mask5 = h.peek(0x4110_9318, 1)[0]
    sys4 = h.peek(0x4110_0004, 1)[0]
    print(f"E6: pre  0x4110_9318=0x{mask5:08X}  peer 0x4110_5318=0x{task5:08X} "
          f" sys0x04=0x{sys4:08X}")
    h.poke(0x4110_9318, (mask5 & ~0xF) | (1 << 5) | (7 << 28))
    h.poke(0x4110_0004, sys4 | (1 << 5))
    time.sleep(0.3)
    try:
        aligned = G.p9(h, taps=TAPS, quiet=True)
    finally:
        h.poke(0x4110_9318, mask5)
        h.poke(0x4110_0004, sys4)
        print(f"E6: restored 0x4110_9318=0x{mask5:08X} sys0x04=0x{sys4:08X}")
    print(f"E6: aligned={aligned}")
    return aligned


def m3(h: H.Mc101Harness, snap: dict[int, int]) -> bool:
    """M3: staged master-B effect program — the full documented wet chain on
    the master side: send [2000] -> ring write [4300] (base insn 324) ->
    tapreq 3a90 (rd = 1.0 + base) -> dest 4301 -> return [2001]
    (Vol. I §16.4 send/return 2000/2002 -> 2001/2003; §9.1 ring program).
    Constant send 0.5 is ARM-poked (bank-1 pair mailbox; the live OS uses
    2000..2003, so those cells are snapshotted and restored). Master task
    bits (+0x318) are set with the KernDataXfer tail-leg semantics
    (mask | (1<<task) | prio<<28); the connect (0x3200_0144) is poked
    mid-run (dspload/dsprun rewrite +0x310). All master state restores in
    finally; chan-6 parked; recovery path = console `reboot`."""
    nop = [0x0001, 0x0001]
    head = G.build("ld r2, [2000]\nst r2, [4300]\nst r2, [4014]")
    base = [0x1D06, 0x4022, 0x7FE0, 0xC1FC, 0x5100, 0x0000]
    mv = G.build("bic r3, r1, #1.0")
    f6c = [0x282, 0xBF6C] + nop
    dest = [0x0B03, 0x4050, 0x4301]
    req = [0x0C02, 0x3A90] + nop
    tail = G.build(
        "ld r4, [4301]\nst r4, [2001]\nst r4, [60A0]\nld r5, [4302]\nst r5, [60A1]\n"
        "ld r6, [4303]\nst r6, [60A2]\nld r7, [4014]\nst r7, [60A3]")
    words = head + base + mv + f6c + dest + req + tail
    image = H.wrap_for_standalone(words, [], strip_slot_gate=True)
    print(f"M3: master effect image {H.count_image_cycles(image)} cyc")
    mirrors = {"ret2001-mir": 0x60A0, "4302": 0x60A1, "4303": 0x60A2,
               "4014": 0x60A3}
    send_a = H.cell_arm_addr(6, 0x2000, raw_view=True)
    ret_a = H.cell_arm_addr(6, 0x2001, raw_view=True)
    mbox = {a: h.peek(a, 1)[0] for a in (send_a, ret_a)}
    print(f"M3: mailbox snapshot send0x2000=0x{mbox[send_a]:08X} "
          f"ret0x2001=0x{mbox[ret_a]:08X}")
    m38 = h.peek(0x4110_2318, 1)[0]
    H.zero_dt_cells_on_dsp(h, 6, [], list(range(0x4000, 0x406A))
                           + list(range(0x4300, 0x4310)),
                           sorted(mirrors.values()) + [0x2000, 0x2001])
    h.dspload(6, image, zero_dt=False)
    try:
        h.poke(0x4110_2318, (m38 & 0xF0FF_FFFF) | (1 << 5) | (7 << 28))
        print(f"M3: master +0x318 0x{m38:08X} -> task5|prio7")
        h.dsprun(6, 64, leave_running=True)
        h.poke(DSPM_RUN, CONNECT3)
        h.poke(send_a, H.f32_to_u32(0.5))
        print(f"M3: running; connect 0x{CONNECT3:08X}; send [2000] = 0.5")
        for settle in (0.1, 0.5, 1.5):
            time.sleep(settle)
            row = {k: H.raw_to_float(h.peek(
                H.cell_arm_addr(6, v, raw_view=True), 1)[0])
                for k, v in mirrors.items()}
            ret = H.raw_to_float(h.peek(ret_a, 1)[0])
            print(f"  +{settle}s: ret[2001]->{ret:+.4g}  " + "  ".join(
                f"[{k}]->{row[k]:+.4g}" for k in mirrors))
        live = abs(ret - 0.5) < 1e-6
    finally:
        restore(h, snap, [DSPM_RUN])
        h.poke(0x4110_2318, m38)
        print(f"M3: restored master +0x318 = 0x{m38:08X}")
        for a, v in mbox.items():
            h.poke(a, v)
        print("M3: mailbox cells restored")
        h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)  # park (unwedge)
    print(f"M3: live={live} (return [2001] carries the send through the ring)")
    return live


def main() -> int:
    args = sys.argv[1:]
    port = "/dev/ttyACM0"
    if "--port" in args:
        port = args[args.index("--port") + 1]
    idx = args.index("--port") + 1 if "--port" in args else -1
    positionals = [a for i, a in enumerate(args)
                   if not a.startswith("-") and i != idx]
    which = positionals[0] if positionals else "all"
    h = H.Mc101Harness(port)
    results: dict[str, bool] = {}
    try:
        print(f"connected: {h.ver()}")
        snap = snapshot(h)
        if which in ("E1", "all"):
            results["E1"] = e12(h, snap, CONNECT2, "E1")
        if which in ("E2", "all"):
            results["E2"] = e12(h, snap, CONNECT3, "E2")
        if which == "E4":
            results["E4"] = e4(h, snap)
        if which in ("E5", "all"):
            results["E5"] = e5(h, snap)
        if which == "E6":
            results["E6"] = e6(h, snap)
        if which == "M2":
            results["M2"] = m2(h, snap)
        if which == "M3":
            results["M3"] = m3(h, snap)
        if which in ("M1", "all"):
            results["M1"] = m1(h, snap)
        any_live = any(results.values())
        print("verdict:", {k: v for k, v in results.items()},
              "->", "WINDOW LIVE" if any_live else "window static (P9 signature unchanged)")
        # master-restore evidence
        post = h.peek(DSPM_RUN, 1)[0]
        print(f"post: 0x4110_2310 = 0x{post:08X} (snapshot 0x{snap[DSPM_RUN]:08X})")
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
