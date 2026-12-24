#!/usr/bin/env python3
"""Flash the console line-buffer fix (512B + loud ERR line_too_long) and
run the owner's gate + final f6 probes (external poisoning, verbatim).

Staging law (BENCH.md boot law §7): serial `send <path> <len> <crc32>`
streams the image to SD (`OK saved` CRC-clean), console `reboot` boots
from SD; power cut never required for a clean re-stage.

Gate: CHK 7.0/7.0; R24w (24w) must read 0x43000000 (3.0); an oversized
(>512B) line must answer `ERR line_too_long`. Any failure => STOP.
"""
import sys
import time
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dsp_silicon_harness as dsh  # noqa: E402
from probe_g9_5 import Mc101Probe  # noqa: E402
import silicon_recovery  # noqa: E402

DIST = HERE.parent / "target" / "dist"
REMOTE = "/firmware/mc1r1"  # parser: path must start with '/'

CHK = [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
       0x0c03, 0x9fe0, 0xa011]
R24W = [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010] \
    + [0x0903, 0x0050, 0x0000] * 4 \
    + [0x0903, 0x1050, 0x4300, 0x0c03, 0x9fe0, 0xa010]

N1 = [0x0903, 0x2050, 0x3000, 0x0a02, 0xaf60,
      0x0903, 0x2050, 0x4200, 0x0a02, 0xaf60,
      0x0903, 0x2050, 0x4300, 0x0a02, 0xaf61,
      0x0c03, 0xafe0, 0xa010,
      0x0903, 0x2050, 0x4400, 0x0a02, 0xaf61,
      0x0c03, 0xafe0, 0xa011]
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
P1H = {nm: ([0x0903, 0x0050, 0x5000, 0x0b02, 0x4000 | T]
            + [0x0903, 0x2050, 0x3000, 0x0a02, 0xaf60]
            + [0x0903, 0x0050, 0x6200, 0x0b02, 0x4000 | T]
            + [0x0903, 0x2050, 0x4200, 0x0a02, 0xaf61]
            + [0x0c03, 0xafe0, 0xa010])
       for nm, T in [("h7", 0xC0), ("h6", 0x80), ("h5", 0x40), ("h4", 0x00)]}


def hx(p):
    return " ".join(f"{w:04x}" for w in p)


def show(pk, label, prog, ncell):
    print(f"--- {label} [{len(prog)}w] ---")
    print("words:", hx(prog))
    out = pk.run_bank(prog, cell=0xA010, n_words=ncell)
    raws = [raw & 0xFFFFFFFF for _ieee, raw in out]
    print("raw:", " ".join(f"0x{w:08X}" for w in raws),
          " float:", [dsh.raw_to_float(w) for w in raws])
    return raws


def flash():
    h = dsh.Mc101Harness("/dev/ttyACM0")
    # tty toggle-reset residue swallows the first command ("ERR ? (help)",
    # #828/#832): greet, drain, then send.
    h.ser.write(b"\r\n")
    time.sleep(0.4)
    h.ser.reset_input_buffer()
    for img in ("MC1R1.C0A", "MC1R1.C1A"):
        line = h.send_file(f"{REMOTE}/{img}", DIST / img)
        print(f"send {img}: {line}")
    h.ser.reset_input_buffer()
    h.ser.write(b"reboot\r\n")
    time.sleep(0.5)
    h.close()
    print("reboot issued; booting new images from SD")
    time.sleep(8.0)


def main():
    flash()
    pk = Mc101Probe("/dev/ttyACM0")
    try:
        if not silicon_recovery.recover(pk):
            raise SystemExit("rig not healed after reboot")
        # ---- gate ----
        chk = show(pk, "GATE CHK (expect 47000000 x2)", CHK, 2)
        if chk != [0x47000000, 0x47000000]:
            raise SystemExit("GATE FAIL: CHK")
        r = show(pk, "GATE R24w (expect 43000000 = 3.0)", R24W, 1)
        if r[0] != 0x43000000:
            raise SystemExit("GATE FAIL: R24w")
        # oversized line: prefix + 100 words = 516 chars > 512
        over = ("dspprobe a010 1 " + " ".join("0001" for _ in range(100))
                + "\r\n").encode()
        pk.s.reset_input_buffer()
        pk.s.write(over)
        deadline = time.time() + 2.0
        reply = ""
        while time.time() < deadline:
            line = pk.s.readline().decode(errors="replace").strip()
            if line:
                reply = line
                break
        print("GATE oversized-line reply:", repr(reply))
        if not reply.startswith("ERR line_too_long"):
            raise SystemExit("GATE FAIL: oversized line")

        # ---- Part 2 probes (CHK gate before each; F1b follows F1a) ----
        def gated(label, prog, ncell):
            chk = show(pk, f"  CHK gate for {label}", CHK, 2)
            if chk != [0x47000000, 0x47000000]:
                print(f"  {label}: CHK gate FAILED - row void")
                return
            show(pk, label, prog, ncell)

        gated("N1 r2 nesting (2.0,1.0)=LIFO / (2.0,0.0)=1-deep", N1, 2)
        gated("F1a r4 SAVE 1.0 (no POP, primes floor)", F1A, 1)
        show(pk, "F1b r4 drain (32.0=floor kept, 1.0/0.0=overwritten)",
             F1B, 2)
        gated("PK r3 PEEK x2 (1.0=non-destructive, 2.0=XCHG, 3.0=no-write,"
              " 4.0=consumed, 0.0=clear)", PK, 2)
        for nm in ("h7", "h6", "h5", "h4"):
            gated(f"P1h {nm} base int16->int32 (1.0=slot unmoved)",
                  P1H[nm], 1)
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
