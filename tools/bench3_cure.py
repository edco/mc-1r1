#!/usr/bin/env python3
"""The VERIFIED remote cure (2026-12-10): send `0a02 ff70` (SYSTEM-8 program
start/end marker) to the probe slot, then certify the 12-seed controls.
Cures the ff71/8f60 unitB in-slot poison class (VERIFIED x1 at discovery)."""
import sys, struct
sys.path.insert(0, '/home/ecoffey/dev/reverse-engineering/mc101/mc-1r1/tools')
from probe_g9_5 import Mc101Probe
import probe_campaign as pc

def cure(port="/dev/ttyACM0", seeds=None):
    pk = Mc101Probe(port)
    pk.run_words([0x0A02, 0xFF70])          # the cure word
    n = 0
    for s in (seeds if seeds is not None else pc.seeds()):
        pk.set_regs(s)
        out = pk.run_words(pc.CTRL_WORDS, 0x10, 8)
        want = struct.unpack('<I', struct.pack('<f', s[0] + s[1]))[0]
        n += out[3][0] == want
    return n          # 12 = fully restored

if __name__ == "__main__":
    print(cure())
