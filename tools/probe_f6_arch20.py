#!/usr/bin/env python3
"""f6 arch probe v20: = v19 (live dspprobe path) + per-program cure.

v19 raw facts: POP-only programs execute (P2b rows live); the f6 rD,r0
SAVE (Y=0 start shape) poisons the slot scheduler and the stream is
silent for all later bundles (P2a/P1h/P4 rows read 0x24000000 = 0.25 =
untouched stale cell); one cure at session open is not enough.
Fix: `arm()` = run_words(CURE) + sanity check + full recovery sweep
escalation BEFORE EVERY probe program. A program whose CHK-poison cell
reads 7.0 (0x47000000) is store-skipped -> void; 0.25 (0x24000000) =
stream dead -> void. Only rows with fresh probe values are [measured].
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_g9_5 import Mc101Probe  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402
import silicon_recovery  # noqa: E402

CURE = [0x0A02, 0xFF70]


def mov(reg, imm):
    return [0x0903, (reg << 8) | 0x050, imm]


def f6(reg, y):
    return [0x0a02, ((8 + reg) << 12) | 0xF60 | y]


def st(reg, addr):
    return [0x0c03, ((8 + reg) << 12) | 0xFE0, addr]


POISON = mov(1, 0x4700) + st(1, 0xA010)      # a010 = 7.0 (store marker)


def arm(pk, log):
    """Re-arm the slot scheduler; escalate to recovery sweep. False = dead."""
    pk.run_words(CURE)
    if silicon_recovery.sanity(pk):
        return True
    log.append("cure: canary dead -> recovery sweep")
    return silicon_recovery.recover(pk, log.append)


def probe(pk, prog, label, log):
    if not arm(pk, log):
        print(f"--- {label} --- RIG DEAD (uncurable), row void")
        return None
    print(f"--- {label} ---")
    print("words:", " ".join(f"{w:04x}" for w in prog))
    out = pk.run_bank(prog, cell=0xA010, n_words=1)
    w = out[0][1] & 0xFFFFFFFF
    print(f"raw: 0x{w:08X}  float: {dsh.raw_to_float(w)}")
    return w


def main():
    pk = Mc101Probe("/dev/ttyACM0")
    log = []
    try:
        probe(pk, POISON, "CHK poison->a010 (expect 0x47000000 = 7.0)", log)

        # P2a: SAVE 1.0; clob 2.0; POP; st a010 -> a010 = read1.
        for D in range(1, 8):
            probe(pk, POISON + mov(D, 0x3000) + f6(D, 0)
                  + mov(D, 0x4200) + f6(D, 1) + st(D, 0xA010),
                  f"P2a r{D} SAVE(1.0)/clob(2.0)/POP [1.0=restored,"
                  " 0.0=empty, 7.0=store skipped, 0.25=dead]", log)
        # P2b (slot rD state from P2a): mov 3.0; POP; st a010.
        for D in range(1, 8):
            probe(pk, POISON + mov(D, 0x4300) + f6(D, 1) + st(D, 0xA010),
                  f"P2b r{D} POP-after-P2a [0.0=consumed->0.0, 3.0=no-write]",
                  log)

        # P1h: A hT:=int16 + SAVE r1(1.0) + st r1 [a010] (1.0 proof);
        # B hT:=int32 + clob 2.0 + POP r1 + st [a010].
        for T, name in [(3, "h7"), (2, "h6"), (1, "h5"), (0, "h4")]:
            hs = [0x0b02, 0x4000 | (T << 6)]
            probe(pk, POISON + mov(0, 0x5000) + hs + mov(1, 0x3000)
                  + f6(1, 0) + st(1, 0xA010),
                  f"P1h-A {name}:=16 SAVE r1(1.0); a010=1.0 proof", log)
            probe(pk, POISON + mov(0, 0x6200) + hs
                  + mov(1, 0x4200) + f6(1, 1) + st(1, 0xA010),
                  f"P1h-B {name}:=32 POP r1 [1.0=unmoved, 0.0=moved/empty,"
                  " 2.0=POP no-write]", log)

        # P4a: POP @N; 0-gap st r1 -> a010.
        probe(pk, POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
              + f6(1, 1) + st(1, 0xA010),
              "P4a st r1 @N+1 (0-gap) [1.0=visible, 2.0=not, 7.0=skipped]",
              log)

        # P4b: POP @N; 0-gap addxy r0,r0,r1 @N+1; st r0 -> a010.
        probe(pk, POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
              + mov(0, 0x0000) + f6(1, 1) + [0x0902, 0x0c01]
              + st(0, 0xA010),
              "P4b addxy r0,r0,r1 @N+1 [1.0=0-gap visible, 2.0=r1 pre-bundle"
              " 2.0, 0.0=op skipped, 7.0=store skipped]", log)

        pk.run_words(CURE)                      # session-close cure
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
