#!/usr/bin/env python3
"""Extract the real vendor DSP program segments from `sdram1.bin` via `ProgListPkt` / `ProgListEnt`.

Replaces the broken `scan5.py` chain-walk (which walked from offset 0 and returned
a constant 838 halfwords). Uses the Ghidra-verified `WriteDspProgAllImpl` (`0x0112_EAA2`)
and `StackWriteDspProg` (`0x0112_C3D2`) format:
  - `ProgListPkt` (8 B): `{ mode: u8, chan: u8, ent_cnt: u16, p_ents: u32 }`
  - `ProgListEnt` (16 B): `{ adrs: u32, byte_size: u32, max_size: u32, data_ptr: u32 }`
  - Halfword order: 32-bit words store high halfword first, low halfword second;
    when `adrs & 2 != 0`, the first `u32` stores the leading halfword in bits `[15:0]`.
  - `0x001F` is a 1-word special opcode (not a 31-word instruction).
"""
import collections
import json
import os
import re
import struct
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SDRAM = os.path.join(
    REPO, "mc-101-re", "vendor", "mc101_sys_v182", "extracts", "RPG69_C1A", "sdram1.bin"
)
RPR = os.path.join(REPO, "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "examples", "from_scratch", "emu"))
sys.path.insert(0, os.path.join(RPR, "asm"))
import dspcomp  # noqa: E402
import disasm  # noqa: E402
import isa  # noqa: E402

IMG_OFF = 0x20
VMA_BASE = 0x6100_0000


def is_valid_ent(raw: bytes, off: int, mode: int, vma_end: int) -> bool:
    if off < IMG_OFF or off + 16 > len(raw):
        return False
    adrs, sz, maxsz, data = struct.unpack_from("<4I", raw, off)
    if data < VMA_BASE or data >= vma_end or (data & 3) != 0:
        return False
    if sz == 0 or sz > 0x20000 or maxsz < sz or maxsz > 0x20000 or adrs > 0x20000:
        return False
    if mode == 0 and ((adrs & 1) or (sz & 1)):
        return False
    if mode == 1 and ((adrs & 7) or (sz & 7)):
        return False
    return IMG_OFF + (data - VMA_BASE) + sz <= len(raw)


def extract_hw_exact(raw: bytes, data_vma: int, adrs: int, byte_len: int) -> list[int]:
    off = IMG_OFF + (data_vma - VMA_BASE)
    out: list[int] = []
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


def walk_instructions(hw: list[int]) -> list[list[int]]:
    insns: list[list[int]] = []
    i = 0
    while i < len(hw):
        w0 = hw[i]
        if w0 == 0x001F:
            insns.append([w0])
            i += 1
            continue
        n = w0 & 0x1F
        if n == 0 or i + n > len(hw):
            raise ValueError(f"desync at halfword {i}/{len(hw)}: w0=0x{w0:04x}")
        insns.append(hw[i : i + n])
        i += n
    return insns


def main() -> None:
    raw = open(SDRAM, "rb").read()
    vma_end = VMA_BASE + len(raw) - IMG_OFF
    table = isa.Table.load()

    segs: dict[tuple[int, int], dict] = {}
    pkt_count_mode0 = 0
    pkt_count_mode1 = 0
    for off in range(IMG_OFF, len(raw) - 8, 4):
        w0, p_ents = struct.unpack_from("<2I", raw, off)
        mode, chan, cnt = w0 & 0xFF, (w0 >> 8) & 0xFF, (w0 >> 16) & 0xFFFF
        if mode not in (0, 1) or chan > 6 or not (1 <= cnt <= 256):
            continue
        if p_ents < VMA_BASE or p_ents >= vma_end or (p_ents & 3) != 0:
            continue
        eoff = IMG_OFF + (p_ents - VMA_BASE)
        if eoff + cnt * 16 > len(raw):
            continue
        if not all(is_valid_ent(raw, eoff + i * 16, mode, vma_end) for i in range(cnt)):
            continue
        if mode == 1:
            pkt_count_mode1 += 1
            continue
        pkt_count_mode0 += 1
        pkt_vma = VMA_BASE + off - IMG_OFF
        for i in range(cnt):
            adrs, sz, maxsz, data = struct.unpack_from("<4I", raw, eoff + i * 16)
            key = (data, sz)
            if key not in segs:
                segs[key] = {
                    "pkt_vma": pkt_vma,
                    "chan": chan,
                    "ent_idx": i,
                    "adrs": adrs,
                    "byte_size": sz,
                    "max_size": maxsz,
                    "start": data,
                    "words": sz // 2,
                }

    programs = []
    portable = []
    blocked = {}

    for idx, (_, meta) in enumerate(sorted(segs.items()), 1):
        hw = extract_hw_exact(raw, meta["start"], meta["adrs"], meta["byte_size"])
        insns = walk_instructions(hw)

        core_ok = 0
        core_fail = 0
        missing_classes = sorted(
            {
                ins[0] >> 5
                for ins in insns
                if ins != [0x001F] and _core_fails(ins)
            }
        )
        for ins in insns:
            if ins == [0x001F] or not _core_fails(ins):
                core_ok += 1
            else:
                core_fail += 1

        normal_flat = [w for ins in insns if ins != [0x001F] for w in ins]
        txt, rep = disasm.program(normal_flat, table, f"seg_{meta['start']:08x}")
        sig = collections.Counter()
        for pat, key in [
            (r"\[4[0-9a-f]{3}\]", "delay"),
            (r"\[6[0-9a-f]{3}\]", "iomd"),
            (r"\[8[0-9a-f]{3}\]", "mxm"),
            (r"\[c[0-9a-f]{3}\]", "param"),
            (r"\[22[0-9a-f]{2}\]", "mailbox"),
            (r"sqrt|log|exp|sin|tan", "sfu"),
            (r"\bmac\b", "mac"),
        ]:
            n_hits = len(re.findall(pat, txt))
            if n_hits:
                sig[key] = n_hits

        entry = {
            "id": idx,
            "start": meta["start"],
            "adrs": meta["adrs"],
            "chan": meta["chan"],
            "pkt_vma": meta["pkt_vma"],
            "words": meta["words"],
            "instr": len(insns),
            "frac": round(core_ok / max(1, len(insns)), 4),
            "missing_classes": [f"0x{c:03x}" for c in missing_classes],
            "sig": dict(sig),
        }
        programs.append(entry)
        if core_fail == 0:
            portable.append(idx)
        else:
            blocked[str(idx)] = f"missing classes {[f'0x{c:03x}' for c in missing_classes]}"

    out_override = None
    if "--out" in sys.argv:
        i = sys.argv.index("--out")
        out_override = sys.argv[i + 1]

    if out_override:
        os.makedirs(os.path.dirname(os.path.abspath(out_override)), exist_ok=True)
        with open(out_override, "w") as f:
            json.dump(programs, f, indent=1)
        print(f"Extracted {len(programs)} unique mode=0 segments -> {out_override}")
        return

    for out_path in [
        os.path.join(REPO, "mc-1r1", "dsp-model", "kernels", "programs.json"),
        os.path.join(REPO, "mc-1r1", "docs", "kernels", "programs.json"),
    ]:
        with open(out_path, "w") as f:
            json.dump(programs, f, indent=1)

    port_path = os.path.join(REPO, "mc-1r1", "dsp-model", "kernels", "portability.json")
    with open(port_path, "w") as f:
        json.dump({"portable": portable, "blocked": blocked}, f, indent=1)

    print(
        f"Extracted {len(programs)} unique mode=0 segments from {pkt_count_mode0} packets "
        f"(+{pkt_count_mode1} mode=1 packets): {len(portable)}/{len(programs)} 100% C-core decodable"
    )


def _core_fails(ins: list[int]) -> bool:
    try:
        dspcomp.decode(ins)
        return False
    except ValueError:
        return True


if __name__ == "__main__":
    main()
