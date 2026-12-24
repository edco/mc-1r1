#!/usr/bin/env python3
"""f6 arch probe v19: hand-encoded words run on the LIVE probe path
(`dspprobe` console command via probe_g9_5.Mc101Probe.run_bank, the same
path the recovery canary uses; bank-addressed postamble reads 0xA010..
directly - no dt0 staging, no co-bundle loads, no dspcapture streaming).

Poison law (silicon_recovery registry): f6 rD,r0 (Y=0, SYSTEM-1 start
shape) latches the slot scheduler OFF -> every later bundle is silent
(this is what killed v11+GAP..v18 streaming sessions; console reboot does
NOT heal; `0a02 ff70` (SYSTEM-8 end shape) re-arms). CURE after EVERY f6
group. CURE runs standalone at session open and close.

Owner protocol 2026-12-25: hand-encoded hex only; print every 16-bit word;
pre-poison a010 with 7.0 (0x47000000) by single store (poison readback =
probe store skipped); raw 32-bit hex + decoded floats.

Encodings (measured + owner-supplied):
  mov rD,#imm 0903,(D<<8)|0x050,imm16  [1.0=3000 2.0=4200 3.0=4300 7.0=4700
                                        16=5000 32=6200 0=0000]
  f6 rD,rY    0a02,((8+D)<<12)|0xf60|Y
  st rD,[a]   0c03,((8+D)<<12)|0xfe0,a
  hset hT<-r0 0b02,0x4000|(T<<6)       h4=T0 h5=T1 h6=T2 h7=T3
  addxy r0,r0,r1  0902,0x0c01          (owner-supplied)
  cure        0a02,0xff70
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


POISON = mov(1, 0x4700) + st(1, 0xA010)      # a010 = 7.0 (2 bundles)


def probe(pk, prog, label, ncell=2):
    print(f"--- {label} ---")
    print("words:", " ".join(f"{w:04x}" for w in prog))
    out = pk.run_bank(prog, cell=0xA010, n_words=ncell)
    raws = [raw for _ieee, raw in out]
    print("raw:", " ".join(f"0x{w & 0xFFFFFFFF:08X}" for w in raws),
          " float:", [dsh.raw_to_float(w) for w in raws])
    return raws


def main():
    pk = Mc101Probe("/dev/ttyACM0")
    try:
        if not silicon_recovery.sanity(pk):
            print("canary DEAD at entry - running recovery sweep")
            if not silicon_recovery.recover(pk):
                raise SystemExit("rig not healed; power cycle required")
        pk.run_words(CURE)                      # session-open cure

        probe(pk, POISON, "CHK poison->a010 (expect 0x47000000 = 7.0)")

        # P2a: SAVE 1.0; CURE; clob 2.0; POP; st a010. a010 = read1.
        for D in range(1, 8):
            probe(pk,
                  POISON + mov(D, 0x3000) + f6(D, 0) + CURE
                  + mov(D, 0x4200) + f6(D, 1) + CURE + st(D, 0xA010),
                  f"P2a r{D} SAVE(1.0)/clob(2.0)/POP [1.0=restored,"
                  " 0.0=slot empty, 7.0=store skipped]")
        # P2b (slot rD state from P2a): mov 3.0; POP; st a010.
        for D in range(1, 8):
            probe(pk,
                  POISON + mov(D, 0x4300) + f6(D, 1) + CURE + st(D, 0xA010),
                  f"P2b r{D} POP-after-P2a [0.0=consumed->0.0, 3.0=no-write]")

        # P1h: A hT:=int16 + SAVE r1(1.0) + cure + st r1 (proof 1.0);
        # B hT:=int32 + clob 2.0 + POP r1 + st a010.
        for T, name in [(3, "h7"), (2, "h6"), (1, "h5"), (0, "h4")]:
            hs = [0x0b02, 0x4000 | (T << 6)]
            probe(pk,
                  POISON + mov(0, 0x5000) + hs + mov(1, 0x3000) + f6(1, 0)
                  + CURE + st(1, 0xA010),
                  f"P1h-A {name}:=16 SAVE r1(1.0); a010=1.0 proof")
            probe(pk,
                  POISON + mov(0, 0x6200) + hs
                  + mov(1, 0x4200) + f6(1, 1) + CURE + st(1, 0xA010),
                  f"P1h-B {name}:=32 POP r1 [1.0=slot unmoved, 0.0=moved,")

        # P4a: POP @N; 0-gap st r1 -> a010.
        probe(pk,
              POISON + mov(1, 0x3000) + f6(1, 0) + CURE + mov(1, 0x4200)
              + f6(1, 1) + CURE + st(1, 0xA010),
              "P4a st r1 @N+1 (0-gap) [1.0=visible, 2.0=not, 7.0=skipped]")

        # P4b: POP @N; 0-gap addxy r0,r0,r1 @N+1; st r0 -> a010.
        probe(pk,
              POISON + mov(1, 0x3000) + f6(1, 0) + CURE + mov(1, 0x4200)
              + mov(0, 0x0000) + f6(1, 1) + CURE + [0x0902, 0x0c01]
              + st(0, 0xA010),
              "P4b addxy r0,r0,r1 @N+1 [1.0=0-gap visible, 2.0=r1 pre-bundle"
              " 2.0, 0.0=op skipped, 7.0=store skipped]")

        pk.run_words(CURE)                      # session-close cure
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
