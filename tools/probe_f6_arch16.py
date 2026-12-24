#!/usr/bin/env python3
"""f6 arch probe v15: hand-encoded; obeys the two stream-silence laws
measured across v9..v14 (raw data):
  (1) programs > 14 bundles -> stream silently stops executing (cells keep
      stale values, capture returns OK);
  (2) >= 4 adjacent same-class groups -> program dies (4x mov v11+GAP dead,
      4+ st v13/v14 dead; 3x st in v9 poison ALIVE).
And the freshness law from v9/v11: the 1e05 ld-pair reads bank-5 FRESH at
+3/+4 bundles after the store; at +2 it reads live/stale.

So: POISON2 = mov + 2 single stores (a010,a011); every probe store to a010
gets one filler st(r0,[a013]) + one mov before the stage; ld-pair at +3;
<= 14 bundles; <= 2 adjacent same-class groups.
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


POISON = mov(1, 0x4700) + st(1, 0xA010) + st(1, 0xA011)   # 3 groups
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
        run(h, chan, POISON + st(0, 0xA012) + STAGE,
            "CHK poison->a010, ld +3 [expect cell0 7.0 = path fresh]")

        # P2a (r1 baseline + r2..r7): SAVE 1.0; clob 2.0; POP -> st a010.
        for D in range(1, 8):
            run(h, chan,
                POISON + mov(D, 0x3000) + f6(D, 0)
                + mov(D, 0x4200) + f6(D, 1) + st(D, 0xA010) + FILL + STAGE,
                f"P2a r{D} SAVE(1.0)/clob(2.0)/POP [1.0=restored,"
                " 0.0=slot empty, 7.0=store skipped, 4.0=dead]")
        # P2b (same session; slot rD state from P2a): mov 3.0; POP.
        for D in range(1, 8):
            run(h, chan,
                POISON + mov(D, 0x4300) + f6(D, 1) + st(D, 0xA010)
                + FILL + STAGE,
                f"P2b r{D} POP-after-P2a [0.0=consumed->0.0, 3.0=no-write]")

        # P1h: A hT:=int16 + SAVE r1(1.0); B hT:=int32 + clob 2.0 + POP r1.
        for T, name in [(3, "h7"), (2, "h6"), (1, "h5"), (0, "h4")]:
            hs = [0x0b02, 0x4000 | (T << 6)]
            run(h, chan,
                POISON + mov(0, 0x5000) + hs + mov(1, 0x3000) + f6(1, 0)
                + STAGE,
                f"P1h-A {name}:=16 SAVE r1(1.0) [no probe store]")
            run(h, chan,
                POISON + mov(0, 0x6200) + hs
                + mov(1, 0x4200) + f6(1, 1) + st(1, 0xA010) + FILL + STAGE,
                f"P1h-B {name}:=32 POP r1 [1.0=slot unmoved, 0.0=moved,")

        # P4a: POP @N; 0-gap st r1 -> a010; filler; stage.
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
            + f6(1, 1) + st(1, 0xA010) + FILL + STAGE,
            "P4a st r1 @N+1 (0-gap) [1.0=visible, 2.0=not, 7.0=skipped]")

        # P4b: POP @N; 0-gap addxy r0,r0,r1 @N+1; st r0; filler; stage.
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
            + mov(0, 0x0000)
            + f6(1, 1) + [0x0902, 0x0c01] + st(0, 0xA010) + FILL + STAGE,
            "P4b addxy @N+1 [1.0=ALU 0-gap visible, 2.0=r1 stale, 0.0=r1=0")
    finally:
        h.close()


if __name__ == "__main__":
    main()
