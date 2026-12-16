#!/usr/bin/env python3
"""Authoritative per-MAC op law of a vendor kernel port, straight from the
Rust model's field law (program.rs mac()): rD = s1*X*Y + sW*W + s2*Z*C."""
import sys, re

K = sys.argv[1] if len(sys.argv) > 1 else "seg0059"
src = open(f"dsp-model/kernels/{K}.rs").read()

def raw(w):
    w &= 0xFFFFFFFF
    s = (w >> 29) & 3
    v = (w & 0x1FFFFFFF) / 2 ** (32 - 4 * s)
    return -v if w >> 31 else v

insn = -1
for line in src.splitlines():
    m = re.search(r"Op::M \{ w1: 0x([0-9a-f]+), w2: 0x([0-9a-f]+), immy: 0x([0-9a-f]+), immc: 0x([0-9a-f]+), immw: 0x([0-9a-f]+)", line)
    if not m:
        if line.strip().startswith("Insn {"):
            insn += 1
        continue
    w1, w2 = int(m.group(1), 16), int(m.group(2), 16)
    iy, ic, iw = (int(m.group(g), 16) for g in (3, 4, 5))
    d, op1, x, ym, y = w1 >> 12, (w1 >> 9) & 7, (w1 >> 6) & 7, (w1 >> 4) & 3, w1 & 15
    z, op2, c, wm, wf = w2 >> 12, (w2 >> 9) & 7, (w2 >> 6) & 7, (w2 >> 4) & 3, w2 & 15
    Y = f"#{raw(iy):.9g}" if ym else f"r{y & 7}"
    C = f"#{raw(ic):.9g}" if op2 >> 1 else f"r{c}"
    W = f"#{raw(iw):.9g}" if wm else f"r{wf & 7}"
    Z = f"-r{z & 7}" if z & 8 else f"r{z & 7}"
    X = f"r{x}"
    terms = []
    if op1 & 1:
        terms.append(f"-({X}*{Y})")
    else:
        terms.append(f"({X}*{Y})")
    if op1 & 2:
        terms.append(("-" if False else "+") + W)
    if op1 & 4:
        terms.append(f"+({Z}*{C})")
    sgn = "-" if op1 & 1 else ""
    print(f"insn {insn:3}: r{d & 7} = {sgn}{X}*{Y} {'+ ' + W if op1 & 2 else ''}{f' + {Z}*{C}' if op1 & 4 else ''}   (op1={op1} op2={op2} sum={op2 == 0 and op1 >= 6})")
