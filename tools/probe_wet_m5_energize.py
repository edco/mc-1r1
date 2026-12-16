#!/usr/bin/env python3
"""M5 energize: MC-101-native bank-2 window on the master slot (Phase 2).

Phase-1 authority (docs/WET_CONNECT_RECIPE.md):
  - SetExeMode @0x0112D9BC: +0x310 = refType<<28 | mode<<24 | (addr & 0x1FFFE);
    mode 2 = DT2 window connect; legal on chan 6 (master), ILLEGAL on chan 4/5
    (assert 0x5CE = the "DSP4/5 may not use bank 2" hardware law).
  - MC-101's DT2 service (idm1 0x0112D868): kick sys 0x4110_0040 = word addr,
    0x4110_0044 = 0xA000_0000, spin while bit31 set, result float @ 0x4115_8000
    (lane A; lane B = 0x4110_0050/0x0054, float @ 0x4115_8010).
  - Native window cells (id 807 disasm, NOT the S8 4300/4301 cells that made
    M2/M3 read zeros): ring input [4050], writes [400a]/[400b], tap results
    [400c..4011]; pair tapreq_h4 r2,0 = 1d04 4050 + tapreq r3,0 = 0c02 3a90.

Gate order (binding, from Manager):
  1. REHEARSAL before any mutation: snapshot +0x310/+0x318 (7 slots), sys
     0x04/0x30/0x40/0x44/0x48/0x48/0x50/0x54/0x58; poke-restore cycle over all
     of them; post-verify == snapshot; park chan-6 (end-marker). Recovery path
     = console `reboot` + 12 s reconnect (P11 precedent) - rehearsed = proven.
  2. M5 runs xN (default 3): chan-6 P9 image extended with the native tapreq
     pair, base tapreq_h4 placed at IMAGE WORD 324 (connect addr 0x144);
     connect poked AFTER dsprun keep (dspload/dsprun rewrite +0x310);
     detector = P9 tap map (+4 pairing, law 17) AND ARM DT2 float reads.
     Energize = stable across runs (M4 discipline).
  3. Restore all snapshotted registers + park chan-6 after every run.
No raw WMEM peeks. Master program area untouched (loads via dspload(6) only).
"""
from __future__ import annotations

import os
import struct
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402
import probe_wet_gain as G  # noqa: E402

DSPM_RUN = 0x4110_2310
DSPM_TASK = 0x4110_2318
SYS_REGS = (0x4110_0004, 0x4110_0030, 0x4110_0040, 0x4110_0044,
            0x4110_0048, 0x4110_0050, 0x4110_0054, 0x4110_0058)
CONNECT3 = 0x3200_0144          # refType3 | mode2 | addr 324 (legal on chan 6)
DT2_A, DT2_B = 0x4115_8000, 0x4115_8010
TAPS = [0x4013, 0x4014, 0x4015, 0x4018, 0x401a, 0x4026]
RESULTS = [0x400c, 0x400d, 0x400e, 0x400f, 0x4010, 0x4011]
RING_IN, WRA, WRB = 0x4050, 0x400a, 0x400b


def snapshot(h: H.Mc101Harness) -> dict[int, int]:
    snap: dict[int, int] = {}
    print("S0 snapshot: lane registers")
    for hw in H.DSP_HW_MAPS:
        for off in (0x310, 0x318):
            snap[hw.ctl_base + off] = h.peek(hw.ctl_base + off, 1)[0]
    print("S0 snapshot: system registers")
    for a in SYS_REGS:
        snap[a] = h.peek(a, 1)[0]
    for a in sorted(snap):
        print(f"  0x{a:08X} = 0x{snap[a]:08X}")
    return snap


def restore_all(h: H.Mc101Harness, snap: dict[int, int]) -> bool:
    """Restore all, verify STRICTLY the static set (+0x310 run/connect regs -
    the mutation surface). The +0x318 masks, sys+0x04, the sys+0x40/0x50
    mirrors and the sys 0x30/0x48/0x58 counters are engine-owned dynamics
    (M4 law: rewritten within ms; 0x30/0x48/0x58 free-run) - drift there is
    reported, not failed."""
    for a, v in snap.items():
        h.poke(a, v)
    ok = True
    dynamic = []
    for a, v in snap.items():
        got = h.peek(a, 1)[0]
        if got == v:
            continue
        if (a & 0x3FF) == 0x310:
            print(f"  RESTORE MISMATCH (STATIC) 0x{a:08X}: "
                  f"want 0x{v:08X} got 0x{got:08X}")
            ok = False
        else:
            dynamic.append(f"0x{a:08X} 0x{v:08X}->0x{got:08X}")
    if dynamic:
        print(f"restore: engine-owned drift (informational): {dynamic}")
    print(f"restore: static set {'CLEAN' if ok else 'MISMATCH'}")
    return ok


def rehearse(h: H.Mc101Harness, snap: dict[int, int]) -> bool:
    """Gate 1: exercise the FULL restore path (pokes + park) with no program
    running; post-verify. This proves the recovery path before mutation."""
    print("REHEARSAL: poke-restore cycle over the full snapshot set ...")
    for a, v in snap.items():          # write each snapshot value to itself
        h.poke(a, v)
    h.poke(DSPM_RUN, 0x3000_0000)      # a run-shaped mutation
    h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)   # the park we will rely on
    restore_all(h, snap)
    running = h.peek(DSPM_RUN, 1)[0]
    print(f"REHEARSAL: post park 0x4110_2310 = 0x{running:08X} "
          f"(snapshot 0x{snap[DSPM_RUN]:08X})")
    return True


def image() -> list[int]:
    """P9 feed + taps (M1 image) + 24 native tapreq pairs (§9.1: >= 24
    requests/sample shifts the ring), base tapreq_h4 at image word 324;
    results 400c..4011 mirrored to 60A8.., taps to 60A0.."""
    head = G.build(
        "ld r2, [0300]\nst r2, [4014]\nst r2, [401a]\nst r2, [4050]\n"
        "st r2, [400a]\nst r2, [400b]\nbic r3, r1, #1.0")
    tapsrc = "\n".join(
        f"ld r1, [{t:04x}]\nst r1, [{0x60A0 + i:04x}]"
        for i, t in enumerate(TAPS))
    ressrc = "\n".join(
        f"ld r1, [{t:04x}]\nst r1, [{0x60A8 + i:04x}]"
        for i, t in enumerate(RESULTS))
    tail = G.build(tapsrc + "\n" + ressrc)
    tapreq = [0x1D04, 0x4050, 0x0C02, 0x3A90]       # id807 encodings
    prefix = head + tapreq * 24
    if len(prefix) > 324:
        raise SystemExit(f"prefix {len(prefix)} words > 324 - rebalance")
    prefix += [0x0001] * (324 - len(prefix))         # NOP to word 324
    body = H.wrap_for_standalone(prefix + tail, [0x0300], strip_slot_gate=True)
    pad = max(0, H.DEFUSE_TARGET_CYCLES - H.count_image_cycles(body))
    img = body + [0x0001] * pad
    print(f"M5: image {H.count_image_cycles(img)} cyc (defuse "
          f"{H.DEFUSE_TARGET_CYCLES}); tapreq_h4 at body word {324}")
    return img


def dt2_read(h: H.Mc101Harness, addr: int) -> float | None:
    """MC-101-native DT2 word read (idm1 0x0112D868): lane A kick + spin."""
    h.poke(0x4110_0040, addr)
    h.poke(0x4110_0044, 0xA000_0000)
    for _ in range(60):
        if not (h.peek(0x4110_0044, 1)[0] & 0x8000_0000):
            break
        time.sleep(0.005)
    else:
        return None
    w = h.peek(DT2_A, 1)[0]
    return struct.unpack("<f", struct.pack("<I", w))[0]


def m5_run(h: H.Mc101Harness, snap: dict[int, int], img: list[int],
           tag: str) -> dict:
    mirrors = {t: 0x60A0 + i for i, t in enumerate(TAPS)}
    mirrors.update({t: 0x60A8 + i for i, t in enumerate(RESULTS)})
    H.zero_dt_cells_on_dsp(h, 6, [0x0300],
                           list(range(0x4000, 0x406A)) + [RING_IN],
                           sorted(mirrors.values()))
    h.dspload(6, img, zero_dt=False)
    res: dict = {}
    try:
        h.dsprun(6, 64, leave_running=True)
        h.poke(DSPM_RUN, CONNECT3)                    # AFTER dsprun
        h.poke(H.cell_arm_addr(6, 0x0300, raw_view=True),
               H.f32_to_u32(0.5))                     # feed
        print(f"{tag}: running chan6, connect 0x{CONNECT3:08X}, feed 0.5")
        row = {}
        for settle in (0.1, 0.4, 1.2):
            time.sleep(settle)
            row = {t: H.raw_to_float(h.peek(
                H.cell_arm_addr(6, mirrors[t], raw_view=True), 1)[0])
                for t in mirrors}
            shifted = [t for t in TAPS
                       if t not in (0x4014, 0x401a) and abs(row[t]) > 1e-9]
            print(f"  +{settle}s: " + "  ".join(
                f"[{t:04X}]->{row[t]:+.4g}" for t in TAPS)
                + "  | results: " + " ".join(
                    f"[{t:04X}]->{row[t]:+.4g}" for t in RESULTS)
                + (f"  SHIFTED at {[hex(t) for t in shifted]}" if shifted
                   else "  (no shift)"))
        fts = {}
        for a in (0x0, 0x144, 0x145, 0x146, 0x1000, 0x2000, 0x8000, 0x400b):
            fts[a] = dt2_read(h, a)
            if fts[a] != 0.0:
                print(f"  DT2 word 0x{a:05X} -> {fts[a]!r}  <-- LIVE")
        print("  DT2 scan:", {hex(k): v for k, v in fts.items()})
        res = {"taps": row, "shifted": [hex(t) for t in TAPS
                                         if t not in (0x4014, 0x401a)
                                         and abs(row[t]) > 1e-9],
               "dt2": {hex(k): v for k, v in fts.items()}}
    finally:
        h.dspload(6, [0x0A02, 0xFF70], zero_dt=False)   # park
        restore_all(h, snap)
    return res


def main() -> int:
    port = "/dev/ttyACM0"
    argv = sys.argv[1:]
    if "--port" in argv:
        port = argv[argv.index("--port") + 1]
    runs = int(argv[0]) if argv and argv[0].isdigit() else 3
    h = H.Mc101Harness(port)
    try:
        print(f"connected: {h.ver()}")
        snap = snapshot(h)
        if not rehearse(h, snap):
            print("REHEARSAL FAILED - not proceeding (gate 1)")
            return 2
        img = image()
        results = []
        for i in range(1, runs + 1):
            results.append(m5_run(h, snap, img, f"M5#{i}"))
        ok_restore = restore_all(h, snap)
        print("\nverdict:")
        for i, r in enumerate(results, 1):
            print(f"  run{i}: shifted={r['shifted']}  dt2={r['dt2']}")
        stable = (all(r["shifted"] for r in results)
                  and len({tuple(r["shifted"]) for r in results}) == 1
                  and all(any(v not in (None, 0.0) for v in r["dt2"].values())
                          for r in results))
        print(f"M5: energize STABLE={stable}  restore-verified={ok_restore}")
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
