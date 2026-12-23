#!/usr/bin/env python3
"""T2 producer probe: what does the hardware SHADOW bank hold under stock seg42?

Stock's 200 seg42 f6 sites stage IO values through the shadow bank
(`mac_p1w2 x2 | f6 r0, r0 | f6 r4, r0 | st r0, [2143] | st r4, [2144]`),
replacing memory-slot `ld` traffic. The producer law owed is the shadow
CONTENT: which values stock keeps in shadow[base + D].

Method (OPCODE-TO-EVIDENCE m1: live readback): replay stock:42 (cert-patched,
identical to k42_cert.py's Test-A flow) with appended PEEK bundles — law 25
Y=2 PEEK loads `rD <- shadow[base + D]` (inert elsewhere) — and store the
peeked values to DT capture cells 0x0060..0x0067. Controls: the staged IO
cells 0x2143/0x2144 (what stock's f6-staged stores write) and 0x2145/0x2146.

usage: probe_shadow_staging.py [--samples 4] [--port /dev/ttyACM0]
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
WS = ROOT.parent
RPR_ASM = WS / "roland-plugout-reveng" / "asm"
HARNESS = HERE / "dsp_silicon_harness.py"


def load_modules():
    spec = importlib.util.spec_from_file_location("dsp_silicon_harness", HARNESS)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["dsp_silicon_harness"] = mod
    spec.loader.exec_module(mod)
    sys.path.insert(0, str(RPR_ASM))
    import asm as dsp_asm
    import isa
    return mod, dsp_asm, isa


def make_setup(asm_mod, tbl) -> list[int]:
    # Test-A cold-start setup, mirroring k42_cert.py::make_setup(zero_b5=True).
    lines = ["mov r0, #0"]
    for addr in list(range(0x8266, 0x827C)) + [0x82B8, 0x82B9]:
        lines.append(f"st r0, [{addr:04x}]")
    lines.append("mov r1, #0.625")
    for off in (0, 19, 20, 117, 118, 129, 130):
        lines.append(f"st r1, [{0x4000 + off:04x}]")
    for base in (0x0400, 0x0464):
        for chunk in range(0, 0x62, 16):
            lines.append(f"hset h7, #{(base + chunk) / 16384.0}")
            for off in range(min(16, 0x62 - chunk)):
                v = 0.0
                lines += [f"mov r2, #{v}", f"stb5h7_db r2, {off}"]
    lines.append("f7 r7, r0")
    return asm_mod.assemble("\n".join(lines), tbl).words


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--samples", type=int, default=4)
    ap.add_argument("--port", default="/dev/ttyACM0")
    args = ap.parse_args()

    h, dsp_asm, isa = load_modules()
    tbl = isa.Table.load(quarantine="off")

    words_raw, chan = h.load_stock_segment(42)
    assert chan == 5
    words_stock = words_raw[:0x3D21] + [0x0A02, 0xFF70] + words_raw[0x3D21:]
    words_stock = [0x3D35 if w == 0x3D33 else w for w in words_stock]

    # INSERT mode: the appended-region control proved f6 shadow moves are
    # inert outside the bypass-gated loop, so PEEK must run INSIDE the
    # program. Insertion is safe (seg42 jumps are relative: `jmp .+20@0`).
    # Target: immediately after the FIRST staging bundle
    # (`mac_p1w2 x2 | f6 r0,r0 | f6 r4,r0 | st r0,[2143] | st r4,[2144]`),
    # located by cumulative word counts of the seg42.s (measured) lists.
    insert = __import__("os").environ.get("SHADOW_INSERT", "") == "1"
    if insert:
        import re as _re
        base = int(__import__("os").environ.get("SHADOW_BASE", "0"))
        # locate the staging bundle by its exact measured word signature
        # (the disasm (measured) lists do not tile the program, so line
        # offsets are not program offsets; search the word sequence).
        sig = [0x884B, 0x064F, 0x474F, 0x8F60, 0xCF60, 0x8FE4, 0xCFE6,
               0x0001, 0x0005, 0x2143, 0x2144]
        offs = [i for i in range(len(words_stock) - len(sig))
                if words_stock[i:i + len(sig)] == sig]
        assert offs, "staging signature not found in patched program"
        off = offs[0] + len(sig)
        peek = dsp_asm.assemble(
            f"mov r7, #{base}\nf6 r0, r2\nf6 r4, r2\nst r0, [0060]\nst r4, [0061]\n"
            "mov r6, #42\nst r6, [0062]\nmov r7, #16",
            tbl).words
        words_stock = words_stock[:off] + peek + words_stock[off:]
        print(f"INSERT: staging signature at word {offs[0]} (x{len(offs)} sites),"
              f" inserting at word {off}, +{len(peek)} words, base={base}")

    # PATCH mode (round 3): ride the PEEK INSIDE the staging bundle by
    # patching individual words IN PLACE (same word count, so the
    # per-bundle bypass gate stays aligned). Encodings: f6 rD,r0 =
    # 0x8f60/0xcf60 (SAVE), PEEK = | 0x2; st words 8fe4/cfe6 with plain
    # address words. mac operand words are assembler-mismatched
    # (064f vs 0647), so locate the bundle with those words wildcarded.
    patch = __import__("os").environ.get("SHADOW_PATCH", "")
    if patch:
        sig = [0x884B, 0x064F, 0x474F, 0x8F60, 0xCF60, 0x8FE4, 0xCFE6,
               0x0001, 0x0005, 0x2143, 0x2144]
        mask = [True, False, False, True, True, True, True, True, True, True, True]
        offs = [i for i in range(len(words_stock) - len(sig))
                if all(w == s or not m for w, s, m in zip(words_stock[i:], sig, mask))]
        assert offs, "staging signature (wildcarded) not found"
        word_idx = {"a": (3, 9), "b": (4, 10), "c": (4, 10)}[patch]  # (f6 word, addr word)
        words_stock = list(words_stock)
        for i0 in offs:
            if patch == "c":
                # slot 1 (was f6 r4,r0 = cf60) -> f6 r0,r2 (8f62): PEEK of
                # the slot slot-0 SAVE r0 wrote in THIS bundle. Proves the
                # SAVE->PEEK round-trip law: shadow[base+0] = r0 at SAVE.
                words_stock[i0 + word_idx[0]] = 0x8F62
            else:
                words_stock[i0 + word_idx[0]] |= 0x2          # SAVE -> PEEK (Y=2)
            words_stock[i0 + word_idx[1]] = {"a": 0x0060, "b": 0x0061,
                                             "c": 0x0061}[patch]
        print(f"PATCH '{patch}': {len(offs)} site(s), patched f6 word "
              f"{word_idx[0]} (+2 Y) and addr word {word_idx[1]} -> DT capture")

    # PEEK bundles: f6 rD, r2 (law 25 Y=2: rD <- shadow[base + D], base
    # register-relative per probe T2), then st to DT capture cell.
    # Base sweep: base 16 (probe-T2) read 0; sweep base 0 next.
    base = int(__import__("os").environ.get("SHADOW_BASE", "0"))
    roundtrip = __import__("os").environ.get("SHADOW_RT", "") == "1"
    peek_lines = [f"mov r7, #{base}"] if (not insert and not patch) else []
    if roundtrip:
        # CONTROL: prove the shadow mechanism is live in the appended
        # region, both direction hypotheses: SAVE(Y=0) as push (rD ->
        # shadow) then PEEK, AND POP(Y=1) as push then PEEK.
        peek_lines += ["mov r3, #777", "f6 r3, r0", "mov r3, #0",
                       "f6 r3, r2", "st r3, [0070]",
                       "mov r3, #555", "f6 r3, r1", "mov r3, #0",
                       "f6 r3, r2", "st r3, [0071]"]
    for d in range(8 if (not insert and not patch) else 0):
        peek_lines += [f"f6 r{d}, r2", f"st r{d}, [{0x0060 + d:04x}]"]
    peek_words = dsp_asm.assemble("\n".join(peek_lines), tbl).words if peek_lines else []
    prog = words_stock + peek_words

    in_cells = [0x2119, 0x211B]
    dt_zero = sorted(set(h.extract_dt_cells(words_stock)))
    b6_cells = sorted(set(h.extract_bank6_cells(words_stock)))
    b6_seeds = {c: 0.125 + 0.0625 * (i % 7) for i, c in enumerate(b6_cells)}
    seed_cells = {0xA004: tbl.raw_encode(0.25), 0xA005: tbl.raw_encode(0.5)}
    setup_w = make_setup(dsp_asm, tbl)

    har = h.Mc101Harness(args.port)
    try:
        hw5 = h.DSP_HW_MAPS[5]
        h.zero_dt_cells_on_dsp(har, 5, dt_zero, None, None)
        for off in range(0x06, 0x1B):
            har.poke(hw5.dpc_ieee + off * 4, 0)
        har.dspload(5, setup_w, stage_only=True)
        har.dspcapture(5, len(setup_w), [h.cell_arm_addr(5, 0x2178, raw_view=True)], [[]])
        for cell, val in b6_seeds.items():
            h.write_bank6_cell(har, 5, cell, val)
        for cell, raw_val in seed_cells.items():
            har.poke(h.cell_arm_addr(5, cell, raw_view=False), h.f32_to_u32(h.raw_to_float(raw_val)))
        wrapped = h.wrap_for_standalone(prog, in_cells, strip_slot_gate=True)
        out_addrs = [hw5.dt0_raw + (0x0060 + d) * 4 for d in range(8)] + [hw5.dt0_raw + c * 4 for c in (0x0070, 0x0071)]
        if insert:
            out_addrs = [hw5.dt0_raw + (0x0060 + d) * 4 for d in range(3)]
        if patch:
            out_addrs = [hw5.dt0_raw + c * 4 for c in (0x0060, 0x0061)]
        nsamp = args.samples
        in_stream = [[tbl.raw_encode(0.125 * (s + 1)), tbl.raw_encode(-0.1875 * (s + 1))] for s in range(nsamp)]
        in_stream_ieee = [[h.f32_to_u32(h.raw_to_float(w)) for w in row] for row in in_stream]
        cap = har.dspcapture(5, len(wrapped), out_addrs, in_stream_ieee)
        vals = [h.raw_to_float(w) for w in cap[-1]]
        print(f"stock seg42 replay, samples={nsamp}: shadow PEEK law-25 Y=2 (base={base})")
        if patch:
            print(f"  PATCH '{patch}' in-bundle PEEK: DT 0x0060 (PEEK r0 slot) = {vals[0]!r}"
                  f"   DT 0x0061 (PEEK r4 slot) = {vals[1]!r}")
        elif insert:
            print(f"  INSERTED PEEK after staging bundle: shadow[base+0] (r0 staged) = {vals[0]!r}")
            print(f"  INSERTED PEEK after staging bundle: shadow[base+4] (r4 staged) = {vals[1]!r}")
            print(f"  INSERT CONTROL mov r6,#42 | st [0062] = {vals[2]!r}   "
                  f"{'insert region LIVE' if vals[2] == 42.0 else 'insert region NOT EXECUTED (gated)'}")
        else:
            for d, v in enumerate(vals[:8]):
                print(f"  shadow[base + {d}] = {v!r}")
        if roundtrip:
            print(f"  CONTROL SAVE(0)->PEEK: {vals[8]!r}   POP(1)->PEEK: {vals[9]!r}   "
                  + ("SAVE-as-push LIVE" if vals[8] == 777.0 else "")
                  + ("POP-as-push LIVE" if vals[9] == 555.0 else "")
                  + ("BOTH 0: f6 shadow moves INERT in appended context -> law unmeasured" if vals[8] == 0.0 and vals[9] == 0.0 else ""))
        # Controls: the f6-staged IO cells stock writes from staged registers.
        def peek1(addr):
            v = har.peek(addr)
            return v[0] if isinstance(v, list) else v
        for cell in (0x2143, 0x2144, 0x2145, 0x2146, 0x2149, 0x214A):
            raw = peek1(h.cell_arm_addr(5, cell, raw_view=True))
            print(f"  staged IO cell 0x{cell:04x} raw=0x{raw & 0xFFFFFFFF:08x}"
                  f" f32={h.raw_to_float(raw)!r}")
    finally:
        har.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
