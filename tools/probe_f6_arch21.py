#!/usr/bin/env python3
"""f6 arch probe v21: final round. No per-program arm() (v20 proved the
canary pokes contaminate reads: P2a rows = CANARY_REGS verbatim).

v19/v20 reproduced facts (POP-only programs = live, poison-verified):
  P2b [mov rD #3.0; f6 rD,r1 (POP); CURE; st rD->[a010]] reads:
    r1 0x70FEBE9F live | r2 0x00000000 | r3 0x44000000 (4.0)
    r4 0x62000000 (32.0) | r5 0x43000000 (3.0) | r6 0x00000000
    r7 0x07D00000 (0.0305) = POP writeback = slot content, not 3.0 (clob
    survived POP? no: readback = what POP wrote to rD) = slots r2..r7
    carry per-index history values, POP returns slot content.

This round:
  P2c POP-only, NO CURE: is CURE benign for POP programs?
  P4c/P4d 0-gap latency on a POP-only program (POP -> 0-gap store/ALU).
  SAVE-containing probes (owner P1/P2-read1/P4-prime) are BLOCKED: the
  f6 rD,r0 SAVE poisons the slot scheduler (registry ff71/8f60 class),
  the 0a02 ff70 cure does not restore slot-task streaming (canary stays
  live throughout; POP-only streams execute; SAVE streams go silent).
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_g9_5 import Mc101Probe  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402

CURE = [0x0A02, 0xFF70]


def mov(reg, imm):
    return [0x0903, (reg << 8) | 0x050, imm]


def f6(reg, y):
    return [0x0a02, ((8 + reg) << 12) | 0xF60 | y]


def st(reg, addr):
    return [0x0c03, ((8 + reg) << 12) | 0xFE0, addr]


POISON = mov(1, 0x4700) + st(1, 0xA010)       # a010 = 7.0 store marker


def probe(pk, prog, label):
    print(f"--- {label} ---")
    print("words:", " ".join(f"{w:04x}" for w in prog))
    out = pk.run_bank(prog, cell=0xA010, n_words=1)
    w = out[0][1] & 0xFFFFFFFF
    print(f"raw: 0x{w:08X}  float: {dsh.raw_to_float(w)}")
    return w


def main():
    pk = Mc101Probe("/dev/ttyACM0")
    try:
        pk.run_words(CURE)                      # session-open cure

        probe(pk, POISON, "CHK poison->a010 (expect 0x47000000 = 7.0)")
        probe(pk, POISON + st(1, 0xA010),
              "CHK2 poison, st a010 twice (expect 7.0 = stores live)")

        # P2c: POP-only WITHOUT cure (v19 P2b had CURE): 3.0-clobbered reg,
        # POP rD -> readback = POP writeback (slot content).
        for D in range(2, 8):
            probe(pk, POISON + mov(D, 0x4300) + f6(D, 1) + st(D, 0xA010),
                  f"P2c r{D} POP(no-cure) [== v19 P2b? slot content]")

        # P4c: 0-gap store after POP: POP r3 @N; st r3 -> a010 @N+1.
        probe(pk, POISON + mov(3, 0x4200) + f6(3, 1) + st(3, 0xA010),
              "P4c st r3 @N+1 (0-gap after POP) [4.0=POP@N visible, 2.0=no")

        # P4d: 0-gap ALU after POP: mov r0 #0; POP r3 @N; addxy r0,r0,r1?
        # owner's r1: POP r1 then addxy r0,r0,r1 @N+1; st r0 -> a010.
        probe(pk, POISON + mov(1, 0x4200) + mov(0, 0x0000) + f6(1, 1)
              + [0x0902, 0x0c01] + st(0, 0xA010),
              "P4d addxy r0,r0,r1 @N+1 [1.0-ish=POP@N visible in ALU,")

        pk.run_words(CURE)                      # session-close cure
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
