#!/usr/bin/env python3
"""k1 certification: 5-suite live DSP0 verification harness for `k1_dsp0_prog`.

Modeled directly on `k42_cert.py` using `dsp_silicon_harness.py` (`DSP_HW_MAPS[0]`,
`ENV_BASES[0]`, `write_bank6_cell`, `cell_arm_addr(0, ..., raw_view=True)`).

Suites on live DSP0 (`chan = 0`):
  1. SVF 5 Modes (B04): Chamberlin 2-pole stereo SVF across modes 0..4
     (`0=LP-HP, 1=IN, 2=LP, 3=BP, 4=HP`) + +-4.0 clamp + 2x2 cross-mix.
  2. TVF 4-Pole Ladder + Dual-SVF (B07): TVF ladder slopes 0/1/2 (12/18/24 dB
     with `[cc16]*k_fb + 1` gain compensation) and Dual-SVF 12 dB vs 24 dB.
  3. Exp & Linear Mod Curves (B14 / B16): Horner `expsplit` mode 0 (`[0, 7.9961]`)
     and mode 1 (`[-0.499, 0.499]`), plus DC-blocked linear mod-to-Bank6.
  4. Guarded Reset (B19 / B20): `[a00c]==0` preserves `B0/B1[h6..]` vs `[a00c]!=0`
     sets `h5=[a00b]`, calls `zero_clear` (`h6 = h5 * 16`, clears `B0[0..13]` and
     `B1[0..12]`, preserves `B0[14]`/`B1[13]`), and clears `[a00c] = 0`.
  5. Mix Tail + Shuttle + Heartbeat (B19 / B21 / B22): `85fe=81fe+81fd`,
     `85ff=81ff+81fd`, `85fc=81fc`, indirect shuttle `a404..a407 -> a400..a403`,
     and heartbeat `[a008] = [e043]`.

usage: k1_cert.py [candidate.asm.json] [--suites 1,2,3,4,5] [--port /dev/ttyACM0]
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent  # mc-1r1/
WS = ROOT.parent
HARNESS = HERE / "dsp_silicon_harness.py"
ASM_DIR = ROOT / "target" / "dsp-edsl"
DEFAULT_ASM = ASM_DIR / "k1_dsp0_prog.asm.json"
RPR_ASM = WS / "roland-plugout-reveng" / "asm"

CHAN = 0  # DSP0

# Bank-5 DPC control / parameter cells (matching `mc-1r1/dsp/k1_dsp0.rs`).
EPILOGUE_HEARTBEAT = 0xA008
EPILOGUE_RESET_VOICE = 0xA00B
EPILOGUE_RESET_FLAG = 0xA00C
K1_BLOCK_SEL = 0xA00D

SHUTTLE_DST = (0xA400, 0xA401, 0xA402, 0xA403)
SHUTTLE_SRC = (0xA404, 0xA405, 0xA406, 0xA407)

PARAM_CACHE_A = 0xA44E
PARAM_CACHE_B = 0xA48E
FILTER_MODE = 0xA4CE
FILTER_SLOPE = 0xA50E
FILTER_PHASE_AUX = 0xA54E
VOICE_BASE = 0xA58E
CURVE_MODE = 0xA5CE
MOD_DST_BASE = 0xA60E
CURVE_GAIN = 0xA64E
DRY_GAIN = 0xA68E

# Global Bank-6 constants (inside DSP0's 1,024-cell `ENV0` aperture `0xC000..0xC3FF`).
CONST_RING_GAIN = 0xC310
CONST_DC_ALPHA = 0xC311
CONST_DC_OUT = 0xC312
CONST_MOD_SCALE = 0xC313
CONST_TVF_COMP = 0xC316

# DT1 scratch mirror base for Bank-4 / Bank-0 readback (Bank 4 has no ARM MMIO mirror;
# Bank 0 DT0 is ring-indexed across samples).
RB_MIRROR_BASE = 0x2700
# Fixed setup-prologue size (halfwords) prepended inside the SAME single `dspcapture`
# so Bank-4 seeds, DT0 ring phase, `h5`/`h6`/`h7`, and Bank-4 readback execute atomically.
PROLOGUE_HW = 256


def load_modules():
    spec = importlib.util.spec_from_file_location("dsp_silicon_harness", HARNESS)
    h = importlib.util.module_from_spec(spec)
    sys.modules["dsp_silicon_harness"] = h
    spec.loader.exec_module(h)
    sys.path.insert(0, str(RPR_ASM))
    import asm as dsp_asm
    import isa
    return h, dsp_asm, isa


def peek1(har, addr: int) -> int:
    v = har.peek(addr)
    return v[0] if isinstance(v, list) else v


def idx_f(slot: int) -> float:
    return slot / 16384.0


def poke_dpc_f32(h, har, cell: int, val: float) -> None:
    har.poke(h.cell_arm_addr(CHAN, cell, raw_view=False), h.f32_to_u32(val))


def poke_dt_f32(h, har, cell: int, val: float) -> None:
    har.poke(h.cell_arm_addr(CHAN, cell, raw_view=False), h.f32_to_u32(val))


def peek_raw(h, har, cell: int) -> int:
    return peek1(har, h.cell_arm_addr(CHAN, cell, raw_view=True))


def peek_f32(h, har, cell: int) -> float:
    return h.raw_to_float(peek_raw(h, har, cell))


def peek_bank6_f32(h, har, cell_ref: int) -> float:
    off = cell_ref & 0x3FF
    base = h.ENV_BASES[CHAN] + off * 16
    return h.u32_to_f32(peek1(har, base))


def assemble_setup(
    dsp_asm,
    tbl,
    voice: int,
    h7_base: int,
    b4_writes: dict[int, float],
    dt_writes: dict[int, float] | None = None,
) -> list[int]:
    """Build a fixed-length (`PROLOGUE_HW`) DSP0 setup prologue to run atomically right
    before the linked `--prg-base 256` program inside ONE `dspcapture`."""
    lines = [
        f"hset h5, #{idx_f(voice)}",
        f"hset h6, #{idx_f(voice * 16)}",
        f"hset h7, #{idx_f(h7_base)}",
    ]
    all_writes: dict[int, float] = {}
    if dt_writes:
        all_writes.update(dt_writes)
    all_writes.update(b4_writes)
    for addr, val in sorted(all_writes.items()):
        lines.append(f"mov r0, #{val}")
        lines.append(f"st r0, [{addr:04x}]")
    w = dsp_asm.assemble("\n".join(lines), tbl).words
    if len(w) > PROLOGUE_HW:
        raise RuntimeError(f"setup prologue {len(w)} hw exceeds PROLOGUE_HW={PROLOGUE_HW}")
    return w + [0x0001] * (PROLOGUE_HW - len(w))


def splice_atomic_image(
    dsp_asm,
    tbl,
    prologue_w: list[int],
    prog_words: list[int],
    rb_addrs: list[int],
) -> list[int]:
    """Combine `[prologue (PROLOGUE_HW)] + [prog_words (linked at PROLOGUE_HW)] + [rb_epilogue]`,
    replacing main's `f7 r7, r0` (`0a02 ff70` before `001f`) with a `jmp` to `rb_epilogue`
    when `rb_addrs` is non-empty so Bank-4/Bank-0 readback runs in the exact same sample."""
    body = list(prog_words)
    if not rb_addrs:
        return prologue_w + body

    # Locate section-0 halt (`0a02 ff70`) right before the `001f` barrier.
    halt_idx = None
    for i in range(len(body) - 2):
        if body[i] == 0x0A02 and body[i + 1] == 0xFF70 and body[i + 2] == 0x001F:
            halt_idx = i
            break
    if halt_idx is None:
        raise RuntimeError("could not locate section-0 `0a02 ff70 001f` halt in program")

    # Assemble readback epilogue placed right after `body` (at `epilogue_pc`).
    rb_lines = []
    for i, addr in enumerate(rb_addrs):
        rb_lines.append(f"ld r0, [{addr:04x}]")
        rb_lines.append(f"st r0, [{RB_MIRROR_BASE + i:04x}]")
    rb_lines.append("f7 r7, r0")
    rb_w = dsp_asm.assemble("\n".join(rb_lines), tbl).words

    # Replace `0a02 ff70` (2 words) with `jmp .+delta` (3 words) + `0001` delay NOP (1 word)?
    # Better: `0a02 ff70` is 2 words, so we cannot expand it without shifting `001f` and
    # all sec1 subroutines! Instead, `k1_dsp0_prog` ends sec0 with `st r0, [a008]; f7 r7, r0`.
    # Wait: `call` is 3 words, `jmp` is 3 words. If we overwrite `0a02 ff70` we'd need 3 words,
    # UNLESS we replace `0a02 ff70` ONLY if there is a 2-word NOP before it — or simply
    # check `body` has `0001` padding or use `0x0001`? Actually, `st r0, [a008]` is 3 words
    # (`0c03 8fe0 a008`) right before `0a02 ff70` (5 words total = `jmp .+delta` (3) + `0001` (1)
    # + `0001` (1)) and we re-emit `st r0, [a008]` at the start of `rb_lines`!
    if halt_idx >= 3 and body[halt_idx - 3:halt_idx] == [0x0C03, 0x8FE0, 0xA008]:
        patch_at = halt_idx - 3
        pad = [0x0001, 0x0001]
    elif halt_idx >= 2 and body[halt_idx - 2:halt_idx] == [0x0C02, 0x8D08]:
        # Compact 2-word `ldb5ds r0, 8, 0` (`[a008]` store): 4 words total with `0a02 ff70`
        # -> replaced by 3-word `jmp .+delta` + 1-word `0001` delay NOP.
        patch_at = halt_idx - 2
        pad = [0x0001]
    else:
        raise RuntimeError(
            f"expected `st r0, [a008]` or `ldb5ds r0, 8, 0` before halt, got {[hex(x) for x in body[max(0,halt_idx-3):halt_idx+2]]}"
        )
    epilogue_pc = len(body)
    delta = epilogue_pc - (patch_at + 3)
    jmp_w = dsp_asm.assemble(f"jmp .{delta:+d}@0", tbl).words
    assert len(jmp_w) == 3, f"expected 3-word jmp, got {jmp_w}"
    # Re-emit `st r0, [a008]` in `rb_lines` before clobbering `r0`!
    rb_full_lines = ["st r0, [a008]"] + rb_lines
    rb_w = dsp_asm.assemble("\n".join(rb_full_lines), tbl).words
    body[patch_at:halt_idx + 2] = jmp_w + pad
    return prologue_w + body + rb_w


def run_dsp0_case(
    h,
    dsp_asm,
    tbl,
    har,
    prog_words: list[int],
    *,
    voice: int,
    h7_base: int,
    dpc_seeds: dict[int, float],
    b6_seeds: dict[int, float],
    b4_seeds: dict[int, float],
    dt_seeds: dict[int, float] | None = None,
    b4_readback: list[int] | None = None,
    dt_zero_cells: list[int] | None = None,
    nsamp: int = 2,
) -> dict[int, float]:
    """Seed DSP0 state, execute `prog_words` atomically, and capture readback mirrors +
    control slots directly via `dspcapture` `watch_addrs` (before DSP0 resumes idle engine)."""
    hw0 = h.DSP_HW_MAPS[CHAN]
    if dt_zero_cells:
        h.zero_dt_cells_on_dsp(har, CHAN, dt_zero_cells, None, None)

    # Clear low ARM-mapped DPC control slots (`0xA000..0xA3FF` — ARM window aliases mod 0x400).
    for off in (0x008, 0x00B, 0x00C, 0x00D):
        har.poke(hw0.dpc_ieee + off * 4, 0)

    for cell, val in b6_seeds.items():
        h.write_bank6_cell(har, CHAN, cell, val)

    # Low DPC (`< 0xA400`) is ARM-mapped; high DPC (`>= 0xA400`, e.g. `a404..a68e`)
    # is DSP-internal Bank-5 RAM and must be written by the DSP setup prologue!
    dsp_dpc_writes: dict[int, float] = {}
    for cell, val in dpc_seeds.items():
        if (cell & 0x1FFF) < 0x0400:
            poke_dpc_f32(h, har, cell, val)
        else:
            dsp_dpc_writes[cell] = val

    merged_dt = dict(dt_seeds) if dt_seeds else {}
    merged_dt.update(dsp_dpc_writes)
    setup_w = assemble_setup(dsp_asm, tbl, voice, h7_base, b4_seeds, merged_dt)
    rb_list = list(b4_readback) if b4_readback else []
    wrapped = splice_atomic_image(dsp_asm, tbl, setup_w, prog_words, rb_list)

    # Watch `a008` (heartbeat), `a00c` (reset flag), plus all DT1 mirror slots atomically!
    watch_addrs = [
        h.cell_arm_addr(CHAN, EPILOGUE_HEARTBEAT, raw_view=True),
        h.cell_arm_addr(CHAN, EPILOGUE_RESET_FLAG, raw_view=True),
    ] + [h.cell_arm_addr(CHAN, RB_MIRROR_BASE + i, raw_view=True) for i in range(len(rb_list))]

    har.dspload(CHAN, wrapped, stage_only=True)
    # Cap watch_addrs per capture; `dspcapture` supports up to 16 watches.
    if len(watch_addrs) <= 16:
        rows = har.dspcapture(CHAN, len(wrapped), watch_addrs, [[] for _ in range(nsamp)])
        snap = rows[-1]
        out_b4: dict[int, float] = {
            EPILOGUE_HEARTBEAT: float(snap[0]),  # raw u32 stored as int-valued float
            EPILOGUE_RESET_FLAG: h.raw_to_float(snap[1]),
        }
        for i, addr in enumerate(rb_list):
            out_b4[addr] = h.raw_to_float(snap[2 + i])
        return out_b4
    else:
        rows = har.dspcapture(CHAN, len(wrapped), watch_addrs[:2], [[] for _ in range(nsamp)])
        snap = rows[-1]
        out_b4 = {
            EPILOGUE_HEARTBEAT: float(snap[0]),
            EPILOGUE_RESET_FLAG: h.raw_to_float(snap[1]),
        }
        for i, addr in enumerate(rb_list):
            out_b4[addr] = peek_f32(h, har, RB_MIRROR_BASE + i)
        return out_b4


def check_close(label: str, actual: float, expected: float, tol: float = 1e-4) -> bool:
    diff = abs(actual - expected)
    ok = diff <= tol
    if not ok:
        print(f"    DIFF {label}: actual={actual:.7f} expected={expected:.7f} diff={diff:.3e}")
    return ok


def suite_1_svf_5_modes(h, dsp_asm, tbl, har, words: list[int], dt_zero: list[int]) -> bool:
    print("\n=== SUITE 1: Chamberlin 2-Pole SVF (B04, all 5 modes + 2x2 cross-mix) ===")
    voice, h7, in_base = 2, 0x0040, 0x0010
    h6 = voice * 16
    out_base = 0x8000 + (voice << 2) + 0x0100

    x_l, x_r = 0.5, -0.25
    freq, damp_q = 0.25, 0.5
    lp0_l, bp0_l = 0.125, 0.25
    lp0_r, bp0_r = -0.125, 0.0625

    lp1_l = bp0_l * freq + lp0_l
    hp1_l = x_l - (bp0_l * damp_q + lp1_l)
    bp1_l = hp1_l * freq + bp0_l
    lp1_r = bp0_r * freq + lp0_r
    hp1_r = x_r - (bp0_r * damp_q + lp1_r)
    bp1_r = hp1_r * freq + bp0_r

    cases = [
        (0.0, "LP-HP", lp1_l - hp1_l, lp1_r - hp1_r),
        (1.0, "IN", x_l, x_r),
        (2.0, "LP", lp1_l, lp1_r),
        (3.0, "BP", bp1_l, bp1_r),
        (4.0, "HP", hp1_l, hp1_r),
    ]
    ok = True
    for mode, name, exp_l, exp_r in cases:
        b4 = run_dsp0_case(
            h, dsp_asm, tbl, har, words,
            voice=voice, h7_base=h7, dt_zero_cells=dt_zero,
            dpc_seeds={
                K1_BLOCK_SEL: 3.0,
                VOICE_BASE: idx_f(in_base),
                PARAM_CACHE_B: 1.0,
                FILTER_MODE: mode,
            },
            b6_seeds={
                0xC000 + h7 + 0: freq,
                0xC000 + h7 + 1: damp_q,
                0xC000 + h7 + 8: 0.5,
                0xC000 + h7 + 9: 0.75,
                0xC000 + h7 + 10: 0.25,
                0xC000 + h7 + 11: -0.25,
            },
            b4_seeds={0x8000 + in_base: x_l, 0x8000 + in_base + 1: x_r},
            dt_seeds={
                0x0000 + h6 + 3: lp0_l,
                0x0000 + h6 + 4: bp0_l,
                0x2000 + h6 + 3: lp0_r,
                0x2000 + h6 + 4: bp0_r,
                0x2403: 0.5,
                0x2404: 0.25,
            },
            b4_readback=[out_base, out_base + 1, 0x0000 + h6 + 14, 0x2000 + h6 + 14],
        )
        m_ok = check_close(f"mode {int(mode)} ({name}) L", b4[out_base], exp_l)
        m_ok &= check_close(f"mode {int(mode)} ({name}) R", b4[out_base + 1], exp_r)
        mix_l = b4[0x0000 + h6 + 14]
        mix_r = b4[0x2000 + h6 + 14]
        m_ok &= check_close(f"mode {int(mode)} mix_L", mix_l, x_l * 0.75 + x_r * 0.25)
        m_ok &= check_close(f"mode {int(mode)} mix_R", mix_r, x_r * 0.5 + x_l * (-0.25))
        print(f"  mode={int(mode)} ({name:5s}): {'PASS' if m_ok else 'FAIL'}  out=({b4[out_base]:.5f}, {b4[out_base + 1]:.5f})")
        ok &= m_ok
    return ok


def suite_2_tvf_and_dual_svf(h, dsp_asm, tbl, har, words: list[int], dt_zero: list[int]) -> bool:
    print("\n=== SUITE 2: TVF 4-Pole Ladder (slopes 0/1/2) + Dual-SVF (12 dB / 24 dB) ===")
    voice, h7, in_base = 1, 0x0060, 0x0020
    out_base = 0x8000 + (voice << 2) + 0x0100
    g, g1, drive, k_fb = 0.25, 0.5, 1.0, 0.5
    comp = 0.5 * k_fb + 1.0

    def ladder_ref(x: float):
        c = max(-1.0, min(1.0, x * 0.5))
        sat = c * drive * (2.0 - abs(c))
        y1 = sat * g
        y2 = y1 * g
        y3 = y2 * g
        y4 = y3 * g
        return (y2 * comp, y3 * comp, y4 * comp)

    ref_l = ladder_ref(0.8)
    ref_r = ladder_ref(-0.4)
    h6 = voice * 16
    zero_voice_dt = {
        **{h6 + i: 0.0 for i in range(3, 14)},
        **{0x2000 + h6 + i: 0.0 for i in range(3, 13)},
    }
    ok = True
    for slope, label in ((0, "12dB"), (1, "18dB"), (2, "24dB")):
        b4 = run_dsp0_case(
            h, dsp_asm, tbl, har, words,
            voice=voice, h7_base=h7, dt_zero_cells=dt_zero,
            dpc_seeds={
                K1_BLOCK_SEL: 5.0,
                VOICE_BASE: idx_f(in_base),
                PARAM_CACHE_A: 0.0,
                PARAM_CACHE_B: 1.0,
                FILTER_MODE: 2.0,
                FILTER_SLOPE: float(slope),
            },
            b6_seeds={
                0xC000 + h7 + 0: g,
                0xC000 + h7 + 1: g1,
                0xC000 + h7 + 2: drive,
                0xC000 + h7 + 3: k_fb,
                0xC000 + h7 + 8: 1.0,
                0xC000 + h7 + 9: 1.0,
                0xC000 + h7 + 10: 0.0,
                0xC000 + h7 + 11: 0.0,
                0xC000 + h7 + 14: 1.0,
                0xC000 + h7 + 15: 0.0,
                CONST_RING_GAIN: 0.0,
                CONST_DC_ALPHA: 0.0,
                CONST_DC_OUT: 1.0,
                CONST_TVF_COMP: 0.5,
            },
            b4_seeds={0x8000 + in_base: 0.8, 0x8000 + in_base + 1: -0.4},
            dt_seeds=zero_voice_dt,
            b4_readback=[out_base, out_base + 1],
        )
        s_ok = check_close(f"TVF {label} L", b4[out_base], ref_l[slope])
        s_ok &= check_close(f"TVF {label} R", b4[out_base + 1], ref_r[slope])
        print(f"  TVF slope={slope} ({label}): {'PASS' if s_ok else 'FAIL'}  out=({b4[out_base]:.6f}, {b4[out_base + 1]:.6f})")
        ok &= s_ok

    for stage2, label, exp_l, exp_r in ((0.0, "Dual-SVF 12dB", 0.25, -0.25), (1.0, "Dual-SVF 24dB", 0.0625, -0.0625)):
        b4 = run_dsp0_case(
            h, dsp_asm, tbl, har, words,
            voice=voice, h7_base=h7, dt_zero_cells=dt_zero,
            dpc_seeds={
                K1_BLOCK_SEL: 5.0,
                VOICE_BASE: idx_f(in_base),
                PARAM_CACHE_A: 0.0,
                PARAM_CACHE_B: 1.0,
                FILTER_MODE: 10.0,  # >6 => Dual-SVF, mode 10-7=3 (BP)
                FILTER_SLOPE: stage2,
            },
            b6_seeds={
                0xC000 + h7 + 0: 0.5,
                0xC000 + h7 + 1: 0.25,
                0xC000 + h7 + 2: 0.25,
                0xC000 + h7 + 3: 0.25,
                0xC000 + h7 + 8: 1.0,
                0xC000 + h7 + 9: 1.0,
                0xC000 + h7 + 10: 0.0,
                0xC000 + h7 + 11: 0.0,
                0xC000 + h7 + 14: 1.0,
                0xC000 + h7 + 15: 0.0,
                CONST_RING_GAIN: 0.0,
                CONST_DC_ALPHA: 0.0,
                CONST_DC_OUT: 1.0,
            },
            b4_seeds={0x8000 + in_base: 0.5, 0x8000 + in_base + 1: -0.5},
            dt_seeds=zero_voice_dt,
            b4_readback=[out_base, out_base + 1],
        )
        d_ok = check_close(f"{label} L", b4[out_base], exp_l)
        d_ok &= check_close(f"{label} R", b4[out_base + 1], exp_r)
        print(f"  {label:14s}: {'PASS' if d_ok else 'FAIL'}  out=({b4[out_base]:.6f}, {b4[out_base + 1]:.6f})")
        ok &= d_ok
    return ok


def suite_3_exp_and_lin_curves(h, dsp_asm, tbl, har, words: list[int], dt_zero: list[int]) -> bool:
    print("\n=== SUITE 3: Exp Pitch/Mod Curve (B14 modes 0/1) & Linear Mod (B16) ===")
    voice, h7, in_base, mod_dst = 0, 0x0040, 0x0010, 0x0030
    out_base = 0x8000 + (voice << 2) + 0x0100
    ok = True

    # B14 Mode 0: x_L=12, x_R=0 -> monotone in [0, 7.9961]
    b4 = run_dsp0_case(
        h, dsp_asm, tbl, har, words,
        voice=voice, h7_base=h7, dt_zero_cells=dt_zero,
        dpc_seeds={
            K1_BLOCK_SEL: 9.0,
            VOICE_BASE: idx_f(in_base),
            DRY_GAIN: 1.0,
            MOD_DST_BASE: idx_f(mod_dst),
            CURVE_MODE: 0.0,
            CURVE_GAIN: 1.0,
        },
        b6_seeds={
            CONST_MOD_SCALE: 1.0,
            0xC000 + mod_dst: 0.0,
            0xC000 + mod_dst + 1: 0.0,
        },
        b4_seeds={0x8000 + in_base: 12.0, 0x8000 + in_base + 1: 0.0},
        b4_readback=[out_base, out_base + 1],
    )
    ml = peek_bank6_f32(h, har, 0xC000 + mod_dst + 2)
    mr = peek_bank6_f32(h, har, 0xC000 + mod_dst + 3)
    m0_ok = check_close("B14 dry L", b4[out_base], 12.0) and (ml > mr >= 0.0 and ml <= 7.9961)
    print(f"  B14 exp mode 0: {'PASS' if m0_ok else 'FAIL'}  mod=({ml:.6f}, {mr:.6f})")
    ok &= m0_ok

    # B14 Mode 1: clamp to [-0.499, 0.499]
    run_dsp0_case(
        h, dsp_asm, tbl, har, words,
        voice=voice, h7_base=h7, dt_zero_cells=dt_zero,
        dpc_seeds={
            K1_BLOCK_SEL: 9.0,
            VOICE_BASE: idx_f(in_base),
            DRY_GAIN: 1.0,
            MOD_DST_BASE: idx_f(mod_dst),
            CURVE_MODE: 1.0,
            CURVE_GAIN: 1.0,
        },
        b6_seeds={CONST_MOD_SCALE: 1.0, 0xC000 + mod_dst: 0.0, 0xC000 + mod_dst + 1: 0.0},
        b4_seeds={0x8000 + in_base: 12.0, 0x8000 + in_base + 1: 12.0},
    )
    ml1 = peek_bank6_f32(h, har, 0xC000 + mod_dst + 2)
    m1_ok = check_close("B14 mode 1 clamp", ml1, 0.4987793, tol=5e-4)
    print(f"  B14 exp mode 1: {'PASS' if m1_ok else 'FAIL'}  mod_L={ml1:.6f}")
    ok &= m1_ok

    # B16 DC-blocked linear mod-to-Bank6: y = clamp(b + (dry-dc)*cc13*b, -0.499, 0.499)
    run_dsp0_case(
        h, dsp_asm, tbl, har, words,
        voice=voice, h7_base=h7, dt_zero_cells=dt_zero,
        dpc_seeds={
            K1_BLOCK_SEL: 11.0,
            VOICE_BASE: idx_f(in_base),
            DRY_GAIN: 0.5,
            MOD_DST_BASE: idx_f(mod_dst),
        },
        b6_seeds={
            CONST_MOD_SCALE: 0.5,
            0xC000 + mod_dst: 0.25,
            0xC000 + mod_dst + 1: 0.25,
        },
        b4_seeds={0x8000 + in_base: 0.8, 0x8000 + in_base + 1: -0.8},
    )
    ll = peek_bank6_f32(h, har, 0xC000 + mod_dst + 2)
    lr = peek_bank6_f32(h, har, 0xC000 + mod_dst + 3)
    lin_ok = check_close("B16 lin L", ll, 0.30) and check_close("B16 lin R", lr, 0.20)
    print(f"  B16 lin mod   : {'PASS' if lin_ok else 'FAIL'}  mod=({ll:.6f}, {lr:.6f})")
    ok &= lin_ok
    return ok


def suite_4_guarded_reset(h, dsp_asm, tbl, har, words: list[int], dt_zero: list[int]) -> bool:
    print("\n=== SUITE 4: Epilogue Guarded Reset ([a00c]==0 vs !=0, h6 = h5 * 16) ===")
    target_voice = 4
    h6 = target_voice * 16
    dt_seed = {}
    for i in range(15):
        dt_seed[0x0000 + h6 + i] = 0.5
        dt_seed[0x2000 + h6 + i] = -0.5

    # Case A: [a00c] == 0 -> preserve all state
    rb_a = run_dsp0_case(
        h, dsp_asm, tbl, har, words,
        voice=0, h7_base=0x0040, dt_zero_cells=dt_zero,
        dpc_seeds={
            K1_BLOCK_SEL: 0.0,
            EPILOGUE_RESET_VOICE: idx_f(target_voice),
            EPILOGUE_RESET_FLAG: 0.0,
        },
        b6_seeds={}, b4_seeds={}, dt_seeds=dt_seed,
        b4_readback=[h6, 0x2000 + h6],
    )
    a_ok = check_close("no-reset B0[h6+0]", rb_a[h6], 0.5)
    a_ok &= check_close("no-reset B1[h6+0]", rb_a[0x2000 + h6], -0.5)
    print(f"  [a00c]==0 (preserve): {'PASS' if a_ok else 'FAIL'}")

    # Case B: [a00c] != 0 -> zero B0[h6..h6+13] & B1[h6..h6+12], preserve B0[h6+14] & B1[h6+13], clear [a00c]
    # Seed `[a00c] = 1.0` inside `dt_seeds` (prologue) so every sample executes `zero_clear`
    # and clears `[a00c]`, and split readback into <= 14 watches per capture (`dspcapture` cap = 16).
    dt_seed_b = dict(dt_seed)
    dt_seed_b[EPILOGUE_RESET_FLAG] = 1.0
    rb_b0_cells = [h6 + i for i in range(14)]
    rb_b0 = run_dsp0_case(
        h, dsp_asm, tbl, har, words,
        voice=0, h7_base=0x0040, dt_zero_cells=dt_zero,
        dpc_seeds={K1_BLOCK_SEL: 0.0, EPILOGUE_RESET_VOICE: idx_f(target_voice)},
        b6_seeds={}, b4_seeds={}, dt_seeds=dt_seed_b,
        b4_readback=rb_b0_cells,
    )
    rb_b1_cells = [0x2000 + h6 + i for i in range(13)] + [h6 + 14]
    rb_b1 = run_dsp0_case(
        h, dsp_asm, tbl, har, words,
        voice=0, h7_base=0x0040, dt_zero_cells=dt_zero,
        dpc_seeds={K1_BLOCK_SEL: 0.0, EPILOGUE_RESET_VOICE: idx_f(target_voice)},
        b6_seeds={}, b4_seeds={}, dt_seeds=dt_seed_b,
        b4_readback=rb_b1_cells,
    )
    rb_b2 = run_dsp0_case(
        h, dsp_asm, tbl, har, words,
        voice=0, h7_base=0x0040, dt_zero_cells=dt_zero,
        dpc_seeds={K1_BLOCK_SEL: 0.0, EPILOGUE_RESET_VOICE: idx_f(target_voice)},
        b6_seeds={}, b4_seeds={}, dt_seeds=dt_seed_b,
        b4_readback=[0x2000 + h6 + 13],
    )
    b_ok = True
    for i in range(14):
        b_ok &= check_close(f"reset B0[h6+{i}]", rb_b0[h6 + i], 0.0)
    for i in range(13):
        b_ok &= check_close(f"reset B1[h6+{i}]", rb_b1[0x2000 + h6 + i], 0.0)
    b_ok &= check_close("reset sentinel B0[h6+14]", rb_b1[h6 + 14], 0.5)
    b_ok &= check_close("reset sentinel B1[h6+13]", rb_b2[0x2000 + h6 + 13], -0.5)
    b_ok &= check_close("reset cleared [a00c]", rb_b0[EPILOGUE_RESET_FLAG], 0.0)
    print(f"  [a00c]!=0 (zero_clear): {'PASS' if b_ok else 'FAIL'}")
    return a_ok and b_ok


def suite_5_mix_tail_shuttle_heartbeat(h, dsp_asm, tbl, har, words: list[int], dt_zero: list[int]) -> bool:
    print("\n=== SUITE 5: Mix Tail + Indirect Shuttle (a400..a403) + Heartbeat ([a008]) ===")
    b4 = run_dsp0_case(
        h, dsp_asm, tbl, har, words,
        voice=0, h7_base=0x0040, dt_zero_cells=dt_zero,
        dpc_seeds={
            K1_BLOCK_SEL: 0.0,
            SHUTTLE_SRC[0]: idx_f(0x0010),
            SHUTTLE_SRC[1]: idx_f(0x0011),
            SHUTTLE_SRC[2]: idx_f(0x0012),
            SHUTTLE_SRC[3]: idx_f(0x0013),
        },
        b6_seeds={},
        b4_seeds={0x81FC: 0.75, 0x81FD: 0.125, 0x81FE: 0.25, 0x81FF: -0.5},
        dt_seeds={0x0010: 0.125, 0x0011: 0.25, 0x2012: 0.375, 0x2013: 0.5},
        b4_readback=[0x85FC, 0x85FE, 0x85FF, *SHUTTLE_DST],
    )
    ok = check_close("85fc", b4[0x85FC], 0.75)
    ok &= check_close("85fe", b4[0x85FE], 0.375)
    ok &= check_close("85ff", b4[0x85FF], -0.375)
    for cell, exp in zip(SHUTTLE_DST, (0.125, 0.25, 0.375, 0.5)):
        ok &= check_close(f"shuttle 0x{cell:04x}", b4[cell], exp)
    hb = int(b4[EPILOGUE_HEARTBEAT])
    hb_ok = hb != 0
    if not hb_ok:
        print(f"    DIFF heartbeat [a008]: got 0x{hb:08x}, expected non-zero ROM [e043]")
    ok &= hb_ok
    print(f"  mix_tail+shuttle+heartbeat: {'PASS' if ok else 'FAIL'}  [a008]=0x{hb:08x}")
    return ok


def main() -> int:
    ap = argparse.ArgumentParser(description="5-suite live DSP0 cert harness for k1_dsp0")
    ap.add_argument("prog", nargs="?", type=Path, default=DEFAULT_ASM,
                    help="Compiled k1_dsp0_prog.asm.json image")
    ap.add_argument("--suites", default="1,2,3,4,5",
                    help="Comma-separated suite numbers to run (1..5)")
    ap.add_argument("--port", default="/dev/ttyACM0",
                    help="MC-101 USB-CDC console port")
    args = ap.parse_args()

    h, dsp_asm, isa = load_modules()
    tbl = isa.Table.load(quarantine="off")
    d = json.loads(args.prog.read_text(encoding="utf-8"))
    words = [int(w) & 0xFFFF for w in d["words"]]
    digest = hashlib.sha256(bytearray(sum([[x & 0xFF, x >> 8] for x in words], []))).hexdigest()
    print(f"candidate: {args.prog} words={len(words)} sha256(words)={digest}")

    dt_zero = sorted(set(h.extract_dt_cells(words)) | set(range(0x0000, 0x0080)) | set(range(0x2000, 0x2080)))
    suites = {int(s.strip()) for s in args.suites.split(",") if s.strip()}

    har = h.Mc101Harness(args.port)
    rc = 0
    try:
        dispatch = {
            1: suite_1_svf_5_modes,
            2: suite_2_tvf_and_dual_svf,
            3: suite_3_exp_and_lin_curves,
            4: suite_4_guarded_reset,
            5: suite_5_mix_tail_shuttle_heartbeat,
        }
        for num in sorted(suites):
            if num not in dispatch:
                raise SystemExit(f"Unknown suite {num}; expected 1..5")
            if not dispatch[num](h, dsp_asm, tbl, har, words, dt_zero):
                rc = 1
    finally:
        har.close()

    print(f"\nCERT {'PASS' if rc == 0 else 'FAIL'}")
    return rc


if __name__ == "__main__":
    sys.exit(main())
