#!/usr/bin/env python3
"""DSP5 micro-probe: `mac_p1p2wp2c0y` / `mac_p1p2c0y` with REGISTER Y.

Context (AUDIO_AND_DSP law 24, 2026-12-23): a producer binding of the
3-term sum `round(±X*Y + W + Z)` to the 1-unit dual-field Macs
(`mac_p1p2c0y` 128 sites + `mac_p1p2wp2c0y` 64 sites, register Y)
CERT-FAILED: divergences at every fused-site cell. isa.json laws:
  mac_p1p2c0y   rD <- rX*Y + W + c*Z   (measured, IMMEDIATE Y evidence)
  mac_p1p2wp2c0y rD <- -rX*Y + W + Z   (C inert, IMMEDIATE Y bit-9-clear)
Producer binds REGISTER Y = unmeasured ground. This probe decides, per
mnemonic, among hypotheses for register Y (coefreg = 0 => C = r0):
  H1  C inert:            D = s*X*Y + W + Z
  H2  C multiplies Z:     D = s*X*Y + W + r0*Z
  H3  C multiplies W:     D = s*X*Y + r0*W + Z
Sentinels are two sets: the canonical [1,2,4,...] (r0 = 1.0, collides
with "inert" — disambiguating needs r0 != 1) and [3,2,4,8,...] (r0 = 3).

usage: probe_mac_y_law.py [--port /dev/ttyACM0] [--chan 4]
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT.parent / "roland-plugout-reveng" / "asm"))

import asm as dsp_asm
import dsp_silicon_harness as dsh
import isa as dsp_isa

TABLE = dsp_isa.Table.load(quarantine="off")
ASM = dsp_asm.Assembler(TABLE, allow_inferred=True)
NOP = ".class 0x0000\nraw"
SENT_A = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]
SENT_B = [3.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]  # r0 = 3.0


def assemble(lines: list[str]) -> list[int]:
    res = ASM.assemble("\n".join(lines) + "\n")
    if not res.ok:
        raise SystemExit(f"asm failed: {res.errors}\n--- src ---\n{lines}")
    return [int(w) & 0xFFFF for w in res.words]


def run_regs(h: dsh.Mc101Harness, chan: int, body: list[str], sentinels: list[float],
             base_cell: int = 0x0060) -> list[float]:
    hw = dsh.DSP_HW_MAPS[chan]
    prog = assemble(
        [f"ld r{i}, [a00{i}]@0" for i in range(8)] + body
        + [NOP] * 5 + [f"st r{i}, [{base_cell+i:04x}]@0" for i in range(8)]
    )
    h.dspload(chan, prog, stage_only=True)
    out_addrs = [hw.dt0_raw + (base_cell + k) * 4 for k in range(8)]
    in_row = [dsh.f32_to_u32(v) for v in sentinels]
    cap = h.dspcapture(chan, len(prog), out_addrs, [in_row, in_row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def hyp(s: float, x: float, y: float, w: float, z: float, r0: float) -> dict[str, float]:
    return {
        "H1_C_inert": s * x * y + w + z,
        "H2_C_times_Z": s * x * y + w + r0 * z,
        "H3_C_times_W": s * x * y + r0 * w + z,
    }


def verdict(obs: float, cands: dict[str, float]) -> str:
    hits = [k for k, v in cands.items() if abs(obs - v) < 1e-4]
    return "+".join(hits) if hits else f"NONE (obs={obs})"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--chan", type=int, default=4)
    args = ap.parse_args()

    h = dsh.Mc101Harness(port=args.port)
    try:
        # Assembler format: mnemonic D, X, Y, Z, C, W.  C is explicit; we
        # bind C = r0 and set r0 = 1.0 (set A, control) or 3.0 (set B,
        # discriminating).  r1=2 r2=4 r3=8 r4=16, D=r7.
        cases = [
            # (name, body, sign, X, Y, W, Z)
            ("wp2c0y reg-Y", ["mac_p1p2wp2c0y r7, r1, r2, r3, r0, r4"],
             -1.0, 2.0, 4.0, 8.0, 16.0),
            ("wp2c0y reg-Y swap", ["mac_p1p2wp2c0y r7, r1, r2, r4, r0, r3"],
             -1.0, 2.0, 4.0, 16.0, 8.0),
            ("c0y    reg-Y", ["mac_p1p2c0y r7, r1, r2, r3, r0, r4"],
             +1.0, 2.0, 4.0, 8.0, 16.0),
            # immediate-Y controls: the documented (measured) conditions.
            # Set B (r0=3) tests whether "C inert" really holds for imm Y,
            # and whether c0y's c*Z law holds there (isa.json, 2026-12-13).
            ("wp2c0y imm-Y", ["mac_p1p2wp2c0y r7, r1, #0.5, r3, r0, r4"],
             -1.0, 2.0, 0.5, 8.0, 16.0),
            ("c0y    imm-Y", ["mac_p1p2c0y r7, r1, #0.5, r3, r0, r4"],
             +1.0, 2.0, 0.5, 8.0, 16.0),
        ]
        for name, body, s, x, y, w, z in cases:
            for sentname, sent in (("A(r0=1)", SENT_A), ("B(r0=3)", SENT_B)):
                r = run_regs(h, args.chan, body, sent)
                d = r[7]
                cands = hyp(s, x, y, w, z, sent[0])
                print(f"{name:20s} set={sentname:8s} r7={d:10.4f}  -> {verdict(d, cands)}",
                      flush=True)
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
