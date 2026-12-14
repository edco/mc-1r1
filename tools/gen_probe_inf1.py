#!/usr/bin/env python3
"""P8-INF1: Synthesized NO-ld silicon certification for all 15 corpus-used
inferred opcode families (7,586 corpus word-ops).

Families covered (15/15):
  MAC (8 families, 6,608 ops):
    mac_p1p2c2r (3676), mac_p1wc1 (888), mac_p1p2c3r (773),
    mac_p1p2wp2c0y (667), mac_p1p2c1 (450), mac_p1p2wp2c1 (57),
    mac_p1c2r (57), mac_p1p2wp2c3r (40)
  ALU_B (7 families, 978 ops):
    shl1 (481), shr1 (300), and1 (81), xor1 (66), absyi (38),
    or1 (11), and1i (1)

Every probe is a 1-instruction ZERO-ld synthesized program verified to
round-trip through disasm, with a mandatory word_eq determinism repeat.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
REVENG = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng", "asm")
sys.path.insert(0, HERE)
sys.path.insert(0, REVENG)

import asm as asm_mod   # noqa: E402
import disasm           # noqa: E402
import isa              # noqa: E402
from probe_g9_5 import raw_value  # noqa: E402

OUT = os.path.join(ROOT, "docs", "kernels", "p8_inf1_probes.json")

# Base register sets
R_MAC1 = [0.125, 0.25, 0.5, 1.0, 2.0, 3.0, 5.0, 7.0]
R_MAC2 = [0.125, -0.5, 1.5, 2.0, -1.0, 3.0, 5.0, 7.0]
R_IMM  = [0.0,   0.0,  0.0, 1.0,  0.0, 0.0, 0.0, 0.0]
R_BIT1 = [0.125, 0.25, 3.0, 1.0, 6.0, 1.5, 5.0, 7.0]
R_BIT2 = [0.125, 0.25, 5.0, 1.0, 12.0, 2.5, 9.0, 7.0]
R_ABS1 = [0.125, -2.0, 3.0, 1.0, -6.0, 1.5, 5.0, 7.0]
R_ABS2 = [0.125, 0.25, 3.0, 1.0,  2.0, 1.5, 5.0, 7.0]


def make_entry(table, a, family, tag, src, regs, expect_val, expect_raw=None, words_override=None):
    if words_override is not None:
        words = list(words_override)
    else:
        r = a.assemble(src)
        if not r.ok:
            raise SystemExit(f"{family}/{tag}: assemble failed for {src!r}: {r.errors}")
        words = list(r.words)
    dec = disasm.disassemble_insn(table, words)
    if dec.text.startswith("raw"):
        raise SystemExit(f"{family}/{tag}: disasm returned raw: {dec.text} ({dec.reason})")
    if not dec.text.startswith(family + " "):
        raise SystemExit(f"{family}/{tag}: disasm mnemonic mismatch: got {dec.text!r}, want {family}")

    base = {
        "id": f"inf1/{family}/{tag}/seed0",
        "kind": "inf1",
        "family": family,
        "src": src,
        "dec": dec.text,
        "words": words,
        "read_off": 0x10,
        "read_words": 8,
        "seed": 0,
        "stage": f"inf1/{family}/{tag}",
        "D": 0,
        "regs": list(regs),
        "expect_val": expect_val,
        "expect_raw": expect_raw,
        "pred": {"kind": "ref", "store": f"inf1:{family}:{tag}"},
    }
    rep = dict(base)
    rep["id"] = f"inf1/{family}/{tag}/rep/seed0"
    rep["pred"] = {"kind": "word_eq", "ref": f"inf1:{family}:{tag}"}
    return [base, rep]


def build():
    table = isa.Table.load(quarantine="off")
    a = asm_mod.Assembler(table, allow_inferred=True, synthesize=True)
    ag = []

    def add(family, tag, src, regs, expect_val, expect_raw=None, words_override=None):
        ag.extend(make_entry(table, a, family, tag, src, regs, expect_val, expect_raw, words_override))

    # --- 8 MAC families ---
    # 1. mac_p1p2c2r (3676): rD <- rX*Y + W + imm24*Z
    add("mac_p1p2c2r", "pt1", "mac_p1p2c2r r0, r1, r2, #0.75@0:24, r3, r4", R_MAC1, 0.25*0.5 + 2.0 + 0.75*1.0)
    add("mac_p1p2c2r", "pt2", "mac_p1p2c2r r0, r1, r2, #0.75@0:24, r3, r4", R_MAC2, -0.5*1.5 - 1.0 + 0.75*2.0)
    add("mac_p1p2c2r", "prec24", "mac_p1p2c2r r0, r1, r2, #1@0:24, r3, r4", R_IMM, raw_value(0x30001200),
        expect_raw=0x30001200, words_override=[0x0808, 0x0C42, 0x3A04, 0, 0, 0, 0x3000, 0x1234])

    # 2. mac_p1wc1 (888): rD <- rX*Y + imm16*Z
    add("mac_p1wc1", "pt1", "mac_p1wc1 r0, r1, r2, #0.75@2:16, r3", R_MAC1, 0.25*0.5 + 0.75*1.0)
    add("mac_p1wc1", "pt2", "mac_p1wc1 r0, r1, r2, #0.75@2:16, r3", R_MAC2, -0.5*1.5 + 0.75*2.0)

    # 3. mac_p1p2c3r (773): rD <- rX*Y + W + imm32*Z
    add("mac_p1p2c3r", "pt1", "mac_p1p2c3r r0, r1, r2, #0.75@0:32, r3, r4", R_MAC1, 0.25*0.5 + 2.0 + 0.75*1.0)
    add("mac_p1p2c3r", "pt2", "mac_p1p2c3r r0, r1, r2, #0.75@0:32, r3, r4", R_MAC2, -0.5*1.5 - 1.0 + 0.75*2.0)
    add("mac_p1p2c3r", "prec32", "mac_p1p2c3r r0, r1, r2, #1@0:32, r3, r4", R_IMM, raw_value(0x30001234),
        expect_raw=0x30001234, words_override=[0x0808, 0x0C42, 0x3E04, 0, 0, 0, 0x3000, 0x1234])

    # 4. mac_p1p2wp2c0y (667): rD <- -rX*Y + W + Z (C field inert / 1.0)
    add("mac_p1p2wp2c0y", "pt1", "mac_p1p2wp2c0y r0, r1, #0.375@2:16, r2, r0, r4", R_MAC1, -0.25*0.375 + 2.0 + 0.5)
    add("mac_p1p2wp2c0y", "pt2", "mac_p1p2wp2c0y r0, r1, #0.375@2:16, r2, r0, r4", R_MAC2, -(-0.5)*0.375 - 1.0 + 1.5)
    add("mac_p1p2wp2c0y", "c_inert", "mac_p1p2wp2c0y r0, r1, #0.375@2:16, r2, r6, r4", R_MAC1, -0.25*0.375 + 2.0 + 0.5,
        words_override=[0x0804, 0x0E52, 0x2184, 0x2600])

    # 5. mac_p1p2c1 (450): rD <- rX*Y + W + imm16*Z
    add("mac_p1p2c1", "pt1", "mac_p1p2c1 r0, r1, r2, #0.75@2:16, r3, r4", R_MAC1, 0.25*0.5 + 2.0 + 0.75*1.0)
    add("mac_p1p2c1", "pt2", "mac_p1p2c1 r0, r1, r2, #0.75@2:16, r3, r4", R_MAC2, -0.5*1.5 - 1.0 + 0.75*2.0)

    # 6. mac_p1p2wp2c1 (57): rD <- -rX*Y + W + imm16*Z
    add("mac_p1p2wp2c1", "pt1", "mac_p1p2wp2c1 r0, r1, r2, #0.75@2:16, r3, r4", R_MAC1, -0.25*0.5 + 2.0 + 0.75*1.0)
    add("mac_p1p2wp2c1", "pt2", "mac_p1p2wp2c1 r0, r1, r2, #0.75@2:16, r3, r4", R_MAC2, -(-0.5)*1.5 - 1.0 + 0.75*2.0)

    # 7. mac_p1c2r (57): rD <- rX*Y + W
    add("mac_p1c2r", "pt1", "mac_p1c2r r0, r1, r2, r4", R_MAC1, 0.25*0.5 + 2.0)
    add("mac_p1c2r", "pt2", "mac_p1c2r r0, r1, r2, r4", R_MAC2, -0.5*1.5 - 1.0)

    # 8. mac_p1p2wp2c3r (40): rD <- -rX*Y + W + imm32*Z
    add("mac_p1p2wp2c3r", "pt1", "mac_p1p2wp2c3r r0, r1, r2, #0.75@0:32, r3, r4", R_MAC1, -0.25*0.5 + 2.0 + 0.75*1.0)
    add("mac_p1p2wp2c3r", "pt2", "mac_p1p2wp2c3r r0, r1, r2, #0.75@0:32, r3, r4", R_MAC2, -(-0.5)*1.5 - 1.0 + 0.75*2.0)
    add("mac_p1p2wp2c3r", "prec32", "mac_p1p2wp2c3r r0, r1, r2, #1@0:32, r3, r4", R_IMM, raw_value(0x30001234),
        expect_raw=0x30001234, words_override=[0x0808, 0x0E42, 0x3E04, 0, 0, 0, 0x3000, 0x1234])

    # --- 7 ALU_B families ---
    # 9. shl1 (481): rD <- rX * 2^Y (X in r4..r7)
    add("shl1", "pt1", "shl1 r0, r5, 2", R_BIT1, 1.5 * 4.0)
    add("shl1", "pt2", "shl1 r0, r5, 3", R_BIT2, 2.5 * 8.0)

    # 10. shr1 (300): rD <- rX * 2^-Y (X in r4..r7)
    add("shr1", "pt1", "shr1 r0, r4, 2", R_BIT1, 6.0 / 4.0)
    add("shr1", "pt2", "shr1 r0, r4, 3", R_BIT2, 12.0 / 8.0)

    # 11. and1 (81): rD <- rX & rY (X in r4..r7)
    add("and1", "pt1", "and1 r0, r4, r2", R_BIT1, float(6 & 3))
    add("and1", "pt2", "and1 r0, r4, r2", R_BIT2, float(12 & 5))

    # 12. xor1 (66): rD <- rX ^ rY (X in r4..r7)
    add("xor1", "pt1", "xor1 r0, r4, r2", R_BIT1, float(6 ^ 3))
    add("xor1", "pt2", "xor1 r0, r4, r2", R_BIT2, float(12 ^ 5))

    # 13. or1 (11): rD <- rX | rY (X in r4..r7)
    add("or1", "pt1", "or1 r0, r4, r2", R_BIT1, float(6 | 3))
    add("or1", "pt2", "or1 r0, r4, r2", R_BIT2, float(12 | 5))

    # 14. and1i (1): rD <- rX & imm16 (X in r4..r7)
    add("and1i", "pt1", "and1i r0, r4, #3:16", R_BIT1, float(6 & 3))
    add("and1i", "pt2", "and1i r0, r4, #5:16", R_BIT2, float(12 & 5))

    # 15. absyi (38): rD <- max(|rX|, imm) (signed imm threshold!)
    add("absyi", "pt1_absx", "absyi r0, r4, #-3:16", R_ABS1, 6.0)
    add("absyi", "pt2_signed_imm", "absyi r0, r4, #-3:16", R_ABS2, 2.0)
    add("absyi", "pt3_imm_wins", "absyi r0, r4, #5:16", R_ABS2, 5.0)

    with open(OUT, "w") as f:
        json.dump(ag, f, indent=1)
    print(f"wrote {len(ag)} entries ({len(ag)//2} probes + repeats across 15 families) -> {OUT}")


if __name__ == "__main__":
    build()
