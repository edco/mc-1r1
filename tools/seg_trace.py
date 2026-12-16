#!/usr/bin/env python3
"""Per-instruction trace of a transcribed op-table kernel port (segNNNN.rs),
a faithful Python mirror of mc-1r1/dsp-model/src/program.rs (a_op/b_op/mac,
quant, bundle laws: Ld -> out window, St -> instruction-start regs snapshot,
registers/hidden persist across samples).

Seeds cells from the segment golden (seed row t=-1), runs the given samples,
and prints the r0..r7 trajectory + cell writes per instruction. The trace is
the decompiler's ground truth for register persistence and bundle order.

    python3 tools/seg_trace.py 59 [--samples 2] [--ops 'A r2, ...' filter]
"""
import math
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
GOLDEN = ROOT / "dsp-model" / "golden"
KERNELS = ROOT / "dsp-model" / "kernels"


def floorf(x):
    return math.floor(x)


def pymod(x, m):
    if m > 0.0:
        if x > 0.0 and x < m:
            return x
        if x >= m and x < 2.0 * m:
            return x - m
        if x < 0.0 and x >= -m:
            r = x + m
            return 0.0 if r == 0.0 else r
    r = math.fmod(x, m)
    if r != 0.0:
        if (m < 0.0) != (r < 0.0):
            r += m
    else:
        r = math.copysign(m, m)
    return r


def wrap1(v):
    return pymod(v + 1.0, 2.0) - 1.0


def quant(v):
    m = abs(v)
    if v == 0.0 or m >= 512.0:
        return v
    g = 4294967296.0 if m < 0.125 else 268435456.0 if m < 2.0 else 16777216.0 if m < 32.0 else 1048576.0
    return math.copysign(floorf(m * g) / g, v)


def grid32(v):
    t = v * 4294967296.0
    if abs(v) < 1048576.0 and t == floorf(t):
        return int(t)
    return None


def raw_f64(w):
    s = (w >> 29) & 3
    v = (w & 0x1FFFFFFF) / 2.0 ** (32 - 4 * s)
    return -v if (w >> 31) else v


def a_op(w, immy, regs, out, hidden):
    w &= 0xFFFF
    d, op, x, mode, y = w >> 12, (w >> 9) & 7, (w >> 6) & 7, (w >> 4) & 3, w & 15
    yy = immy if mode else (-regs[y & 7] if y & 8 else regs[y])
    dd, xx = regs[d & 7], regs[x]
    if d >= 8:
        out[d - 8] = xx + yy + regs[op]
        return
    if op == 0:
        if x == 1:
            out[d] = yy
        elif x in (4, 5):
            out[d] = dd + yy + hidden[x]
        elif x in (6, 7):
            out[d] = dd + yy
        return
    r = {1: dd + xx + yy, 2: xx * yy, 3: dd + xx * yy, 4: yy + xx * dd,
         5: yy - xx * dd, 6: xx + yy, 7: yy - xx}[op]
    if abs(r) >= 512.0:
        a = abs(r)
        v = math.nan if math.isinf(a) else (0.0 if a >= 2305843009213693952.0 else a - 512.0 * int(a / 512.0))
        out[d & 7] = math.copysign(v, r)
    else:
        out[d & 7] = r


def frexp(x):
    return math.frexp(x)


def recip_seed(m):
    # program.rs recip_seed: polynomial seed; unused by seg traces (no SFU rows)
    raise NotImplementedError("recip_seed not needed for traced segments")


def b_op(w, immy, regs, out, hidden, t_sample):
    w &= 0xFFFF
    d, b, x, mode, y = w >> 12, (w >> 8) & 15, (w >> 6) & 7, (w >> 4) & 3, w & 15
    if d >= 8 and b == 0xF:
        b76 = (w >> 6) & 3
        if b76 == 1:
            sub, y2 = (w >> 4) & 3, w & 15
            if sub == 0:
                out[d & 7] = regs[y2 & 7]
            elif sub == 2 and y2 >= 12:
                out[d & 7] = pymod(regs[d & 7] + hidden[y2 - 8], 512.0)
            elif sub == 1 and y2 != 12:
                out[d & 7] = 0.0
            elif sub == 1:
                out[d & 7] = (t_sample % (512.0 * 16384.0)) / 16384.0
        return
    yy = immy if mode else (-regs[y & 7] if y & 8 else regs[y])
    xx = regs[x]
    if d >= 8 and b == 0xE:
        sub = (w >> 6) & 3
        if sub == 0:
            return
        if sub == 1:
            out[d & 7] = yy
            return
        r = regs[y & 7]
        neg = y & 8 != 0
        v = ({0: (lambda: regs[d & 7] - r if neg else regs[d & 7] + r),
              1: (lambda: max(-1.0, min(1.0, r)) if neg else abs(r)),
              2: (lambda: 1.0 - 2.0 * abs(wrap1(-r - 1.5)) if neg else wrap1(r)),
              3: (lambda: -r if neg else pymod(r, 2.0) / 2.0)}[mode]())
        out[d & 7] = v
        return
    k0, k1 = d >> 3, b & 0xE
    if k0 == 0 and k1 <= 0xA:
        Q = 8388608.0
        xi, yi = round(xx * Q), round(yy * Q)
        r = {0: xi & yi, 2: ~xi & yi, 4: xi | yi, 6: ~xi | yi, 8: xi ^ yi, 0xA: ~(xi ^ yi)}[k1]
        out[d & 7] = pymod(r / Q, 512.0)
        return
    if k0 == 1 and k1 == 0xC:
        if mode:
            sh = y if mode == 1 else -y if mode == 2 else -16 - y
            out[d & 7] = pymod(floorf(xx * 2.0 ** (sh + 32)) / 4294967296.0 + 512.0, 1024.0) - 512.0
        return
    v = {(0, 0xC): abs(xx) + yy, (0, 0xE): yy - abs(xx),
         (1, 0): min(xx, yy), (1, 4): max(xx, yy), (1, 2): min(-xx, yy),
         (1, 6): max(-xx, yy), (1, 8): abs(xx), (1, 0xA): abs(yy),
         (1, 0xE): yy}.get((k0, k1))
    if v is not None:
        out[d & 7] = v


def pow2(e):
    return 2.0 ** e


def mac(w1, w2, immy, immc, immw, regs, out):
    w1, w2 = w1 & 0xFFFF, w2 & 0xFFFF
    d, op1, x, ym, y = w1 >> 12, (w1 >> 9) & 7, (w1 >> 6) & 7, (w1 >> 4) & 3, w1 & 15
    z, op2, c, wm, wf = w2 >> 12, (w2 >> 9) & 7, (w2 >> 6) & 7, (w2 >> 4) & 3, w2 & 15
    if op1 < 2 or (d >= 8 and op1 < 4):
        return
    yy = immy if ym else (-regs[y & 7] if y & 8 else regs[y])
    cc = immc if op2 >> 1 else regs[c]
    wv = immw if wm else (-regs[wf & 7] if wf & 8 else regs[wf])
    zz = -regs[z & 7] if z & 8 else regs[z]
    xx = regs[x]
    sum_ = op2 == 0 and op1 >= 6
    f1 = 1.0 if (sum_ and ym == 0) else yy
    f2 = 1.0 if sum_ else cc
    g = [grid32(xx), grid32(f1), grid32(zz), grid32(f2), grid32(wv)]
    if all(v is not None for v in g):
        xg, yg, zg, cg, wg = g
        p1 = xg * yg
        r = -p1 if op1 & 1 else p1
        if op1 & 2:
            r += wg << 32
        if op1 & 4:
            r += zg * cg
        neg = r < 0
        m = abs(r)
        sh = 65 if d >= 8 else 64
        done = False
        for s in range(4):
            q = sh - (32 - 4 * s)
            mv = m >> q
            if mv < (1 << 29):
                v = mv * pow2(-(32 - 4 * s))
                out[d & 7] = -v if neg else v
                done = True
                break
        if not done:
            v = float(m) * pow2(-sh)
            out[d & 7] = -v if neg else v
        return
    p1 = xx if (sum_ and ym == 0) else xx * yy
    p2 = zz if sum_ else zz * cc
    r = (-p1 if op1 & 1 else p1) + (wv if op1 & 2 else 0.0) + (p2 if op1 & 4 else 0.0)
    if d >= 8:
        r /= 2.0
    out[d & 7] = r


def parse_kernel(path):
    src = open(path).read()
    ins = re.findall(r"Insn \{\s*ops: &\[(.*?)\],\s*conds: (.*?) \}", src, re.S)
    prog = []
    for ops_s, conds_s in ins:
        ops = []
        for ln in ops_s.strip().splitlines():
            ln = ln.strip().rstrip(",")
            if ln.startswith("Op::A"):
                m = re.match(r"Op::A \{ w: 0x([0-9a-f]+), imm: 0x([0-9a-f]+), unit: (\d+) \}", ln)
                ops.append(("A", int(m.group(1), 16), int(m.group(2), 16)))
            elif ln.startswith("Op::B"):
                m = re.match(r"Op::B \{ w: 0x([0-9a-f]+), imm: 0x([0-9a-f]+), unit: (\d+) \}", ln)
                ops.append(("B", int(m.group(1), 16), int(m.group(2), 16)))
            elif ln.startswith("Op::M"):
                m = re.match(r"Op::M \{ w1: 0x([0-9a-f]+), w2: 0x([0-9a-f]+), immy: 0x([0-9a-f]+), "
                             r"immc: 0x([0-9a-f]+), immw: 0x([0-9a-f]+), unit: (\d+) \}", ln)
                ops.append(("M", int(m.group(1), 16), int(m.group(2), 16),
                            int(m.group(3), 16), int(m.group(4), 16), int(m.group(5), 16)))
            elif ln.startswith("Op::Ld"):
                m = re.match(r"Op::Ld \{ reg: (\d+), addr: 0x([0-9a-f]+) \}", ln)
                ops.append(("Ld", int(m.group(1)), int(m.group(2), 16)))
            elif ln.startswith("Op::St"):
                m = re.match(r"Op::St \{ reg: (\d+), addr: 0x([0-9a-f]+) \}", ln)
                ops.append(("St", int(m.group(1)), int(m.group(2), 16)))
            elif ln.startswith("Op::Hid"):
                m = re.match(r"Op::Hid \{ slot: (\d+), reg: (\d+), imm_mode: (\w+), imm: 0x([0-9a-f]+) \}", ln)
                ops.append(("Hid", int(m.group(1)), int(m.group(2)), m.group(3) == "true", int(m.group(4), 16)))
        prog.append(ops)
    return prog


def seed_from_golden(seg):
    rows = (GOLDEN / f"seg{seg:04d}.csv").read_text().splitlines()
    cols = rows[0].split(",")
    mem = [0.0] * 0x10000
    seed = rows[1].split(",")
    for c, v in zip(cols[1:], seed[1:]):
        if c[0] == "s":
            mem[int(c[1:], 16)] = float(v)
    flags = int(seed[cols.index("flags")])
    hidden = [0.0, 0.0, 0.0, 0.0, float(seed[cols.index("h4")]), float(seed[cols.index("h5")]),
              float(seed[cols.index("h6")]), float(seed[cols.index("h7")])]
    inputs = {}
    for c in cols[1:]:
        if c[0] == "i":
            inputs[int(c[1:], 16)] = c
    return mem, flags, hidden, inputs, cols


def main():
    seg = int(sys.argv[1])
    nsamp = int(sys.argv[sys.argv.index("--samples") + 1]) if "--samples" in sys.argv else 2
    prog = parse_kernel(KERNELS / f"seg{seg:04d}.rs")
    mem, flags, hidden, inputs, cols = seed_from_golden(seg)
    regs = [0.0] * 8
    print(f"# seg {seg}: seed inputs {sorted(inputs)} ; running {nsamp} samples")
    for t in range(nsamp):
        rows = (GOLDEN / f"seg{seg:04d}.csv").read_text().splitlines()
        hcols = rows[0].split(",")
        srow = rows[2 + t].split(",")
        for addr, col in inputs.items():
            mem[addr] = float(srow[hcols.index(col)])
        trace = []
        for k, ops in enumerate(prog):
            snapshot = list(regs)
            out = list(regs)
            for op in ops:
                if op[0] == "A":
                    a_op(op[1], raw_f64(op[2]), snapshot, out, hidden)
                elif op[0] == "B":
                    b_op(op[1], raw_f64(op[2]), snapshot, out, hidden, t)
                elif op[0] == "M":
                    mac(op[1], op[2], raw_f64(op[3]), raw_f64(op[4]), raw_f64(op[5]), snapshot, out)
                elif op[0] == "Ld":
                    out[op[1]] = mem[op[2]]
                elif op[0] == "St":
                    mem[op[2]] = snapshot[op[1]]
                elif op[0] == "Hid":
                    slot, reg, imm_mode, imm = op[1], op[2], op[3], op[4]
                    hidden[slot] = raw_f64(imm) if imm_mode else pymod(snapshot[reg], 512.0)
            for j in range(8):
                out[j] = quant(out[j])
            regs = out
            trace.append((k, list(regs)))
        print(f"## sample {t}: end regs {['%.9g' % v for v in regs]}")
    # dump per-instruction trajectory of sample 1
    print("## per-instruction r0..r7 (sample 1):")
    regs = [0.0] * 8
    rows = (GOLDEN / f"seg{seg:04d}.csv").read_text().splitlines()
    hcols = rows[0].split(",")
    srow = rows[3].split(",")
    for addr, col in inputs.items():
        mem[addr] = float(srow[hcols.index(col)])
    for k, ops in enumerate(prog):
        snapshot = list(regs)
        out = list(regs)
        notes = []
        for op in ops:
            if op[0] == "A":
                a_op(op[1], raw_f64(op[2]), snapshot, out, hidden)
            elif op[0] == "B":
                b_op(op[1], raw_f64(op[2]), snapshot, out, hidden, 1)
            elif op[0] == "M":
                mac(op[1], op[2], raw_f64(op[3]), raw_f64(op[4]), raw_f64(op[5]), snapshot, out)
            elif op[0] == "Ld":
                out[op[1]] = mem[op[2]]
                notes.append(f"r{op[1]}=[{op[2]:04x}]={mem[op[2]]:.9g}")
            elif op[0] == "St":
                mem[op[2]] = snapshot[op[1]]
                notes.append(f"[{op[2]:04x}]={snapshot[op[1]]:.9g}")
            elif op[0] == "Hid":
                hidden[op[1]] = raw_f64(op[3]) if op[2] is True else 0
        for j in range(8):
            out[j] = quant(out[j])
        regs = out
        print(f"{k:2d}: r={['%.9g' % v for v in regs]}  {' '.join(notes)}")


if __name__ == "__main__":
    main()
