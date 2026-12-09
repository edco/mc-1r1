#!/usr/bin/env python3
"""Golden-vector generator for mc-1r1/dsp-model (G9.3 port harness).

Method: the vendor's own blessed single-instruction path (test_core.py:
cchain.Slave with a one-instruction program, full sample step, snapshot
of DSP registers). Inputs are RAW-grid values < 512 so every register is
exactly representable as a RAW word; outputs are compared as RAW words
(the model implements quant_ref: smallest-exponent grid, floor of the
magnitude, |v| >= 512 kept; op overflow: copysign(fmod(|v|, 512))).

    python3 gen_golden.py OUTDIR
"""
import sys, random

EMU = "/home/ecoffey/dev/reverse-engineering/mc101/roland-plugout-reveng/examples/from_scratch/emu"
sys.path.insert(0, EMU)
sys.path.insert(0, "/home/ecoffey/dev/reverse-engineering/mc101/roland-plugout-reveng/examples/from_scratch/re")
sys.path.insert(0, "/home/ecoffey/dev/reverse-engineering/mc101/roland-plugout-reveng/asm")

import asm, dspnum, chain, test_core

OPS = {
    "addxy":   "addxy r3, r0, r1",
    "subxy":   "subxy r3, r0, r1",
    "mul":     "mul r3, r0, r1",
    "ymacd":   "ymacd r3, r0, r1",
    "macp1":   "mac_p1 r3, r2, r0, r1",        # rD = rX*Y + W, operands (D, X, Y, W)
    "macp1p2": "mac_p1p2 r3, r2, r0, r1, r5, r6",  # rD = X*Y + Z*C + W,  (D, X, Y, Z, C, W)
    # B-unit op pairs share an encoding slot; bit 3 of the Y field selects the
    # second op (printed as "-rY" in listings). Verified on the emulator.
    "ph_add":   "ph_add r3, r2, r1",
    "ph_sub":   "ph_sub r3, r2, -r1",
    "ph_abs":   "ph_abs r3, r2, r1",
    "ph_clamp": "ph_clamp r3, r2, -r1",
    "ph_wrap":  "ph_wrap r3, r2, r1",
    "ph_tri":   "ph_tri r3, r2, -r1",
    "ph_mod2":  "ph_mod2 r3, r2, r1",
    "ph_neg":   "ph_neg r3, r2, -r1",
    # newton r7 register form (0x7080): inert on MC-101 silicon (12-seed
    # d7 + d6-control probes, 2026-12-10) — the golden pins out == in.
    "newton7":  "newton r7, r0",
}

# Per-op input scale pools. The A unit wraps |v| >= 512 mod 512 (word-safe);
# the B unit and MAC keep large results unquantized (word-UNSAFE), so those
# ops get bands that keep results < 512: MAC inputs |v| < 2; ph_add/ph_sub
# |v| < 32 (sums < 64).
POOLS = {
    "full": [0, 0, 1, 1, 2, 3, 3],
    "s01":  [0, 1],
    "s012": [0, 1, 2],
}
BANDS = {"macp1": "s01", "macp1p2": "s01", "ph_add": "s012", "ph_sub": "s012"}


def rnd_word(r, pool):
    s = r.choice(pool)
    w = (s << 29) | (r.randrange(1 << 24) << 5)
    return w | (1 << 31) if r.random() < 0.5 else w


def main(outdir):
    words = {}
    for name, t in OPS.items():
        res = asm.assemble(t)
        assert res.ok, (name, res.errors)
        words[name] = res.words
    r = random.Random(20261208)
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 2000
    for fname, ops in (("ops.csv", ["addxy", "subxy", "mul", "ymacd", "macp1", "macp1p2",
                                    "newton7"]),
                       ("ph.csv", ["ph_add", "ph_sub", "ph_abs", "ph_clamp",
                                   "ph_wrap", "ph_tri", "ph_mod2", "ph_neg"])):
        rows = []
        for op in ops:
            ins = words[op]
            pool = POOLS[BANDS.get(op, "full")]
            for _ in range(n):
                ws = [rnd_word(r, pool) for _ in range(8)]
                if pool is POOLS["full"] and r.random() < 0.25:  # overflow band (A unit: mod 512)
                    ws[0] = (3 << 29) | r.randrange(1 << 29)
                    ws[1] = (3 << 29) | r.randrange(1 << 29)
                regs = [dspnum.decode(w) for w in ws]
                st = test_core.State.__new__(test_core.State)
                st.regs, st.flags = regs, "0" * 32
                st.pending = {}
                st.hidden = {4: 288.0, 5: 0.01593017578125, 6: 0.0, 7: 0.0}
                st.bank0 = [0.0] * chain.RING
                st.bank1 = [0.0] * chain.RING
                st.bank5 = [0.0] * 0x400
                st.iomd = [0.0] * 0x100
                st.params = [0.0] * 0x400
                res = test_core.one_instruction(ins, st)
                if isinstance(res, tuple) and res[0] == "error":
                    raise SystemExit(f"{op}: {res}")
                out_regs = res[0][0][0]
                outs = [dspnum.encode(v) & 0xFFFFFFFF for v in out_regs]
                rows.append([op] + ws + outs)
        with open(f"{outdir}/{fname}", "w") as f:
            for row in rows:
                f.write(",".join([row[0]] + ["%08x" % w for w in row[1:]]) + "\n")
        print(fname, "vectors:", len(rows))


if __name__ == "__main__":
    main(sys.argv[1])
