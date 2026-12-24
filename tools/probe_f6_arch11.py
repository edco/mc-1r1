#!/usr/bin/env python3
"""f6 arch probe v11: HAND-ENCODED; proven staging = v9's 1e05 ld-pair +
1e05 st-pair (the ONLY staging measured to read bank-5 FRESH: v9 P2 rows
read probe-store 0.0 over 7.0 poison; v10's single 0c03 2fe0 ld read
stale/garbage: CHK returned live-data 0x70FAB41C).

Staging law set (all measured this session):
 - co-bundle bank-5 ld/st pair: only the FIRST op executes;
 - single 0c03 st to a010: executes, fresh-readable by 1e05 ld-pair;
 - 1e05 ld-pair ld r2,[a010] | ld r3,[a010]: first load executes;
 - 1e05 st-pair to two dt0 cells: both writes land (dt0 != bank 5);
 - poison a010 with 7.0 by single store; 7.0 cell readback = probe store
   skipped; programs <= 14 bundles.

Encodings (evidence-backed; hset/addxy owner-supplied):
  mov rD,#imm   0903, (D<<8)|0x050, imm16  [1.0=3000 2.0=4200 3.0=4300
                                           7.0=4700 16=5000 32=6200 0=0000]
  f6 rD,rY      0a02, ((8+D)<<12)|0xf60|Y
  st rD,[a]     0c03, ((8+D)<<12)|0xfe0, a
  hset hT<-r0   0b02, 0x4000|(T<<6)        h4=T0 h5=T1 h6=T2 h7=T3
  addxy r0,r0,r1  0902, 0x0c01             (owner-supplied)
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dsp_silicon_harness as dsh  # noqa: E402

CELLS = (0x0060, 0x0061)


def mov(reg, imm):
    return [0x0903, (reg << 8) | 0x050, imm]


def f6(reg, y):
    return [0x0a02, ((8 + reg) << 12) | 0xF60 | y]


def st(reg, addr):
    return [0x0c03, ((8 + reg) << 12) | 0xFE0, addr]


POISON = mov(1, 0x4700) + st(1, 0xA010)          # a010 = 7.0 (2 bundles)
# measured (v11 vs v9): bank-5 ld reads FRESH only >= 4 bundles after the
# store (+2 -> live-data/stale reads). Pad probe->staging with 4 movs.
GAP = mov(0, 0x0000) * 4   # 4 harmless bundles (r0=0.0 repeated)
STAGE = [0x1e05, 0x2fe0, 0x3fe2, 0xA010, 0xA010,  # ld r2, r3 <- a010
         0x1e05, 0xafe0, 0xbfe2, *CELLS]          # st r2, r3 -> cells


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
        run(h, chan, POISON + GAP + STAGE,
            "CHK poison->a010->stage (expect 7.0 x2)")

        # P2a: SAVE 1.0; mov 2.0; POP -> st a010 -> cell (r1 = known-good
        # baseline from arch5; r2..r7 = the anomaly set)
        for D in range(1, 8):
            run(h, chan,
                POISON + mov(D, 0x3000) + f6(D, 0)
                + mov(D, 0x4200) + f6(D, 1) + st(D, 0xA010) + GAP + STAGE,
                f"P2a r{D} SAVE(1.0)/clob(2.0)/POP [1.0=restored,"
                " 0.0=slot empty, 7.0=store skipped]")
            # P2b (same session; slot rD consumed by P2a): mov 3.0; POP
            run(h, chan,
                POISON + mov(D, 0x4300) + f6(D, 1) + st(D, 0xA010) + GAP + STAGE,
                f"P2b r{D} POP-after-consumed [0.0=consumed, 3.0=no-write,")

        # P1h: A leg hT(int16)+SAVE r1(1.0); B leg hT(int32)+clob 2.0+POP r1.
        # B: 1.0 = hT does not move slot; 0.0 = slot moved/empty;
        #    7.0 = store skipped; 2.0 = POP no-write.
        for T, name in [(3, "h7"), (2, "h6"), (1, "h5"), (0, "h4")]:
            hs = [0x0b02, 0x4000 | (T << 6)]
            run(h, chan,
                POISON + mov(0, 0x5000) + hs + mov(1, 0x3000) + f6(1, 0)
                + GAP + STAGE,
                f"P1h-A {name}:=16 SAVE r1(1.0) [7.0=path ok]")
            run(h, chan,
                POISON + mov(0, 0x6200) + hs
                + mov(1, 0x4200) + f6(1, 1) + st(1, 0xA010) + GAP + STAGE,
                f"P1h-B {name}:=32 POP r1 [1.0=slot unmoved, 0.0=moved,")

        # P4a: POP @N; 0-gap st r1 -> a010
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
            + f6(1, 1) + st(1, 0xA010) + GAP + STAGE,
            "P4a st r1 @N+1 (0-gap) [1.0=visible, 2.0=not, 7.0=skipped]")

        # P4b: POP @N; 0-gap addxy r0,r0,r1; st r0 -> a010
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
            + mov(0, 0x0000)
            + f6(1, 1) + [0x0902, 0x0c01] + st(0, 0xA010) + GAP + STAGE,
            "P4b addxy @N+1 [1.0=ALU 0-gap, 2.0=r1 stale 2.0, 0.0=r1 0-gap")
    finally:
        h.close()


if __name__ == "__main__":
    main()
