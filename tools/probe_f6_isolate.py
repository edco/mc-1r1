#!/usr/bin/env python3
"""f6 per-op ISOLATION: decode each Y selector independently.

For value v, slot r1, base 16, four controlled histories:
  P: rD=v; f6 rD,r0                       -> rD after Y0 alone
  Q: rD=v; f6 rD,r1                       -> rD after Y1 alone
  R: rD=v; f6 rD,r2                       -> rD after Y2 alone
  S: rD=v; f6 rD,r0; rD=8.0; f6 rD,r1     -> rD (Y1 with slot written by Y0 on v)
  T: rD=v; f6 rD,r0; rD=8.0; f6 rD,r2     -> rD (Y2 with slot written by Y0 on v)
history S/T programs run in list order right after their P/Q program so the
slot carries exactly {Y0(v)} into S and {Y0(v), S-Y1} into T.
"""
from __future__ import annotations
import sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT.parent / "roland-plugout-reveng" / "asm"))
import asm as dsp_asm  # noqa: E402
import dsp_silicon_harness as dsh  # noqa: E402
import isa as dsp_isa  # noqa: E402

TABLE = dsp_isa.Table.load(quarantine="off")
ASM = dsp_asm.Assembler(TABLE, allow_inferred=True)
NOP = ".class 0x0000\nraw"
SENT = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]


def assemble(lines):
    res = ASM.assemble("\n".join(lines) + "\n")
    if not res.ok:
        raise SystemExit(f"asm failed: {res.errors}\n{lines}")
    return [int(w) & 0xFFFF for w in res.words]


def run_cap(h, chan, lines, cells):
    prog = assemble(lines + [NOP] * 5)
    h.dspload(chan, prog, stage_only=True)
    out = [dsh.DSP_HW_MAPS[chan].dt0_raw + c * 4 for c in cells]
    row = [dsh.f32_to_u32(v) for v in SENT]
    cap = h.dspcapture(chan, len(prog), out, [row, row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def main():
    h = dsh.Mc101Harness("/dev/ttyACM0")
    cell = 0x0090
    try:
        for v, src in [("0.5", "#0.5"), ("1.0", "a001"), ("1.5", "#1.5"),
                       ("2.0", "a002"), ("3.0", "#3"), ("8.0", "a004"),
                       ("128.0", "a008")]:
            ldv = (f"ld r1, [{src}]@0" if src.startswith("a")
                   else f"mov r1, {src}@0:16")
            c = cell; cell += 1
            p = run_cap(h, 4, [
                "ld r7, [a005]@0", ldv, "f6 r1, r0", f"st r1, [{c:04x}]@0",
            ], [c])
            c = cell; cell += 1
            q = run_cap(h, 4, [
                "ld r7, [a005]@0", ldv, "f6 r1, r1", f"st r1, [{c:04x}]@0",
            ], [c])
            c = cell; cell += 1
            r = run_cap(h, 4, [
                "ld r7, [a005]@0", ldv, "f6 r1, r2", f"st r1, [{c:04x}]@0",
            ], [c])
            c = cell; cell += 1
            s = run_cap(h, 4, [
                "ld r7, [a005]@0", ldv, "f6 r1, r0",
                "mov r1, #8@0:16", "f6 r1, r1", f"st r1, [{c:04x}]@0",
            ], [c])
            c = cell; cell += 1
            t = run_cap(h, 4, [
                "ld r7, [a005]@0", ldv, "f6 r1, r0",
                "mov r1, #8@0:16", "f6 r1, r2", f"st r1, [{c:04x}]@0",
            ], [c])
            print(f"v={v:6s} P(Y0 v)={p[0]:8.4g} Q(Y1 v)={q[0]:8.4g} "
                  f"R(Y2 v)={r[0]:8.4g} S(Y0;8;Y1)={s[0]:8.4g} T(Y0;8;Y2)={t[0]:8.4g}")
    finally:
        h.close()


if __name__ == "__main__":
    main()
