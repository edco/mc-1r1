#!/usr/bin/env python3
"""Harness sanity check on probe_g9_5.run_bank (owner-ordered 2026-12-25).

Owner-flagged anomalies from the v22 f6 round:
  1. apparent ~22-word cutoff: every store past word 22 left poison 7.0
  2. phantom 0.5 (0x28000000) in a010 of every P2 row (0.5 not in hex;
     P4a, identical first half to P2 r1, read 1.0)

Three parts, no f6 characterization probing:
  P1: pure mov/nop/st length ramp (word count vs insn count limit)
  P2: dump the EXACT uploaded payload (wire string, preamble, footer,
      padding, word count, buffer limit) for P2 r1 and P2 r2.
      Instrumentation = monkeypatch in this file only; probe_g9_5.py
      is NOT modified.
  P3: single-shot vs looping (fresh cell a012 counter) + fresh-cell
      P2 r1 on a012/a013.

All hex verbatim from the owner.
"""
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from probe_g9_5 import Mc101Probe  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402


def hx(prog):
    return " ".join(f"{w:04x}" for w in prog)


def show(pk, label, prog, cell, n):
    print(f"--- {label} ---")
    print("hex:", hx(prog))
    out = pk.run_bank(prog, cell=cell, n_words=n)
    raws = [raw & 0xFFFFFFFF for _ieee, raw in out]
    print(f"raw: {' '.join(f'0x{w:08X}' for w in raws)}"
          f"  float: {[dsh.raw_to_float(w) for w in raws]}")
    return raws


# ---- Part 2 instrumentation: capture the exact wire payload ----
DUMP = []


def instrumented(pk, test_hw, read_off=0x10, read_words=8):
    hex_str = " ".join(f"{w:04x}" for w in test_hw)
    cmd = f"dspprobe {read_off:x} {read_words} {hex_str}\r\n"
    DUMP.append((read_off, read_words, list(test_hw), cmd))
    # replay the identical body of run_words (no probe_g9_5 edits)
    import time
    pk.s.reset_input_buffer()
    pk.s.write(cmd.encode())
    deadline = time.time() + 1.5
    while time.time() < deadline:
        line = pk.s.readline().decode(errors="replace").strip()
        if line.startswith("OK dspprobe"):
            parts = line.split()[3:]
            out = []
            for p in parts:
                ieee_s, raw_s = p.split("/")
                out.append((int(ieee_s, 16), int(raw_s, 16)))
            return out
        if line.startswith("ERR"):
            raise RuntimeError(line)
    raise TimeoutError("dspprobe timed out")


P2_R1 = [0x0903, 0x1050, 0x4700,
         0x0c03, 0x9fe0, 0xa010, 0x0c03, 0x9fe0, 0xa011,
         0x0903, 0x1050, 0x3000, 0x0a02, 0x9f60,
         0x0903, 0x1050, 0x4200, 0x0a02, 0x9f61,
         0x0c03, 0x9fe0, 0xa010,
         0x0903, 0x1050, 0x4300, 0x0a02, 0x9f61,
         0x0c03, 0x9fe0, 0xa011]
P2_R2 = [0x0903, 0x1050, 0x4700,
         0x0c03, 0x9fe0, 0xa010, 0x0c03, 0x9fe0, 0xa011,
         0x0903, 0x2050, 0x3000, 0x0a02, 0xaf60,
         0x0903, 0x2050, 0x4200, 0x0a02, 0xaf61,
         0x0c03, 0xafe0, 0xa010,
         0x0903, 0x2050, 0x4300, 0x0a02, 0xaf61,
         0x0c03, 0xafe0, 0xa011]

RAMP = [
    ("R18w (6 insn, 18w, expect 1.0)",
     [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
      0x0903, 0x0050, 0x0000, 0x0903, 0x0050, 0x0000,
      0x0903, 0x1050, 0x3000, 0x0c03, 0x9fe0, 0xa010]),
    ("R21w (7 insn, 21w, expect 2.0)",
     [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
      0x0903, 0x0050, 0x0000, 0x0903, 0x0050, 0x0000,
      0x0903, 0x0050, 0x0000,
      0x0903, 0x1050, 0x4200, 0x0c03, 0x9fe0, 0xa010]),
    ("R24w (8 insn, 24w, expect 3.0)",
     [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
      0x0903, 0x0050, 0x0000, 0x0903, 0x0050, 0x0000,
      0x0903, 0x0050, 0x0000, 0x0903, 0x0050, 0x0000,
      0x0903, 0x1050, 0x4300, 0x0c03, 0x9fe0, 0xa010]),
    ("R27w (9 insn, 27w, expect 4.0)",
     [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
      0x0903, 0x0050, 0x0000, 0x0903, 0x0050, 0x0000,
      0x0903, 0x0050, 0x0000, 0x0903, 0x0050, 0x0000,
      0x0903, 0x0050, 0x0000,
      0x0903, 0x1050, 0x4400, 0x0c03, 0x9fe0, 0xa010]),
    ("R30w (10 insn, 30w, expect 1.0)",
     [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
      0x0903, 0x0050, 0x0000, 0x0903, 0x0050, 0x0000,
      0x0903, 0x0050, 0x0000, 0x0903, 0x0050, 0x0000,
      0x0903, 0x0050, 0x0000, 0x0903, 0x0050, 0x0000,
      0x0903, 0x1050, 0x3000, 0x0c03, 0x9fe0, 0xa010]),
    ("R18w_nop (10 insn, 18w, expect 2.0)",
     [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010,
      0x0001, 0x0001, 0x0001, 0x0001, 0x0001, 0x0001,
      0x0903, 0x1050, 0x4200, 0x0c03, 0x9fe0, 0xa010]),
]


def main():
    pk = Mc101Probe("/dev/ttyACM0")
    try:
        # ---- gate: poison (15w, proven live in v22) ----
        show(pk, "CHK poison a010 (15w, expect 0x47000000)",
             [0x0903, 0x1050, 0x4700, 0x0c03, 0x9fe0, 0xa010], 0xA010, 1)

        # ---- Part 1: pure mov/nop/st length ramp ----
        for label, prog in RAMP:
            show(pk, label, prog, 0xA010, 1)

        # ---- Part 3.1: single-shot vs looping (fresh cell a012) ----
        show(pk, "ZERO a012 (expect 0x00000000)",
             [0x0903, 0x1050, 0x0000, 0x0c03, 0x9fe0, 0xa012], 0xA012, 1)
        show(pk, "INC a012 run #1 (0x30000000 = single-shot)",
             [0x0c03, 0x1fe0, 0xa012, 0x0903, 0x1190, 0x3000,
              0x0c03, 0x9fe0, 0xa012], 0xA012, 1)
        show(pk, "INC a012 run #2 (same value = single-shot; grows = loop)",
             [0x0c03, 0x1fe0, 0xa012, 0x0903, 0x1190, 0x3000,
              0x0c03, 0x9fe0, 0xa012], 0xA012, 1)

        # ---- Part 3.2: fresh-cell P2 r1 on a012/a013 (verbatim) ----
        show(pk, "P2r1-fresh a012/a013",
             [0x0903, 0x1050, 0x4700,
              0x0c03, 0x9fe0, 0xa012, 0x0c03, 0x9fe0, 0xa013,
              0x0903, 0x1050, 0x3000, 0x0a02, 0x9f60,
              0x0903, 0x1050, 0x4200, 0x0a02, 0x9f61,
              0x0c03, 0x9fe0, 0xa012,
              0x0903, 0x1050, 0x4300, 0x0a02, 0x9f61,
              0x0c03, 0x9fe0, 0xa013], 0xA012, 2)

        # ---- Part 2: exact payload dump for P2 r1 / P2 r2 ----
        Mc101Probe.run_words = instrumented
        for label, prog in (("P2 r1", P2_R1), ("P2 r2", P2_R2)):
            show(pk, f"DUMP {label}", prog, 0xA010, 2)
        print("=== Part 2 payload dumps ===")
        for read_off, read_words, hw, cmd in DUMP:
            print(f"call: read_off=0x{read_off:04x} read_words={read_words}")
            print(f"test_hw words ({len(hw)}): {hx(hw)}")
            print(f"wire bytes ({len(cmd.encode())} incl CRLF): {cmd!r}")
            # locate the final a011 store word index (1-based)
            for i in range(len(hw) - 1, -1, -1):
                if hw[i] == 0xA011:
                    print(f"last a011 store: words 1-based {i}..{i + 2}")
                    break
    finally:
        pk.s.close()


if __name__ == "__main__":
    main()
