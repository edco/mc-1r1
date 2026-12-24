#!/usr/bin/env python3
"""f6 arch probe v10: HAND-ENCODED words; ONE output cell per program.

Measured harness laws (v8/v9, today's raw data):
 - co-bundle ld pair from two bank-5 addrs -> ONLY the first load executes
   (cell1 was stale 4.0 in every v9 row while the same bundle's ld of a010
   read fresh values);
 - co-bundle st pair to two bank-5 addrs -> ONLY the first store executes
   (v8: a011 never written);
 - co-bundle st pair to dt0 cells works (both cells distinct).
 => bank-5 memory ops get ONE per bundle; every staging ld/st single 0c03.
 - pre-poison a010 with 7.0 (0x47000000) via single store: a010 readback of
   7.0 = poison store executed AND probe store skipped (proves poison path).
 - programs kept <= 16 bundles.

Encodings (evidence-backed; hset/addxy owner-supplied):
  mov rD,#imm   0903, (D<<8)|0x050, imm16   [1.0=3000 2.0=4200 3.0=4300
                                            7.0=4700 16=5000 32=6200 0=0000]
  f6 rD,rY      0a02, ((8+D)<<12)|0xf60|Y
  st rD,[a]     0c03, ((8+D)<<12)|0xfe0, a
  ld rD,[a]     0c03, ((8+D)<<12)|0x2fe0, a   (measured: 2fe0 = ld r2)
  hset hT<-r0   0b02, 0x4000|(T<<6)           h4=T0 h5=T1 h6=T2 h7=T3
  addxy r0,r0,r1  0902, 0x0c01                (owner-supplied)
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dsp_silicon_harness as dsh  # noqa: E402

CELL = 0x0060  # one dt0 capture cell per run, reused


def mov(reg, imm):
    return [0x0903, (reg << 8) | 0x050, imm]


def f6(reg, y):
    return [0x0a02, ((8 + reg) << 12) | 0xF60 | y]


def st(reg, addr):
    return [0x0c03, ((8 + reg) << 12) | 0xFE0, addr]


def ld(reg, addr):
    # measured: ld field = (D<<12)|0xfe0 (ld r2 = 2fe0); st sets bit 15.
    return [0x0c03, (reg << 12) | 0xFE0, addr]


POISON = mov(1, 0x4700) + st(1, 0xA010)          # a010 = 7.0, 2 bundles
STAGE = ld(2, 0xA010) + st(2, CELL)              # 2 bundles


def run(h, chan, prog, label):
    groups = 0
    i = 0
    while i < len(prog):
        groups += 1
        i += (prog[i] & 0x1F) or 1
    print(f"--- {label} [{groups} bundles] ---")
    print("words:", " ".join(f"{w:04x}" for w in prog))
    h.dspload(chan, prog, stage_only=True)
    out = [dsh.DSP_HW_MAPS[chan].dt0_raw + CELL * 4]
    row = [dsh.f32_to_u32(v) for v in
           [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]]
    cap = h.dspcapture(chan, len(prog), out, [row, row])[-1]
    w = cap[0] & 0xFFFFFFFF
    print(f"raw: 0x{w:08X}  float: {dsh.raw_to_float(w)}")
    return w


def main():
    h = dsh.Mc101Harness("/dev/ttyACM0")
    chan = 4
    try:
        run(h, chan, POISON + STAGE,
            "CHK poison->a010->cell (expect 0x47000000 = 7.0)")

        # P2 owner form (read1 leg first; read2 = separate program, slot
        # state continues in-session): SAVE 1.0; mov 2.0; POP -> a010.
        for D in range(2, 8):
            run(h, chan,
                POISON + mov(D, 0x3000) + f6(D, 0)
                + mov(D, 0x4200) + f6(D, 1) + st(D, 0xA010) + STAGE,
                f"P2a r{D} SAVE(1.0)/clob(2.0)/POP -> a010 [1.0=restored,")
            # read2 leg: slot rD is consumed (0.0) from P2a; clobber 3.0; POP
            run(h, chan,
                POISON + mov(D, 0x4300) + f6(D, 1) + st(D, 0xA010) + STAGE,
                f"P2b r{D} POP-after-consumed -> a010 [0.0=consumed->0.0,")

        # P1h A/B legs per hT: A = hT(int 16) then SAVE r1(1.0); B (same
        # session) = hT(int 32), clobber 2.0, POP r1 -> a010.
        # B read: 1.0 = hT does NOT move the slot; 0.0 = slot moved/empty;
        # 7.0 = store skipped; 2.0 = POP did not write r1.
        for T, name in [(3, "h7"), (2, "h6"), (1, "h5"), (0, "h4")]:
            hs = [0x0b02, 0x4000 | (T << 6)]
            run(h, chan,
                POISON + mov(0, 0x5000) + hs + mov(1, 0x3000) + f6(1, 0)
                + STAGE,
                f"P1h-A {name}:=16 (int) SAVE r1(1.0) [cell unused]")
            run(h, chan,
                POISON + mov(0, 0x6200) + hs
                + mov(1, 0x4200) + f6(1, 1) + st(1, 0xA010) + STAGE,
                f"P1h-B {name}:=32 (int) POP r1 -> a010 [1.0=unmoved,")

        # P4a: POP at N; NEXT-bundle (0-gap) st r1 -> a010
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
            + f6(1, 1) + st(1, 0xA010) + STAGE,
            "P4a st r1 @N+1 (0-gap) [1.0=visible, 2.0=not, 7.0=skipped]")

        # P4b: POP at N; NEXT-bundle (0-gap) addxy r0,r0,r1; st r0 -> a010
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0) + mov(1, 0x4200)
            + mov(0, 0x0000)
            + f6(1, 1) + [0x0902, 0x0c01] + st(0, 0xA010) + STAGE,
            "P4b addxy r0,r0,r1 @N+1 -> a010 [1.0=ALU 0-gap visible,")
    finally:
        h.close()


if __name__ == "__main__":
    main()
