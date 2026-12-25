#!/usr/bin/env python3
"""f6 probe v26: owner compact probes (stack independence, depth>=3,
Y=3..7 sweep). STOCK 128-byte console buffer; every dspprobe line
(prefix + words + CRLF) asserted STRICTLY < 127 bytes before send.
External poisoning: CHK (9w) separate call before every probe; gate
a010 = a011 = 0x47000000. Owner hex verbatim.
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_g9_5 import Mc101Probe  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402

CHK = [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
       0x0c03, 0x9fe0, 0xa011]

I0 = [0x0903, 0x0050, 0x3000, 0x0a02, 0x8f60,
      0x0903, 0x0050, 0x4200, 0x0a02, 0x8f61,
      0x0c03, 0x8fe0, 0xa010]
I12 = [0x0903, 0x1050, 0x3000, 0x0a02, 0x9f60,
       0x0903, 0x2050, 0x4200, 0x0a02, 0xaf60,
       0x0903, 0x1050, 0x4300, 0x0a02, 0x9f61,
       0x0c03, 0x9fe0, 0xa010,
       0x0a02, 0xaf61]
D3 = [0x0903, 0x2050, 0x3000, 0x0a02, 0xaf60,
      0x0903, 0x2050, 0x4200, 0x0a02, 0xaf60,
      0x0a02, 0xaf60,
      0x0a02, 0xaf61, 0x0a02, 0xaf61, 0x0a02, 0xaf61,
      0x0c03, 0xafe0, 0xa010]

YSW = {y: [0x0903, 0x3050, 0x3000, 0x0a02, 0xbf60,
           0x0903, 0x3050, 0x4200, 0x0a02, 0xBF60 | y,
           0x0c03, 0xbfe0, 0xa010,
           0x0903, 0x3050, 0x4300, 0x0a02, 0xBF60 | y,
           0x0c03, 0xbfe0, 0xa011]
       for y in (3, 4, 5, 6, 7)}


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
        gated("I0 r0 stack PUSH/POP (expect 1.0)", I0, 1)
        gated("I12 r1/r2 independence (1.0=independent, 2.0=shared)", I12, 1)
        gated("D3 r2 depth>=3 (1.0=depth>=3, 2.0=depth 2)", D3, 1)
        for y in (3, 4, 5, 6, 7):
            gated(f"Y{y} r3 sweep (1.0,1.0)=PEEK (1.0,2.0)=SWAP "
                  f"(2.0,3.0)=no-write", YSW[y], 2)
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
