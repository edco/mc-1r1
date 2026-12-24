#!/usr/bin/env python3
"""Wet-path probes for seg 1458 (DSP5) — the wet-outlet leg (Rule 11, 2026-12-17).

Seg 1458's signature wet outlets 0x200A/0x200B read deterministic 0/0 on this
device boot (defuse mirror proves 0 is the program's true frame-tail value), so
the stock-vs-port wet A/B is vacuous (Rule 2). This tool probes the wet path:

  P9 bank2-tap-alignment:
    Stock's pre-delay/diffuser chain is a bank-2 (4nnn) delay window whose
    tap pairing is load-bearing: `st [4014]` must arrive at `ld [4018]`
    (law 17: the stock pairing is `4014->4018`/`4015->4019`; "a +1 link
    delivers nothing"), and the tank allpass taps are `st [401a] -> ld [4022]`.
    Bank 2 is ring-indexed relative to a 44.1 kHz hardware counter
    (AUDIO_AND_DSP.md IDM/EDM note). If the ring phase vs frame start moves
    (boot-to-boot), the writes land in slots the taps never read and the wet
    chain dies at the pre-delay while the dry path stays alive — the exact
    signal->silence signature.
    Probe: every frame feed r0=0.5 (DPC), `st r0,[4014] | st r0,[401a]`, then
    map the window 4014..401f + 4026 + 4069 into IOMD0 mirrors at frame tail
    (law 18 phase). Steady-state expectation on an ALIGNED window: every tap
    in the write horizon reads 0.5 (writes sweep the ring at +1/frame with
    store-to-load forward at +0). Misalignment signature: a sliding band of
    0.5 taps at an offset, zeros elsewhere; blackout: all taps 0.

Usage: python3 mc-1r1/tools/probe_wet_gain.py [--port /dev/ttyACM0] [P9]
"""

from __future__ import annotations

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
sys.path.insert(0, HERE)

import asm  # noqa: E402
import isa  # noqa: E402
import dsp_silicon_harness as H  # noqa: E402

CHAN = 5
TABLE = isa.Table.load(quarantine="off")


def build(src: str) -> list[int]:
    res = asm.Assembler(TABLE).assemble(src)
    if not res.ok:
        raise SystemExit(f"assembler rejected probe:\n  {src}\n  {res.errors}")
    return res.words


def p9(h: H.Mc101Harness, taps=None, quiet=False) -> bool:
    """Bank-2 tap-alignment map: st [4014]/[401a] = 0.5 every frame, read the
    window via frame-tail IOMD mirrors. Returns True if the window shifts
    (tap 0x4015 carries the 4014 write: steady 0.5)."""
    if taps is None:
        taps = ([0x4008, 0x400C, 0x4010, 0x4011, 0x4012, 0x4013]
                + [0x4014, 0x4015, 0x401a, 0x4026])  # <=16 capture outputs (law 6)
    # Is the 44.1 kHz hardware counter (IDM/EDM ring index source) ticking?
    c0 = h.peek(0x4110_0030, 1)[0] & 0x7F_FFFF
    c1 = h.peek(0x4110_0030, 1)[0] & 0x7F_FFFF
    print(f"P9: 0x4110_0030 counter {c0} -> {c1} (delta {c0 - c1} ticks)")
    taps = ([0x4008, 0x400C, 0x4010, 0x4011, 0x4012, 0x4013]
            + [0x4014, 0x4015, 0x401a, 0x4026])  # <=16 capture outputs (law 6)
    lines = ["ld r0, [0300]", "st r0, [4014]", "st r0, [401a]"]
    mirrors = {}
    for i, tap in enumerate(taps):
        lines.append(f"ld r1, [{tap:04x}]")
        lines.append(f"st r1, [{0x60A0 + i:04x}]")
        mirrors[tap] = 0x60A0 + i
    words = build("\n".join(lines))
    # Frame-tail phase (law 18): NOP-pad so the mirror stores land at ~864 cyc.
    body = H.wrap_for_standalone(words, [0x0300], strip_slot_gate=True)
    pad = max(0, H.DEFUSE_TARGET_CYCLES - H.count_image_cycles(body))
    image = body + [0x0001] * pad
    print(f"P9: image {H.count_image_cycles(image)} cyc, tail store at "
          f"{H.count_image_cycles(image)} (target {H.DEFUSE_TARGET_CYCLES})")
    out_cells = [mirrors[t] for t in taps]
    in_stream = [[TABLE.raw_encode(0.5)]] * 16
    delay = list(range(0x4000, 0x406A))  # clear the whole window + headroom
    dt = [0x0300] + out_cells
    # Clear the IOMD mirror cells first (bank-3 port = 1 store/cycle).
    H.zero_dt_cells_on_dsp(h, CHAN, [0x0300], delay, out_cells)
    trace = H.capture_run(h, CHAN, image, [0x0300], out_cells, 16, {},
                          in_stream, dt, None, [], None)
    print("  frame -> taps " + "  ".join(f"{t:04x}" for t in taps) + "  (all expect 0.5 if aligned)")
    for f, row in enumerate(trace):
        print(f"  [{f:2d}] " + "  ".join(f"{H.raw_to_float(w):+.4g}" for w in row))
    print("  steady state (last 4 frames):")
    aligned = False
    for i, t in enumerate(taps):
        vals = [H.raw_to_float(row[i]) for row in trace[-4:]]
        print(f"    tap 0x{t:04X} (offset {t - 0x4014:+d}): " +
              " ".join(f"{v:+.4g}" for v in vals))
        if t == 0x4015 and all(abs(v - 0.5) < 1e-6 for v in vals):
            aligned = True
    if quiet:
        nz = {f"0x{taps[i]:04X}": round(H.raw_to_float(trace[-1][i]), 4)
              for i in range(len(taps))}
        print(f"  P9 quiet: last-frame taps {nz}; aligned={aligned}")
    return aligned


def p10(h: H.Mc101Harness) -> None:
    """Energize recipes for the dead bank-2 window shift, then re-map taps (P9).

    R1: law-4 slot-clock toggle — clear bit `chan` of 0x4110_0004 (halts/resets
        DSP5 + its ENV clock), restore 0x2700_7FFF, settle ~3 frames.
    R2: BMC IDM/EDM port re-arm — strobe the IDM port A read (0x4110_0044 =
        0xA000_0000, idm 0x0112_D6E2), the documented delay-memory clock path.
    """
    import time
    cur = h.peek(0x4110_0004, 1)[0]
    print(f"P10/R1: 0x4110_0004 = 0x{cur:08X}")
    h.poke(0x4110_0004, cur & ~(1 << CHAN))
    time.sleep(0.2)
    h.poke(0x4110_0004, 0x2700_7FFF)
    time.sleep(0.2)
    print("P10/R1: slot5 clock toggled (law 4), settling 200ms")
    p9(h)


def p11(h: H.Mc101Harness, tries: int = 6) -> int:
    """Energize recipe search: console `reboot` (Core1 soft reset re-runs the
    BMC cold-boot init, silicon_recovery cure_reboot) and re-run the P9 tap
    map. A boot whose window shifts (tap 0x4015 steady 0.5) can energize the
    wet chain. Returns the boot index that aligned, -1 if none."""
    import time
    for n in range(1, tries + 1):
        print(f"P11: reboot #{n} ...")
        try:
            h.cmd("reboot", timeout=5.0)
        except Exception as exc:
            print(f"  reboot cmd: {exc} (continuing)")
        h.close()
        time.sleep(12.0)
        h = H.Mc101Harness("/dev/ttyACM0")
        for _ in range(10):
            try:
                print(f"  back: {h.ver()}")
                break
            except Exception:
                time.sleep(3.0)
        else:
            raise SystemExit("P11: device did not come back after reboot")
        taps = [0x4013, 0x4014, 0x4015, 0x4018, 0x401a, 0x4026]
        aligned = p9(h, taps=taps, quiet=True)
        if aligned:
            print(f"P11: boot #{n} window ALIGNED (tap +1 carries)")
            return n
        print(f"P11: boot #{n} window static")
    return -1


def p12(h: H.Mc101Harness) -> None:
    """Free-run (dsprun) window-shift test: same P9 image, but executed in
    standalone free-run mode (0x3000_0000 from 0 every 44.1 kHz) instead of
    dspcapture framing, then read the IOMD mirrors over the ARM view."""
    import time
    taps = [0x4013, 0x4014, 0x4015, 0x4018, 0x401a, 0x4026]
    mirrors = {tap: 0x60A0 + i for i, tap in enumerate(taps)}
    # Free-run has no DPC feed: use a literal constant (bic imm = imm load, law 16).
    src = "bic r0, r1, #0.5\nst r0, [4014]\nst r0, [401a]\n" + "\n".join(
        f"ld r1, [{t:04x}]\nst r1, [{0x60A0 + i:04x}]" for i, t in enumerate(taps)
    )
    words = build(src)
    image = H.wrap_for_standalone(words, [], strip_slot_gate=True)
    print(f"P12: free-run image {H.count_image_cycles(image)} cyc")
    H.zero_dt_cells_on_dsp(h, CHAN, [], list(range(0x4000, 0x406A)),
                           sorted(mirrors.values()))
    h.dspload(CHAN, image, zero_dt=False)
    h.dsprun(CHAN, 64, leave_running=True)
    time.sleep(0.1)
    for t in taps:
        w = h.peek(H.cell_arm_addr(CHAN, mirrors[t], raw_view=True), 1)[0]
        print(f"    tap 0x{t:04X} (offset {t - 0x4014:+d}) -> {H.raw_to_float(w):+.4g}")
    h.dspload(CHAN, [0x0A02, 0xFF70], zero_dt=False)  # park end-marker (unwedge)


def main() -> int:
    args = sys.argv[1:]
    port = "/dev/ttyACM0"
    if "--port" in args:
        port = args[args.index("--port") + 1]
    port_idx = args.index("--port") + 1 if "--port" in args else -1
    positionals = [a for i, a in enumerate(args) if not a.startswith("-") and i != port_idx]
    which = positionals[0] if positionals else "P9"
    h = H.Mc101Harness(port)
    try:
        print(f"connected: {h.ver()}")
        if which in ("P9", "all"):
            p9(h)
        if which in ("P10", "all"):
            p10(h)
        if which == "P11":
            n = p11(h)
            print(f"P11: {'ALIGNED on boot ' + str(n) if n > 0 else 'NO ALIGNED BOOT in budget'}")
        if which == "P12":
            p12(h)
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
