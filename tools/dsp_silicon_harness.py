#!/usr/bin/env python3
"""Compiler-agnostic Multi-DSP On-Silicon Test Harness (DSP0..DSP6, up to 32,768 halfwords).

Deploys full-size BMC DSP microcode binaries (up to 64 KiB = 32,768 halfwords,
covering Segment 3's 19,523 halfwords on DSP6) onto ANY of the 7 BMC DSP cores
(`chan 0..=6`: DSP0..DSP5 + DSP6/DSPM) via the `dspload` / `dsprun` USB-CDC
console commands, steps exact 44.1 kHz sample counts, and compares outputs
bit-for-bit on real MC-101 silicon.

Accepted program sources (compiler-agnostic):
  - `stock:<seg_id>`      Vendor segment from `sdram1.bin` + `programs.json`
  - `<path>.asm.json`     JSON with `"words": [u16, ...]` (e.g. `emit_asm.py`)
  - `<path>.s` / `.asm`   BMC assembly source (assembled via `asm.py`)
  - `<path>.bin`          Raw big-endian 16-bit halfword binary
  - `<path>.hex`          Whitespace-separated 16-bit hex halfwords

Examples:
  # Verify all 7 DSP cores (DSP0..DSP6) + full Segment 3 (19,523 hw) load on DSP6:
  python3 tools/dsp_silicon_harness.py selftest

  # Load and step stock Segment 3 on DSP6 for 4 samples:
  python3 tools/dsp_silicon_harness.py run --dsp 6 --prog stock:3 --samples 4

  # Bit-exact silicon A/B comparison on DSP5 (stock seg 1458 vs compiled binary):
  python3 tools/dsp_silicon_harness.py compare --dsp 5 \\
      --prog-a stock:1458 \\
      --prog-b ../roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k1458_fx.asm.json \\
      --in-cells 2008,2009 --out-cells 200a,200b --samples 16
"""

from __future__ import annotations

import argparse
import glob
import json
import math
import os
import struct
import sys
import time
import zlib
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import serial

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
REPO = ROOT.parent
RPR_ASM = REPO / "roland-plugout-reveng" / "asm"
PROGRAMS_JSON = ROOT / "dsp-model" / "kernels" / "programs.json"
SDRAM1_BIN = (
    REPO
    / "mc-101-re"
    / "vendor"
    / "mc101_sys_v182"
    / "extracts"
    / "RPG69_C1A"
    / "sdram1.bin"
)

FRAME_END = 0xFFFF_FFFF
FRAME_MAX = 4096
MAX_SEG_HALFWORDS = 0x8000  # 32,768 halfwords = 64 KiB


@dataclass(frozen=True)
class DspHwMap:
    chan: int
    ctl_base: int
    ctl_run: int
    prg_base: int
    dt0_ieee: int
    dt0_raw: int
    dt1_ieee: int
    dt1_raw: int
    dpc_ieee: int
    dpc_raw: int


DSP_HW_MAPS: tuple[DspHwMap, ...] = (
    DspHwMap(0, 0x4110_4000, 0x4110_4310, 0x4146_0000, 0x4140_0000, 0x4140_4000, 0x4141_0000, 0x4141_4000, 0x4111_4000, 0x4111_6000),
    DspHwMap(1, 0x4110_5000, 0x4110_5310, 0x4156_0000, 0x4150_0000, 0x4150_4000, 0x4151_0000, 0x4151_4000, 0x4111_8000, 0x4111_A000),
    DspHwMap(2, 0x4110_6000, 0x4110_6310, 0x4166_0000, 0x4160_0000, 0x4160_4000, 0x4161_0000, 0x4161_4000, 0x4111_C000, 0x4111_E000),
    DspHwMap(3, 0x4110_7000, 0x4110_7310, 0x4176_0000, 0x4170_0000, 0x4170_4000, 0x4171_0000, 0x4171_4000, 0x4112_0000, 0x4112_2000),
    DspHwMap(4, 0x4110_8000, 0x4110_8310, 0x4186_0000, 0x4180_0000, 0x4180_4000, 0x4181_0000, 0x4181_4000, 0x4112_4000, 0x4112_6000),
    DspHwMap(5, 0x4110_9000, 0x4110_9310, 0x4196_0000, 0x4190_0000, 0x4190_4000, 0x4191_0000, 0x4191_4000, 0x4112_8000, 0x4112_A000),
    DspHwMap(6, 0x4110_2000, 0x4110_2310, 0x4126_0000, 0x4120_0000, 0x4120_4000, 0x4121_0000, 0x4121_4000, 0x4111_0000, 0x4111_2000),
)

# Per-DSP Bank-6 ENV parameter RAM base (16-byte stride per cell: +0 cur IEEE, +8 ctl, +C target IEEE).
ENV_BASES: dict[int, int] = {
    0: 0x414A_0000,
    1: 0x415A_0000,
    2: 0x416A_0000,
    3: 0x417A_0000,
    4: 0x418A_0000,
    5: 0x419A_0000,
}


def write_bank6_cell(h: Mc101Harness, chan: int, cell_ref: int, val_f32: float) -> None:
    """Write a static (non-ramped) IEEE-754 value into Bank-6 (`C000..CFFF`) ENV RAM."""
    if chan not in ENV_BASES:
        raise ValueError(f"DSP{chan} has no Bank-6 ENV RAM base")
    off = cell_ref & 0x3FF
    base = ENV_BASES[chan] + off * 16
    bits = f32_to_u32(val_f32)
    # Halt any active hardware envelope ramp first (`+0x8 = 0`), then set cur/target static.
    h.poke(base + 0x8, 0)
    h.poke(base + 0xC, bits)
    h.poke(base + 0x0, bits)


def extract_bank6_cells(words: list[int]) -> list[int]:
    """Disassemble `words` via `disasm.py` and return sorted unique Bank-6 (`C000..CFFF`) refs."""
    import re

    sys.path.insert(0, str(RPR_ASM))
    import disasm
    import isa as dsp_isa

    table = dsp_isa.Table.load(quarantine="off")
    listing, _ = disasm.program(words, table, "probe")
    cells = {int(m.group(1), 16) for m in re.finditer(r"\[(c[0-9a-f]{3})\]", listing, re.I)}
    return sorted(cells)


def extract_dt_cells(words: list[int]) -> list[int]:
    """Disassemble `words` and return sorted unique Bank-0/1 (`0000..3FFF`) refs for zeroing."""
    import re

    sys.path.insert(0, str(RPR_ASM))
    import disasm
    import isa as dsp_isa

    table = dsp_isa.Table.load(quarantine="off")
    listing, _ = disasm.program(words, table, "probe")
    cells = {int(m.group(1), 16) for m in re.finditer(r"\[([0-3][0-9a-f]{3})\]", listing, re.I)}
    return sorted(cells)


def extract_bank3_cells(words: list[int]) -> list[int]:
    """Disassemble `words` and return sorted unique Bank-3 (`6000..60BF`) IOMD refs.

    The ring-defuse mirrors live in spare IOMD0 slots (`RING_MIRROR_BASE`); a
    program that itself touches those slots must not have its reads mirrored.
    """
    import re

    sys.path.insert(0, str(RPR_ASM))
    import disasm
    import isa as dsp_isa

    table = dsp_isa.Table.load(quarantine="off")
    listing, _ = disasm.program(words, table, "probe")
    cells = {int(m.group(1), 16) for m in re.finditer(r"\[(6[0-9a-f]{3})\]", listing, re.I)}
    return sorted(cells)


def extract_delay_cells(words: list[int]) -> list[int]:
    """Disassemble `words` and return sorted unique Bank-2 (`4000..5FFF`) delay-window refs.

    Bank 2 has no ARM mirror (`cell_arm_addr` rejects it), so its power-on /
    previous-run residue can only be cleared by running a store program on the
    DSP itself, exactly like the Bank-0 clear in `zero_dt_cells_on_dsp`.
    """
    import re

    sys.path.insert(0, str(RPR_ASM))
    import disasm
    import isa as dsp_isa

    table = dsp_isa.Table.load(quarantine="off")
    listing, _ = disasm.program(words, table, "probe")
    cells = {int(m.group(1), 16) for m in re.finditer(r"\[(4[0-9a-f]{3})\]", listing, re.I)}
    return sorted(cells)


# The delay window auto-advances by one word per 44.1 kHz tick, so the clear
# must cover every window offset the segment can ever address, not just the
# literal `4nnn` refs it names: clearing the whole low page absorbs the shift.
DELAY_CLEAR_CELLS = 0x200  # 4000..41FF (512 words = 256 store bundles)


def extract_poked_slots(words: list[int]) -> list[dict[str, int]]:
    """Program-order list of the ARM-poked immediate slots of a program image.

    A vendor segment ships its live coefficients as 32-bit immediates that are
    ZERO in ROM and that ARM patches in PRG RAM at runtime (`poked32`).
    `disasm.ImmStream` is instrumented so every immediate read reports its byte
    offset in the instruction's slot array; the byte maps to a program halfword
    through the same `layout.py` rule the disassembler, `asm.py` and
    `emit_asm.py` all share (`emit_asm.py:152` uses `1 + prefix_len + byte//2`).
    Slots are returned in program order, which is the order a faithful port
    declares its `poked32`s in.
    """
    sys.path.insert(0, str(RPR_ASM))
    import disasm
    import isa as dsp_isa
    import layout as layout_rules

    table = dsp_isa.Table.load(quarantine="off")
    real_stream = disasm.ImmStream
    reads: list[list[tuple[int, int]]] = []

    class SpyStream(real_stream):
        def __init__(self, words_, refs=()):
            self.spy = []
            super().__init__(words_, refs)
            reads.append(self.spy)

        def take(self, at_bit, n):
            v = super().take(at_bit, n)
            self.spy.append((at_bit, n, v))
            return v

    disasm.ImmStream = SpyStream
    out: list[dict[str, int]] = []
    try:
        i = 0
        while i < len(words):
            n = words[i] & 0x1F
            if words[i] == 0x001F or n == 0 or i + n > len(words):
                i += 1
                continue
            ins = words[i:i + n]
            cdef = table.classes.get(ins[0] >> 5)
            prefix = layout_rules.prefix_length(cdef.layout) if cdef else n - 1
            del reads[:]
            disasm.disassemble_insn(table, ins)
            for spy in reads:
                for (at_bit, nbits, val) in spy:
                    if val != 0 or at_bit is None:
                        continue  # a real ROM literal, not an ARM-poked slot
                    hw = i + 1 + prefix + (at_bit // 16)
                    out.append({"abs_hw": hw, "width_bits": nbits})
            i += n
    finally:
        disasm.ImmStream = real_stream
    out.sort(key=lambda s: s["abs_hw"])
    return out


def extract_poked_relocs(spec: str) -> list[dict[str, int]]:
    """The candidate side's poked slots, from an `emit_asm.py` `.asm.json`.

    Returned in `poked_id` order = the order the kernel DECLARES its `poked32`s,
    which is the order a faithful port mirrors the stock segment's poked slots
    in (stock's slots appear in program order: input matrix, pre-filter
    sections, allpass stages, tank branches, output stage). The scheduler moves
    the immediates around, so ordering the candidate by `prg_word_offset` would
    NOT line up with the stock side.
    """
    doc = json.loads(Path(spec).read_text(encoding="utf-8"))
    relocs = doc.get("poked_relocations")
    if not relocs:
        raise ValueError(f"{spec}: no poked_relocations table to seed")
    out = [
        {"abs_hw": int(r["prg_word_offset"]), "width_bits": int(r["width_bits"]),
         "poked_id": int(r.get("poked_id", 0)), "name": str(r.get("name", ""))}
        for r in relocs
    ]
    out.sort(key=lambda s: s["poked_id"])
    return out


def patch_poked_slots(
    table, words: list[int], slots: list[dict[str, int]], values: list[float]
) -> list[int]:
    """Write RAW values into a program image's poked immediate slots.

    Offsets are program halfword indices, so the patch happens BEFORE
    `wrap_for_standalone` prepends its preamble, and `dspload`/`dspcapture`
    stages the patched image straight into PRG RAM (no live PRG poking).
    """
    if len(slots) != len(values):
        raise ValueError(f"{len(slots)} poked slots vs {len(values)} seed values")
    out = list(words)
    for slot, val in zip(slots, values):
        nwords = slot["width_bits"] // 16
        if slot["width_bits"] not in (16, 32):
            raise ValueError(f"poked slot width {slot['width_bits']} unsupported")
        raw = table.raw_encode(val)
        for q in range(nwords):  # big-endian halfwords, high word first
            out[slot["abs_hw"] + q] = (raw >> (16 * (nwords - 1 - q))) & 0xFFFF
    return out


# Deterministic non-zero RAW-grid values (all exact multiples of 1/16, so they
# encode bit-exactly in the BMC RAW format). Distinct per index: a swapped
# lane/pair pairing in a port shows up as a coefficient mismatch, not a match.
POKED_SEED_VALUES = (0.125, 0.1875, 0.25, 0.3125, 0.375, 0.4375, 0.5)


def clear_idm_hardware(h: Mc101Harness, words: int = 0x2_0000, timeout_s: float = 2.0) -> None:
    """Zero `words` of internal delay memory (`IDM`) via the BMC hardware fill port.

    Uses the verified `audio_poc.rs` sequence (`0x4110_0040 = 0`, `0x4110_0044 = 0xC000_0000 | words`),
    polling bit 31 until clear. Clears `0x20000` (128K) words in ~10 ms so back-to-back
    `--load-dram-io` runs start from exact zero delay state.
    """
    deadline = time.time() + timeout_s
    while h.peek(0x4110_0044, 1)[0] & 0x8000_0000:
        if time.time() > deadline:
            raise TimeoutError("IDM clear port busy timeout (pre)")
        time.sleep(0.002)
    h.poke(0x4110_0040, 0)
    h.poke(0x4110_0044, 0xC000_0000 | (words & 0x00FF_FFFF))
    while h.peek(0x4110_0044, 1)[0] & 0x8000_0000:
        if time.time() > deadline:
            raise TimeoutError("IDM clear port busy timeout (post)")
        time.sleep(0.002)


def zero_dt_cells_on_dsp(
    h: Mc101Harness, chan: int, cells: list[int], delay_cells: list[int] | None = None,
    mirror_cells: list[int] | None = None,
) -> None:
    """Zero `r0..r7`, all 2048 Bank-0 (`DT0`) AND all 2048 Bank-1 (`DT1`) ring-buffer slots,
    referenced Bank-1 cells, and (when the segment uses them) the Bank-2 (`4nnn`) delay
    window and the ring-defuse IOMD mirror cells (one `st` each; Bank 3 takes
    <=1 store per cycle — a 2-store bundle to Bank 3 drops BOTH stores, probe
    `probe_ring_defuse_iomd.py` P5i, DSP5 2026-12-17).

    Bank 0 and Bank 1 (`DTn0` / `DTn1`) are hardware 2048-word circular delay lines that shift
    by 1 every 44.1 kHz tick even while the DSP is halted; clearing all 2048 slots of each in a
    1024-cycle frame guarantees `t = 0` always sees exact zeros regardless of inter-command tick
    latency. Clearing only the cells a program *names* is not enough: the per-tick shift walks
    residue from an un-named offset into a named one, and the A and B runs of a `compare` then
    start from different state (live evidence: the same seg-1458 `compare` command reported a
    `0x03AC` A=0 / B=0.75 divergence on one invocation and 0 mismatches on the next).
    The Bank-2 delay window shifts the same way, so it is cleared with
    `st` bundles run on the DSP itself (2 writes/bank/cycle is the hardware limit); the whole
    low page is cleared so the window shift cannot walk a run onto un-cleared residue.
    """
    hw = DSP_HW_MAPS[chan]
    prog = [
        0x0C03, 0x0FE0, 0xA000,
        0x0C03, 0x1FE0, 0xA000,
        0x0C03, 0x2FE0, 0xA000,
        0x0C03, 0x3FE0, 0xA000,
        0x0C03, 0x4FE0, 0xA000,
        0x0C03, 0x5FE0, 0xA000,
        0x0C03, 0x6FE0, 0xA000,
        0x0C03, 0x7FE0, 0xA000,
        0x0001, 0x0001,
    ]
    # 1024 bundles of `st r0, [2*i]@0 | st r1, [2*i+1]@1` (2 writes/bank/cycle = hardware limit).
    for addr in range(0, 2048, 2):
        prog += [0x1E05, 0x8FE0, 0x9FE2, addr, addr + 1]
    # Same for Bank 1 (`DTn1`, ISA 2000..27FF): the whole ring, not just the named cells.
    for addr in range(0x2000, 0x2000 + 2048, 2):
        prog += [0x1E05, 0x8FE0, 0x9FE2, addr, addr + 1]
    if delay_cells:
        clear_idm_hardware(h)
        for addr in range(0x4000, 0x4000 + DELAY_CLEAR_CELLS, 2):
            prog += [0x1E05, 0x8FE0, 0x9FE2, addr, addr + 1]
    for cell in cells:
        if (cell >> 13) == 1:
            prog += [0x0C03, 0x8FE0, cell]
    for cell in mirror_cells or []:
        prog += [0x0C03, 0x8FE0, cell]  # single st: Bank 3 write port is 1/cycle
    h.poke(hw.dpc_ieee + 0, 0)
    h.dspload(chan, prog, zero_dt=False)
    # ~2,300 store bundles = ~3 x 1024-cycle frames, so run 4 frames to guarantee full coverage.
    h.dsprun(chan, 4)


def wrap_for_standalone(words: list[int], in_cells: list[int], strip_slot_gate: bool = True) -> list[int]:
    """
    Prepare a segment for standalone execution on silicon:
    1. Strip `0a02 ff71` / `0a02 ff70` slot-scheduler bookends (which gate off standalone runs).
    2. Prepend a tiny `DPC[0..k] -> in_cells[0..k]` copy preamble so the host can inject
       per-sample inputs via ARM-writable `DPC` into `DT0`/`DT1` (which are ARM read-only).
    """
    body = list(words)
    if strip_slot_gate:
        if body[:2] == [0x0A02, 0xFF71]:
            body = body[2:]
        if body[-2:] == [0x0A02, 0xFF70]:
            body = body[:-2]
        # Only strip trailing slot-scheduler `0b02 00f8` + NOPs on single-section images;
        # multi-section images with `0x001F` barriers end with an outlined subroutine's
        # `ret` (`0b02 00f8`) + 1-bundle delay slot (`0001`) which must stay intact!
        has_barrier = 0x001F in body
        if not has_barrier:
            if body[-2:] == [0x0B02, 0x00F8]:
                body = body[:-2]
            while body and body[-1] == 0x0001:
                body.pop()
    if not in_cells:
        return body
    if len(in_cells) > 8:
        raise ValueError(f"at most 8 per-sample in_cells supported (got {len(in_cells)})")
    pre: list[int] = []
    for i in range(len(in_cells)):
        pre += [0x0C03, (i << 12) | 0x0FE0, 0xA000 + i]
    pre += [0x0001, 0x0001]
    for i, cell in enumerate(in_cells):
        pre += [0x0C03, ((8 + i) << 12) | 0x0FE0, cell]
    pre += [0x0001, 0x0001]
    return pre + body


# --- Ring-defuse-to-mirror (opt-in, `compare --defuse-ring`; laws 13/18) -----
# Bank-0/1 (DT ring) cells auto-shift +1 slot per 44.1 kHz tick (law 5), so an
# absolute ARM read of a ring slot sees a rotating phase and stock-vs-stock
# jitters (seg 1458: 1-4 mismatches/run on 0x0352/0360/036E). Defuse: append a
# snapshot epilogue that runs INSIDE every frame, reading each probed ring cell
# (program phase is frame-locked, so a ring `ld` at fixed program phase is
# deterministic) and storing it into a static, ARM-readable IOMD0 slot (Bank 3,
# not a ring). The ARM side then reads the mirror, not the ring.
#
# Frame phase is the whole law (probe `tools/probe_ring_defuse_iomd.py` P6i/P7i,
# DSP5 2026-12-17): a cell written MID-frame races the capture loop's read
# window (occupancy ~630/710/960 cycles -> cross-run divergence), while a
# snapshot store landing at ~870 cycles (>= ~850, in-frame) is read with a
# fixed 1-frame lag, bit-identical across 3/3 runs — the same phase that makes
# the vendor frame-tail outlet stores (`0x200A/200B`) reproducible. So the
# epilogue is NOP-padded to land at frame end. Bank 3 takes <=1 store/cycle
# (P5i: a 2-store bundle to IOMD drops BOTH stores), so each snapshot is its
# own 3-halfword `st`.
# Static DT1 (Bank 1) mirror slots (`0x2700..0x271F`): unlike Bank 3 (`IOMD0`,
# which exhibits a -2/+2 frame hardware ping-pong beat across 64-frame captures),
# Bank 1 (`DT1`) does NOT shift per tick on DSP5 and gives 0 skips across 3/3
# 64-frame captures at `pad >= 600` (measured 2026-12-21).
# Static DT1 cell used by `compare --frame-tag` as an independent harness-only
# frame-index tag channel (never passes through the segment under test).
FRAME_TAG_CELL = 0x27FF
FRAME_TAG_DENOM = 1024

RING_MIRROR_BASE = 0x2700
RING_MIRROR_SLOTS = 0x20
DEFUSE_TARGET_CYCLES = 500  # snapshot lands at ~11 us, safely before DspCapture's 3000-tick (~16.3 us) read
DEFUSE_WARMUP_FRAMES = 4  # arm transient (frames 0..3) can lag one frame per run
FRAME_CYCLES = 1024


def count_image_cycles(words: list[int]) -> int:
    """Instruction (bundle) count of an image: every bundle retires in 1 cycle."""
    cycles, i = 0, 0
    while i < len(words):
        n = words[i] & 0x1F
        if n == 0:
            i += 1  # unparseable word: count as one nop cycle
            continue
        i += n
        cycles += 1
    return cycles


def build_ring_defuse_epilogue(mirrors: dict[int, int]) -> list[int]:
    """`ld rX,[ring] ; st rX,[mirror]` pairs, one store per cycle (Bank-3 port law)."""
    sys.path.insert(0, str(RPR_ASM))
    import asm as dsp_asm
    import isa as dsp_isa

    lines = []
    for i, (cell, mirror) in enumerate(sorted(mirrors.items())):
        reg = i % 8
        lines.append(f"ld r{reg}, [{cell:04x}]")
        lines.append(f"st r{reg}, [{mirror:04x}]")
    res = dsp_asm.Assembler(dsp_isa.Table.load(quarantine="off")).assemble("\n".join(lines))
    if not res.ok:
        raise RuntimeError(f"defuse epilogue assembly failed: {res.errors}")
    return res.words


def append_ring_defuse(wrapped: list[int], mirrors: dict[int, int]) -> list[int]:
    """NOP-pad the image so the snapshot epilogue lands at frame end (~870 cycles)."""
    epi = build_ring_defuse_epilogue(mirrors)
    pad = max(0, DEFUSE_TARGET_CYCLES - count_image_cycles(wrapped) - count_image_cycles(epi))
    out = wrapped + [0x0001] * pad + epi
    total = count_image_cycles(out)
    if total > FRAME_CYCLES:
        raise ValueError(
            f"defused image is {total} cycles > {FRAME_CYCLES}/frame: the segment "
            f"cannot complete a frame, ring-defuse is not applicable"
        )
    return out


def remap_bank2_to_bank0(
    words: list[int], base: int = 0x0100
) -> tuple[list[int], int, int]:
    """Remap Bank-2 (`4nnn`) memory-reference address halfwords to Bank-0 (`base + nnn`).

    Unlike Bank 1 (`DT1`, which does NOT shift per tick on DSP5), Bank 0 (`DT0`) is a
    true 2048-word hardware circular delay line that shifts `+1` every 44.1 kHz sample.
    Only modifies actual memory-reference halfwords parsed via `disasm.py` + `layout.py`
    (never opcode or immediate words). If a bundle exceeds Bank-0's 2R/2W per-cycle cap
    after remapping, excess `st` ops are hoisted to a preceding bundle and excess `ld`
    ops are deferred to a following bundle, preserving pre-bundle snapshot semantics.
    """
    import re

    sys.path.insert(0, str(RPR_ASM))
    import asm as dsp_asm
    import disasm
    import isa as dsp_isa
    import layout as layout_rules

    table = dsp_isa.Table.load(quarantine="off")
    assembler = dsp_asm.Assembler(table)
    existing_b0 = {
        int(m, 16)
        for m in re.findall(r"\[(0[0-7][0-9a-f]{2})\]", disasm.program(words, table, "check")[0], re.I)
    }
    out: list[int] = []
    i = 0
    remapped = 0
    split_bundles = 0
    while i < len(words):
        n = words[i] & 0x1F
        if words[i] == 0x001F or n == 0 or i + n > len(words):
            out.append(words[i])
            i += 1
            continue
        ins = list(words[i : i + n])
        cdef = table.classes.get(ins[0] >> 5)
        prefix = layout_rules.prefix_length(cdef.layout) if cdef else n - 1
        d = disasm.disassemble_insn(table, ins)
        b2_refs = {int(m, 16) for m in re.findall(r"\[(4[0-9a-f]{3})\]", d.text, re.I)}
        if b2_refs:
            for k in range(1 + prefix, n):
                old = ins[k]
                if old in b2_refs:
                    new = base + (old & 0x0FFF)
                    if new in existing_b0:
                        raise ValueError(
                            f"remap_bank2_to_bank0: target 0x{new:04X} collides with existing Bank-0 ref"
                        )
                    ins[k] = new
                    remapped += 1
            d2 = disasm.disassemble_insn(table, ins)
            r0 = [m for m in re.findall(r"ld r\d+, \[([0-9a-f]{4})\]", d2.text, re.I) if int(m, 16) >> 13 == 0]
            w0 = [m for m in re.findall(r"st r\d+, \[([0-9a-f]{4})\]", d2.text, re.I) if int(m, 16) >> 13 == 0]
            if len(r0) > 2 or len(w0) > 2:
                ops = [re.sub(r"@\d+(:\d+)?", "", p.strip()) for p in d2.text.split("|")]
                keep, extra_st, extra_ld = [], [], []
                nr = nw = 0
                for op in ops:
                    m_ld = re.match(r"ld r\d+, \[([0-9a-f]{4})\]$", op, re.I)
                    m_st = re.match(r"st r\d+, \[([0-9a-f]{4})\]$", op, re.I)
                    if m_ld and (int(m_ld.group(1), 16) >> 13) == 0:
                        if nr < 2:
                            keep.append(op)
                            nr += 1
                        else:
                            extra_ld.append(op)
                    elif m_st and (int(m_st.group(1), 16) >> 13) == 0:
                        if nw < 2:
                            keep.append(op)
                            nw += 1
                        else:
                            extra_st.append(op)
                    else:
                        keep.append(op)
                seq = []
                if extra_st:
                    seq.append(" | ".join(extra_st))
                seq.append(" | ".join(keep))
                if extra_ld:
                    seq.append(" | ".join(extra_ld))
                res = assembler.assemble("\n".join(seq))
                if not res.ok:
                    raise ValueError(f"remap_bank2_to_bank0: split failed for {seq}: {res.errors}")
                out.extend(res.words)
                split_bundles += 1
                i += n
                continue
        out.extend(ins)
        i += n
    return out, remapped, split_bundles


def neutralize_cond_gates(words: list[int]) -> tuple[list[int], list[str]]:
    """Replace `cond 0, 15, 8`-gated store bundles with their unconditional equivalents.

    Hardware law (live-verified on DSP5 chan 5 AND DSP4 chan 4, `dspcapture`): a bundle
    whose slot op is the slot-scheduler condition `cond 0, 15, 8` (header class `0x0d`
    with the operand word `00f8`) never becomes true for a segment running standalone on
    one core, and the core SPINS INSIDE THAT BUNDLE: the 44.1 kHz frame never returns to
    PC=0, so every cell of the segment reads back as zero. Bisect evidence: stock seg-1458
    prefixes are live through instruction 145 and dead at instruction 146, which is exactly
    `3d06 00f8 8fe0 200a cfe2 200b` = `cond 0,15,8 | st r0,[200a] | st r4,[200b]`. The
    same bundle in isolation wedges both cores; dropping the `00f8` operand (len 6 -> 5)
    frees the frame, and replacing the bundle with 3-halfword `st` instructions executes
    the stores bit-exactly (probe: `200a` = RAW 0.5, `200b` = RAW 0.25).

    The vendor's audio-output store is that bundle, so a vendor segment's audible output
    can only be observed on silicon once the condition is neutralized. The ported kernel
    stores unconditionally, so an A/B compare normalizes both images the same way. The
    rewrite is length-1:1 per store (`2 + 2k` -> `3k` halfwords) and uses the harness's
    own proven store encoding, so no instruction boundary is shifted in an unaccounted way.
    """
    out: list[int] = []
    notes: list[str] = []
    i = 0
    while i < len(words):
        n = words[i] & 0x1F
        if (
            n >= 4
            and n % 2 == 0
            and ((words[i] >> 8) & 0x0F) == 0x0D
            and i + 1 < len(words)
            and words[i + 1] == 0x00F8
        ):
            # Bundle layout is header, slot operands, then address words:
            # `3d06 | 00f8(cond) 8fe0(st r0) cfe2(st r4) | 200a 200b`.
            k = (n - 2) // 2
            stores, cells = [], []
            for j in range(k):
                operand = words[i + 2 + j]
                if (operand >> 12) < 8:  # not a store operand (data register 8..15)
                    break
                cell = words[i + 2 + k + j]
                stores += [0x0C03, (operand & 0xF000) | 0x0FE0, cell]
                cells.append(f"[{cell:04X}]")
            if stores:
                notes.append(
                    f"hw 0x{i:04X}: `cond 0,15,8` bundle ({n} hw) -> unconditional st "
                    + ", ".join(cells)
                )
                out += stores
                i += n
                continue
        # `cond 0,10,0 | cond 0,10,2 | cond 4,1,2` (`00a0 00a2 0812`) wrapping
        # `.slot @0 3d33` delay-ring descriptor requests (e.g. `stock:42` b1404/1418/1468/1477):
        # stalls the standalone core just like `cond 0,15,8`. Neutralizing `00a0` & `0812`
        # to always-pass `00e8` in place preserves bundle length and executes the stores.
        if (
            n in (6, 8, 10)
            and words[i] in (0x3B06, 0x7508, 0xE10A)
            and i + n <= len(words)
            and words[i + 1] == 0x00A0
            and words[i + 2] == 0x00A2
            and words[i + 3] == 0x0812
        ):
            notes.append(
                f"hw 0x{i:04X}: `cond 0,10,0 | 0,10,2 | 4,1,2` bundle ({n} hw) -> always-pass `00e8`"
            )
            out.append(words[i])
            out.extend([0x00E8, 0x00E8, 0x00E8])
            out.extend(words[i + 4 : i + n])
            i += n
            continue
        out.append(words[i])
        i += 1
    return out, notes


def cell_arm_addr(chan: int, cell_ref: int, raw_view: bool = True) -> int:
    """Resolve a 16-bit DSP data cell reference (`bank<<13 | off`) to its ARM MMIO address."""
    hw = DSP_HW_MAPS[chan]
    bank = (cell_ref >> 13) & 7
    off = cell_ref & 0x1FFF
    if bank == 0:
        base = hw.dt0_raw if raw_view else hw.dt0_ieee
        return base + (off & 0x7FF) * 4
    if bank == 1:
        base = hw.dt1_raw if raw_view else hw.dt1_ieee
        return base + (off & 0x7FF) * 4
    if bank == 3:
        # IOMD0..2 (IEEE at 0x4113_C000, SD31 at +0x1000, RAW at +0x2000)
        base = 0x4113_E000 if raw_view else 0x4113_C000
        return base + off * 4
    if bank == 5:
        base = hw.dpc_raw if raw_view else hw.dpc_ieee
        return base + (off & 0x3FF) * 4
    raise ValueError(
        f"cell 0x{cell_ref:04X} (bank {bank}) has no direct ARM mirror in cell_arm_addr"
    )


def f32_to_u32(v: float) -> int:
    return struct.unpack("<I", struct.pack("<f", v))[0]


def u32_to_f32(w: int) -> float:
    return struct.unpack("<f", struct.pack("<I", w))[0]


def raw_to_float(w: int) -> float:
    e = (w >> 29) & 3
    m = w & 0x1FFF_FFFF
    v = m * (2.0 ** (4 * e - 32))
    return -v if (w >> 31) else v


DRAM_IO1_BASE = 0x4144_0000
DRAM_IO_CHAN_STRIDE = 0x10_0000


def load_dram_io_packet(seg_id: int) -> tuple[int, list[tuple[int, int, list[int]]]]:
    """Locate the `mode=1` DRAM-IO table adjacent (`pkt_vma + 8`) to `stock:<seg_id>` in `sdram1.bin`.

    Returns `(chan, entries)` where each entry is `(adrs_byte_off, sz_bytes, u32_words)`.
    Raises `KeyError` if `seg_id` has no matching `mode=1` packet.
    """
    progs = json.loads(PROGRAMS_JSON.read_text(encoding="utf-8"))
    rec = next((p for p in progs if p["id"] == seg_id), None)
    if rec is None:
        raise KeyError(f"segment {seg_id} not found in {PROGRAMS_JSON}")
    raw = SDRAM1_BIN.read_bytes()
    img_off = 0x20
    vma_base = 0x6100_0000
    vma_end = vma_base + len(raw) - img_off
    pkt_vma = rec["pkt_vma"] + 8
    off = img_off + (pkt_vma - vma_base)
    if off < img_off or off + 8 > len(raw):
        raise KeyError(f"segment {seg_id}: no adjacent mode=1 DRAM-IO packet at 0x{pkt_vma:08X}")
    w0, p_ents = struct.unpack_from("<2I", raw, off)
    mode, chan, cnt = w0 & 0xFF, (w0 >> 8) & 0xFF, (w0 >> 16) & 0xFFFF
    if mode != 1 or chan > 6 or not (1 <= cnt <= 256) or not (vma_base <= p_ents < vma_end) or (p_ents & 3):
        raise KeyError(f"segment {seg_id}: no valid mode=1 DRAM-IO packet at 0x{pkt_vma:08X}")
    eoff = img_off + (p_ents - vma_base)
    entries: list[tuple[int, int, list[int]]] = []
    for i in range(cnt):
        adrs, sz, maxsz, data = struct.unpack_from("<4I", raw, eoff + 16 * i)
        if not (vma_base <= data < vma_end) or sz == 0 or sz > maxsz or (sz & 7) or (adrs & 7):
            raise KeyError(f"segment {seg_id}: invalid DRAM-IO descriptor entry {i}")
        doff = img_off + (data - vma_base)
        u32s = list(struct.unpack_from(f"<{sz // 4}I", raw, doff))
        entries.append((adrs, sz, u32s))
    return chan, entries


def write_dram_io_table(
    h: Mc101Harness, chan: int, entries: list[tuple[int, int, list[int]]]
) -> int:
    """Write `mode=1` DRAM-IO descriptor entries into `DRAM_IO1` (`0x4144_0000 + chan*0x10_0000`)."""
    if chan >= 6:
        raise ValueError(f"DSP{chan} has no DRAM_IO1 window (only DSP0..DSP5)")
    base = DRAM_IO1_BASE + chan * DRAM_IO_CHAN_STRIDE
    total_u32 = 0
    for adrs, _sz, u32s in entries:
        for i, w in enumerate(u32s):
            h.poke(base + adrs + i * 4, w)
        # Terminate table with a zero descriptor pair so stale entries cannot alias.
        end_addr = base + adrs + len(u32s) * 4
        h.poke(end_addr, 0)
        h.poke(end_addr + 4, 0)
        total_u32 += len(u32s)
    if entries and entries[0][2]:
        rb = h.peek(base + entries[0][0], 1)[0]
        if rb != entries[0][2][0]:
            raise RuntimeError(
                f"DRAM_IO1 readback mismatch at 0x{base + entries[0][0]:08X}: "
                f"got 0x{rb:08X}, want 0x{entries[0][2][0]:08X}"
            )
    return total_u32


def load_stock_segment(seg_id: int) -> tuple[list[int], int]:
    """Extract a stock vendor DSP segment's 16-bit halfwords and native DSP channel."""
    progs = json.loads(PROGRAMS_JSON.read_text(encoding="utf-8"))
    rec = next((p for p in progs if p["id"] == seg_id), None)
    if rec is None:
        raise KeyError(f"segment {seg_id} not found in {PROGRAMS_JSON}")
    raw = SDRAM1_BIN.read_bytes()
    # Same offset convention as gen_prog_golden.py: sdram1.bin starts at VMA 0x6100_0000 - 0x20.
    img_hdr = 0x20
    vma_base = 0x6100_0000
    byte_off = img_hdr + (rec["start"] - vma_base)
    n_hw = rec["words"]
    n_u32 = (n_hw + 1) // 2
    words: list[int] = []
    for i in range(n_u32):
        w32 = struct.unpack_from("<I", raw, byte_off + i * 4)[0]
        words.append((w32 >> 16) & 0xFFFF)
        if len(words) < n_hw:
            words.append(w32 & 0xFFFF)
    return words, int(rec["chan"])


def load_program(spec: str) -> tuple[list[int], int | None]:
    """Load halfwords from `stock:<id>`, `.asm.json`, `.s`/`.asm`, `.bin`, or `.hex`."""
    if spec.startswith("stock:"):
        seg_id = int(spec.split(":", 1)[1])
        return load_stock_segment(seg_id)

    p = Path(spec)
    if not p.exists():
        raise FileNotFoundError(f"program file not found: {p}")

    if p.name.endswith(".json"):
        doc = json.loads(p.read_text(encoding="utf-8"))
        words = [int(w) & 0xFFFF for w in doc["words"]]
        return words, doc.get("chan")

    if p.suffix in (".s", ".asm"):
        sys.path.insert(0, str(RPR_ASM))
        import asm as dsp_asm
        import isa as dsp_isa

        table = dsp_isa.Table.load(quarantine="off")
        res = dsp_asm.Assembler(table, allow_inferred=True).assemble(
            p.read_text(encoding="utf-8")
        )
        if not res.ok:
            raise RuntimeError(f"asm.py failed for {p}: {res.errors}")
        return [int(w) & 0xFFFF for w in res.words], None

    if p.suffix == ".bin":
        data = p.read_bytes()
        if len(data) & 1:
            raise ValueError(f"{p}: odd byte length {len(data)}")
        return list(struct.unpack(f">{len(data) // 2}H", data)), None

    # Default: whitespace-separated hex halfwords
    toks = p.read_text(encoding="utf-8").split()
    return [int(t, 16) & 0xFFFF for t in toks], None


def words_to_be_bytes(words: list[int]) -> bytes:
    return struct.pack(f">{len(words)}H", *(w & 0xFFFF for w in words))


class Mc101Harness:
    """Host client for MC-1R1 USB-CDC console (`dspload`, `dsprun`, `peek`, `poke`, `send`)."""

    def __init__(self, port: str = "/dev/ttyACM0", baud: int = 115200, timeout: float = 2.0):
        if not os.path.exists(port):
            # Console-bridge renumber law (observed Session 6: after a
            # reboot the CDC interface re-enumerated ACM0 -> ACM1):
            # fall back to the first present ACM device.
            cands = sorted(glob.glob("/dev/ttyACM*"))
            if cands:
                port = cands[0]
        self.ser = serial.Serial(port, baud, timeout=timeout)
        self.ser.write(b"\r\n")
        time.sleep(0.08)
        self.ser.reset_input_buffer()

    def close(self) -> None:
        self.ser.close()

    def _readline(self, deadline: float) -> str:
        while time.time() < deadline:
            raw = self.ser.readline()
            if raw:
                line = raw.decode(errors="replace").strip()
                if line:
                    return line
        raise TimeoutError("serial readline timed out")

    def cmd(self, line: str, expect_prefix: str | None = None, timeout: float = 2.0) -> str:
        self.ser.reset_input_buffer()
        self.ser.write((line + "\r\n").encode())
        deadline = time.time() + timeout
        while time.time() < deadline:
            resp = self._readline(deadline)
            if resp.startswith("ERR"):
                raise RuntimeError(f"device error for `{line}`: {resp}")
            if expect_prefix is None or resp.startswith(expect_prefix):
                return resp
        raise TimeoutError(f"timeout waiting for `{expect_prefix}` on `{line}`")

    def ver(self) -> str:
        return self.cmd("ver", "MC1R1")

    def poke(self, addr: int, val: int) -> int:
        resp = self.cmd(f"poke {addr:08x} {val:08x}", f"{addr:08X}<=")
        # Format: `ADDR<=VAL read RB`
        parts = resp.split()
        return int(parts[-1], 16)

    def peek(self, addr: int, words: int = 1) -> list[int]:
        self.ser.reset_input_buffer()
        self.ser.write(f"peek {addr:08x} {words}\r\n".encode())
        out: list[int] = []
        deadline = time.time() + max(2.0, words * 0.02)
        while len(out) < words:
            line = self._readline(deadline)
            if line.startswith("ERR"):
                raise RuntimeError(f"peek error: {line}")
            if "=" in line:
                _, val_s = line.split("=", 1)
                out.append(int(val_s.strip(), 16))
        return out

    def _stream_frames(self, payload: bytes, timeout: float = 10.0) -> None:
        """Stream `payload` using MC-1R1's 8-byte `(offset_le, len_le)` frame protocol."""
        total = len(payload)
        off = 0
        while off < total:
            chunk = payload[off : off + FRAME_MAX]
            hdr = struct.pack("<II", off, len(chunk))
            self.ser.write(hdr + chunk)
            off += len(chunk)
        self.ser.write(struct.pack("<II", 0, FRAME_END))
        self.ser.flush()

    def dspload(
        self, chan: int, words: list[int], zero_dt: bool = True, stage_only: bool = False,
        word_off: int = 0,
    ) -> dict[str, Any]:
        """Load microcode. `word_off` (vendor slot HALFWORD address, e.g. 0x4020)
        selects the Phase-2 slot-offset task load: writes only the image words
        (readback-verified), leaves word 0 / chan maps / rest of slot untouched."""
        if not (0 <= chan <= 6):
            raise ValueError(f"invalid DSP chan {chan} (expected 0..6)")
        if not (1 <= len(words) <= MAX_SEG_HALFWORDS):
            raise ValueError(f"program length {len(words)} out of 1..{MAX_SEG_HALFWORDS}")
        payload = words_to_be_bytes(words)
        crc = zlib.crc32(payload) & 0xFFFF_FFFF
        mode_tok = " stage" if stage_only else (" zero" if zero_dt else "")
        if word_off:
            mode_tok += f" @{word_off:04X}"
        cmd_str = f"dspload {chan} {len(payload)} {crc:08X}{mode_tok}"
        self.ser.reset_input_buffer()
        self.ser.write((cmd_str + "\r\n").encode())
        deadline = time.time() + 5.0
        ready = self._readline(deadline)
        if not ready.startswith("DATA 0"):
            raise RuntimeError(f"dspload handshake failed: {ready}")
        t0 = time.time()
        self._stream_frames(payload)
        resp = self._readline(time.time() + 5.0)
        if not resp.startswith("OK dspload"):
            raise RuntimeError(f"dspload failed: {resp}")
        return {"resp": resp, "words": len(words), "bytes": len(payload), "elapsed_s": time.time() - t0}

    def dspcapture(
        self,
        chan: int,
        prog_words: int,
        out_addrs: list[int],
        in_stream_ieee: list[list[int]],
    ) -> list[list[int]]:
        """Execute a continuous real-time 44.1 kHz multi-sample capture inside Core 1."""
        samples = len(in_stream_ieee)
        n_in = len(in_stream_ieee[0]) if samples > 0 else 0
        n_out = len(out_addrs)
        parts = [struct.pack("<IIII", samples, n_in, n_out, 0)]
        parts.append(struct.pack(f"<{n_out}I", *out_addrs))
        for row in in_stream_ieee:
            if len(row) != n_in:
                raise ValueError("inconsistent n_in across samples")
            if n_in:
                parts.append(struct.pack(f"<{n_in}I", *row))
        req = b"".join(parts)
        crc = zlib.crc32(req) & 0xFFFF_FFFF
        cmd_str = f"dspcapture {chan} {prog_words} {len(req)} {crc:08X}"
        self.ser.reset_input_buffer()
        self.ser.write((cmd_str + "\r\n").encode())
        ready = self._readline(time.time() + 5.0)
        if not ready.startswith("DATA 0"):
            raise RuntimeError(f"dspcapture handshake failed: {ready}")
        self._stream_frames(req)

        out: list[list[int]] = []
        deadline = time.time() + max(5.0, samples * 0.02)
        while True:
            line = self._readline(deadline)
            if line.startswith("ERR"):
                raise RuntimeError(f"dspcapture failed: {line}")
            if line.startswith("CAP "):
                toks = line.split()[2:]
                out.append([int(x, 16) for x in toks])
            elif line.startswith("OK dspcapture"):
                if "st=0" not in line:
                    raise RuntimeError(f"dspcapture non-zero status: {line}")
                break
        if len(out) != samples:
            raise RuntimeError(f"dspcapture expected {samples} rows, got {len(out)}")
        return out

    def dsprun(self, chan: int, samples: int, leave_running: bool = False) -> str:
        keep_tok = " keep" if leave_running else ""
        timeout = max(2.0, samples / 20_000.0 + 1.5)
        return self.cmd(f"dsprun {chan} {samples}{keep_tok}", "OK dsprun", timeout=timeout)

    def dspslotctl(self, chan: int, reg_off: int, word: int) -> str:
        """Write the slot scheduler's `+0x310` (run/connect) / `+0x318` (task mask)
        THROUGH the engine (Core 1 IPC loop = register owner), validated against the
        vendor gates (SetExeMode 0x0112D9BC / SetDspFlag 0x0112C30A; mode 2 rejected
        on chan 4/5). The engine re-issues its own writes on every command, so an
        external `poke` here is reclaimed within milliseconds (M4 law) — this is the
        only path that HOLDS. `reg_off 0x004` = global sys flag word (chan 6 only,
        DspFlagOrStore 0x0112C2F6: mirrors `g_dwDspFlagWordBA0` then 0x4110_0004).
        Returns the `OK dspslotctl ...` line (`st=4` = gate rejection, `st=0` = written)."""
        if reg_off not in (0x310, 0x318, 0x004):
            raise ValueError(f"reg_off must be 0x310/0x318/0x004, got 0x{reg_off:03X}")
        if reg_off == 0x004 and chan != 6:
            raise ValueError("sys flag word 0x004 is master (chan 6) owned")
        return self.cmd(
            f"dspslotctl {chan} {reg_off:03X} {word:08X}", "OK dspslotctl", timeout=3.0
        )

    def dspscanpin(self, chan: int, reg_off: int, word: int, on: bool = True) -> str:
        """Continuous scan pin (WET-1458 Phase-3, spec s10, `C0Cmd::DspScanPin`):
        while ON, Core 1's 1 ms tick RE-PUBLISHES `ctl_base + reg_off = word`.
        The scan scheduler hardware re-publishes its idle connect state
        (V12-V17 readbacks: `0x310 = 0xF0xx_xxxx` every wave), so a live
        connect/flag/arm must be sustained at frame rate. Same vendor gates
        as `dspslotctl` (`st=4` gate rejection, `st=3` pin table full,
        `st=0` pinned). OFF removes the pin."""
        if reg_off not in (0x310, 0x318, 0x004):
            raise ValueError(f"reg_off must be 0x310/0x318/0x004, got 0x{reg_off:03X}")
        if reg_off == 0x004 and chan != 6:
            raise ValueError("sys flag word 0x004 is master (chan 6) owned")
        return self.cmd(
            f"dspscanpin {chan} {reg_off:03X} {word:08X} {'on' if on else 'off'}",
            "OK dspscanpin",
            timeout=3.0,
        )

    def dspbringup(self, chan: int) -> str:
        """Vendor scan-engine lane bring-up (`FUN_6103293E`, WET_TASKREG_SPEC
        §7): fill lane-config region + secondary block with the vendor
        patterns through the engine (owner side). Returns the
        `OK dspbringup ...` line (`st=0` = written)."""
        return self.cmd(f"dspbringup {chan}", "OK dspbringup", timeout=3.0)

    def send_file(self, remote_path: str, local_path: Path) -> str:
        data = local_path.read_bytes()
        crc = zlib.crc32(data) & 0xFFFF_FFFF
        self.ser.reset_input_buffer()
        self.ser.write(f"send {remote_path} {len(data)} {crc:08X}\r\n".encode())
        ready = self._readline(time.time() + 5.0)
        if not ready.startswith("DATA 0"):
            raise RuntimeError(f"send handshake failed for {remote_path}: {ready}")
        self._stream_frames(data)
        deadline = time.time() + 20.0
        while True:
            line = self._readline(deadline)
            if line.startswith("ERR"):
                raise RuntimeError(f"send failed for {remote_path}: {line}")
            if line.startswith("OK send") or line.startswith("OK saved"):
                return line


def run_selftest(h: Mc101Harness) -> None:
    print("Device:", h.ver())
    # Tiny canary program (12 halfwords):
    #   ld r0, [a000]; ld r1, [a001]; nop; nop; add r0, r0, r1; nop; nop; st r0, [0010]
    # Uses DPC[0]=0.5, DPC[1]=0.25 -> DT0[0x10]=0.75 (IEEE 0x3F400000).
    canary = [
        0x0C03, 0x0FE0, 0xA000,
        0x0C03, 0x1FE0, 0xA001,
        0x0001, 0x0001,
        0x0902, 0x0C01,  # add r0, r0, r1 (Wait: verify with 0902 3C01 -> r3 = r0 + r1)
    ]
    # Use the silicon-verified canary from silicon_recovery.py:
    #   ld r0, [a000]; ld r1, [a001]; nop; nop; 0902 3C01 (r3 = r0 + r1); nop; nop; st r3, [0010]
    canary = [
        0x0C03, 0x0FE0, 0xA000,
        0x0C03, 0x1FE0, 0xA001,
        0x0001, 0x0001,
        0x0902, 0x3C01,
        0x0001, 0x0001,
        0x0C03, 0xBFE0, 0x0010,
    ]
    want_ieee = f32_to_u32(0.75)
    for chan in range(7):
        hw = DSP_HW_MAPS[chan]
        h.dspload(chan, canary, zero_dt=True)
        h.poke(hw.dpc_ieee + 0, f32_to_u32(0.5))
        h.poke(hw.dpc_ieee + 4, f32_to_u32(0.25))
        h.dsprun(chan, 2)
        got_ieee = h.peek(hw.dt0_ieee + 0x10 * 4, 1)[0]
        got_raw = h.peek(hw.dt0_raw + 0x10 * 4, 1)[0]
        ok = got_ieee == want_ieee
        print(
            f"  DSP{chan}: IEEE=0x{got_ieee:08X} ({u32_to_f32(got_ieee):g}) "
            f"RAW=0x{got_raw:08X} ({raw_to_float(got_raw):g}) "
            f"{'PASS' if ok else 'FAIL'}"
        )
        if not ok:
            raise SystemExit(f"selftest failed on DSP{chan}")

    # Full-scale capacity test: load Segment 3 (19,523 halfwords) onto DSP6 and step 4 samples.
    if PROGRAMS_JSON.exists() and SDRAM1_BIN.exists():
        seg3_words, seg3_chan = load_stock_segment(3)
        res = h.dspload(seg3_chan, seg3_words, zero_dt=True)
        run_resp = h.dsprun(seg3_chan, 4)
        print(
            f"  Segment 3 ({len(seg3_words)} hw = {res['bytes']} B) -> DSP{seg3_chan}: "
            f"loaded in {res['elapsed_s']*1000:.1f} ms, {run_resp} PASS"
        )


def capture_run(
    h: Mc101Harness,
    chan: int,
    words: list[int],
    in_cells: list[int],
    out_cells: list[int],
    samples: int,
    seed_cells: dict[int, int],
    in_stream: list[list[int]],
    dt_zero_cells: list[int] | None = None,
    bank6_seeds: dict[int, float] | None = None,
    delay_cells: list[int] | None = None,
    ring_mirrors: dict[int, int] | None = None,
) -> list[list[int]]:
    # 1. Zero r0..r7 + all 2048 DT0 ring-buffer slots + DT1 cells (+ the DT2 delay window
    #    + the ring-defuse IOMD mirror cells when defusing).
    zero_dt_cells_on_dsp(
        h, chan, dt_zero_cells or [], delay_cells,
        sorted(ring_mirrors.values()) if ring_mirrors else None,
    )
    # 2. Seed Bank-6 ENV cells AFTER zero_dt (which may disturb ENV cur).
    if bank6_seeds:
        for cell, val in bank6_seeds.items():
            write_bank6_cell(h, chan, cell, val)
    # 3. Stage wrapped segment into SDRAM WITHOUT touching PRG RAM yet (0 pre-t=0 ticks!).
    wrapped = wrap_for_standalone(words, in_cells, strip_slot_gate=True)
    if ring_mirrors:
        wrapped = append_ring_defuse(wrapped, ring_mirrors)
    h.dspload(chan, wrapped, stage_only=True)
    for cell, raw_val in seed_cells.items():
        h.poke(cell_arm_addr(chan, cell, raw_view=False), f32_to_u32(raw_to_float(raw_val)))
    # 3. Atomically load PRG RAM + capture `samples` consecutive 44.1 kHz frames inside Core 1.
    #    Defused ring cells read their static IOMD mirror instead of the rotating ring slot.
    out_addrs = [
        cell_arm_addr(chan, (ring_mirrors or {}).get(cell, cell), raw_view=True)
        for cell in out_cells
    ]
    in_stream_ieee = [[f32_to_u32(raw_to_float(w)) for w in row] for row in in_stream]
    return h.dspcapture(chan, len(wrapped), out_addrs, in_stream_ieee)


def capture_post_halt(
    h: Mc101Harness,
    chan: int,
    words: list[int],
    in_cells: list[int],
    out_cells: list[int],
    samples: int,
    seed_cells: dict[int, int],
    in_stream: list[list[int]],
    dt_zero_cells: list[int] | None = None,
    bank6_seeds: dict[int, float] | None = None,
    delay_cells: list[int] | None = None,
    ring_mirrors: dict[int, int] | None = None,
) -> list[int]:
    """Run `capture_run` for `samples` frames, then read `out_cells` AFTER the DSP halts.

    For large segments exceeding `DspCapture`'s ~16.3 us (`3000`-tick) mid-frame read
    window (e.g. `stock:42` `sec0`: `15,649` hw / `1,598` bundles), live ARM reads of
    `DT1` contend with DSP execution and return transient `0x0000_0000` words. Waiting
    for `DspCapture` to halt the core and reading the settled `DT1`/`DPC` words afterward
    produces deterministic, bit-exact snapshots (verified reproducible stock-vs-stock).
    """
    dummy = [out_cells[0]] if out_cells else [0x2178]
    capture_run(
        h,
        chan,
        words,
        in_cells,
        dummy,
        samples,
        seed_cells,
        in_stream,
        dt_zero_cells,
        bank6_seeds,
        delay_cells,
        ring_mirrors,
    )
    out: list[int] = []
    for cell in out_cells:
        target = (ring_mirrors or {}).get(cell, cell)
        v = h.peek(cell_arm_addr(chan, target, raw_view=True))
        out.append(v[0] if isinstance(v, list) else v)
    return out


def parse_hex_cells(spec: str) -> list[int]:
    if not spec:
        return []
    return [int(tok.strip(), 16) for tok in spec.split(",") if tok.strip()]


# ---------------------------------------------------------------------------
# fxdrive: FX-segment drive & capture (session-15 aperture laws).
#
# Segment-agnostic energize protocol for effect segments: the host drives a
# waveform into the segment's feed aperture (the dt1 0x110 gate cell under
# the VR05 boot, where the graph FX engine is off and the console CAM poke
# wins the aperture) and simultaneously streams the segment's output-store
# cells (dt0 cells = program-store-land law, bit-transparent RAW). Waveform
# values are IEEE floats: the dt1 CAM aperture stores normal-float bit
# patterns bit-transparently and flushes |x| < ~1e-7 to zero, so every
# driven sample must be FTZ-safe (asserted at build time). The CAM poll
# loop (~20 ms/sample) sets the drive rate: 1.9 ms peeks reach ~250 Hz
# square drive = the lower audio band.
# ---------------------------------------------------------------------------

FX_ARENA_CMD = 0x602C_BFFC
FX_VR05 = 0x5652_3005


def _fx_bits(x: float) -> int:
    return struct.unpack("I", struct.pack("f", x))[0]


def _fx_ftz_ok(bits: int) -> bool:
    """dt1 CAM aperture law: bits are stored transparently only for normal
    IEEE floats with |x| >= ~1e-7 (plus exact zero); everything flushes."""
    if bits == 0:
        return True
    mag = bits & 0x7FFF_FFFF
    return 0x3300_0000 <= mag < 0x7F80_0000


def fx_build_wave(spec: str) -> list[int]:
    """Build one period of a drive waveform as FTZ-safe u32 bit patterns.

    Kinds: dc:V | step:LO,HI[,PRE] | square:HI,LO[,PERIOD] |
    sine:CENTER_BITS,AMP_BITS,PERIOD (hex ints; body-space linear PCM code) |
    impulse:V,ZEROS[,REPS]
    """
    kind, _, rest = spec.partition(":")
    toks = [t for t in rest.split(",") if t.strip()]
    if not toks:
        raise SystemExit(f"fxdrive: wave '{spec}' missing values")
    wave: list[int] = []
    if kind == "dc":
        wave = [_fx_bits(float(toks[0]))]
    elif kind == "step":
        lo, hi = _fx_bits(float(toks[0])), _fx_bits(float(toks[1]))
        pre = int(toks[2]) if len(toks) > 2 else 8
        wave = [lo] * pre + [hi] * pre
    elif kind == "square":
        hi, lo = _fx_bits(float(toks[0])), _fx_bits(float(toks[1]))
        period = int(toks[2]) if len(toks) > 2 else 4
        half = max(1, period // 2)
        wave = [hi] * half + [lo] * (period - half)
    elif kind == "sine":
        center = int(toks[0], 16)
        amp = int(toks[1], 16)
        period = int(toks[2]) if len(toks) > 2 else 40
        for t in range(period):
            wave.append(center + int(round(amp * math.sin(2 * math.pi * t / period))))
    elif kind == "impulse":
        hi = _fx_bits(float(toks[0]))
        zeros = int(toks[1]) if len(toks) > 1 else 32
        reps = int(toks[2]) if len(toks) > 2 else 1
        wave = ([hi] + [0] * zeros) * reps
    else:
        raise SystemExit(f"fxdrive: unknown wave kind '{kind}'")
    for w in wave:
        if not _fx_ftz_ok(w):
            raise SystemExit(
                f"fxdrive: wave sample 0x{w:08X} is not FTZ-safe "
                "(|x| < ~1e-7 flushes at the dt1 aperture; use dc:0 for silence)"
            )
    return wave


def fxdrive_cmd(h: "Mc101Harness", args) -> int:
    """Arm the VR05 feed boot, drive the waveform, capture output streams."""
    port = args.port
    chan = args.dsp
    # Addresses: absolute ARM windows (--in-addr/--out-addrs, e.g. the WET
    # lane 0x4190_0000/0x4191_0000 apertures) override cell_arm_addr cells.
    in_addr = int(args.in_addr, 0) if args.in_addr else cell_arm_addr(
        chan, int(args.in_cell, 16), raw_view=True)
    if args.out_addrs:
        out_addrs = [int(tok, 0) for tok in args.out_addrs.split(",") if tok.strip()]
        out_cells = [(a & 0xFFF) >> 2 for a in out_addrs]
    else:
        out_cells = parse_hex_cells(args.out_cells)
        out_addrs = [cell_arm_addr(chan, c, raw_view=True) for c in out_cells]
    wave = fx_build_wave(args.wave)
    mode = int(args.mode, 0)

    print(f"fxdrive: mode=0x{mode:08X} in=0x{in_addr:08X} "
          f"cells={[f'{c:04X}' for c in out_cells]} wave={args.wave} "
          f"(period {len(wave)} samples)")
    h.poke(FX_ARENA_CMD, mode)
    h.ser.write(b"reboot\r\n")
    h.ser.flush()
    time.sleep(25)
    for attempt in range(8):
        try:
            h = Mc101Harness(port)
            break
        except Exception:
            time.sleep(8)
    else:
        raise SystemExit("fxdrive: serial did not come back after reboot")
    time.sleep(20)
    print(f"fxdrive: armed (feed cell reads 0x{h.peek(in_addr, 1)[0]:08X})")

    # Wet-block enable: FX seg1458 dispatches its 6-branch tap/wa/wb block
    # under w7, loaded every wave from graph bus cell dt1 0x2008. Under the
    # VR05 boot the graph is off = that cell is unowned = a constant IEEE
    # CAM poke enables the wet block for the whole session (0x2008 -> CAM
    # index 0x008 = aperture base + 0x20).
    if args.enable_addr:
        ea = int(args.enable_addr, 0)
        ev = _fx_bits(float(args.enable_value))
        h.poke(ea, ev)
        print(f"fxdrive: enable 0x{ea:08X} wrote 0x{ev:08X} reads 0x{h.peek(ea, 1)[0]:08X}")

    trace: list[tuple[float, int, list[int]]] = []
    t_end = time.time() + args.secs
    i = 0
    while time.time() < t_end:
        s = wave[i % len(wave)]
        h.poke(in_addr, s)
        vals = [h.peek(a, 1)[0] for a in out_addrs]
        trace.append((time.time(), s, vals))
        i += 1
    print(f"fxdrive: {len(trace)} samples driven in {args.secs:.1f} s")

    fam = {3.0, -5.0, 3.03125, -4.96875, 3.046875, -4.953125, 3.9990234375}
    for cell, vals in zip(out_cells, zip(*[t[2] for t in trace])):
        n = len(vals)
        nz = [v for v in vals if v != 0]
        hist: dict[int, int] = {}
        for v in nz:
            hist[v] = hist.get(v, 0) + 1
        off = [v for v in hist if not any(abs(raw_to_float(v) - f) < 1e-4 for f in fam)]
        top = sorted(hist.items(), key=lambda x: -x[1])[:8]
        print(f"  [0x{cell:04X}] n={n} nz={len(nz)} off-family-uniques={len(off)} "
              + " ".join(f"0x{v:08X}({raw_to_float(v):+.6f})x{c}" for v, c in top))
    if args.dump:
        with open(args.dump, "w") as f:
            json.dump(
                {
                    "mode": mode,
                    "wave": args.wave,
                    "in_addr": in_addr,
                    "cells": out_cells,
                    "trace": [[t, s, v] for t, s, v in trace],
                },
                f,
            )
        print(f"fxdrive: trace dumped to {args.dump}")

    if not args.no_restore:
        h.poke(FX_ARENA_CMD, 0)
        h.ser.write(b"reboot\r\n")
        h.ser.flush()
        time.sleep(25)
        for attempt in range(6):
            try:
                h = Mc101Harness(port)
                print(f"fxdrive: plain boot, feed cell reads 0x{h.peek(in_addr, 1)[0]:08X}")
                break
            except Exception:
                time.sleep(8)
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="MC-101 Multi-DSP On-Silicon Test Harness (DSP0..DSP6)")
    ap.add_argument("--port", default="/dev/ttyACM0", help="MC-1R1 USB-CDC serial port")
    sub = ap.add_subparsers(dest="subcmd", required=True)

    sub.add_parser("ver", help="Print connected MC-1R1 firmware version")
    sub.add_parser("selftest", help="Verify DSP0..DSP6 execution + full Segment 3 load on DSP6")

    p_flash = sub.add_parser("flash", help="Upload MC1R1.C0A + MC1R1.C1A to SD card via `send`")
    p_flash.add_argument("--dist", default=str(ROOT / "target" / "dist"), help="Dist directory")
    p_flash.add_argument("--reboot", action="store_true", help="Send `reboot` after flashing")

    p_run = sub.add_parser("run", help="Load any segment onto any DSP and step N samples")
    p_run.add_argument("--dsp", type=int, help="Target DSP 0..6 (defaults to stock segment chan)")
    p_run.add_argument("--prog", required=True, help="Program spec: stock:<id>, .asm.json, .s, .bin, .hex")
    p_run.add_argument("--samples", type=int, default=1, help="Exact 44.1 kHz samples to execute")
    p_run.add_argument("--out-cells", default="", help="Comma-separated 16-bit hex cells to read back")
    p_run.add_argument("--no-zero", action="store_true", help="Do not zero DT0/DT1 before loading")

    p_cmp = sub.add_parser("compare", help="Bit-exact on-silicon A/B comparison of two programs")
    p_cmp.add_argument("--dsp", type=int, help="Target DSP 0..6 (defaults to prog-a chan)")
    p_cmp.add_argument("--prog-a", required=True, help="Reference program (e.g. stock:1458)")
    p_cmp.add_argument("--prog-b", required=True, help="Candidate program (e.g. .asm.json)")
    p_cmp.add_argument("--in-cells", default="", help="Comma-separated 16-bit hex input cells")
    p_cmp.add_argument("--out-cells", required=True, help="Comma-separated 16-bit hex output cells")
    p_cmp.add_argument("--samples", type=int, default=16, help="Number of samples to step & compare")
    p_cmp.add_argument(
        "--seed-bank6-auto",
        action="store_true",
        help="Auto-extract all Bank-6 (C000..CFFF) cells from prog-a and seed with deterministic non-zero floats",
    )
    p_cmp.add_argument(
        "--seed-poked-auto",
        action="store_true",
        help="Seed prog-a's ARM-poked PRG immediates and prog-b's poked_relocations with the SAME "
             "deterministic non-zero values (both programs then run the same live coefficients)",
    )
    p_cmp.add_argument(
        "--poked-value",
        type=float,
        default=None,
        help="With --seed-poked-auto, use this one RAW-grid value for EVERY poked slot on both "
             "sides (pairing-independent coefficient set); the default cycles distinct values per slot",
    )
    p_cmp.add_argument(
        "--stimulus",
        choices=("impulse", "sustained", "dc", "chirp"),
        default="impulse",
        help="Input stimulus on the RAW grid: `impulse` (0.5/0.25 hit then silence), "
             "`sustained` (continuous ±0.125 square every 4 samples), `dc` (constant "
             "0.5/0.25), or `chirp` (44.1 kHz linear sine/cosine chirp 200 Hz -> 10 kHz, amp 0.5); "
             "long-latency feedback networks need a sustained/AC drive to reach a "
             "non-zero output on the SD31 RAW grid",
    )
    p_cmp.add_argument(
        "--load-dram-io",
        action="store_true",
        help="Load prog-a's adjacent `mode=1` DRAM-IO descriptor table from `sdram1.bin` into "
             "the target DSP's `DRAM_IO1` window (`0x4144_0000 + chan*0x10_0000`) so native "
             "Bank-2 (`4nnn`) delay lines shift in hardware (zero firmware/scheduler changes)",
    )
    p_cmp.add_argument(
        "--remap-delay-to-bank0",
        action="store_true",
        help="Remap Bank-2 (4nnn) memory-reference address halfwords identically in both "
             "prog-a and prog-b into unused Bank-0 DT0 ring cells (0x0100+offset), splitting "
             "any bundle that exceeds Bank-0's 2R/2W limit. Exercises the full delay/diffuser/"
             "tank/output math on live silicon without requiring Bank-2 DRAM-IO bring-up",
    )
    p_cmp.add_argument(
        "--bank6-value",
        type=float,
        default=None,
        help="With --seed-bank6-auto, write this one float to every referenced Bank-6 (ENV) "
             "cell (1.0 = unity knobs, the vendor's boots-a-segment state); the default "
             "cycles distinct values in [0.125, 0.5]",
    )
    p_cmp.add_argument(
        "--no-delay-zero",
        action="store_true",
        help="Do not clear the Bank-2 (4nnn) delay window before each run",
    )
    p_cmp.add_argument(
        "--no-neutralize-cond-gates",
        action="store_true",
        help="Do NOT rewrite `cond 0,15,8`-gated store bundles into unconditional stores "
             "(default rewrites them: the condition never becomes true standalone and the "
             "core spins in the bundle, so a vendor segment's output is unobservable)",
    )
    p_cmp.add_argument(
        "--show-trace",
        action="store_true",
        help="Print the raw captured RAW words of every out-cell for both runs (non-vacuity evidence)",
    )
    p_cmp.add_argument(
        "--frame-tag",
        action="store_true",
        help="Inject an independent monotonic frame-index tag via an unused DPC channel "
             "copied to static DT1 `0x27FF` in the harness wrapper (never passes through "
             "the segment under test). Asserts strict +1 monotonicity (catches any skipped "
             "or repeated frame) and aligns A/B solely on the tag so a 0..2 frame arm-tick "
             "offset is removed WITHOUT ever masking a 1-sample delay bug in the segment.",
    )
    p_cmp.add_argument(
        "--defuse-ring",
        action="store_true",
        help="Make Bank-0/1 (DT ring) out-cell reads deterministic: append a frame-tail "
             "snapshot epilogue (ld ring ; st IOMD mirror, one store/cycle) to every "
             "captured image and read the static IOMD0 mirror instead of the rotating "
             "ring slot (probe laws 13/18: mid-frame stores race the capture read window, "
             "frame-tail stores do not). Off by default; non-ring out cells and zeroing "
             "are untouched."
    )
    p_cmp.add_argument(
        "--post-halt",
        action="store_true",
        help="Read out_cells AFTER the DSP halts (1 settled snapshot after --samples frames) "
             "instead of inside DspCapture's ~16.3 us mid-frame read window. Required for large "
             "segments (e.g. stock:42 sec0: 15,649 hw / 1,598 bundles) where mid-frame ARM DT1 "
             "reads contend with execution and return transient zeros.",
    )

    p_fx = sub.add_parser(
        "fxdrive",
        help="FX-segment drive & capture: host waveform into the feed aperture, "
             "synchronized streams out of the segment's output-store cells (VR05)",
    )
    p_fx.add_argument("--mode", default="0x56523005", help="Console boot gate magic (default VR05 feed-inject)")
    p_fx.add_argument("--dsp", type=int, default=5, help="DSP channel for cell_arm_addr addressing (default 5 = WET lane)")
    p_fx.add_argument("--in-cell", default="1110", help="Feed cell (default dt1 0x1110 = gate)")
    p_fx.add_argument("--in-addr", default="", help="Absolute ARM aperture address for the feed (overrides --in-cell)")
    p_fx.add_argument(
        "--enable-addr",
        default="",
        help="Auxiliary aperture held at --enable-value for the whole run "
             "(FX seg1458: dt1 0x2008 wet-gate cell = w7, the 6-branch tap-block dispatch condition)",
    )
    p_fx.add_argument("--enable-value", default="1.0", help="IEEE float to hold at --enable-addr (0 = disable)")
    p_fx.add_argument("--out-cells", default="", help="Comma-separated 16-bit hex output cells")
    p_fx.add_argument("--out-addrs", default="", help="Absolute ARM aperture addresses for outputs (overrides --out-cells)")
    p_fx.add_argument(
        "--wave",
        required=True,
        help="dc:V | step:LO,HI[,PRE] | square:HI,LO[,PERIOD] | "
             "sine:CENTER_BITS,AMP_BITS,PERIOD | impulse:V,ZEROS[,REPS]",
    )
    p_fx.add_argument("--secs", type=float, default=12.0, help="Drive+capture duration")
    p_fx.add_argument("--dump", default=None, help="Write the raw trace (t, in, outs) to this JSON file")
    p_fx.add_argument("--no-restore", action="store_true", help="Do not restore the plain boot afterwards")

    args = ap.parse_args()
    h = Mc101Harness(args.port)
    try:
        if args.subcmd == "ver":
            print(h.ver())
            return 0
        if args.subcmd == "selftest":
            run_selftest(h)
            return 0
        if args.subcmd == "fxdrive":
            return fxdrive_cmd(h, args)
        if args.subcmd == "flash":
            dist = Path(args.dist)
            for local_name, remote_path in (
                ("MC1R1.C0A", "/firmware/mc1r1/MC1R1.C0A"),
                ("MC1R1.C1A", "/firmware/mc1r1/MC1R1.C1A"),
            ):
                lp = dist / local_name
                print(f"Uploading {lp} -> {remote_path} ...")
                print(" ", h.send_file(remote_path, lp))
            if args.reboot:
                print("Rebooting into mc-101-boot...")
                h.ser.write(b"reboot\r\n")
                h.ser.flush()
            else:
                print("Done. Run `reboot` (or `poweroff`) to boot the new SD image.")
            return 0
        if args.subcmd == "run":
            words, inferred_ch = load_program(args.prog)
            chan = args.dsp if args.dsp is not None else inferred_ch
            if chan is None:
                raise SystemExit("specify --dsp 0..6")
            res = h.dspload(chan, words, zero_dt=not args.no_zero)
            run_resp = h.dsprun(chan, args.samples)
            print(f"DSP{chan}: loaded {len(words)} hw in {res['elapsed_s']*1000:.1f} ms; {run_resp}")
            for cell in parse_hex_cells(args.out_cells):
                raw_w = h.peek(cell_arm_addr(chan, cell, raw_view=True), 1)[0]
                ieee_w = h.peek(cell_arm_addr(chan, cell, raw_view=False), 1)[0]
                print(
                    f"  [0x{cell:04X}] RAW=0x{raw_w:08X} ({raw_to_float(raw_w):.8g})  "
                    f"IEEE=0x{ieee_w:08X} ({u32_to_f32(ieee_w):.8g})"
                )
            return 0
        if args.subcmd == "compare":
            words_a, ch_a = load_program(args.prog_a)
            words_b, ch_b = load_program(args.prog_b)
            chan = args.dsp if args.dsp is not None else (ch_a if ch_a is not None else ch_b)
            if chan is None:
                raise SystemExit("specify --dsp 0..6")
            in_cells = parse_hex_cells(args.in_cells)
            out_cells = parse_hex_cells(args.out_cells)
            # Deterministic RAW-grid stimulus. `impulse` = 0.5/0.25 hit then silence (exposes
            # impulse responses); `sustained` = a continuous ±0.125 square every 4 samples,
            # which a long-latency feedback network (pre-delay + allpass + tank) needs to
            # reach a non-zero steady state: a 4-sample impulse through a loop gain of 0.25
            # decays below the SD31 RAW grid's flush-to-zero floor before it reaches the taps.
            in_stream: list[list[int]] = []
            if args.stimulus == "chirp":
                sys.path.insert(0, str(RPR_ASM))
                import isa as dsp_isa

                _chirp_tbl = dsp_isa.Table.load(quarantine="off")
                f0, f1, fs = 200.0, 10000.0, 44100.0
                dur = max(1, args.samples) / fs
                k = (f1 - f0) / dur
                for t in range(args.samples):
                    tt = t / fs
                    phase = 2.0 * math.pi * (f0 * tt + 0.5 * k * tt * tt)
                    row = []
                    for idx in range(len(in_cells)):
                        s = 0.5 * (math.sin(phase) if idx % 2 == 0 else math.cos(phase))
                        row.append(_chirp_tbl.raw_encode(s))
                    in_stream.append(row)
            else:
                for t in range(args.samples):
                    row = []
                    for idx in range(len(in_cells)):
                        if args.stimulus == "sustained":
                            val = 0x2200_0000 if (t // 4 + idx) % 2 == 0 else 0xA200_0000  # ±0.125
                        elif args.stimulus == "dc":
                            val = 0x2800_0000 if idx == 0 else 0x2400_0000  # constant 0.5 / 0.25
                        elif t == 0:
                            val = 0x2800_0000 if idx == 0 else 0x2400_0000  # 0.5 / 0.25 RAW
                        elif t < 4:
                            val = 0x2200_0000 if (t + idx) % 2 == 0 else 0xA200_0000  # ±0.125 RAW
                        else:
                            val = 0
                        row.append(val)
                    in_stream.append(row)

            bank6_seeds: dict[int, float] = {}
            if args.seed_bank6_auto:
                h.dsprun(chan, 0)  # ensure cold_boot_init() clocked ENV RAM before writing
                b6_cells = extract_bank6_cells(words_a)
                print(f"Seeding {len(b6_cells)} Bank-6 ENV cells on DSP{chan}...")
                # Deterministic non-zero RAW-grid floats; 0.5 is a safe filter/gain range,
                # 1.0 is the unity-knob state the vendor product itself boots a segment into.
                for idx, cell in enumerate(b6_cells):
                    bank6_seeds[cell] = (
                        args.bank6_value
                        if args.bank6_value is not None
                        else 0.125 + ((idx % 7) * 0.0625)
                    )

            # A vendor segment ships its live coefficients as PRG immediates that are ZERO in
            # ROM (ARM pokes them at runtime), so an un-poked stock segment runs a silent,
            # all-zero FX. Seed BOTH programs with the same non-zero values, paired by
            # program order, so the A/B compare exercises every coefficient and is non-vacuous.
            if args.seed_poked_auto:
                sys.path.insert(0, str(RPR_ASM))
                import isa as dsp_isa

                table = dsp_isa.Table.load(quarantine="off")
                slots_a = extract_poked_slots(words_a)
                slots_b = (
                    extract_poked_slots(words_b)
                    if args.prog_b.startswith("stock:")
                    else extract_poked_relocs(args.prog_b)
                )
                if len(slots_a) != len(slots_b):
                    raise SystemExit(
                        f"poked slot count mismatch: prog-a has {len(slots_a)} "
                        f"ROM-zero PRG immediates, prog-b has {len(slots_b)} relocations"
                    )
                values = (
                    [args.poked_value] * len(slots_a)
                    if args.poked_value is not None
                    else [POKED_SEED_VALUES[i % len(POKED_SEED_VALUES)] for i in range(len(slots_a))]
                )
                table.raw_encode(values[0])  # reject a value the RAW format cannot represent
                words_a = patch_poked_slots(table, words_a, slots_a, values)
                words_b = patch_poked_slots(table, words_b, slots_b, values)
                print(f"Seeding {len(slots_a)} paired poked-immediate slots "
                      f"(prog-a ROM zeros <-> prog-b relocations):")
                for i, (sa, sb, v) in enumerate(zip(slots_a, slots_b, values)):
                    print(f"  #{i:2d}  A hw 0x{sa['abs_hw']:04X} <-> B hw 0x{sb['abs_hw']:04X} "
                          f"({sb.get('name', 'stock'):<14s}) = {v}")

            # A vendor segment's audio-output store is gated by the slot-scheduler condition
            # `cond 0, 15, 8`, which never becomes true for a segment running standalone on a
            # single core and wedges the core inside the bundle (see neutralize_cond_gates).
            # The ported kernel stores unconditionally, so normalize both images identically.
            if not args.no_neutralize_cond_gates:
                for tag in ("a", "b"):
                    words = words_a if tag == "a" else words_b
                    norm, notes = neutralize_cond_gates(words)
                    for note in notes:
                        print(f"  prog-{tag}: {note}")
                    if tag == "a":
                        words_a = norm
                    else:
                        words_b = norm

            if args.load_dram_io:
                if not args.prog_a.startswith("stock:"):
                    raise SystemExit("--load-dram-io requires --prog-a stock:<id>")
                seg_id = int(args.prog_a.split(":", 1)[1])
                io_chan, io_entries = load_dram_io_packet(seg_id)
                n_u32 = write_dram_io_table(h, chan, io_entries)
                print(
                    f"Loaded DRAM_IO1 on DSP{chan} from stock:{seg_id} "
                    f"(pkt chan={io_chan}, {len(io_entries)} entry, {n_u32 // 2} descriptors)"
                )

            if args.remap_delay_to_bank0:
                words_a, na, sa = remap_bank2_to_bank0(words_a)
                words_b, nb, sb = remap_bank2_to_bank0(words_b)
                print(
                    f"Remapped Bank-2 (4nnn) -> Bank-0 DT0 (0x0100+): "
                    f"prog-a={na} refs ({sa} split), prog-b={nb} refs ({sb} split)"
                )

            if args.frame_tag:
                if len(in_cells) >= 8:
                    raise SystemExit(
                        "--frame-tag needs 1 free DPC input slot (max 7 user --in-cells)"
                    )
                if FRAME_TAG_CELL in set(out_cells) | set(extract_dt_cells(words_a)) | set(extract_dt_cells(words_b)):
                    raise SystemExit(
                        f"--frame-tag cell 0x{FRAME_TAG_CELL:04X} collides with an out cell or DT ref"
                    )
                in_cells = list(in_cells) + [FRAME_TAG_CELL]
                out_cells = list(out_cells) + [FRAME_TAG_CELL]

            ring_mirrors: dict[int, int] | None = None
            if args.defuse_ring:
                ring_cells = [c for c in out_cells if (c >> 13) & 7 in (0, 1, 2)]
                if ring_cells:
                    taken = (
                        set(out_cells)
                        | set(extract_dt_cells(words_a))
                        | set(extract_dt_cells(words_b))
                    )
                    ring_mirrors = {}
                    for i, cell in enumerate(ring_cells):
                        mirror = RING_MIRROR_BASE + i
                        if i >= RING_MIRROR_SLOTS:
                            raise SystemExit(
                                f"--defuse-ring: {len(ring_cells)} ring cells exceed the "
                                f"{RING_MIRROR_SLOTS} spare IOMD0 mirror slots"
                            )
                        if mirror in taken:
                            raise SystemExit(
                                f"--defuse-ring: DT1 mirror slot 0x{mirror:04X} collides with "
                                "an out cell or a DT cell the programs touch; move the probe "
                                "set off the DT1 mirror slots"
                            )
                        ring_mirrors[cell] = mirror
                    # Warm up the defused frame phase: the first frames after the
                    # arm tick run inside the capture loop's arm transient, so
                    # prepend stimulus rows and drop the same frames on BOTH sides.
                    if in_stream:
                        in_stream = [list(in_stream[0])] * DEFUSE_WARMUP_FRAMES + in_stream
                    print(
                        f"Ring-defuse on DSP{chan}: {len(ring_mirrors)} cells snapshot "
                        f"to static DT1 mirrors at frame tail (target {DEFUSE_TARGET_CYCLES} cyc, "
                        f"warmup {DEFUSE_WARMUP_FRAMES} frames): "
                        + ", ".join(f"0x{c:04X}->0x{m:04X}" for c, m in sorted(ring_mirrors.items()))
                    )

            if args.frame_tag:
                # Assign every frame (including warmup rows) a unique exact dyadic RAW tag
                # `(i + 1) / 1024.0` so both monotonicity and A/B alignment are unambiguous.
                sys.path.insert(0, str(RPR_ASM))
                import isa as dsp_isa

                _tag_tbl = dsp_isa.Table.load(quarantine="off")
                in_stream = [
                    list(row) + [_tag_tbl.raw_encode((i + 1) / float(FRAME_TAG_DENOM))]
                    for i, row in enumerate(in_stream)
                ]
                print(
                    f"Frame-tag enabled: DPC[{len(in_cells) - 1}] -> 0x{FRAME_TAG_CELL:04X} "
                    f"(strict +1 monotonicity check + tag-only A/B alignment)"
                )

            dt_zero = sorted(set(extract_dt_cells(words_a)) | set(extract_dt_cells(words_b)) | set(out_cells))
            delay_zero = [] if args.no_delay_zero else sorted(
                set(extract_delay_cells(words_a)) | set(extract_delay_cells(words_b))
            )
            if delay_zero:
                print(f"Clearing the DSP{chan} Bank-2 delay window before each run "
                      f"({len(delay_zero)} referenced cells, e.g. 0x{delay_zero[0]:04X}..0x{delay_zero[-1]:04X})...")
            print(f"Running A ({args.prog_a}, {len(words_a)} hw) on DSP{chan}{' [post-halt]' if args.post_halt else ''}...")
            if args.post_halt:
                trace_a = [capture_post_halt(h, chan, words_a, in_cells, out_cells, args.samples, {}, in_stream, dt_zero, bank6_seeds, delay_zero, ring_mirrors)]
            else:
                trace_a = capture_run(h, chan, words_a, in_cells, out_cells, args.samples, {}, in_stream, dt_zero, bank6_seeds, delay_zero, ring_mirrors)
            print(f"Running B ({args.prog_b}, {len(words_b)} hw) on DSP{chan}{' [post-halt]' if args.post_halt else ''}...")
            if args.post_halt:
                trace_b = [capture_post_halt(h, chan, words_b, in_cells, out_cells, args.samples, {}, in_stream, dt_zero, bank6_seeds, delay_zero, ring_mirrors)]
            else:
                trace_b = capture_run(h, chan, words_b, in_cells, out_cells, args.samples, {}, in_stream, dt_zero, bank6_seeds, delay_zero, ring_mirrors)
            if ring_mirrors and not args.post_halt:
                trace_a = trace_a[DEFUSE_WARMUP_FRAMES:]
                trace_b = trace_b[DEFUSE_WARMUP_FRAMES:]

            compare_samples = 1 if args.post_halt else args.samples
            if args.frame_tag:
                def _decode_tags(tr: list[list[int]], label: str) -> list[int]:
                    tags = [round(raw_to_float(row[-1]) * FRAME_TAG_DENOM) - 1 for row in tr]
                    skips = [
                        (i, tags[i - 1], tags[i])
                        for i in range(1, len(tags))
                        if tags[i] - tags[i - 1] != 1
                    ]
                    if skips:
                        print(f"FRAME-TAG ERROR on {label}: non-monotonic capture (skips={skips[:8]})")
                        raise SystemExit(3)
                    return tags

                tags_a = _decode_tags(trace_a, "A")
                tags_b = _decode_tags(trace_b, "B")
                common_lo = max(tags_a[0], tags_b[0])
                common_hi = min(tags_a[-1], tags_b[-1])
                if common_hi < common_lo:
                    print(
                        f"FRAME-TAG ERROR: no overlapping tag range between "
                        f"A=[{tags_a[0]}..{tags_a[-1]}] and B=[{tags_b[0]}..{tags_b[-1]}]"
                    )
                    raise SystemExit(3)
                off_a = common_lo - tags_a[0]
                off_b = common_lo - tags_b[0]
                compare_samples = common_hi - common_lo + 1
                print(
                    f"Frame-tag alignment: A=[{tags_a[0]}..{tags_a[-1]}] B=[{tags_b[0]}..{tags_b[-1]}] "
                    f"(arm offset={tags_b[0] - tags_a[0]:+d}) -> comparing {compare_samples} aligned frames"
                )
                trace_a = [row[:-1] for row in trace_a[off_a : off_a + compare_samples]]
                trace_b = [row[:-1] for row in trace_b[off_b : off_b + compare_samples]]
                out_cells = out_cells[:-1]

            if args.show_trace:
                hdr = "  ".join(f"0x{c:04X}" for c in out_cells)
                print(f"Trace A (stock, RAW words):  {hdr}")
                for t, row in enumerate(trace_a):
                    print(f"  A[{t:2d}] " + "  ".join(f"{w:08X}" for w in row))
                print(f"Trace B (candidate, RAW words): {hdr}")
                for t, row in enumerate(trace_b):
                    print(f"  B[{t:2d}] " + "  ".join(f"{w:08X}" for w in row))

            nonzero_a = sum(1 for row in trace_a for w in row if w != 0)
            nonzero_b = sum(1 for row in trace_b for w in row if w != 0)
            mismatches = 0
            for t in range(compare_samples):
                for c_idx, cell in enumerate(out_cells):
                    wa, wb = trace_a[t][c_idx], trace_b[t][c_idx]
                    if wa != wb:
                        mismatches += 1
                        if mismatches <= 10:
                            print(
                                f"  MISMATCH sample={t} cell=0x{cell:04X}: "
                                f"A=0x{wa:08X} ({raw_to_float(wa):.8g}) vs "
                                f"B=0x{wb:08X} ({raw_to_float(wb):.8g})"
                            )
            # Hard Rule 2: a 0-mismatch run proves nothing unless every probed out cell carries
            # energy in BOTH runs. A cell that is zero on both sides is an un-exercised path
            # (silent stimulus, dead coefficient, frame that never reaches the store), and a
            # 0/0 agreement on it is worthless, so refuse to certify it.
            dead = [
                cell
                for idx, cell in enumerate(out_cells)
                if not any(row[idx] for row in trace_a) or not any(row[idx] for row in trace_b)
            ]
            if mismatches == 0 and dead:
                print(
                    f"VACUOUS RUN on DSP{chan}: 0 mismatches but {len(dead)}/{len(out_cells)} probed "
                    f"out cell(s) stayed zero in both runs: "
                    + ", ".join(f"0x{c:04X}" for c in dead)
                    + " — seed state/params/inputs so those cells carry energy and re-run"
                )
                return 2
            if mismatches == 0:
                per_cell = ", ".join(
                    f"0x{cell:04X}:{sum(1 for row in trace_a if row[idx])}/{sum(1 for row in trace_b if row[idx])}"
                    for idx, cell in enumerate(out_cells)
                )
                print(
                    f"BIT-EXACT MATCH on DSP{chan}: {compare_samples} samples x "
                    f"{len(out_cells)} output cells (0 mismatches, non-zero frames A/B per cell: {per_cell})"
                )
                return 0
            print(
                f"TOTAL MISMATCHES: {mismatches} "
                f"(non-zero captured words: A={nonzero_a}, B={nonzero_b})"
            )
            return 1
    finally:
        h.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
