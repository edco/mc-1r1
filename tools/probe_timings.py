#!/usr/bin/env python3
"""Systematic MC-101 BMC DSP Timing & Hazard Micro-Probe Suite.

Measures exact pipeline latencies and hazards on live silicon (DSP4 + DSP6)
using `dsp_silicon_harness.py` (`dspcapture` + `dspload`):
  1. Register RAW latencies: ALU A (`addxy`, `mul`, `newton`), ALU B (`absy`, `divseed`), MAC (`mac_p1`)
  2. Same-bundle (`delta=0`) WAR & `st`/`ld+st` snapshot semantics
  3. Per-bank `ld` -> ALU load-to-use latencies (Bank 0 DT0, Bank 1 DT1, Bank 3 IOMD0, Bank 5 DPC, Bank 6 ENV)
  4. Per-bank `st [a] -> ld [a]` store-to-load forwarding latencies (DT0, DT1)
  5. `setflags -> cond` latency, `jmp` delay-slot count, and conditional `jmp` latency
  6. DSP6 SFU (`recipseed`, `expsplit`, `sqrtsplit`, `log2split`) latencies (`rD` & `rD+1`) + back-to-back throughput

Usage:
    python3 tools/probe_timings.py [--port /dev/ttyACM0]
"""

from __future__ import annotations

import argparse
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
REPO = ROOT.parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(REPO / "roland-plugout-reveng" / "asm"))

import asm as dsp_asm
import dsp_silicon_harness as dsh
import isa as dsp_isa

TABLE = dsp_isa.Table.load(quarantine="off")
ASM = dsp_asm.Assembler(TABLE, allow_inferred=True)

# 1-word NOP in asm.py syntax:
NOP_LINE = ".class 0x0000\nraw"

# Distinct non-zero sentinel values preloaded into r0..r7 via DPC[0..7]:
#   r0=1.0, r1=2.0, r2=4.0, r3=8.0, r4=16.0, r5=32.0, r6=64.0, r7=128.0
SENTINELS = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]


def assemble_prog(lines: list[str]) -> list[int]:
    src = "\n".join(lines) + "\n"
    res = ASM.assemble(src)
    if not res.ok:
        raise RuntimeError(f"asm.py failed:\n{src}\nerrors: {res.errors}")
    return [int(w) & 0xFFFF for w in res.words]


def nops(n: int) -> list[str]:
    return [NOP_LINE] * n


def preamble_load_regs() -> list[str]:
    # Load r0..r7 from DPC[0..7] (A000..A007), 1 transfer per bundle (matching proven DspProbe preamble).
    return [f"ld r{i}, [a00{i}]@0" for i in range(8)] + nops(4)


def postamble_store_regs(base_cell: int = 0x0060) -> list[str]:
    # 5 NOPs so any in-flight op finishes, then store r0..r7 to DT0[base..base+7] (1 transfer per bundle).
    return nops(5) + [f"st r{i}, [{base_cell+i:04x}]@0" for i in range(8)]


def run_probe_regs(
    h: dsh.Mc101Harness,
    chan: int,
    body_lines: list[str],
    extra_dpc: dict[int, float] | None = None,
    base_cell: int = 0x0060,
) -> list[float]:
    hw = dsh.DSP_HW_MAPS[chan]
    prog = assemble_prog(preamble_load_regs() + body_lines + postamble_store_regs(base_cell))
    if extra_dpc:
        for idx, val in extra_dpc.items():
            h.poke(hw.dpc_ieee + idx * 4, dsh.f32_to_u32(val))
    h.dspload(chan, prog, stage_only=True)
    out_addrs = [hw.dt0_raw + (base_cell + k) * 4 for k in range(8)]
    in_row = [dsh.f32_to_u32(v) for v in SENTINELS]
    cap = h.dspcapture(chan, len(prog), out_addrs, [in_row, in_row])
    return [dsh.raw_to_float(w) for w in cap[-1]]


def first_ready_delta(results: list[tuple[int, float]], want: float, tol: float = 1e-4) -> int | None:
    for d, v in results:
        if abs(v - want) <= tol:
            return d
    return None


def main() -> int:
    ap = argparse.ArgumentParser(description="MC-101 BMC DSP Timing & Hazard Micro-Probe Suite")
    ap.add_argument("--port", default="/dev/ttyACM0")
    args = ap.parse_args()

    h = dsh.Mc101Harness(args.port)
    try:
        print("Device:", h.ver())
        h.dsprun(4, 0)  # ensure cold_boot_init()

        # =====================================================================
        # 1. Core Compute RAW Latencies (DSP4)
        # =====================================================================
        print("\n=== 1. Compute RAW Latencies (DSP4) ===")
        compute_cases = [
            # (name, producer, consumer, out_reg, want_ready, stale_val)
            ("addxy -> addxy", "addxy r2, r0, r1", "addxy r3, r2, r0", 3, 4.0, 5.0),
            ("absy -> addxy", "absy r2, r0, -r1", "addxy r3, r2, r0", 3, 3.0, 5.0),
            ("mul -> addxy", "mul r2, r1, r4", "addxy r3, r2, r0", 3, 33.0, 5.0),
            ("mac_p1 -> addxy", "mac_p1 r2, r1, r4, r0", "addxy r3, r2, r0", 3, 34.0, 5.0),
            ("divseed -> addxy (rD)", "divseed r2, r0, r1", "addxy r3, r2, r0", 3, 1.5, 5.0),
            # newton r2, r1 (r2=4, r1=2 -> r2_new = 4*(2 - 2*4) or similar; measure delta where r3 changes from stale 5.0)
            ("newton -> addxy (rD)", "newton r2, r1", "addxy r3, r2, r0", 3, None, 5.0),
        ]
        for name, prod, cons, reg, want, stale in compute_cases:
            res = []
            for delta in (1, 2, 3, 4):
                regs = run_probe_regs(h, 4, [prod, *nops(delta - 1), cons])
                res.append((delta, regs[reg]))
            if want is not None:
                md = first_ready_delta(res, want)
                print(f"  {name:24s}: min_delta={md}  vals={[(d, round(v, 5)) for d, v in res]}")
            else:
                # For newton, find first delta != stale (and matching delta=4 settled value)
                settled = res[-1][1]
                md = first_ready_delta(res, settled)
                print(f"  {name:24s}: min_delta={md} (settled={settled:.5g})  vals={[(d, round(v, 5)) for d, v in res]}")

        # =====================================================================
        # 2. Same-Bundle (delta=0) WAR & Store Snapshot Semantics (DSP4)
        # =====================================================================
        print("\n=== 2. Same-Bundle (delta=0) Snapshot & WAR Semantics (DSP4) ===")
        # 2a. ALU + st on same reg in same bundle (delta=0 vs delta=1):
        hw4 = dsh.DSP_HW_MAPS[4]
        for delta in (0, 1, 2):
            if delta == 0:
                body = ["addxy r2, r0, r1 | st r2, [0050]@0"]
            else:
                body = ["addxy r2, r0, r1", *nops(delta - 1), "st r2, [0050]@0"]
            run_probe_regs(h, 4, body)
            got = dsh.raw_to_float(h.peek(hw4.dt0_raw + 0x50 * 4, 1)[0])
            print(f"  addxy r2(=3) -> st r2 @ delta={delta}: stored={got:g} ({'OLD snapshot' if abs(got-4.0)<1e-4 else 'NEW value'})")

        # 2b. ld + st on same reg in same bundle (delta=0):
        run_probe_regs(h, 4, ["ld r2, [a008]@0 | st r2, [0050]@1"], extra_dpc={8: 0.75})
        got = dsh.raw_to_float(h.peek(hw4.dt0_raw + 0x50 * 4, 1)[0])
        print(f"  ld r2(=0.75) | st r2 @ delta=0:      stored={got:g} ({'OLD snapshot' if abs(got-4.0)<1e-4 else 'NEW value'})")

        # =====================================================================
        # 3. Per-Bank `ld` -> ALU Load-to-Use Latencies (DSP4)
        # =====================================================================
        print("\n=== 3. Per-Bank `ld` -> ALU Load-to-Use Latencies (DSP4) ===")
        # Seed Bank-6 ENV4[c1f4] = 0.75 static
        dsh.write_bank6_cell(h, 4, 0xC1F4, 0.75)
        bank_cases = [
            ("Bank 0 DT0  [0040]", ["ld r5, [a008]@0", *nops(4), "st r5, [0040]@0", *nops(4)], "0040"),
            ("Bank 1 DT1  [2040]", ["ld r5, [a008]@0", *nops(4), "st r5, [2040]@0", *nops(4)], "2040"),
            ("Bank 3 IOMD [6024]", ["ld r5, [a008]@0", *nops(4), "st r5, [6024]@0", *nops(4)], "6024"),
            ("Bank 5 DPC  [a008]", [], "a008"),
            ("Bank 6 ENV  [c1f4]", [], "c1f4"),
        ]
        for label, setup, cell_hex in bank_cases:
            res = []
            for delta in (1, 2, 3, 4):
                body = setup + [f"ld r2, [{cell_hex}]@0", *nops(delta - 1), "addxy r3, r2, r0"]
                regs = run_probe_regs(h, 4, body, extra_dpc={8: 0.75})
                res.append((delta, regs[3]))
            md = first_ready_delta(res, 1.75)
            print(f"  {label:20s}: min_delta={md}  vals={[(d, round(v, 4)) for d, v in res]}")

        # =====================================================================
        # 4. Store-to-Load Forwarding (`st [a] -> ld [a]`) Latencies (DSP4)
        # =====================================================================
        print("\n=== 4. Store-to-Load (`st [a] -> ld [a]`) Forwarding Latencies (DSP4) ===")
        for label, cell_hex in (("Bank 0 DT0 [0042]", "0042"), ("Bank 1 DT1 [2042]", "2042")):
            res = []
            for delta in (1, 2, 3, 4):
                # Pre-store 0.25 (DPC[9]), then st r0 (1.0) -> (delta-1) NOPs -> ld r2 -> 4 NOPs -> check r2
                body = [
                    "ld r5, [a009]@0",
                    *nops(4),
                    f"st r5, [{cell_hex}]@0",
                    *nops(4),
                    f"st r0, [{cell_hex}]@0",
                    *nops(delta - 1),
                    f"ld r2, [{cell_hex}]@0",
                ]
                regs = run_probe_regs(h, 4, body, extra_dpc={9: 0.25})
                res.append((delta, regs[2]))
            md = first_ready_delta(res, 1.0)
            print(f"  {label:20s}: min_delta={md}  vals={[(d, round(v, 4)) for d, v in res]}")

        # =====================================================================
        # 5. Flags (`setflags -> cond`) & `jmp` Delay Slots (DSP4)
        # =====================================================================
        print("\n=== 5. Flags (`setflags -> cond`) & `jmp` Delay Slots (DSP4) ===")
        # 5a. setflags -> cond:
        # First set flag cc=0 FALSE (cmp 1 - 2 < 0 -> sign=1? Let's just contrast two opposite cmps!).
        # Set cc=0 using cmp r0, r0, -r1 (1 - 2 = -1 < 0), wait 4 NOPs, then flip cc=0 with cmp r1, r0, -r0 (2 - 1 = +1 > 0),
        # and at `delta` cycles execute `cond 0, 1, 0 | addxy r3, r0, r1` (r3 becomes 3.0 if executed, stays 8.0 if skipped).
        res_sf = []
        for delta in (1, 2, 3, 4):
            body = [
                "cmp r0, r0, -r1 | setflags 0, 0",  # 1 - 2 = -1 (neg)
                *nops(4),
                "cmp r1, r0, -r0 | setflags 0, 0",  # 2 - 1 = +1 (pos)
                *nops(delta - 1),
                "cond 0, 1, 0 | addxy r3, r0, r1",
            ]
            regs = run_probe_regs(h, 4, body)
            res_sf.append((delta, regs[3]))
        settled_sf = res_sf[-1][1]
        md_sf = first_ready_delta(res_sf, settled_sf)
        print(f"  setflags -> cond (cc=0): min_delta={md_sf} (settled={settled_sf:g})  vals={[(d, v) for d, v in res_sf]}")

        # 5b. Unconditional `jmp` delay slots:
        # Each `addxy` is 2 halfwords, so skipping all 3 = `.+6` halfwords from jmp end.
        jmp_body = [
            "jmp .+6",
            "addxy r4, r0, r0",
            "addxy r5, r0, r0",
            "addxy r6, r0, r0",
            "addxy r7, r0, r1",
        ]
        regs_j = run_probe_regs(h, 4, jmp_body)
        executed = [i for i, (r_idx, orig) in enumerate(((4, 16.0), (5, 32.0), (6, 64.0))) if abs(regs_j[r_idx] - orig) > 1e-4]
        print(f"  jmp delay slots: count={len(executed)}  (r4={regs_j[4]:g}, r5={regs_j[5]:g}, r6={regs_j[6]:g}, target r7={regs_j[7]:g})")

        # =====================================================================
        # 6. DSP6 SFU Latencies (`rD` and `rD+1`) + Back-to-Back Throughput
        # =====================================================================
        print("\n=== 6. DSP6 SFU Latencies (rD & rD+1) & Back-to-Back Throughput ===")
        for sfu_op in ("recipseed", "expsplit", "sqrtsplit", "log2split"):
            # Probe r2 (rD) and r3 (rD+1) — preloaded with r2=4.0, r3=8.0, input r1=2.0 (or r0=1.0 -> use 0.75 in r5!)
            res_d0, res_d1 = [], []
            for delta in (1, 2, 3, 4, 5):
                # Check r2 (rD) via addxy r6, r2, r0
                body0 = [
                    "ld r5, [a008]@0",
                    *nops(4),
                    f"{sfu_op} r2, r5",
                    *nops(delta - 1),
                    "addxy r6, r2, r0",
                ]
                regs0 = run_probe_regs(h, 6, body0, extra_dpc={8: 0.75})
                res_d0.append((delta, regs0[6]))

                # Check r3 (rD+1) via addxy r7, r3, r0
                body1 = [
                    "ld r5, [a008]@0",
                    *nops(4),
                    f"{sfu_op} r2, r5",
                    *nops(delta - 1),
                    "addxy r7, r3, r0",
                ]
                regs1 = run_probe_regs(h, 6, body1, extra_dpc={8: 0.75})
                res_d1.append((delta, regs1[7]))

            s0, s1 = res_d0[-1][1], res_d1[-1][1]
            md0 = first_ready_delta(res_d0, s0)
            md1 = first_ready_delta(res_d1, s1) if abs(s1 - 9.0) > 1e-4 else None
            print(
                f"  {sfu_op:10s} rD  : min_delta={md0} (settled={s0:.5g}) vals={[(d, round(v, 4)) for d, v in res_d0]}"
            )
            if md1 is not None:
                print(
                    f"  {sfu_op:10s} rD+1: min_delta={md1} (settled={s1:.5g}) vals={[(d, round(v, 4)) for d, v in res_d1]}"
                )

        # Back-to-back SFU throughput on DSP6: two `recipseed` ops at delta=1, 2, 3
        print("  Back-to-back SFU (`recipseed r2, r0` -> `recipseed r4, r1`):")
        for delta in (1, 2, 3):
            body = ["recipseed r2, r0", *nops(delta - 1), "recipseed r4, r1"]
            regs = run_probe_regs(h, 6, body)
            print(f"    delta={delta}: r2={regs[2]:.5g}, r4={regs[4]:.5g}")

    finally:
        h.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
