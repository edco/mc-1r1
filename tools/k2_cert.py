#!/usr/bin/env python3
"""
4-suite live DSP2 silicon certification harness for `k2_dsp2_prog` (`stock:2`).

Modeled directly on `mc-1r1/tools/k1_cert.py` using `dsp_silicon_harness.py`
(`DSP_HW_MAPS[2]`, `ENV_BASES[2]`, `write_bank6_cell`, `cell_arm_addr(2, ..., raw_view=True)`)
with an atomic single-capture layout:
  [setup prologue (PROLOGUE_HW=256)] + [k2_dsp2_prog linked at --prg-base 256] + [DT1 mirror readback]
and `dspcapture` `watch_addrs` capture so Bank-4 (MXM) and Bank-0/1 state are
read atomically before DSP2 resumes its idle engine.

Suites:
  1. Active Voice Strips 0/1/2 (biquad writeback, send matrix, indirect send bus, fade output)
  2. Muted Fade / Notify Blocks (mailbox free vs mailbox busy, send-bus clear)
  3. Epilogue Guarded `zero_clear` (`[a00c]==0` preserve vs `!=0` reset with `B1[h6+0]=0x00040000`)
  4. `mix_tail` + `a400..a403` indirect shuttle + heartbeat (`[a008] <- [e043]`)

usage: k2_cert.py [candidate.asm.json] [--suites 1,2,3,4] [--port /dev/ttyACM0]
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
WS = ROOT.parent    # workspace root
HARNESS = HERE / "dsp_silicon_harness.py"
RPR_ASM = WS / "roland-plugout-reveng" / "asm"
DEFAULT_ASM = ROOT / "target" / "dsp-edsl" / "k2_dsp2_prog.asm.json"

CHAN = 2
PROLOGUE_HW = 256
RB_MIRROR_BASE = 0x2700

# Fixed layout cells from `mc-1r1/dsp/k2_dsp2.rs`.
VOICE_IN_L = 0x2030
VOICE_IN_R = 0x2031
BUS_IN_L = 0x81FE
BUS_IN_R = 0x81FF
BUS_ACC_L = 0x85FE
BUS_ACC_R = 0x85FF
PASS_IN = 0x81FC
PASS_OUT_L = 0x85FC
PASS_OUT_R = 0x85FD
SEND_MATRIX = (0x8480, 0x8481, 0x8482, 0x8483)
SHUTTLE_DST = (0xA400, 0xA401, 0xA402, 0xA403)
SHUTTLE_SRC = (0xA404, 0xA405, 0xA406, 0xA407)
STAGE_BUS_L = 0x2305
STAGE_BUS_R = 0x2306

MAILBOX_HEARTBEAT = 0xA008
MAILBOX_MUTE_SLOT = 0xA009
MAILBOX_MUTE_FLAG = 0xA00A
MAILBOX_RESET_SLOT = 0xA00B
MAILBOX_RESET_REQ = 0xA00C

C_FB_PTR = 0xA44E
C_GAIN_RATE = 0xA48E
C2_A0 = 0xA4CE
C2_A1 = 0xA50E
C2_A2 = 0xA54E
C2_B2 = 0xA58E
C2_B1 = 0xA5CE
C2_G = 0xA60E
C1_A1 = 0xA64E
C1_B1 = 0xA68E
C1_B2 = 0xA6CE
C3_MID = 0xA74E
C3_ROT = 0xA78E

IDX_ONE = 1.0 / 16384.0
MUTE_NOTIFIED = 2.0 / 16384.0
PAN_OFFSET = 9
SEND_PTR_OFFSET = 10


def load_modules():
    spec = importlib.util.spec_from_file_location("dsp_silicon_harness", HARNESS)
    h = importlib.util.module_from_spec(spec)
    sys.modules["dsp_silicon_harness"] = h
    spec.loader.exec_module(h)
    sys.path.insert(0, str(RPR_ASM))
    import asm as dsp_asm
    import isa
    return h, dsp_asm, isa


def idx_f(slot: int) -> float:
    return slot / 16384.0


def poke_dpc_f32(h, har, cell: int, val: float) -> None:
    har.poke(h.cell_arm_addr(CHAN, cell, raw_view=False), h.f32_to_u32(val))


def assemble_setup(
    dsp_asm,
    tbl,
    voice: int,
    h7_base: int,
    b4_writes: dict[int, float],
    dt_writes: dict[int, float] | None = None,
) -> list[int]:
    lines = [
        f"hset h5, #{idx_f(voice)}",
        f"hset h6, #{idx_f(voice * 12)}",
        f"hset h7, #{idx_f(h7_base)}",
    ]
    all_writes: dict[int, float] = {}
    if dt_writes:
        all_writes.update(dt_writes)
    all_writes.update(b4_writes)
    for addr, val in sorted(all_writes.items()):
        lines.append(f"mov r0, #{val}")
        lines.append(f"st r0, [{addr:04x}]")
    res = dsp_asm.assemble("\n".join(lines), tbl)
    if not res.ok:
        raise RuntimeError(f"setup assemble failed: {res.errors}")
    w = res.words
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
    body = list(prog_words)
    if not rb_addrs:
        return prologue_w + body

    halt_idx = None
    for i in range(len(body) - 2):
        if body[i] == 0x0A02 and body[i + 1] == 0xFF70 and body[i + 2] == 0x001F:
            halt_idx = i
            break
    if halt_idx is None:
        raise RuntimeError("could not locate section-0 `0a02 ff70 001f` halt in program")

    if halt_idx >= 3 and body[halt_idx - 3:halt_idx] == [0x0C03, 0x8FE0, 0xA008]:
        patch_at = halt_idx - 3
        pad = [0x0001, 0x0001]
    elif halt_idx >= 2 and body[halt_idx - 2:halt_idx] == [0x0C02, 0x8D08]:
        patch_at = halt_idx - 2
        pad = [0x0001]
    else:
        raise RuntimeError(
            f"expected `st r0, [a008]` or `ldb5ds r0, 8, 0` before halt, got {[hex(x) for x in body[max(0, halt_idx-3):halt_idx+2]]}"
        )
    epilogue_pc = len(body)
    delta = epilogue_pc - (patch_at + 3)
    jmp_w = dsp_asm.assemble(f"jmp .{delta:+d}@0", tbl).words
    assert len(jmp_w) == 3, f"expected 3-word jmp, got {jmp_w}"

    rb_lines = ["st r0, [a008]"]
    for i, addr in enumerate(rb_addrs):
        rb_lines.append(f"ld r0, [{addr:04x}]")
        rb_lines.append(f"st r0, [{RB_MIRROR_BASE + i:04x}]")
    rb_lines.append("f7 r7, r0")
    rb_res = dsp_asm.assemble("\n".join(rb_lines), tbl)
    if not rb_res.ok:
        raise RuntimeError(f"readback assemble failed: {rb_res.errors}")
    body[patch_at:halt_idx + 2] = jmp_w + pad
    return prologue_w + body + rb_res.words


def run_dsp2_case(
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
    rb_addrs: list[int] | None = None,
    dt_zero_cells: list[int] | None = None,
    nsamp: int = 2,
) -> dict[int, int]:
    """Return map `{addr: raw_u32}` captured atomically at the end of `nsamp` samples."""
    hw2 = h.DSP_HW_MAPS[CHAN]
    if dt_zero_cells:
        h.zero_dt_cells_on_dsp(har, CHAN, dt_zero_cells, None, None)

    for off in (0x008, 0x009, 0x00A, 0x00B, 0x00C):
        har.poke(hw2.dpc_ieee + off * 4, 0)

    for cell, val in b6_seeds.items():
        h.write_bank6_cell(har, CHAN, cell, val)

    dsp_dpc: dict[int, float] = {}
    for cell, val in dpc_seeds.items():
        if (cell & 0x1FFF) < 0x0400:
            poke_dpc_f32(h, har, cell, val)
        else:
            dsp_dpc[cell] = val

    merged_dt = dict(dt_seeds) if dt_seeds else {}
    merged_dt.update(dsp_dpc)
    rb_list = list(rb_addrs) if rb_addrs else []
    prologue = assemble_setup(dsp_asm, tbl, voice, h7_base, b4_seeds, merged_dt)
    wrapped = splice_atomic_image(dsp_asm, tbl, prologue, prog_words, rb_list)

    watches = [
        h.cell_arm_addr(CHAN, MAILBOX_HEARTBEAT, raw_view=True),
        h.cell_arm_addr(CHAN, MAILBOX_RESET_REQ, raw_view=True),
        h.cell_arm_addr(CHAN, MAILBOX_MUTE_SLOT, raw_view=True),
        h.cell_arm_addr(CHAN, MAILBOX_MUTE_FLAG, raw_view=True),
    ] + [h.cell_arm_addr(CHAN, RB_MIRROR_BASE + i, raw_view=True) for i in range(len(rb_list))]
    assert len(watches) <= 16, f"too many watches ({len(watches)} > 16)"

    har.dspload(CHAN, wrapped, stage_only=True)
    rows = har.dspcapture(CHAN, len(wrapped), watches, [[] for _ in range(nsamp)])
    snap = rows[-1]
    out = {
        MAILBOX_HEARTBEAT: snap[0],
        MAILBOX_RESET_REQ: snap[1],
        MAILBOX_MUTE_SLOT: snap[2],
        MAILBOX_MUTE_FLAG: snap[3],
    }
    for i, addr in enumerate(rb_list):
        out[addr] = snap[4 + i]
    return out


def check_close(h, label: str, raw: int, expected: float, tol: float = 2e-4) -> bool:
    actual = h.raw_to_float(raw)
    diff = abs(actual - expected)
    ok = diff <= tol
    if not ok:
        print(f"    DIFF {label}: actual={actual:.7f} (0x{raw:08x}) expected={expected:.7f} diff={diff:.3e}")
    return ok


def suite_1_active_strips(h, dsp_asm, tbl, har, words: list[int], dt_zero: list[int]) -> bool:
    print("\n=== SUITE 1: Active Voice Strips 0/1/2 (biquad + send bus + send matrix + fade) ===")
    voice, h7 = 1, 0x0040
    h6 = voice * 12
    fb_base = 0x0020
    send_bus = 0x0030
    next_b4 = 0x0050

    dt_seeds = {
        0x2000 + h6 + 0: IDX_ONE,  # active flag = 1
        0x2000 + h6 + 1: 0.0,      # notified = 0
        0x2000 + h6 + 2: 1.0,      # gain smoother = 1.0
        VOICE_IN_L: 0.5,
        VOICE_IN_R: -0.25,
    }
    # Pass-through biquad: C1_A1=0, C3_MID=0, C2_A0=1, all other coeffs=0.
    # Actually emit_biquad_voice_strip does: s1 = in*c64 + s0*c64 + y1, s2 = s2_pre*c74 + in,
    # x = s2*c4c + ..., o = x * g_cur * g_pan. So C2_A0=1.0 passes `in` cleanly through!
    dpc_seeds = {
        C_FB_PTR: idx_f(fb_base),
        C_GAIN_RATE: 0.0,
        C2_A0: 1.0,
        C2_A1: 0.0,
        C2_A2: 0.0,
        C2_B1: 0.0,
        C2_B2: 1.0,
        C2_G: 0.0,
        C1_A1: 0.0,
        C1_B1: 0.0,
        C1_B2: 0.0,
        C3_MID: 0.0,
        C3_ROT: 0.0,
    }
    dt_seeds[MAILBOX_RESET_REQ] = 0.0
    b6_seeds = {
        0xC000 + h7 + 0: 1.0,           # active = 1.0 (fade = 1*(2-1) = 1.0)
        0xC000 + h7 + 2: 0.5,           # send_a
        0xC000 + h7 + 3: 0.0,           # send_b
        0xC000 + h7 + 4: 0.0,           # fb L
        0xC000 + h7 + 5: 0.5,           # s_diag L
        0xC000 + h7 + 6: 0.0,           # fb R
        0xC000 + h7 + 7: 0.5,           # s_diag R
        0xC000 + h7 + 8: 1.0,           # g_tgt
        0xC000 + h7 + PAN_OFFSET: 1.0,  # g_pan
        0xC000 + h7 + SEND_PTR_OFFSET: idx_f(send_bus),
        # Strip 1 & 2 run with h7 = next_b4 after Strip 0's fade advances h7.
        0xC000 + next_b4 + 0: 1.0,      # next-stage active = 1.0
        0xC000 + next_b4 + 8: 1.0,      # next-stage g_tgt
        0xC000 + next_b4 + PAN_OFFSET: 1.0,
        0xC000 + next_b4 + SEND_PTR_OFFSET: idx_f(send_bus),
    }
    b4_seeds = {
        0x8000 + fb_base: 0.0,
        0x8000 + fb_base + 1: 0.0,
        0x8000 + next_b4 + 0: 0.25,
        0x8000 + next_b4 + 1: -0.5,
        SEND_MATRIX[0]: 0.0,
        SEND_MATRIX[1]: 0.0,
        SEND_MATRIX[2]: 0.0,
        SEND_MATRIX[3]: 0.0,
    }
    # Bank-5 slot `[h5 + 14]` holds `next_b4` pointer.
    dt_seeds[0xA000 + voice + 14] = idx_f(next_b4)

    out = run_dsp2_case(
        h, dsp_asm, tbl, har, words,
        voice=voice, h7_base=h7, dt_zero_cells=dt_zero,
        dpc_seeds=dpc_seeds, b6_seeds=b6_seeds, b4_seeds=b4_seeds, dt_seeds=dt_seeds,
        rb_addrs=[
            0x8000 + fb_base, 0x8000 + fb_base + 1,
            0x8000 + send_bus, 0x8000 + send_bus + 1,
            STAGE_BUS_L, STAGE_BUS_R,
            SEND_MATRIX[0], SEND_MATRIX[1],
            0x2000 + h6 + 0,
        ],
        nsamp=1,
    )
    # Bypass adds next_b4 (0.25, -0.5) to fb_base; Strip 0 adds (0.5, -0.25) to fb_base;
    # Strip 1 adds fade output (0.25, -0.5) to fb_base & writes send_bus;
    # Strip 2 writes fade output (0.25, -0.5) to send_bus and leaves STAGE_BUS = (0.25, -0.5).
    ok = check_close(h, "fb_base L", out[0x8000 + fb_base], 1.0)
    ok &= check_close(h, "fb_base R", out[0x8000 + fb_base + 1], -1.25)
    ok &= check_close(h, "send_bus L", out[0x8000 + send_bus], 0.25)
    ok &= check_close(h, "send_bus R", out[0x8000 + send_bus + 1], -0.5)
    ok &= check_close(h, "STAGE_BUS L", out[STAGE_BUS_L], 0.25)
    ok &= check_close(h, "STAGE_BUS R", out[STAGE_BUS_R], -0.5)
    ok &= check_close(h, "B1[h6+0] active", out[0x2000 + h6 + 0], IDX_ONE, tol=1e-6)
    print(f"  active strips 0/1/2: {'PASS' if ok else 'FAIL'}  fb=({h.raw_to_float(out[0x8000+fb_base]):.4f},{h.raw_to_float(out[0x8000+fb_base+1]):.4f}) hb=0x{out[MAILBOX_HEARTBEAT]:08x}")
    return ok


def suite_2_muted_fade_notify(h, dsp_asm, tbl, har, words: list[int], dt_zero: list[int]) -> bool:
    print("\n=== SUITE 2: Muted Fade / Notify Blocks (mailbox free vs busy) ===")
    voice, h7, send_bus, next_b4 = 2, 0x0040, 0x0030, 0x0050
    h6 = voice * 12

    base_b6 = {0xC000 + h7 + SEND_PTR_OFFSET: idx_f(send_bus)}
    base_b4 = {0x8000 + send_bus: 0.75, 0x8000 + send_bus + 1: -0.75}
    base_dt = {
        0x2000 + h6 + 0: 0.0,  # muted
        0x2000 + h6 + 1: 0.0,  # not yet notified
        STAGE_BUS_L: 0.5,
        STAGE_BUS_R: -0.5,
        0xA000 + voice + 14: idx_f(next_b4),
    }

    # Case A: mailbox free ([a00a] == 0)
    dt_a = dict(base_dt)
    dt_a.update({MAILBOX_MUTE_FLAG: 0.0, MAILBOX_MUTE_SLOT: 0.0, MAILBOX_RESET_REQ: 0.0})
    out_a = run_dsp2_case(
        h, dsp_asm, tbl, har, words,
        voice=voice, h7_base=h7, dt_zero_cells=dt_zero,
        dpc_seeds={C3_ROT: 0.0},
        b6_seeds=base_b6, b4_seeds=base_b4, dt_seeds=dt_a,
        rb_addrs=[
            0x8000 + send_bus, 0x8000 + send_bus + 1,
            STAGE_BUS_L, STAGE_BUS_R, 0x2000 + h6 + 1,
            MAILBOX_MUTE_SLOT, MAILBOX_MUTE_FLAG,
        ],
        nsamp=1,
    )
    a_ok = check_close(h, "free send_bus L", out_a[0x8000 + send_bus], 0.0)
    a_ok &= check_close(h, "free send_bus R", out_a[0x8000 + send_bus + 1], 0.0)
    a_ok &= check_close(h, "free STAGE_BUS L", out_a[STAGE_BUS_L], 0.0)
    a_ok &= check_close(h, "free STAGE_BUS R", out_a[STAGE_BUS_R], 0.0)
    a_ok &= check_close(h, "free [a009] slot", out_a[MAILBOX_MUTE_SLOT], idx_f(voice), tol=1e-6)
    a_ok &= check_close(h, "free [a00a] flag", out_a[MAILBOX_MUTE_FLAG], IDX_ONE, tol=1e-6)
    a_ok &= check_close(h, "free B1[h6+1]", out_a[0x2000 + h6 + 1], MUTE_NOTIFIED, tol=1e-6)
    print(f"  mailbox free: {'PASS' if a_ok else 'FAIL'}")

    # Case B: mailbox busy ([a00a] != 0)
    dt_b = dict(base_dt)
    dt_b.update({MAILBOX_MUTE_FLAG: IDX_ONE, MAILBOX_MUTE_SLOT: idx_f(7), MAILBOX_RESET_REQ: 0.0})
    out_b = run_dsp2_case(
        h, dsp_asm, tbl, har, words,
        voice=voice, h7_base=h7, dt_zero_cells=dt_zero,
        dpc_seeds={C3_ROT: 0.0},
        b6_seeds=base_b6, b4_seeds=base_b4, dt_seeds=dt_b,
        rb_addrs=[0x8000 + send_bus, 0x2000 + h6 + 1],
        nsamp=1,
    )
    b_ok = check_close(h, "busy send_bus L", out_b[0x8000 + send_bus], 0.0)
    b_ok &= check_close(h, "busy [a009] kept", out_b[MAILBOX_MUTE_SLOT], idx_f(7), tol=1e-6)
    b_ok &= check_close(h, "busy B1[h6+1] kept", out_b[0x2000 + h6 + 1], 0.0)
    print(f"  mailbox busy: {'PASS' if b_ok else 'FAIL'}")
    return a_ok and b_ok


def suite_3_guarded_zero_clear(h, dsp_asm, tbl, har, words: list[int], dt_zero: list[int]) -> bool:
    print("\n=== SUITE 3: Epilogue Guarded zero_clear (h6 = h5*12, B1[h6+0] = 0x00040000) ===")
    target_voice = 3
    h6 = target_voice * 12
    dt_seed = {
        **{h6 + i: 0.5 for i in range(6)},
        **{0x2000 + h6 + i: -0.5 for i in range(9)},
        0x2000 + 0: 0.0,  # voice 0 muted so strips skip fast
    }
    b6 = {0xC000 + 0x40 + SEND_PTR_OFFSET: idx_f(0x0030)}

    # Case A: [a00c] == 0 -> preserve
    dt_seed_a = dict(dt_seed)
    dt_seed_a[MAILBOX_RESET_SLOT] = idx_f(target_voice)
    dt_seed_a[MAILBOX_RESET_REQ] = 0.0
    out_a = run_dsp2_case(
        h, dsp_asm, tbl, har, words,
        voice=0, h7_base=0x0040, dt_zero_cells=dt_zero,
        dpc_seeds={C3_ROT: 0.0},
        b6_seeds=b6, b4_seeds={}, dt_seeds=dt_seed_a,
        rb_addrs=[h6 + 0, 0x2000 + h6 + 0, 0x2000 + h6 + 8],
        nsamp=2,
    )
    a_ok = check_close(h, "no-reset B0[h6+0]", out_a[h6 + 0], 0.5)
    a_ok &= check_close(h, "no-reset B1[h6+0]", out_a[0x2000 + h6 + 0], -0.5)
    a_ok &= check_close(h, "no-reset B1[h6+8]", out_a[0x2000 + h6 + 8], -0.5)
    print(f"  [a00c]==0 (preserve): {'PASS' if a_ok else 'FAIL'}")

    # Case B: [a00c] != 0 -> zero B0[0..5], B1[0]=0x00040000, B1[1..8]=0, clear [a00c]
    dt_seed_b = dict(dt_seed)
    dt_seed_b[MAILBOX_RESET_SLOT] = idx_f(target_voice)
    dt_seed_b[MAILBOX_RESET_REQ] = 1.0
    out_b = run_dsp2_case(
        h, dsp_asm, tbl, har, words,
        voice=0, h7_base=0x0040, dt_zero_cells=dt_zero,
        dpc_seeds={C3_ROT: 0.0},
        b6_seeds=b6, b4_seeds={}, dt_seeds=dt_seed_b,
        rb_addrs=[h6 + 0, h6 + 5, 0x2000 + h6 + 0, 0x2000 + h6 + 1, 0x2000 + h6 + 8, MAILBOX_RESET_REQ],
        nsamp=2,
    )
    b_ok = check_close(h, "reset B0[h6+0]", out_b[h6 + 0], 0.0)
    b_ok &= check_close(h, "reset B0[h6+5]", out_b[h6 + 5], 0.0)
    b_ok &= check_close(h, "reset B1[h6+0]==IDX_ONE", out_b[0x2000 + h6 + 0], IDX_ONE, tol=1e-6)
    b_ok &= check_close(h, "reset B1[h6+1]", out_b[0x2000 + h6 + 1], 0.0)
    b_ok &= check_close(h, "reset B1[h6+8]", out_b[0x2000 + h6 + 8], 0.0)
    b_ok &= check_close(h, "reset cleared [a00c]", out_b[MAILBOX_RESET_REQ], 0.0)
    print(f"  [a00c]!=0 (zero_clear): {'PASS' if b_ok else 'FAIL'}")
    return a_ok and b_ok


def suite_4_mix_tail_shuttle_heartbeat(h, dsp_asm, tbl, har, words: list[int], dt_zero: list[int]) -> bool:
    print("\n=== SUITE 4: mix_tail + a400..a403 Indirect Shuttle + Heartbeat ([a008]) ===")
    b6 = {0xC000 + 0x40 + SEND_PTR_OFFSET: idx_f(0x0030)}
    out = run_dsp2_case(
        h, dsp_asm, tbl, har, words,
        voice=0, h7_base=0x0040, dt_zero_cells=dt_zero,
        dpc_seeds={
            C3_ROT: 0.0,
            MAILBOX_RESET_REQ: 0.0,
            SHUTTLE_SRC[0]: idx_f(0x0010),
            SHUTTLE_SRC[1]: idx_f(0x0011),
            SHUTTLE_SRC[2]: idx_f(0x0012),
            SHUTTLE_SRC[3]: idx_f(0x0013),
        },
        b6_seeds=b6,
        b4_seeds={
            PASS_IN: 0.625,
            BUS_IN_L: 0.25, BUS_IN_R: -0.5,
            BUS_ACC_L: 0.125, BUS_ACC_R: 0.25,
        },
        dt_seeds={
            0x2000 + 0: 0.0,
            0x0010: 0.125, 0x0011: 0.25, 0x2012: 0.375, 0x2013: 0.5,
        },
        rb_addrs=[PASS_OUT_L, PASS_OUT_R, BUS_ACC_L, BUS_ACC_R, *SHUTTLE_DST],
        nsamp=2,
    )
    ok = check_close(h, "85fc", out[PASS_OUT_L], 0.625)
    ok &= check_close(h, "85fd", out[PASS_OUT_R], 0.625)
    ok &= check_close(h, "85fe", out[BUS_ACC_L], 0.375)
    ok &= check_close(h, "85ff", out[BUS_ACC_R], -0.25)
    for cell, exp in zip(SHUTTLE_DST, (0.125, 0.25, 0.375, 0.5)):
        ok &= check_close(h, f"shuttle 0x{cell:04x}", out[cell], exp)
    hb = out[MAILBOX_HEARTBEAT]
    hb_ok = hb != 0
    if not hb_ok:
        print("    DIFF heartbeat [a008]: got 0x00000000, expected non-zero ROM [e043]")
    ok &= hb_ok
    print(f"  mix_tail+shuttle+heartbeat: {'PASS' if ok else 'FAIL'}  [a008]=0x{hb:08x}")
    return ok


def main() -> int:
    ap = argparse.ArgumentParser(description="4-suite live DSP2 cert harness for k2_dsp2_prog")
    ap.add_argument("prog", nargs="?", type=Path, default=DEFAULT_ASM,
                    help="Compiled k2_dsp2_prog.asm.json image")
    ap.add_argument("--suites", default="1,2,3,4",
                    help="Comma-separated suite numbers to run (1..4)")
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
            1: suite_1_active_strips,
            2: suite_2_muted_fade_notify,
            3: suite_3_guarded_zero_clear,
            4: suite_4_mix_tail_shuttle_heartbeat,
        }
        for num in sorted(suites):
            if num not in dispatch:
                raise SystemExit(f"Unknown suite {num}; expected 1..4")
            if not dispatch[num](h, dsp_asm, tbl, har, words, dt_zero):
                rc = 1
    finally:
        har.close()

    print(f"\nCERT {'PASS' if rc == 0 else 'FAIL'}")
    return rc


if __name__ == "__main__":
    sys.exit(main())
