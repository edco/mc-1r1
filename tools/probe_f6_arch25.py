#!/usr/bin/env python3
"""f6 probe v25: owner protocol on the STOCK 128-byte console buffer.

- every dspprobe line (prefix + words + CRLF) must be STRICTLY < 127
  bytes; client-side assert aborts before sending any longer line
- external poisoning: CHK (9w) as a separate call before every probe
  (except F1b, primed by F1a); gate a010 = a011 = 0x47000000
- owner hex executed verbatim
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_g9_5 import Mc101Probe  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402

CHK = [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
       0x0c03, 0x9fe0, 0xa011]

N1A = [0x0903, 0x2050, 0x3000, 0x0a02, 0xaf60,
       0x0903, 0x2050, 0x4200, 0x0a02, 0xaf60,
       0x0903, 0x2050, 0x4300, 0x0a02, 0xaf61,
       0x0c03, 0xafe0, 0xa010,
       0x0a02, 0xaf61]
N1B = [0x0903, 0x2050, 0x3000, 0x0a02, 0xaf60,
       0x0903, 0x2050, 0x4200, 0x0a02, 0xaf60,
       0x0a02, 0xaf61,
       0x0903, 0x2050, 0x4400, 0x0a02, 0xaf61,
       0x0c03, 0xafe0, 0xa010]

F1A = [0x0903, 0x4050, 0x3000, 0x0a02, 0xcf60]
F1B = [0x0903, 0x4050, 0x4200, 0x0a02, 0xcf61,
       0x0c03, 0xcfe0, 0xa010,
       0x0903, 0x4050, 0x4300, 0x0a02, 0xcf61,
       0x0c03, 0xcfe0, 0xa011]
PK = [0x0903, 0x3050, 0x3000, 0x0a02, 0xbf60,
      0x0903, 0x3050, 0x4200, 0x0a02, 0xbf62,
      0x0c03, 0xbfe0, 0xa010,
      0x0903, 0x3050, 0x4300, 0x0a02, 0xbf62,
      0x0c03, 0xbfe0, 0xa011]

P1H = {nm: ([0x0903, 0x2050, 0x5000, 0x0b02, W, 0x0001, 0x0a02, 0xaf60]
            + [0x0903, 0x2050, 0x6200, 0x0b02, W, 0x0001, 0x0a02, 0xaf61]
            + [0x0c03, 0xafe0, 0xa010])
       for nm, W in [("h7", 0x40C2), ("h6", 0x4082),
                     ("h5", 0x4042), ("h4", 0x4002)]}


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
        gated("N1a r2 nest POP#1 (expect 2.0)", N1A, 1)
        gated("N1b r2 nest POP#2 (1.0=LIFO, 0.0=1-deep)", N1B, 1)
        gated("F1a r4 SAVE 1.0 alone (primes floor)", F1A, 1)
        show(pk, "F1b r4 drain, no CHK (32.0=floor kept, 1.0/0.0=overwritten)",
             F1B, 2)
        gated("PK r3 PEEK x2 (1.0=non-destructive, 2.0=XCHG, 3.0=no-write,"
              " 4.0=consumed, 0.0=clear)", PK, 2)
        for nm in ("h7", "h6", "h5", "h4"):
            gated(f"P1h {nm} base 16->32 (16.0=unmoved, 0.0=moved, 32.0=no-write)",
                  P1H[nm], 1)
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
