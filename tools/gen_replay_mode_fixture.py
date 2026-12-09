#!/usr/bin/env python3
"""Golden for the replay-mode law (G9.3 rung 3a): `dsp-model/golden/replay_modes.csv`.

The fixture pins what the *reference model* (`dsp-model/src/program.rs`, the port of the
device-verified C core) records for the synthetic window-copy program of
`dsp-model/tests/program.rs::alloc` — the program that moves four raw window cells from
the input cells to the output cells with transfers only. It is a synthetic op table, not
a vendor program, so no vendor golden exists for it: the reference model *is* its oracle
(reference-model law, KERNELS.md §Port harness), and `make test` closes the loop — the
pinned replay of this golden against `alloc` passes, so the file is exactly what the
model produces.

Model law the fixture encodes (program.rs, exact):
  - `Op::Ld` / `Op::St` are the K_XMEM transfers: they move doubles between a register
    and flat memory with no arithmetic, and they carry `unit == 0`, so the per-instruction
    register re-quantization (`dspcore.c:565`, applied only when an A/B/M unit ran) never
    touches them: every value round-trips bit-exact, including the |v| >= 512 band that
    `quant` leaves alone (program.rs:254) — the raw window-cell band of rung 3's wall 1.
  - registers start at 0 (`Core::new`), `flags` start at 0 (no setflags unit in the
    program), hidden registers are the hardware defaults (`Core::new`: h4 = 288,
    h5 = 1/63 = 0.01593017578125, h6 = h7 = 0) and stay untouched.
  - the program is two instructions: all four loads (parallel), then all four stores
    (parallel, reading the registers the loads wrote), so the recorded register set is
    the four input values and the recorded output set is the same four values.

Inputs are seg1054's own grid words (the state cells the amp lift must reproduce:
666.5062411112533, 319.6940641403198, 46.334595680236816, -2.5), stepped per sample by
multiples of 2^-10, which every band represents exactly.

    python3 tools/gen_replay_mode_fixture.py [out.csv]
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "dsp-model" / "golden" / "replay_modes.csv"
N = 20                                    # samples (the rig requires >= 16)

# the window cells: inputs -> outputs (program.rs::alloc)
IN_CELLS = [0x0100, 0x0101, 0x0102, 0x0103]
OUT_CELLS = [0x0200, 0x0201, 0x0202, 0x0203]
BASE = [666.5062411112533, 319.6940641403198, 46.334595680236816, -2.5]
HIDDEN = [288.0, 0.01593017578125, 0.0, 0.0]      # Core::new's hidden h4..h7


def row(t: int, vals) -> str:
    """one CSV row: t, the inputs, the outputs (= the inputs), r0..r7, flags, h4..h7."""
    regs = list(vals) + [0.0] * (8 - len(vals))
    cells = ",".join(repr(v) for v in vals)
    return ",".join([str(t), cells, cells,
                     ",".join(repr(v) for v in regs), "0"] + [repr(v) for v in HIDDEN])


def main() -> int:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    head = ["t"] + [f"i{a:04x}" for a in IN_CELLS] + [f"o{a:04x}" for a in OUT_CELLS]
    head += [f"r{r}" for r in range(8)] + ["flags"] + [f"h{h}" for h in range(4, 8)]
    rows = [",".join(head)]
    step = 2.0 ** -10
    for t in range(-1, N):                 # t = -1: the seed row (rig law)
        vals = [b + max(t, 0) * step for b in BASE]
        rows.append(row(t, vals))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(rows) + "\n")
    print(f"{out.relative_to(ROOT)}: {N} samples, {len(head) - 1} recorded columns")
    return 0


if __name__ == "__main__":
    sys.exit(main())
