#!/usr/bin/env python3
"""f6 probe v28: owner DUP-vs-NOP (Y=3,4,6,7) on r3's stack, and Yb
(bf6b) stack-side check on r3. Stock 128B console buffer; client-side
assert len(line) < 127 before every send. CHK (9w) separate call
before every probe, gate a010 = a011 = 0x47000000. Owner hex verbatim.
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_g9_5 import Mc101Probe  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402

CHK = [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
       0x0c03, 0x9fe0, 0xa011]

DN = {y: [0x0903, 0x3050, 0x3000, 0x0a02, 0xbf60,
          0x0903, 0x3050, 0x4200, 0x0a02, 0xbf60,
          0x0a02, 0xBF60 | y,
          0x0a02, 0xbf61,
          0x0a02, 0xbf61,
          0x0c03, 0xbfe0, 0xa010]
      for y in (3, 4, 6, 7)}

SB = [0x0903, 0x3050, 0x2800, 0x0a02, 0xbf60,
      0x0903, 0x3050, 0x4200, 0x0a02, 0xbf6b,
      0x0903, 0x3050, 0x4300, 0x0a02, 0xbf61,
      0x0c03, 0xbfe0, 0xa010]


def wire_line(prog):
    return f"dspprobe a010 2 {' '.join(f'{w:04x}' for w in prog)}\r\n"


def show(pk, label, prog, ncell):
    line = wire_line(prog)
    assert len(line) < 127, f"WIRE LIMIT: {label} = {len(line)} bytes"
    print(f"--- {label} [{len(prog)}w, wire {len(line)}B < 127] ---")
    print("words:", " ".join(f"{w:04x}" for w in prog))
    out = pk.run_bank(prog, cell=0xA010, n_words=ncell)
    raws = [raw & 0xFFFFFFFF for _ieee, raw in out]
    print("raw:", " ".join(f"0x{w:08X}" for w in raws),
          " float:", [dsh.raw_to_float(w) for w in raws])
    return raws


def main():
    pk = Mc101Probe("/dev/ttyACM0")

    def gated(label, prog, ncell):
        chk = show(pk, f"  CHK gate for {label}", CHK, 2)
        if chk != [0x47000000, 0x47000000]:
            print(f"  {label}: CHK gate FAILED - row void")
            return
        show(pk, label, prog, ncell)

    try:
        for y in (3, 4, 6, 7):
            gated(f"DN{y} DUP-vs-NOP (1.0=NOP, 2.0=DUP)", DN[y], 1)
        gated("Sb Yb stack-side (2800=0.5 stack-inert, 4200=pushed r3,"
              " 0000=pushed 0.0/cleared)", SB, 1)
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
