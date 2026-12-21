#!/usr/bin/env python3
"""Pack multiple independently-scheduled eDSL `.asm.json` sections into a single
multi-entry DSP PRG RAM image using the vendor `0x001F, 0x0001` barrier.

Matches the MC-101 stock firmware (`WriteDspProgAllImpl` 0x0112_EAA2 /
`StackWriteDspProg` 0x0112_C3D2) layout verified across all 12 system programs
(`seg 1, 2, 3, 4, 24, 25, 27, 28, 41, 42, 48, 65`) and DSP2/4/5 silicon:
  - Sections are copied verbatim into a single halfword stream.
  - Adjacent sections are separated by `[0x001F, 0x0001]` (the 1-word barrier
    followed by a 1-word NOP; note `0x001F` aborts standalone fall-through).
  - Byte/halfword entry offsets are recorded for each packed section.
  - Optional `--bin-out` emits 32-bit LE words in `StackWriteDspProg` order
    (high halfword in bits [31:16], low halfword in bits [15:0]; when `adrs & 2 != 0`,
    the first u32 places the leading halfword in bits [15:0]).

Usage:
    python3 mc-1r1/tools/pack_dsp_system.py --chan 0 --adrs 0x0000 \
        --section exp=mc-1r1/target/dsp-edsl/k1_exp_curve.asm.json \
        --section tail=mc-1r1/target/dsp-edsl/k1_mix_tail.asm.json \
        --out mc-1r1/target/dsp-edsl/k1_packed.asm.json

    python3 mc-1r1/tools/pack_dsp_system.py --selftest
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
RPR = ROOT.parent / "roland-plugout-reveng"

BARRIER = [0x001F, 0x0001]


def load_words(path: Path) -> list[int]:
    data = json.loads(path.read_text())
    raw_words = data.get("words")
    if not isinstance(raw_words, list):
        raise ValueError(f"{path}: missing integer list field 'words'")
    return [int(w, 16) if isinstance(w, str) else int(w) & 0xFFFF for w in raw_words]


def pack_sections(
    sections: list[tuple[str, list[int]]],
    chan: int,
    adrs: int,
) -> dict:
    if not (0 <= chan <= 6):
        raise ValueError(f"chan must be 0..6, got {chan}")
    if adrs < 0 or (adrs & 1):
        raise ValueError(f"adrs must be non-negative and even (halfword-aligned), got {adrs:#x}")
    if not sections:
        raise ValueError("at least one section is required")

    words: list[int] = []
    entries: list[dict] = []
    base_hw = adrs // 2

    for idx, (name, sec_words) in enumerate(sections):
        if idx > 0:
            words.extend(BARRIER)
        off_hw = len(words)
        words.extend(sec_words)
        entries.append(
            {
                "name": name,
                "offset_hw": off_hw,
                "offset_bytes": off_hw * 2,
                "prg_hw": base_hw + off_hw,
                "prg_byte": adrs + off_hw * 2,
                "word_count": len(sec_words),
            }
        )

    return {
        "schema": "mc1r1-dsp-packed/v1",
        "chan": chan,
        "adrs": adrs,
        "barrier": BARRIER,
        "word_count": len(words),
        "byte_count": len(words) * 2,
        "entries": entries,
        "words": words,
    }


def encode_stack_write_words(words: list[int], adrs: int) -> bytes:
    """Encode halfwords in `StackWriteDspProg` u32 LE stream order."""
    out = bytearray()
    i = 0
    n = len(words)
    if (adrs & 2) and i < n:
        out.extend(struct.pack("<I", words[i] & 0xFFFF))
        i += 1
    while i < n:
        hi = words[i] & 0xFFFF
        lo = words[i + 1] & 0xFFFF if i + 1 < n else 0
        out.extend(struct.pack("<I", (hi << 16) | lo))
        i += 2
    return bytes(out)


def parse_section_arg(spec: str) -> tuple[str, Path]:
    if "=" not in spec:
        raise argparse.ArgumentTypeError(f"expected NAME=PATH, got {spec!r}")
    name, p = spec.split("=", 1)
    if not name:
        raise argparse.ArgumentTypeError(f"empty section name in {spec!r}")
    return name, Path(p)


def run_selftest() -> int:
    sys.path.insert(0, str(RPR / "asm"))
    import disasm  # noqa: E402
    import isa  # noqa: E402

    sec_a = [0x0A02, 0xFF75]  # f7 r7, r5
    sec_b = [0x0B02, 0x00FD, 0x0001]  # cond 0, 15, 13; nop
    packed = pack_sections([("head", sec_a), ("body", sec_b)], chan=0, adrs=0)
    assert packed["words"] == [0x0A02, 0xFF75, 0x001F, 0x0001, 0x0B02, 0x00FD, 0x0001]
    assert packed["entries"][0]["offset_hw"] == 0
    assert packed["entries"][1]["offset_hw"] == 4
    assert packed["entries"][1]["prg_byte"] == 8

    # Verify disasm round-trip keeps 0x001F as `.words 001f` with zero desync.
    table = isa.Table.load(quarantine="off")
    text, report = disasm.program(packed["words"], table, "PACKED_TEST")
    assert ".words 001f" in text, text
    assert "cond 0, 15, 13" in text, text
    assert len(report["verbatim"]) == 1, report["verbatim"]

    # Verify StackWriteDspProg u32 packing for even (adrs=0) and odd-hw (adrs=2).
    blob0 = encode_stack_write_words([0x0A02, 0xFF75, 0x001F, 0x0001], adrs=0)
    assert struct.unpack("<2I", blob0) == (0x0A02FF75, 0x001F0001)
    blob2 = encode_stack_write_words([0x0A02, 0xFF75, 0x001F], adrs=2)
    assert struct.unpack("<2I", blob2) == (0x00000A02, 0xFF75001F)

    print("PACK-DSP-SYSTEM SELFTEST: PASS")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="Pack multi-entry DSP images with 0x001F, 0x0001 barriers.")
    ap.add_argument("--selftest", action="store_true", help="Run built-in packing/disasm self-test")
    ap.add_argument("--chan", type=int, default=0, help="Target DSP unit (0..6)")
    ap.add_argument("--adrs", type=lambda s: int(s, 0), default=0, help="PRG RAM base byte address (even)")
    ap.add_argument("--section", type=parse_section_arg, action="append", default=[], help="NAME=ASM_JSON")
    ap.add_argument("--out", type=Path, help="Output packed .asm.json path")
    ap.add_argument("--bin-out", type=Path, help="Optional StackWriteDspProg u32 LE binary output path")
    args = ap.parse_args()

    if args.selftest:
        return run_selftest()
    if not args.section:
        ap.error("at least one --section NAME=PATH is required")
    if not args.out:
        ap.error("--out is required")

    sections = [(name, load_words(path)) for name, path in args.section]
    packed = pack_sections(sections, chan=args.chan, adrs=args.adrs)

    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(packed, indent=2) + "\n")
    print(f"packed {len(sections)} sections ({packed['word_count']} halfwords) -> {args.out}")
    for ent in packed["entries"]:
        print(
            f"  {ent['name']}: offset_hw={ent['offset_hw']} "
            f"(prg_byte=0x{ent['prg_byte']:04x}, len={ent['word_count']} hw)"
        )

    if args.bin_out:
        args.bin_out.parent.mkdir(parents=True, exist_ok=True)
        blob = encode_stack_write_words(packed["words"], args.adrs)
        args.bin_out.write_bytes(blob)
        print(f"wrote {len(blob)} bytes -> {args.bin_out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
