"""One command for stuck silicon: the natural entry point whenever the
rig behaves dead (zero registers, silent probes, hung engine).

    python3 tools/recover.py [--port /dev/ttyACM0]

Registry model: each step is (id, cure(pk) -> healed?).  Steps run in
increasing blast radius; the sequence stops at the first step that
restores the sanity canary.  ADDING A FIX: when a new sticky silicon
state gets a VERIFIED remote cure, append a step here with a ledger
citation (BENCH.md / SURVEY-1 section).  That is the whole mechanism —
agents do not have to remember cures; they have to remember one
command.

Registry:
  unitB-slot-poison — ff71/8f60 (SYSTEM-1 start shape) latch the slot
      scheduler OFF; DPC4 preload reads zero; console reboot does NOT
      heal (boot soft reset misses the poison domain).  Cure:
      `0a02 ff70` (SYSTEM-8 end shape) re-arms it.  VERIFIED x3 poison
      classes + x3 supervisor cures (BENCH.md probe3-cure,
      bench3_cure.py; SURVEY-1 18).  Post-cure caveat (measured):
      seed pokes are not readback-verified — this step re-pokes.
  console-reboot — general soft reset (boot law: BENCH.md 31); heals
      non-poison hung states, NOT the poison class (step order
      matters).
  wave-bus-latch — DETECT-ONLY (no remote cure known): out-of-range
      Wave-Bus addrs latch 0x4110_00E4 (AUDIO_AND_DSP 126); reported
      so the operator knows a power cycle is the only path.
"""
import sys
import time

CANARY = [0x0902, 0x3C01]           # r3 = r3 + r1
CANARY_REGS = [0.5, 0.25, 0.125, -0.375, 0.0625, -0.75, 0.875, -0.0625]


def _f32(w):
    import struct
    return struct.unpack("<f", struct.pack("<I", w))[0]


def sanity(pk):
    """DPC4 preload + DSP4 slot scheduler canary: poke r0..r7, run
    r3=r3+r1, read back.  True = engine live."""
    from probe_g9_5 import f32_to_u32
    for i, v in enumerate(CANARY_REGS):
        pk.console(f"poke {0x41124000 + i * 4:08x} {f32_to_u32(v):08x}")
    time.sleep(0.03)
    try:
        out = pk.run_words(CANARY, 0x10, 8)
    except Exception:
        return False
    # device law of the canary word pair (live-verified 2026-12-12):
    # r3 <- r0 + r1
    want = CANARY_REGS[0] + CANARY_REGS[1]
    return abs(_f32(out[3][0]) - want) < 1e-9


def cure_poison(pk):
    pk.run_words([0x0A02, 0xFF70], 0x10, 8)   # SYSTEM-8 end shape
    return sanity(pk)


def cure_reboot(pk):
    pk.console("reboot")
    time.sleep(3.0)
    return sanity(pk)


def detect_wave_bus(pk):
    """DETECT-ONLY: 0x4110_00E4 == 0xC000_0000 => Wave-Bus latch,
    power-cycle-only (AUDIO_AND_DSP 126).  Returns True if detected
    (which 'heals' the sequence by terminating it with instructions)."""
    for line in pk.console("peek 411000e4 1"):
        if line.endswith("c0000000"):
            print("WAVE-BUS LATCHED (0x4110_00E4): no remote cure exists; "
                  "power cycle required (AUDIO_AND_DSP 126).")
            return True
    return False


STEPS = [
    ("unitB-slot-poison (0a02 ff70)", cure_poison),
    ("console reboot (soft reset)", cure_reboot),
]
DETECTS = [
    ("wave-bus-latch (power-cycle only)", detect_wave_bus),
]


def recover(pk, log=print):
    """Full recovery sweep.  True = rig healthy at entry or restored."""
    if sanity(pk):
        log("recover: rig healthy (canary exact), nothing to do")
        return True
    for name, det in DETECTS:
        try:
            if det(pk):
                return False            # detected, uncurable remotely
        except Exception:
            pass
    for name, cure in STEPS:
        log("recover: trying %s ..." % name)
        try:
            if cure(pk):
                log("recover: HEALED by %s" % name)
                return True
        except Exception as exc:
            log("recover: %s raised %s" % (name, exc))
    log("recover: NOT healed remotely - power cycle required")
    return False


def main():
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    a = ap.parse_args()
    from probe_g9_5 import Mc101Probe
    sys.exit(0 if recover(Mc101Probe(a.port)) else 4)


if __name__ == "__main__":
    main()
