#!/usr/bin/env python3
"""P8-LT2: Synthesized NO-ld lattice-closing probes (mac_p1wc3 / mac_p1wc3r).

Closes the 4 open lattice axes (accumulator, round_flag_scope, unrounded_mode,
and observational invariance of adder_bypass_single_product) using zero-ld
mac_p1wc3 (0x0807, round=false) and mac_p1wc3r (0x580d, round=true) programs
with exact f32 power-of-two register preloads and full 32-bit raw DspWord
immediates (Y_raw, C_raw).

Every probe carries a mandatory word_eq determinism repeat.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
from probe_g9_5 import raw_value  # noqa: E402

OUT = os.path.join(ROOT, "docs", "kernels", "p8_lt2_probes.json")

# (name, kind: "nr"|"r", rx_f32, y_raw, rk_f32, c_raw)
PROBES = [
    # 1. unrounded_mode: TruncateTowardZero vs FloorTowardNegInf
    ("unr_neg_mac_dual",  "nr", -1.0,      0x30000000, -2.0**-30, 0x30000000),
    # 2. 2^-33 half-ULP sum & single-product probes (frac_bits=32 / qpp / bypass)
    ("half33_sum_nr",     "nr",  2.0**-17, 0x00010000,  2.0**-17, 0x00010000),
    ("half33_sum_r",      "r",   2.0**-17, 0x00010000,  2.0**-17, 0x00010000),
    ("half33_single_nr",  "nr",  2.0**-17, 0x00010000,  0.0,      0x00000000),
    ("half33_single_r",   "r",   2.0**-17, 0x00010000,  0.0,      0x00000000),
    # 3. Accumulator fractional-bit carry ladder at scale 2^-32 (36..60 bits, fine 44..47)
    ("carry36_r",         "r",   2.0**-32, 0x2F000000,  2.0**-32, 0x21000000),
    ("carry40_r",         "r",   2.0**-32, 0x2FF00000,  2.0**-32, 0x20100000),
    ("carry44_r",         "r",   2.0**-32, 0x2FFF0000,  2.0**-32, 0x20010000),
    ("carry45_r",         "r",   2.0**-32, 0x2FFF8000,  2.0**-32, 0x20008000),
    ("carry46_r",         "r",   2.0**-32, 0x2FFFC000,  2.0**-32, 0x20004000),
    ("carry47_r",         "r",   2.0**-32, 0x2FFFE000,  2.0**-32, 0x20002000),
    ("carry48_r",         "r",   2.0**-32, 0x2FFFF000,  2.0**-32, 0x20001000),
    ("carry56_r",         "r",   2.0**-32, 0x2FFFFF00,  2.0**-32, 0x20000100),
    ("carry60_r",         "r",   2.0**-32, 0x2FFFFFFF,  2.0**-32, 0x20000001),
    # 4. FixedGrid(44) scale-invariance verification at 2^-28 and 2^-20
    ("fg44_at_2m28_hit",  "r",   2.0**-28, 0x2FFFF000,  2.0**-28, 0x20001000),
    ("fg44_at_2m28_miss", "r",   2.0**-28, 0x2FFFF800,  2.0**-28, 0x20000800),
    ("fg44_at_2m20_hit",  "r",   2.0**-20, 0x2FFFFFF0,  2.0**-20, 0x20000010),
    ("fg44_at_2m20_miss", "r",   2.0**-20, 0x2FFFFFF8,  2.0**-20, 0x20000008),
    # 5. Half-ULP tie probes (product_quant_mode & round_flag_scope)
    ("tie36_nr",          "nr",  2.0**-32, 0x2F800000,  0.0,      0x00000000),
    ("tie36_r",           "r",   2.0**-32, 0x2F800000,  0.0,      0x00000000),
    ("tie36_sum_nr",      "nr",  2.0**-32, 0x2F000000,  2.0**-32, 0x20800000),
    ("tie36_sum_r",       "r",   2.0**-32, 0x2F000000,  2.0**-32, 0x20800000),
    ("tie40_sum_nr",      "nr",  2.0**-32, 0x2FF00000,  2.0**-32, 0x20080000),
    ("tie44_sum_nr",      "nr",  2.0**-32, 0x2FFF0000,  2.0**-32, 0x20008000),
    ("tie48_sum_nr",      "nr",  2.0**-32, 0x2FFFF000,  2.0**-32, 0x20000800),
    ("tie56_sum_nr",      "nr",  2.0**-32, 0x2FFFFF00,  2.0**-32, 0x20000080),
]


def build():
    ag = []
    for name, kind, rx, yw, rk, cw in PROBES:
        if kind == "nr":
            words = [0x0807, 0x0872, 0x5D80,
                     (yw >> 16) & 0xFFFF, yw & 0xFFFF,
                     (cw >> 16) & 0xFFFF, cw & 0xFFFF]
            D, X, K = 0, 1, 5
            regs = [0.0] * 8
            regs[1], regs[5], regs[0] = rx, rk, 7.0
        else:
            words = [0x580D, 0x4978, 0x8FE2, 0x9FE4, 0xDFE6, 0x1F00,
                     0x0010, 0x0011, 0x0012,
                     (yw >> 16) & 0xFFFF, yw & 0xFFFF,
                     (cw >> 16) & 0xFFFF, cw & 0xFFFF]
            D, X, K = 4, 5, 1
            regs = [0.0] * 8
            regs[5], regs[1], regs[4] = rx, rk, 7.0

        base = {
            "id": f"macnull/lt2/{name}/seed0",
            "kind": "macnull",
            "words": words,
            "read_off": 0x10,
            "read_words": 8,
            "seed": 0,
            "stage": f"lt2/{name}",
            "D": D, "X": X, "K": K,
            "Y": raw_value(yw), "C": raw_value(cw),
            "Y_raw": yw, "C_raw": cw,
            "regs": regs,
            "pred": {"kind": "ref", "store": f"lt2:{name}"},
            "solver_probe": {"name": name},
        }
        ag.append(base)
        rep = dict(base)
        rep["id"] = f"macnull/lt2/{name}/rep/seed0"
        rep["pred"] = {"kind": "word_eq", "ref": f"lt2:{name}"}
        ag.append(rep)

    with open(OUT, "w") as f:
        json.dump(ag, f, indent=1)
    print(f"wrote {len(ag)} entries ({len(PROBES)} probes + repeats) -> {OUT}")


if __name__ == "__main__":
    build()
