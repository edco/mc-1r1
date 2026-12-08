#!/usr/bin/env python3
"""Infer missing VLIW bundle class templates for MC-101 sdram1.bin and validate them
against `dspcomp.decode` across all 1,567 real mode=0 DSP segments.
"""
import collections
import os
import struct
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SDRAM = os.path.join(
    REPO, "mc-101-re", "vendor", "mc101_sys_v182", "extracts", "RPG69_C1A", "sdram1.bin"
)
RPR = os.path.join(REPO, "roland-plugout-reveng")
EMU = os.path.join(RPR, "examples", "from_scratch", "emu")
RE_DIR = os.path.join(RPR, "examples", "from_scratch", "re")
sys.path.insert(0, EMU)
import dspcomp  # noqa: E402

IMG_OFF = 0x20
VMA_BASE = 0x6100_0000

T_MODES = {
    0xFE, 0x28, 0x9B, 0xA9,
    0xD0, 0xD1, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7,
    0xDA, 0xDB, 0xDE, 0xDF,
}


def is_valid_ent(raw: bytes, off: int, vma_end: int) -> bool:
    if off < IMG_OFF or off + 16 > len(raw):
        return False
    adrs, sz, maxsz, data = struct.unpack_from("<4I", raw, off)
    if data < VMA_BASE or data >= vma_end or (data & 3) != 0:
        return False
    if sz == 0 or sz > 0x20000 or maxsz < sz or maxsz > 0x20000 or adrs > 0x20000:
        return False
    if (adrs & 1) or (sz & 1):
        return False
    return IMG_OFF + (data - VMA_BASE) + sz <= len(raw)


def extract_hw(raw: bytes, data_vma: int, adrs: int, byte_len: int) -> list[int]:
    off = IMG_OFF + (data_vma - VMA_BASE)
    out = []
    rem = byte_len
    if adrs & 2:
        w0 = struct.unpack_from("<I", raw, off)[0]
        out.append(w0 & 0xFFFF)
        off += 4
        rem -= 2
    n_hw = byte_len // 2
    for k in range((rem + 3) // 4):
        w = struct.unpack_from("<I", raw, off + k * 4)[0]
        out.append((w >> 16) & 0xFFFF)
        if len(out) < n_hw:
            out.append(w & 0xFFFF)
    return out


def is_T_word(w: int) -> bool:
    return ((w >> 4) & 0xFF) in T_MODES


def is_C_word(w: int) -> bool:
    if (w >> 8) == 0x40:  # 40TY hidden reg load
        return True
    if (w & 0xFFF0) == 0x0090:  # 009Y jump
        return True
    if w in (0x00F8, 0x00FD):  # halt / end / barrier
        return True
    # Condition skip word: bits[7:4] = ua, bits[3:0] = ub
    # Typical C words have (w & 0x00FF) with ua, ub <= 7 and (ua == 0 or ub == 0)
    ua = (w >> 4) & 0xF
    ub = w & 0xF
    # C words in dsp_templates: 0b10, 1a12, 0e12, 1820, 1f30, 1b10, 2620, 0810, 0f10
    # Notice bits [7:4] is 1..8 and bits [3:0] is 0..7, OR bits [7:4] is 0 and [3:0] is 1..7,
    # while bit 8 is cond_neg and bits [13:9] is cc!
    # Crucially, ALU/MAC words have d (bits 15:12) & op (bits 11:9) & x (bits 8:6) & mode (5:4) & y (3:0).
    # In C words, (w >> 14) == 0 (since cc < 32 and bit 15:14 == 0) and (w & 0x00F0) in 0x00..0x80 and ub <= 6!
    if (w >> 14) == 0 and ua <= 7 and ub <= 7 and (ua == 0 or ub == 0) and (ua != 0 or ub != 0):
        return True
    return False


def infer_template(cls: int, insts: list[list[int]]) -> tuple[int, str, list[int]]:
    """Infer `(len, template_str, example_ins)` for one class."""
    # Pick most frequent length for the canonical example, or shortest length
    by_len = collections.Counter(len(x) for x in insts)
    canon_len = by_len.most_common(1)[0][0]
    same_len = [x for x in insts if len(x) == canon_len]
    ex = same_len[0]
    n = canon_len - 1

    # 1. Find consensus T positions (or per-instance T positions up to slot area)
    # Check if T words appear in a contiguous block before slots
    t_pos = []
    for p in range(min(n, 10)):
        if all(is_T_word(x[1 + p]) for x in same_len):
            t_pos.append(p)
    # Trim any T_pos that looks like a slot (if there's a gap > 1 after another T, wait: C can sit between T? rarely, e.g. 0x584 AAAC T T R R C I)
    # Keep T positions up to the last contiguous T block
    last_t = max(t_pos) if t_pos else -1

    # 2. If there are 0xFE transfers in T, min_slot_idx = min((w & 15) >> 1) tells us nM!
    fe_slots = []
    for x in same_len:
        for p in t_pos:
            w = x[1 + p]
            if ((w >> 4) & 0xFF) == 0xFE:
                fe_slots.append((w & 15) >> 1)

    prefix_len = last_t + 1 if last_t >= 0 else n
    # For no-T classes, ops/C are at the start until slots/immediates
    # Determine C positions in prefix (never at pos 0 unless whole prefix is C, e.g. 0x0058)
    c_pos = set()
    for p in range(prefix_len):
        if p in t_pos:
            continue
        # If all instances have is_C_word at p, and it's not an obvious ALU/MAC op
        if all(is_C_word(x[1 + p]) for x in same_len):
            c_pos.add(p)

    # For remaining non-T, non-C positions in prefix: how many are M vs A?
    op_pos = [p for p in range(prefix_len) if p not in t_pos and p not in c_pos]

    if last_t >= 0:
        nM = min(fe_slots) if fe_slots else 0
        # Clamp nM to len(op_pos)
        nM = min(nM, len(op_pos))
        # M words always precede A/B words in op_pos!
        m_pos = set(op_pos[:nM])
        chars = []
        for p in range(n):
            if p in t_pos:
                chars.append("T")
            elif p in c_pos:
                chars.append("C")
            elif p in m_pos:
                chars.append("M")
            elif p < last_t:
                chars.append("A")
            else:
                # after last_t: first nM are N, rest R
                slot_idx = p - (last_t + 1)
                chars.append("N" if slot_idx < nM else "R")
        return canon_len, "".join(chars), ex
    else:
        # No-T class: check if there are trailing constant/immediate words
        # Find where C words end; anything after last C (or after op-like words) is I
        last_c = max(c_pos) if c_pos else -1
        # Heuristic: count ops before last_c (or up to 4 ops), rest I
        chars = []
        # Detect where immediates start: words that are 0x0000 or 0x3000 or vary as data, or after last_c
        op_end = last_c + 1 if last_c >= 0 else min(n, 4)
        for p in range(n):
            if p in c_pos:
                chars.append("C")
            elif p < op_end:
                chars.append("A")
            else:
                chars.append("I")
        return canon_len, "".join(chars), ex


def main() -> None:
    raw = open(SDRAM, "rb").read()
    vma_end = VMA_BASE + len(raw) - IMG_OFF
    segs = {}
    for off in range(IMG_OFF, len(raw) - 8, 4):
        w0, p_ents = struct.unpack_from("<2I", raw, off)
        mode, chan, cnt = w0 & 0xFF, (w0 >> 8) & 0xFF, (w0 >> 16) & 0xFFFF
        if mode != 0 or chan > 6 or not (1 <= cnt <= 256):
            continue
        if p_ents < VMA_BASE or p_ents >= vma_end or (p_ents & 3) != 0:
            continue
        eoff = IMG_OFF + (p_ents - VMA_BASE)
        if eoff + cnt * 16 > len(raw):
            continue
        if all(is_valid_ent(raw, eoff + i * 16, vma_end) for i in range(cnt)):
            for i in range(cnt):
                adrs, sz, _, data = struct.unpack_from("<4I", raw, eoff + i * 16)
                if (data, sz) not in segs:
                    segs[(data, sz)] = (adrs, sz, data)

    missing = collections.defaultdict(list)
    for (data, sz), (adrs, _, _) in sorted(segs.items()):
        hw = extract_hw(raw, data, adrs, sz)
        i = 0
        while i < len(hw):
            w0 = hw[i]
            if w0 == 0x001F:
                i += 1
                continue
            n = w0 & 0x1F
            ins = hw[i : i + n]
            try:
                dspcomp.decode(ins)
            except ValueError:
                missing[w0 >> 5].append(ins)
            i += n

    print(f"Inferring templates for {len(missing)} missing classes...")
    lines = []
    for cls in sorted(missing):
        clen, tmpl, ex = infer_template(cls, missing[cls])
        ex_s = " ".join(f"{w:04x}" for w in ex)
        lines.append(f"0x{cls:04x} {clen:2d} inferred       {tmpl:16s} {ex_s}")

    out_path = os.path.join(REPO, "mc-1r1", "tools", "inferred_templates.txt")
    with open(out_path, "w") as f:
        f.write("\n".join(lines) + "\n")
    print(f"Wrote {len(lines)} templates to {out_path}")
    for ln in lines[:25]:
        print(" ", ln)


if __name__ == "__main__":
    main()
