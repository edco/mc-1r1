#!/usr/bin/env python3
"""f6 arch probe v18: hand-encoded; CURE-AWARE.

ROOT CAUSE of the silent-dead sessions (v11+GAP..v16): the slot-scheduler
POISON class (silicon_recovery registry: ff71/8f60 = SYSTEM-1 start shape
latches the scheduler OFF; console reboot does NOT heal; cure = `0a02 ff70`
SYSTEM-8 end shape). f6 rD,r0 (Y=0) = 9f60/af60/... = the same start-shape
family: every probe's SAVE poisons the scheduler, so every bundle AFTER it
(staging) is silent => cells keep stale values while dspcapture reports OK.
Fix: re-arm with `0a02 ff70` (own 2-word bundle) IMMEDIATELY after each SAVE
group, and run the cure standalone (loaded + executed) at session open.

Staging laws (from the live v9/v10/v11-noGAP sessions): co-bundle ld/st
pairs on bank 5 execute only the first op; 1e05 ld-pair reads bank-5 fresh
at +3/+4 bundles; poison a010 with 7.0 (0x47000000) by single store;
programs <= 14 bundles.

Encodings (measured + owner-supplied):
  mov rD,#imm 0903,(D<<8)|0x050,imm16  [1.0=3000 2.0=4200 3.0=4300 7.0=4700
                                        16=5000 32=6200 0=0000]
  f6 rD,rY    0a02,((8+D)<<12)|0xf60|Y
  st rD,[a]   0c03,((8+D)<<12)|0xfe0,a
  hset hT<-r0 0b02,0x4000|(T<<6)       h4=T0 h5=T1 h6=T2 h7=T3
  addxy r0,r0,r1  0902,0x0c01
  cure        0a02,0xff70
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dsp_silicon_harness as dsh  # noqa: E402

CELLS = (0x0060, 0x0061)
CURE = [0x0A02, 0xFF70]


def mov(reg, imm):
    return [0x0903, (reg << 8) | 0x050, imm]


def f6(reg, y):
    return [0x0a02, ((8 + reg) << 12) | 0xF60 | y]


def st(reg, addr):
    return [0x0c03, ((8 + reg) << 12) | 0xFE0, addr]


POISON = mov(1, 0x4700) + st(1, 0xA010) + st(1, 0xA011)   # 3 groups
POISON1 = mov(1, 0x4700) + st(1, 0xA010)                  # 2 groups
FILL = st(0, 0xA012) + mov(0, 0x3000)                      # +2 bundles
STAGE = [0x1e05, 0x2fe0, 0x3fe2, 0xA010, 0xA011,           # ld pair
         0x1e05, 0xafe0, 0xbfe2, *CELLS]                   # st pair -> dt0


def run(h, chan, prog, label):
    groups = 0
    i = 0
    while i < len(prog):
        groups += 1
        i += (prog[i] & 0x1F) or 1
    print(f"--- {label} [{groups} bundles] ---")
    print("words:", " ".join(f"{w:04x}" for w in prog))
    h.dspload(chan, prog, stage_only=True)
    out = [dsh.DSP_HW_MAPS[chan].dt0_raw + c * 4 for c in CELLS]
    row = [dsh.f32_to_u32(v) for v in
           [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]]
    cap = h.dspcapture(chan, len(prog), out, [row, row])[-1]
    print("raw:", " ".join(f"0x{w & 0xFFFFFFFF:08X}" for w in cap),
          " float:", [dsh.raw_to_float(w) for w in cap])
    return [w & 0xFFFFFFFF for w in cap]


def main():
    h = dsh.Mc101Harness("/dev/ttyACM0")
    chan = 4
    try:
        # session-open cure: load the end-marker alone, execute it
        h.dspload(chan, CURE, zero_dt=False)
        h.dsprun(chan, 4)

        run(h, chan, POISON + st(0, 0xA012) + STAGE,
            "CHK poison->a010, ld +3 [expect cell0 7.0 = path live]")

        # P2a: SAVE 1.0; CURE; clob 2.0; POP -> st a010; FILL; stage.
        for D in range(1, 8):
            run(h, chan,
                POISON + mov(D, 0x3000) + f6(D, 0) + CURE
                + mov(D, 0x4200) + f6(D, 1) + st(D, 0xA010) + FILL + STAGE,
                f"P2a r{D} SAVE(1.0)/clob(2.0)/POP [1.0=restored,"
                " 0.0=slot empty, 7.0=store skipped, 4.0=dead]")
        # P2b (same session; slot rD state from P2a): mov 3.0; POP; st.
        for D in range(1, 8):
            run(h, chan,
                POISON + mov(D, 0x4300) + f6(D, 1) + st(D, 0xA010)
                + FILL + STAGE,
                f"P2b r{D} POP-after-P2a [0.0=consumed->0.0, 3.0=no-write]")

        # P1h: A hT:=int16 + SAVE r1(1.0) + cure; B hT:=int32 + clob + POP.
        for T, name in [(3, "h7"), (2, "h6"), (1, "h5"), (0, "h4")]:
            hs = [0x0b02, 0x4000 | (T << 6)]
            run(h, chan,
                POISON + mov(0, 0x5000) + hs + mov(1, 0x3000) + f6(1, 0)
                + CURE + STAGE,
                f"P1h-A {name}:=16 SAVE r1(1.0)+cure [no probe store]")
            run(h, chan,
                POISON + mov(0, 0x6200) + hs
                + mov(1, 0x4200) + f6(1, 1) + st(1, 0xA010) + FILL + STAGE,
                f"P1h-B {name}:=32 POP r1 [1.0=slot unmoved, 0.0=moved,")

        # P4a: POP @N; 0-gap st r1 -> a010; FILL; stage.
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0) + CURE + mov(1, 0x4200)
            + f6(1, 1) + st(1, 0xA010) + FILL + STAGE,
            "P4a st r1 @N+1 (0-gap) [1.0=visible, 2.0=not, 7.0=skipped]")

        # P4b: POP @N; 0-gap addxy r0,r0,r1 @N+1; st r0; FILL; stage.
        run(h, chan,
            POISON1 + mov(1, 0x3000) + f6(1, 0) + CURE + mov(1, 0x4200)
            + f6(1, 1) + [0x0902, 0x0c01] + st(0, 0xA010) + FILL + STAGE,
            "P4b addxy @N+1 [1.0=ALU 0-gap (r0=0+r1=1.0), 2.0=r1 stale,")

        # session-close cure
        h.dspload(chan, CURE, zero_dt=False)
        h.dsprun(chan, 4)
    finally:
        h.close()


if __name__ == "__main__":
    main()
