#!/usr/bin/env python3
"""f6 probe v23: owner Part 2 (external poisoning), runs verbatim.

Harness facts (Part 1, mc-1r1 source):
  core0/src/console.rs:292  line = [u8; 128]; :329-332 bytes past 128
      SILENTLY dropped, truncated line dispatched (23rd word of a
      `dspprobe a010 2` line arrives as a 2-hex-digit fragment word).
  core0/src/console.rs:821  hw cap 256 words, over-cap = ERR bad_hex.
  shared/src/dspprobe.rs:297-310  bank postamble = 2 NOP + ld cell->r_i
      + 2 NOP + st r_i->scratch (bank 0); NEVER stores into the read
      cells.

Protocol: CHK (9w) as a SEPARATE dspprobe call before EVERY probe,
a010 = a011 = 0x47000000 verified; then probe (<= 21w, 121 bytes wire);
read a010/a011. No inline poison.
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_g9_5 import Mc101Probe  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402

CHK = [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
       0x0c03, 0x9fe0, 0xa011]

P4B = [0x0903, 0x1050, 0x3000, 0x0a02, 0x9f60,
       0x0903, 0x1050, 0x4200,
       0x0903, 0x0050, 0x0000,
       0x0a02, 0x9f61, 0x0902, 0x0c01,
       0x0c03, 0x8fe0, 0xa010]

P2 = {}
for D in range(1, 8):
    m = lambda imm: [0x0903, (D << 12) | 0x050, imm]     # noqa: E731
    P2[D] = (m(0x3000) + [0x0a02, ((8 + D) << 12) | 0xF60]
             + m(0x4200) + [0x0a02, ((8 + D) << 12) | 0xF61]
             + [0x0c03, ((8 + D) << 12) | 0xFE0, 0xa010]
             + m(0x4300) + [0x0a02, ((8 + D) << 12) | 0xF61]
             + [0x0c03, ((8 + D) << 12) | 0xFE0, 0xa011])


def hx(p):
    return " ".join(f"{w:04x}" for w in p)


def wire_len(p):
    return len(f"dspprobe a010 2 {' '.join(f'{w:04x}' for w in p)}")


def run(pk, prog, ncell):
    out = pk.run_bank(prog, cell=0xA010, n_words=ncell)
    return [raw & 0xFFFFFFFF for _ieee, raw in out]


def main():
    pk = Mc101Probe("/dev/ttyACM0")
    probes = [("P4b", P4B, 1)] + [(f"P2 r{d}", P2[d], 2) for d in range(1, 8)]
    try:
        for name, prog, ncell in probes:
            chk = run(pk, CHK, 2)
            gate = chk == [0x47000000, 0x47000000]
            print(f"=== {name} (chk {'PASS' if gate else 'FAIL'} "
                  f"{hx(chk)}) [{len(prog)}w, wire {wire_len(prog)}B] ===")
            print("words:", hx(prog))
            if not gate:
                print("CHK gate FAILED before probe - row void")
                continue
            res = run(pk, prog, ncell)
            print("raw:", " ".join(f"0x{w:08X}" for w in res),
                  " float:", [dsh.raw_to_float(w) for w in res])
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
