#!/usr/bin/env python3
"""f6 probe v27: owner S3..S7 (stack-side effect of Y=3..7 on r3) and
Y8..Yb sweep. Stock 128B console buffer; client-side assert
len(line) < 127 before every send. CHK (9w) separate call before every
probe, gate a010 = a011 = 0x47000000. Owner hex verbatim.
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_g9_5 import Mc101Probe  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402

CHK = [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
       0x0c03, 0x9fe0, 0xa011]

S = {y: [0x0903, 0x3050, 0x3000, 0x0a02, 0xbf60,
         0x0903, 0x3050, 0x4200, 0x0a02, 0xbf60,
         0x0903, 0x3050, 0x4300, 0x0a02, 0xBF60 | y,
         0x0a02, 0xbf61,
         0x0c03, 0xbfe0, 0xa010]
     for y in (3, 4, 5, 6, 7)}

YSW = {y: [0x0903, 0x3050, 0x3000, 0x0a02, 0xbf60,
           0x0903, 0x3050, 0x4200, 0x0a02, 0xBF60 | y,
           0x0c03, 0xbfe0, 0xa010,
           0x0903, 0x3050, 0x4300, 0x0a02, 0xBF60 | y,
           0x0c03, 0xbfe0, 0xa011]
       for y in (8, 9, 0xA, 0xB)}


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
        for y in (3, 4, 5, 6, 7):
            gated(f"S{y} stack-side (1.0=DROP, 2.0=NOP/DUP, 3.0=PUSH alias)",
                  S[y], 1)
        for y in (8, 9, 0xA, 0xB):
            gated(f"Y{y:x} sweep (1.0,1.0)=PEEK (1.0,2.0)=SWAP "
                  "(2.0,3.0)=no-write", YSW[y], 2)
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
