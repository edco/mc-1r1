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
SECTION_HALT = [0x0A02, 0xFF70]  # f7 r7, r0 (verified DSP5 halt before 0x001F)
DISPATCH_HDR_LEN = 4  # [0x0B03, 0x0090, entry_hw - 3, 0x0001]


def make_dispatch_header(entry_hw: int) -> list[int]:
    if entry_hw < DISPATCH_HDR_LEN:
        raise ValueError(f"entry_hw must be >= {DISPATCH_HDR_LEN}, got {entry_hw}")
    return [0x0B03, 0x0090, (entry_hw - 3) & 0xFFFF, 0x0001]


def split_words_on_barrier(words: list[int]) -> list[list[int]]:
    """Split a halfword image into sections separated by true `0x001F` barrier opcodes.

    Walks instruction lengths (`w0 & 0x1F`) so `0x001F` appearing inside an
    instruction's payload/immediate words never triggers a false split.
    """
    sections: list[list[int]] = []
    cur: list[int] = []
    i = 0
    n = len(words)
    while i < n:
        w = words[i]
        if w == 0x001F:
            sections.append(cur)
            cur = []
            i += 1
            if i < n and words[i] == 0x0001:
                i += 1
            continue
        length = w & 0x1F
        if length == 0 or i + length > n:
            cur.extend(words[i:])
            break
        cur.extend(words[i : i + length])
        i += length
    if cur or not sections:
        sections.append(cur)
    return sections


def split_to_dir(words: list[int], chan: int, out_dir: Path, label_prefix: str) -> dict:
    """Disassemble each `0x001F`-delimited section into its own `.s` file + `manifest.json`."""
    sys.path.insert(0, str(RPR / "asm"))
    import disasm  # noqa: E402
    import isa  # noqa: E402

    table = isa.Table.load(quarantine="off")
    secs = split_words_on_barrier(words)
    out_dir.mkdir(parents=True, exist_ok=True)
    manifest_secs: list[dict] = []
    offset_hw = 0
    for idx, sec_words in enumerate(secs):
        # Record where this section began inside the original image (including skipped barriers)
        s_name = f"sec{idx}"
        s_path = out_dir / f"{s_name}.s"
        if sec_words:
            txt, _report = disasm.program(sec_words, table, f"{label_prefix}_{s_name} (DSP{chan})")
            s_path.write_text(txt + "\n")
        else:
            s_path.write_text(f"; {label_prefix}_{s_name} (empty)\n")
        manifest_secs.append(
            {
                "name": s_name,
                "offset_hw": offset_hw,
                "offset_bytes": offset_hw * 2,
                "word_count": len(sec_words),
                "disasm": s_path.name,
            }
        )
        offset_hw += len(sec_words)
        if offset_hw < len(words) and words[offset_hw] == 0x001F:
            offset_hw += 1
            if offset_hw < len(words) and words[offset_hw] == 0x0001:
                offset_hw += 1

    manifest = {
        "schema": "mc1r1-dsp-split/v1",
        "chan": chan,
        "total_words": len(words),
        "section_count": len(manifest_secs),
        "sections": manifest_secs,
    }
    (out_dir / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    return manifest


def load_section_data(path: Path) -> tuple[list[int], list[dict]]:
    data = json.loads(path.read_text())
    raw_words = data.get("words")
    if not isinstance(raw_words, list):
        raise ValueError(f"{path}: missing integer list field 'words'")
    words = [int(w, 16) if isinstance(w, str) else int(w) & 0xFFFF for w in raw_words]
    call_relocs = list(data.get("call_relocations", []))
    return words, call_relocs


def load_words(path: Path) -> list[int]:
    return load_section_data(path)[0]


def pack_sections(
    sections: list[tuple[str, list[int]]],
    chan: int,
    adrs: int,
    dispatch_header: bool = False,
    section_call_relocs: dict[str, list[dict]] | None = None,
) -> dict:
    if not (0 <= chan <= 6):
        raise ValueError(f"chan must be 0..6, got {chan}")
    if adrs < 0 or (adrs & 1):
        raise ValueError(f"adrs must be non-negative and even (halfword-aligned), got {adrs:#x}")
    if not sections:
        raise ValueError("at least one section is required")

    words: list[int] = []
    entries: list[dict] = []
    entry_prg_hw: dict[str, int] = {}
    entry_off_hw: dict[str, int] = {}
    base_hw = adrs // 2

    if dispatch_header:
        words.extend(make_dispatch_header(DISPATCH_HDR_LEN))

    for idx, (name, sec_words) in enumerate(sections):
        if idx > 0:
            words.extend(BARRIER)
        off_hw = len(words)
        words.extend(sec_words)
        if dispatch_header and not (len(sec_words) >= 2 and sec_words[-2:] == SECTION_HALT):
            words.extend(SECTION_HALT)
        entry_prg_hw[name] = base_hw + off_hw
        entry_off_hw[name] = off_hw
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

    resolved_calls: list[dict] = []
    if section_call_relocs:
        for caller, relocs in section_call_relocs.items():
            caller_off = entry_off_hw[caller]
            for cr in relocs:
                tgt = cr["target"]
                if tgt not in entry_prg_hw:
                    raise ValueError(f"unresolved call relocation target {tgt!r} from section {caller!r}")
                word_idx = caller_off + int(cr["prg_word_offset"])
                tgt_hw = entry_prg_hw[tgt] & 0xFFFF
                words[word_idx] = tgt_hw
                resolved_calls.append(
                    {
                        "caller": caller,
                        "target": tgt,
                        "kind": cr.get("kind", "call"),
                        "prg_word_offset": base_hw + word_idx,
                        "resolved_prg_hw": tgt_hw,
                    }
                )

    return {
        "schema": "mc1r1-dsp-packed/v1",
        "chan": chan,
        "adrs": adrs,
        "dispatch_header": dispatch_header,
        "barrier": BARRIER,
        "section_halt": SECTION_HALT if dispatch_header else None,
        "word_count": len(words),
        "byte_count": len(words) * 2,
        "entries": entries,
        "call_relocations": resolved_calls,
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

    # Verify dispatch-header packing (4-hw jmp trampoline + f7 r7,r0 halt + 0x001F,0x0001 barrier).
    dp = pack_sections([("s0", sec_a), ("s1", sec_b)], chan=5, adrs=0, dispatch_header=True)
    assert dp["words"][:4] == [0x0B03, 0x0090, 1, 0x0001], dp["words"][:4]
    assert dp["entries"][0]["prg_hw"] == 4
    s1_hw = dp["entries"][1]["prg_hw"]
    assert dp["words"][s1_hw - 4 : s1_hw] == [0x0A02, 0xFF70, 0x001F, 0x0001]
    assert dp["words"][-2:] == [0x0A02, 0xFF70]

    # Verify split_words_on_barrier round-trip (drop 4-hw dispatch header, split on 0x001F,0x0001).
    split_secs = split_words_on_barrier(dp["words"][DISPATCH_HDR_LEN:])
    assert len(split_secs) == 2
    assert split_secs[0] == sec_a + SECTION_HALT
    assert split_secs[1] == sec_b + SECTION_HALT

    # Verify cross-0x001F symbolic call relocation patching.
    caller_w = [0x0B03, 0x00A0, 0x0000, 0x0001]  # call 0x0000@0; noop
    callee_w = [0x0B02, 0x00F8, 0x0001]          # ret; noop
    rel_packed = pack_sections(
        [("main", caller_w), ("helper", callee_w)],
        chan=5,
        adrs=0,
        section_call_relocs={"main": [{"target": "helper", "kind": "call", "prg_word_offset": 2}]},
    )
    helper_hw = rel_packed["entries"][1]["prg_hw"]
    assert rel_packed["words"][2] == helper_hw, (rel_packed["words"], helper_hw)
    assert rel_packed["call_relocations"][0]["resolved_prg_hw"] == helper_hw

    print("PACK-DSP-SYSTEM SELFTEST: PASS")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="Pack/split multi-entry DSP images with 0x001F, 0x0001 barriers.")
    ap.add_argument("--selftest", action="store_true", help="Run built-in packing/split/disasm self-test")
    ap.add_argument("--chan", type=int, default=0, help="Target DSP unit (0..6)")
    ap.add_argument("--adrs", type=lambda s: int(s, 0), default=0, help="PRG RAM base byte address (even)")
    ap.add_argument("--dispatch-header", action="store_true", help="Prepend 4-hw core1 jmp trampoline and halt each section with f7 r7, r0")
    ap.add_argument("--section", type=parse_section_arg, action="append", default=[], help="NAME=ASM_JSON")
    ap.add_argument("--out", type=Path, help="Output packed .asm.json path")
    ap.add_argument("--bin-out", type=Path, help="Optional StackWriteDspProg u32 LE binary output path")
    ap.add_argument("--split-stock", type=int, help="Disassemble and split a stock segment ID on 0x001F barriers")
    ap.add_argument("--out-dir", type=Path, help="Output directory for --split-stock")
    args = ap.parse_args()

    if args.selftest:
        return run_selftest()
    if args.split_stock is not None:
        if not args.out_dir:
            ap.error("--out-dir is required with --split-stock")
        sys.path.insert(0, str(HERE))
        import dsp_silicon_harness as harness  # noqa: E402

        words, chan = harness.load_stock_segment(args.split_stock)
        manifest = split_to_dir(words, chan, args.out_dir, f"SEG{args.split_stock}")
        print(f"split stock:{args.split_stock} (DSP{chan}) -> {manifest['section_count']} sections in {args.out_dir}")
        for sec in manifest["sections"]:
            print(f"  {sec['name']}: offset_hw={sec['offset_hw']} ({sec['word_count']} hw) -> {sec['disasm']}")
        return 0
    if not args.section:
        ap.error("at least one --section NAME=PATH is required")
    if not args.out:
        ap.error("--out is required")

    sections: list[tuple[str, list[int]]] = []
    call_relocs: dict[str, list[dict]] = {}
    for name, path in args.section:
        sec_words, sec_relocs = load_section_data(path)
        sections.append((name, sec_words))
        if sec_relocs:
            call_relocs[name] = sec_relocs
    packed = pack_sections(
        sections,
        chan=args.chan,
        adrs=args.adrs,
        dispatch_header=args.dispatch_header,
        section_call_relocs=call_relocs or None,
    )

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
