#!/usr/bin/env python3
"""f6 arch probe v9: HAND-ENCODED words only (assembler emits wrong opcodes
for add/addxy; hset imm16 scaling confounds int() tests).

Owner protocol 2026-12-25 + v8 harness lessons (measured today):
 - a co-bundle st-pair writing TWO bank-5 addresses only executes the FIRST
   store (v8: a011 never written, stale 4.0 in every readback). => every
   bank-5 store gets its OWN bundle (single 0c03 group).
 - pre-poison a010/a011/a012 with 7.0 (0x47000000) via single stores before
   EVERY probe; poison readback = that probe's store was skipped.
 - keep every program <= 16 bundles (harness unstable above ~16).
 - print every 16-bit word executed; raw 32-bit hex + decoded floats.

Encodings (evidence-backed; hset/addxy owner-supplied):
  mov rD,#imm   0903, (D<<8)|0x050, imm16   [1.0=3000 2.0=4200 3.0=4300
                                            7.0=4700 9.0=4900 16=5000
                                            32=6200 0=0000]
  f6 rD,rY      0a02, ((8+D)<<12)|0xf60|Y
  st rD,[a]     0c03, ((8+D)<<12)|0xfe0, a        (single, 3 words)
  ld rD,[a]     0c03, ((8+D)<<12)|0x2fe0, a       (measured 2fe0 = ld r2)
  ld pair       1e05, 0x2fe0, 0x3fe2, a, b        (ld r2,[a] | ld r3,[b])
  st pair->dt0  1e05, 0xafe0, 0xbfe2, c0, c1      (st r2,[c0] | st r3,[c1])
  hset hT<-r0   0b02, 0x4000|(T<<6)               h4=T0 h5=T1 h6=T2 h7=T3
  addxy r0,r0,r1: 0902, 0x0c01                    (owner-supplied)
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dsp_silicon_harness as dsh  # noqa: E402


def mov(reg, imm):
    return [0x0903, (reg << 8) | 0x050, imm]


def f6(reg, y):
    return [0x0a02, ((8 + reg) << 12) | 0xF60 | y]


def st(reg, addr):
    return [0x0c03, ((8 + reg) << 12) | 0xFE0, addr]


# poison: r1 = 7.0, single stores to a010/a011/a012 (3 bundles)
POISON = (mov(1, 0x4700) + st(1, 0xA010) + st(1, 0xA011) + st(1, 0xA012))

# stage: ld pair r2<-a010,r3<-a011; st pair -> dt0 cells (2 bundles)
STAGE = lambda a0, a1, c0, c1: [0x1e05, 0x2fe0, 0x3fe2, a0, a1,
                                0x1e05, 0xafe0, 0xbfe2, c0, c1]

CELLS = (0x0060, 0x0061)  # reused: every run re-poisons and re-stages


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
        # CHK: poison only, no probe stores -> expect 7.0 x2 (proves the
        # poison + stage + capture path; any skip shows as stale values)
        run(h, chan, POISON + STAGE(0xA010, 0xA011, *CELLS),
            "CHK poison (expect 0x47000000 x2 = 7.0)")

        # P1h A/B legs per hT: SAVE r1(1.0) at hT=16 (A, proof store 9.0
        # leg); then in-session hT=32, clobber 2.0, POP r1 -> a010 (B).
        # B read1: 1.0 = hT does NOT move the slot; 0.0 = slot moved/empty.
        for T, name in [(3, "h7"), (2, "h6"), (1, "h5"), (0, "h4")]:
            hs = [0x0b02, 0x4000 | (T << 6)]
            run(h, chan,
                POISON + mov(0, 0x5000) + hs
                + mov(1, 0x3000) + f6(1, 0)
                + mov(1, 0x4900) + st(1, 0xA012)
                + STAGE(0xA010, 0xA012, *CELLS),
                f"P1h-A {name}:=16 SAVE r1(1.0); a012=9.0 proof")
            run(h, chan,
                POISON + mov(0, 0x6200) + hs
                + mov(1, 0x4200) + f6(1, 1)
                + st(1, 0xA010)
                + STAGE(0xA010, 0xA011, *CELLS),
                f"P1h-B {name}:=32 POP r1 -> a010 [1.0=slot unmoved,"
                " 0.0=moved/empty, 7.0=store skipped, 2.0=POP no-op]")

        # P2 owner form, single-store bundles: SAVE 1.0; mov 2.0; POP ->
        # a010; mov 3.0; POP -> a011. Poison in a cell = store skipped.
        for D in range(2, 8):
            run(h, chan,
                POISON + mov(D, 0x3000) + f6(D, 0)
                + mov(D, 0x4200) + f6(D, 1) + st(D, 0xA010)
                + mov(D, 0x4300) + f6(D, 1) + st(D, 0xA011)
                + STAGE(0xA010, 0xA011, *CELLS),
                f"P2 r{D} SAVE/POP/POP [read1, read2]")

        # P4a: POP; NEXT-bundle st r1 -> a010 (0-gap store read)
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0)
            + mov(1, 0x4200)
            + f6(1, 1)
            + st(1, 0xA010)
            + STAGE(0xA010, 0xA011, *CELLS),
            "P4a st r1 @N+1 (0-gap) [1.0=visible, 2.0=not, 7.0=skipped]")

        # P4b: POP; NEXT-bundle addxy r0,r0,r1; st r0 -> a011 (0-gap ALU)
        run(h, chan,
            POISON + mov(1, 0x3000) + f6(1, 0)
            + mov(1, 0x4200)
            + mov(0, 0x0000)
            + f6(1, 1)
            + [0x0902, 0x0c01]
            + st(0, 0xA011)
            + STAGE(0xA010, 0xA011, *CELLS),
            "P4b addxy r0,r0,r1 @N+1 -> a011 [1.0=ALU 0-gap visible,"
            " 2.0=not, 0.0=r1 pre-bundle 2.0-op skipped, 7.0=skipped]")
    finally:
        h.close()


if __name__ == "__main__":
    main()
