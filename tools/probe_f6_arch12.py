#!/usr/bin/env python3
"""f6 arch probe v12: rebuild on the v9 skeleton (the ONLY config that
produced FRESH bank-5 readbacks today: POISON = 3 single stores, STAGE =
1e05 ld-pair(a010,a011) + st-pair(dt0), programs <= 14 bundles).

Freshness law (v9 vs v11, raw data): ld-pair >= 4 bundles after the probe
store reads FRESH; at +2 it reads live/stale data. Pad after every probe
store with 4 bundles of ALTERNATING movs (v11's 4x identical mov r0,#0
killed the whole session: every cell kept its stale value).

Bank-5 laws measured so far: one bank-5 memory op per bundle (co-bundle
pairs: only the first executes); single 0c03 st to a010 executes and is
fresh-readable.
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


# v9 poison: mov + 3 single stores (4 bundles)
POISON = (mov(1, 0x4700) + st(1, 0xA010) + st(1, 0xA011) + st(1, 0xA012))
# v9 staging: ld pair a010/a011 (only 1st executes), st pair -> dt0 cells
STAGE = [0x1e05, 0x2fe0, 0x3fe2, 0xA010, 0xA011,
         0x1e05, 0xafe0, 0xbfe2, *CELLS]
# 4-bundle freshness pad, ALTERNATING classes (measured law: >3 adjacent
# same-class groups kill execution: 4x mov v11+GAP dead, 5x st v13 dead,
# 3x st in v9 poison alive).
PAD = (st(0, 0xA013) + mov(0, 0x3000) + st(0, 0xA014) + mov(0, 0x3000))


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
        run(h, chan, POISON + PAD + STAGE,
            "CHK poison + pad + stage (expect cell0 7.0)")

        # P2a (r1 baseline + r2..r7 anomaly): SAVE 1.0; clob 2.0; POP ->
        # st a010; 4-bundle pad; stage. cell0 = read1.
        for D in range(1, 8):
            run(h, chan,
                POISON + mov(D, 0x3000) + f6(D, 0)
                + mov(D, 0x4200) + f6(D, 1) + st(D, 0xA010) + PAD + STAGE,
                f"P2a r{D} SAVE(1.0)/clob(2.0)/POP [1.0=restored,"
                " 0.0=slot empty, 7.0=store skipped]")
        # P2b (same session, slot rD consumed by P2a): mov 3.0; POP -> a010.
        for D in range(1, 8):
            run(h, chan,
                POISON + mov(D, 0x4300) + f6(D, 1) + st(D, 0xA010)
                + PAD + STAGE,
                f"P2b r{D} POP-after-consumed [0.0=consumed->0.0,")

        # P1h: A: hT:=int16 + SAVE r1(1.0); B: hT:=int32 + clob 2.0 + POP.
        for T, name in [(3, "h7"), (2, "h6"), (1, "h5"), (0, "h4")]:
            hs = [0x0b02, 0x4000 | (T << 6)]
            run(h, chan,
                POISON + mov(0, 0x5000) + hs + mov(1, 0x3000) + f6(1, 0)
                + PAD + STAGE,
                f"P1h-A {name}:=16 SAVE r1(1.0) [cell0 7.0=path ok]")
            run(h, chan,
                POISON + mov(0, 0x6200) + hs
                + mov(1, 0x4200) + f6(1, 1) + st(1, 0xA010) + PAD + STAGE,
                f"P1h-B {name}:=32 POP r1 [1.0=slot unmoved, 0.0=moved,")

        # P4a: POP @N; 0-gap st r1 -> a010 (st is N+1); pad; stage.
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
            + f6(1, 1) + st(1, 0xA010) + PAD + STAGE,
            "P4a st r1 @N+1 (0-gap) [1.0=visible, 2.0=not, 7.0=skipped]")

        # P4b: POP @N; 0-gap addxy r0,r0,r1 @N+1; st r0 @N+2; pad; stage.
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
            + mov(0, 0x0000)
            + f6(1, 1) + [0x0902, 0x0c01] + st(0, 0xA010)
            + st(0, 0xA013) + mov(0, 0x3000) + st(0, 0xA014) + STAGE,
            "P4b addxy @N+1 [1.0=ALU 0-gap, 2.0=r1 stale 2.0, 0.0=r1 0-gap")
    finally:
        h.close()


if __name__ == "__main__":
    main()
