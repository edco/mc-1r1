#!/usr/bin/env python3
"""Automated live-silicon verifier for `inferred` VLIW bundle classes in `isa.json`.

For each target `(class_id, length)` pair, reads the class's slot layout (`M`, `A`,
`B`, `C`, `T`) from `isa.json`, synthesizes an all-slots-live test bundle where every
slot writes a distinct observable register or DT1 cell, executes it on live DSP4
silicon via `dsp_silicon_harness.py` (with a determinism repeat), and verifies that
every single slot executes without silent drops or aliasing.

Usage:
    python3 mc-1r1/tools/probe_classes.py --corpus
    python3 mc-1r1/tools/probe_classes.py --class 0x3b0:5 0x3b0:8 0x71c:8
    python3 mc-1r1/tools/probe_classes.py --all-inferred --limit 20
"""

from __future__ import annotations

import argparse
import json
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
RPR = ROOT.parent / "roland-plugout-reveng"

sys.path.insert(0, str(RPR / "asm"))
sys.path.insert(0, str(HERE))

import asm as dsp_asm  # noqa: E402
import dsp_silicon_harness as harness  # noqa: E402
import isa as dsp_isa  # noqa: E402

ISA_JSON = RPR / "asm" / "isa.json"
PROGS_JSON = ROOT / "target" / "dsp-artifacts" / "programs.json"
DISASM_DIR = ROOT / "target" / "dsp-artifacts" / "disasm"

# Distinct non-zero BMC RAW seeds loaded into r0..r7 before each probe:
# r0=0.125, r1=0.25, r2=0.375, r3=0.5, r4=0.625, r5=0.75, r6=0.875, r7=1.0
SEED_RAW = [
    0x22000000,  # r0 = 0.125
    0x24000000,  # r1 = 0.25
    0x26000000,  # r2 = 0.375
    0x28000000,  # r3 = 0.5
    0x2a000000,  # r4 = 0.625
    0x2c000000,  # r5 = 0.75
    0x2e000000,  # r6 = 0.875
    0x30000000,  # r7 = 1.0
]
SEED_FLT = [0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0]

IN_CELLS = [0x2030 + r for r in range(8)]
REG_OUT_CELLS = [0x2040 + r for r in range(8)]
MEM_OUT_CELLS = [0x2050 + i for i in range(6)]
H4_BASE = 0x2050  # Bank-1 offset 0x0050 -> h4 = 0x0050 * 0x0004_0000 = 0x0140_0000


def load_classes() -> dict[int, tuple[str, dict]]:
    data = json.loads(ISA_JSON.read_text())
    return {int(k, 16): (k, v) for k, v in data["classes"].items() if k.startswith("0x")}


def find_corpus_inferred_class_lens(classes: dict[int, tuple[str, dict]]) -> list[tuple[int, int, int]]:
    counts: Counter[tuple[int, int]] = Counter()
    progs = json.loads(PROGS_JSON.read_text())
    for p in progs:
        sf = DISASM_DIR / f"seg{p['id']}.s"
        if not sf.exists():
            continue
        for line in sf.read_text().splitlines():
            if "; (inferred)" not in line:
                continue
            rhs = line.split("; (inferred)", 1)[1].strip()
            w0 = int(rhs.split()[0], 16)
            cid = w0 >> 5
            ln = w0 & 0x1F
            body_len = ln - 1
            _, cval = classes[cid]
            st = cval.get("status_by_length", {}).get(str(body_len), cval.get("status"))
            if st == "inferred":
                counts[(cid, ln)] += 1
    return [(cid, ln, cnt) for (cid, ln), cnt in counts.most_common()]


def synthesize_probe_bundle(
    assembler: dsp_asm.Assembler,
    cid: int,
    layout: str,
    target_len: int,
    cond_override: str | None = None,
    skip_ma_slot: int | None = None,
) -> tuple[list[int], dict[int, int], str] | None:
    """Build one pinned-class bundle of exact length `target_len` with all active slots live.

    Law 39: `M+A >= 3` classes require `cond` skipping at least one M/A slot (`skip_ma_slot`
    is 1-based: 1 skips the 1st M/A slot, 2 skips the 2nd M/A slot).
    Law 40: `B >= 3` classes execute all 3 B slots when `non_f6_B <= 2` (extra B slots use `f6`).
    """
    n_m = layout.count("M")
    n_a = layout.count("A")
    n_b = layout.count("B")
    n_c = layout.count("C")
    n_t = layout.count("T")
    n_nr = layout.count("N") + layout.count("R")
    n_units = n_m + n_a + n_b + n_c + n_t
    if n_units == 0 or target_len < 1 + n_units:
        return None
    if (n_m + n_a >= 3) and n_c == 0:
        return None

    # Account for fixed N/R words that asm.py appends automatically when length allows.
    extra_needed = max(0, target_len - (1 + n_units + n_nr))

    # Assign distinct destination registers for M, A, B so zero aliasing occurs.
    # Keep r0, r1 as clean inputs (0.125, 0.25); allocate dests from r2..r7.
    dest_pool = [2, 3, 4, 5, 6, 7]
    if n_m + n_a + n_b > len(dest_pool):
        return None

    expected: dict[int, int] = {REG_OUT_CELLS[r]: SEED_RAW[r] for r in range(8)}
    for c in MEM_OUT_CELLS:
        expected[c] = 0x00000000

    rem = extra_needed
    ops: list[str] = []
    d_idx = 0
    ma_slot_num = 0
    uses_f6_regs: list[int] = []

    # M slots (`mac` family): `mac_p1 rD, r1, r7, r0` (0.375 = 0x26000000) or `mac_p1 rD, r1, #0.5:16, r0` (0.25 = 0x24000000)
    # Use r7 (1.0) as W for distinct output vs seed r2=0.375 -> `r1*r7 + r7 = 1.25 = 0x34000000` (wait: in BMC RAW 1.25 = 0x34000000)
    for _ in range(n_m):
        d = dest_pool[d_idx]
        d_idx += 1
        ma_slot_num += 1
        if rem >= 2:
            ops.append(f"mac_p1 r{d}, r1, #0.5:32, r0")
            out_raw = 0x24000000
            rem -= 2
        elif rem >= 1:
            ops.append(f"mac_p1 r{d}, r1, #0.5:16, r0")
            out_raw = 0x24000000
            rem -= 1
        else:
            ops.append(f"mac_p1 r{d}, r1, r7, r7")
            out_raw = 0x34000000
        if skip_ma_slot != ma_slot_num:
            expected[REG_OUT_CELLS[d]] = out_raw

    # A slots: `addxy rD, r0, r1` (0.375 = 0x26000000) or `addxy rD, r0, #0.5:16` (0.625 = 0x2a000000)
    for _ in range(n_a):
        d = dest_pool[d_idx]
        d_idx += 1
        ma_slot_num += 1
        if rem >= 2:
            ops.append(f"addxy r{d}, r0, #0.5:32")
            out_raw = 0x2a000000
            rem -= 2
        elif rem >= 1:
            ops.append(f"addxy r{d}, r0, #0.5:16")
            out_raw = 0x2a000000
            rem -= 1
        else:
            ops.append(f"addxy r{d}, r0, r1")
            out_raw = 0x26000000
        if skip_ma_slot != ma_slot_num:
            expected[REG_OUT_CELLS[d]] = out_raw

    # B slots: use distinct Unit-B sub-pipes for B0/B1 (`shl`, `ph_abs`), and `f6 rD, r1` (Law 40:
    # shadow-bank POP, pre-pushed with 0x30000000) for any 3rd+ B slot so `non_f6_B <= 2`.
    for b_i in range(n_b):
        d = dest_pool[d_idx]
        d_idx += 1
        if b_i == 0 and rem >= 2:
            ops.append(f"max r{d}, r0, #0.75:32")
            expected[REG_OUT_CELLS[d]] = 0x2c000000
            rem -= 2
        elif b_i == 0 and rem >= 1:
            ops.append(f"max r{d}, r0, #0.75:16")
            expected[REG_OUT_CELLS[d]] = 0x2c000000
            rem -= 1
        elif b_i == 0:
            ops.append(f"shl r{d}, r1, 1")
            expected[REG_OUT_CELLS[d]] = 0x28000000
        elif b_i == 1:
            ops.append(f"ph_abs r{d}, r1, r1")
            expected[REG_OUT_CELLS[d]] = 0x24000000
        else:
            ops.append(f"f6 r{d}, r1")
            uses_f6_regs.append(d)
            expected[REG_OUT_CELLS[d]] = 0x30000000

    # C slots: use `cond_override` on C0 if provided (Law 39 for M+A>=3).
    for c_i in range(n_c):
        if c_i == 0 and cond_override is not None:
            ops.append(cond_override)
        elif c_i == 0 and rem >= 2 and n_t == 0:
            ops.append("hset h5, #0.0:32")
            rem -= 2
        elif c_i == 0 and rem >= 1 and n_t == 0:
            ops.append("hset h5, #0.0:16")
            rem -= 1
        else:
            ops.append("cond 0, 0, 0")

    # T slots: store distinct pre-instruction regs (r0..r1) to distinct DT1/Bank0/Bank5 cells,
    # and for 6..8 T slots use Bank-1/Bank-0 reads into r7/r6/r5 (always free since n_m+n_a+n_b <= 2
    # whenever n_t >= 6, as total ROM units <= 8).
    # Bank port caps: Bank 1 <= 2W+2R, Bank 0 <= 2W+1R, Bank 5 <= 1W.
    t_specs = [
        # (bank_name, direct_addr, idx_op_0w, is_write, reg_idx)
        ("b1", 0x2050, "stb1idx_h4 r0, 0", True, 0),
        ("b1", 0x2051, "stb1idx_h4 r1, 1", True, 1),
        ("b0", 0x0052, "stidx_h4 r0, 2", True, 0),
        ("b0", 0x0053, "stidx_h4 r1, 3", True, 1),
        ("b5", 0xa054, "stb5 r0, 4", True, 0),
        ("b1r", 0x2030, "ldb1idx_h4 r7, 5", False, 7),
        ("b0r", 0x0055, "ldidx_h4 r6, 5", False, 6),
        ("b1r", 0x2031, "ldb1idx_h4 r5, 5", False, 5),
    ]
    # Keep track of bank-0/bank-5 observability: we read back DT1 0x2050..0x2055 directly;
    # for Bank-0 stores [0052]/[0053], we copy them into [2052]/[2053] in the postamble!
    used_b0_copy: list[tuple[int, int]] = []
    used_b5_copy: list[tuple[int, int]] = []
    for t_i in range(n_t):
        bname, daddr, idx_op, is_wr, r_src = t_specs[t_i]
        if is_wr:
            if rem >= 1 and bname in ("b1", "b0", "b5"):
                ops.append(f"st r{r_src}, [{daddr:04x}]")
                rem -= 1
            else:
                ops.append(idx_op)
            if bname == "b1":
                expected[daddr] = SEED_RAW[r_src]
            elif bname == "b0":
                out_c = 0x2050 + t_i
                used_b0_copy.append((daddr, out_c))
                expected[out_c] = SEED_RAW[r_src]
            elif bname == "b5":
                out_c = 0x2050 + t_i
                used_b5_copy.append((daddr, out_c))
                expected[out_c] = SEED_RAW[r_src]
        else:
            # Read-only 6th..8th T slots: overwrite r7/r6/r5 with 0x00000000 (or IN_CELLS[0/1])
            if rem >= 1:
                ops.append(f"ld r{r_src}, [{daddr:04x}]")
                rem -= 1
                if daddr in IN_CELLS:
                    expected[REG_OUT_CELLS[r_src]] = SEED_RAW[IN_CELLS.index(daddr)]
                else:
                    expected[REG_OUT_CELLS[r_src]] = 0x00000000
            else:
                ops.append(idx_op)
                expected[REG_OUT_CELLS[r_src]] = 0x00000000

    text = " | ".join(ops)
    src = f".class 0x{cid:03x}\n{text}\n"
    res = assembler.assemble(src)
    if res.errors or not res.words:
        return None
    words = list(res.words)
    # Trim trailing 0x0000 N/R pad words if target_len omits optional R/N (e.g. 0x3b0 len=5)
    while len(words) > target_len and ("N" in layout or "R" in layout) and words[-1] == 0x0000:
        words.pop()
    if len(words) < target_len and ("N" in layout or "R" in layout):
        words.extend([0x0000] * (target_len - len(words)))
    if len(words) != target_len:
        return None
    words[0] = (cid << 5) | target_len
    return words, expected, text, used_b0_copy, used_b5_copy, uses_f6_regs  # type: ignore[return-value]


def run_probe_on_dsp4(
    rig: harness.Mc101Harness,
    assembler: dsp_asm.Assembler,
    bundle_words: list[int],
    used_b0_copy: list[tuple[int, int]],
    used_b5_copy: list[tuple[int, int]],
    uses_f6_regs: list[int] | None = None,
    set_gt_flag: bool = False,
) -> dict[int, int]:
    def asm1(line: str) -> list[int]:
        r = assembler.assemble(line)
        assert not r.errors, f"asm failed for {line}: {r.errors}"
        return list(r.words)

    w: list[int] = []
    # Clear Bank0 0052..0055 and Bank5 a054 before target bundle.
    # NOTE: DT1 MEM_OUT_CELLS (2050..2055) are zeroed once via seed_cells rather than
    # every audio frame, avoiding an async UART read race with the preamble clear.
    w.extend(asm1("mov r0, #0.0:16"))
    w.extend(asm1("st r0, [0055]"))
    for b0, _ in used_b0_copy:
        w.extend(asm1(f"st r0, [{b0:04x}]"))
    for b5, _ in used_b5_copy:
        w.extend(asm1(f"st r0, [{b5:04x}]"))

    # Set h4, h5, h6 = 0x0050 * 0x0004_0000 = 0x0140_0000 before loading r0..r7
    w.extend(asm1("mov r0, #raw.01400000:32"))
    w.extend(asm1("hset h4, r0"))
    w.extend(asm1("hset h5, r0"))
    w.extend(asm1("hset h6, r0"))

    # Push 0x30000000 (1.0) into f6 shadow bank for any B2+ `f6 rD, r1` POP slots (Law 40)
    if uses_f6_regs:
        w.extend(asm1("ld r7, [2037]"))
        for r in uses_f6_regs:
            w.extend(asm1(f"mov r{r}, r7"))
            w.extend(asm1(f"f6 r{r}, r0"))

    # Load r0..r7 from IN_CELLS [2030..2037]
    for r in range(8):
        w.extend(asm1(f"ld r{r}, [{IN_CELLS[r]:04x}]"))
    if set_gt_flag:
        w.extend(asm1("cmp r7, r0, #0:16 | setflags 1, 1"))
    w.extend([0x0001])  # 1-cycle separation before target bundle

    # Target bundle under test!
    w.extend(bundle_words)
    w.extend([0x0001])

    # Store r0..r7 to REG_OUT_CELLS [2040..2047]
    for r in range(8):
        w.extend(asm1(f"st r{r}, [{REG_OUT_CELLS[r]:04x}]"))
    # Copy any Bank-0 / Bank-5 target cells to DT1 MEM_OUT_CELLS for readback
    for b0, out_c in used_b0_copy:
        w.extend(asm1(f"ld r0, [{b0:04x}]"))
        w.extend(asm1(f"st r0, [{out_c:04x}]"))
    for b5, out_c in used_b5_copy:
        w.extend(asm1(f"ld r0, [{b5:04x}]"))
        w.extend(asm1(f"st r0, [{out_c:04x}]"))

    out_cells = REG_OUT_CELLS + MEM_OUT_CELLS
    rows = harness.capture_run(
        rig,
        chan=4,
        words=w,
        in_cells=IN_CELLS,
        out_cells=out_cells,
        samples=2,
        seed_cells={c: 0 for c in MEM_OUT_CELLS},
        in_stream=[SEED_RAW, SEED_RAW],
    )
    return dict(zip(out_cells, rows[1]))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus", action="store_true", help="Probe all inferred (class, len) pairs in MC-101 stock corpus")
    ap.add_argument("--all-inferred", action="store_true", help="Probe all inferred classes in isa.json")
    ap.add_argument("--phantoms", action="store_true", help="Probe all M+A>=3 and B>=3 classes under Laws 39 & 40")
    ap.add_argument("--rom", action="store_true", help="Probe all canonical _SYNTH_BY_PREFIX ROM classes absent from isa.json")
    ap.add_argument("--class", dest="classes_arg", nargs="*", help="Explicit 0xCID:LEN list")
    ap.add_argument("--limit", type=int, default=0, help="Cap number of targets")
    ap.add_argument("--out", type=str, default="", help="Optional JSON summary output path")
    args = ap.parse_args()

    classes = load_classes()
    table = dsp_isa.Table.load(quarantine="off")
    assembler = dsp_asm.Assembler(table=table, allow_inferred=True, multiset=True, synthesize=True)

    targets: list[tuple[int, int, int]] = []
    if args.classes_arg:
        for spec in args.classes_arg:
            c_s, l_s = spec.split(":")
            cid = int(c_s, 16)
            if cid not in classes:
                sdef = dsp_isa.synthesized_class_def(cid)
                if sdef is not None:
                    classes[cid] = (f"0x{cid:03x}", {"layout": sdef.layout, "status": "rom"})
            targets.append((cid, int(l_s), 0))
    elif args.phantoms:
        for cid, (ckey, cval) in sorted(classes.items()):
            lay = cval.get("layout", "")
            if (lay.count("M") + lay.count("A") >= 3) or (lay.count("B") >= 3):
                n_u = sum(lay.count(u) for u in "MABCT")
                n_n = lay.count("N")
                targets.append((cid, 1 + max(1, n_u + n_n), 0))
    elif args.rom:
        for pref, cid in sorted(dsp_isa._SYNTH_BY_PREFIX.items(), key=lambda kv: kv[1]):
            if cid in classes or cid == 0:
                continue
            lay = pref + ("N" * pref.count("M"))
            classes[cid] = (f"0x{cid:03x}", {"layout": lay, "status": "rom"})
            targets.append((cid, 1 + len(lay), 0))
    elif args.all_inferred:
        for cid, (ckey, cval) in sorted(classes.items()):
            if cval.get("status") == "inferred":
                lay = cval.get("layout", "")
                n_u = sum(lay.count(u) for u in "MABCT")
                n_n = lay.count("N")
                # Include mandatory `N` words for M slots; skip if already measured.
                sbl = cval.get("status_by_length", {})
                cand_body = max(1, n_u + n_n)
                if sbl.get(str(cand_body)) == "measured":
                    continue
                targets.append((cid, 1 + cand_body, 0))
    else:
        targets = find_corpus_inferred_class_lens(classes)

    if args.limit > 0:
        targets = targets[: args.limit]

    print(f"Probing {len(targets)} (class, len) targets on live DSP4...")
    rig = harness.Mc101Harness()
    passed = failed = skipped = 0
    results: list[dict] = []
    try:
        for cid, ln, cnt in targets:
            ckey, cval = classes[cid]
            lay = cval.get("layout", "")
            is_3ma = (lay.count("M") + lay.count("A")) >= 3
            # Law 39: for M+A>=3, verify BOTH cond polarities (skip 1 -> run 2+3, and skip 2 -> run 1+3)
            sub_cases = (
                [("cond 4, 1, 2", 1, True), ("cond !4, 1, 2", 2, True)]
                if is_3ma
                else [(None, None, False)]
            )
            all_ok = True
            last_words: list[int] = []
            last_text = ""
            last_diffs: list = []
            last_det = True
            skipped_here = False
            for c_ov, sk_slot, need_flag in sub_cases:
                synth = synthesize_probe_bundle(assembler, cid, lay, ln, cond_override=c_ov, skip_ma_slot=sk_slot)
                if synth is None:
                    skipped_here = True
                    break
                words, expected, text, b0_cp, b5_cp, f6_regs = synth  # type: ignore[misc]
                last_words, last_text = words, text
                got1 = run_probe_on_dsp4(rig, assembler, words, b0_cp, b5_cp, f6_regs, need_flag)
                got2 = run_probe_on_dsp4(rig, assembler, words, b0_cp, b5_cp, f6_regs, need_flag)
                diffs = [
                    (f"0x{c:04x}", f"exp=0x{expected[c]:08x}", f"got=0x{got1[c]:08x}")
                    for c in sorted(expected)
                    if got1.get(c) != expected[c]
                ]
                if not diffs and got1 != got2:
                    got2 = run_probe_on_dsp4(rig, assembler, words, b0_cp, b5_cp, f6_regs, need_flag)
                det_ok = got1 == got2
                if not det_ok or diffs:
                    all_ok = False
                    last_diffs = diffs
                    last_det = det_ok
                    break
            if skipped_here:
                print(f"  SKIP  {ckey} ({lay:12s}) len={ln:2d} (x{cnt:2d}) — could not synthesize exact length")
                skipped += 1
                results.append({"class": ckey, "layout": lay, "len": ln, "body_len": ln - 1, "status": "SKIP"})
            elif all_ok:
                tag = " [Law39x2]" if is_3ma else (" [Law40]" if lay.count("B") >= 3 else "")
                print(f"  PASS  {ckey} ({lay:12s}) len={ln:2d}{tag} | {' '.join(f'{x:04x}' for x in last_words[:4])}... | {last_text[:56]}")
                passed += 1
                results.append({"class": ckey, "layout": lay, "len": ln, "body_len": ln - 1, "status": "PASS"})
            else:
                print(f"  FAIL  {ckey} ({lay:12s}) len={ln:2d} det={last_det} | words={' '.join(f'{x:04x}' for x in last_words)}")
                print(f"        asm:   {last_text}")
                print(f"        diffs: {last_diffs}")
                failed += 1
                results.append({"class": ckey, "layout": lay, "len": ln, "body_len": ln - 1, "status": "FAIL", "det": last_det, "diffs": last_diffs})
    finally:
        rig.close()

    if args.out:
        Path(args.out).write_text(json.dumps(results, indent=2) + "\n")
    print(f"\nSummary: PASS={passed}, FAIL={failed}, SKIP={skipped} / {len(targets)}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
