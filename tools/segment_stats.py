#!/usr/bin/env python3
"""Generate untracked per-segment Markdown comparison stats (stock vs semantic eDSL).

Output defaults to `mc-1r1/target/dsp-stats/seg<id>_<name>.md` (gitignored via `target/`).

Usage:
    python3 mc-1r1/tools/segment_stats.py --seg 1458 \
        --asm roland-plugout-reveng/sdk/bmc_edsl/target/e2e/k1458_fx.asm.json
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
RPR = ROOT.parent / "roland-plugout-reveng"

sys.path.insert(0, str(RPR / "asm"))
sys.path.insert(0, str(HERE))

import disasm  # noqa: E402
import dsp_silicon_harness as h  # noqa: E402
import isa  # noqa: E402

LOAD_PREFIXES = ("ld", "ldf", "ldidx", "ldb", "ldreg")
STORE_PREFIXES = ("st", "stf", "stidx", "stb", "streg")
CTRL_MNEMS = {"cond", "jmp", "setflags", "raw", "tnop", "nop", "anop", "nop3", "bnoop2", "bnoop3"}
B_UNIT_MNEMS = {
    "min", "max", "absy", "absx", "absxy", "ph_clamp", "ph_wrap", "ph_tri",
    "cmp", "bic", "and1", "or1", "xor1", "shl1", "shr1", "shrn1", "frexp", "frexp1",
    "expsplit", "log2split", "sqrtsplit", "recip_seed", "divseed", "divseedr",
    "sign", "mov", "f5", "f6", "f7", "hset", "addh4", "addh5", "addh6", "addh7",
}


def analyze_words(words: list[int], table: isa.Table, label: str, poked_count: int | None = None) -> dict:
    txt = disasm.program(words, table, label)[0]
    bundles = 0
    total_ops = 0
    am_ops = 0
    b_ops = 0
    c_ops = 0
    loads = 0
    stores = 0
    raw_lines = 0
    nops = 0

    for line in txt.splitlines():
        s = line.strip()
        if not s or s.startswith(";") or s.startswith(".") or s.endswith(":"):
            continue
        code = s.split(";", 1)[0].strip()
        if not code:
            continue
        bundles += 1
        for part in code.split("|"):
            p = part.strip()
            if not p:
                continue
            mnem = p.split()[0]
            total_ops += 1
            if mnem == "raw":
                raw_lines += 1
                c_ops += 1
            elif mnem in ("nop", "anop", "tnop", "nop3", "bnoop2", "bnoop3"):
                nops += 1
                c_ops += 1
            elif mnem in ("cond", "jmp", "setflags"):
                c_ops += 1
            elif mnem.startswith(LOAD_PREFIXES):
                loads += 1
            elif mnem.startswith(STORE_PREFIXES):
                stores += 1
            elif mnem in B_UNIT_MNEMS:
                b_ops += 1
            else:
                am_ops += 1

    if poked_count is None:
        poked_count = len(h.extract_poked_slots(words))

    n_words = len(words)
    return {
        "words": n_words,
        "bundles": bundles,
        "total_ops": total_ops,
        "avg_ops_per_cycle": (total_ops / bundles) if bundles else 0.0,
        "avg_words_per_cycle": (n_words / bundles) if bundles else 0.0,
        "am_ops": am_ops,
        "b_ops": b_ops,
        "c_ops": c_ops,
        "loads": loads,
        "stores": stores,
        "raw": raw_lines,
        "nops": nops,
        "poked": poked_count,
    }


def fmt_delta(stock_v: int, port_v: int, pct: bool = False) -> str:
    d = port_v - stock_v
    if d == 0:
        return "0"
    sign = "+" if d > 0 else "−"
    mag = abs(d)
    if pct and stock_v > 0:
        return f"{sign}{mag:,} ({sign}{100.0 * mag / stock_v:.1f}%)"
    return f"{sign}{mag:,}"


def fmt_fdelta(stock_v: float, port_v: float) -> str:
    d = port_v - stock_v
    if abs(d) < 0.005:
        return "—"
    sign = "+" if d > 0 else "−"
    return f"{sign}{abs(d):.2f}"


def render_markdown(seg_id: int, chan: int | None, port_name: str, st: dict, pt: dict) -> str:
    dsp_label = f"DSP{chan}" if chan is not None else "DSP?"
    lines = [
        f"# `stock:{seg_id}` vs `{port_name}` ({dsp_label})",
        "",
        "| Metric | `stock:" + str(seg_id) + "` | `" + port_name + "` | Delta |",
        "| --- | ---: | ---: | ---: |",
        f"| Size (halfwords) | {st['words']:,} | {pt['words']:,} | {fmt_delta(st['words'], pt['words'], pct=True)} |",
        f"| Bundles / cycles | {st['bundles']:,} | {pt['bundles']:,} | {fmt_delta(st['bundles'], pt['bundles'], pct=True)} |",
        f"| Total ops | {st['total_ops']:,} | {pt['total_ops']:,} | {fmt_delta(st['total_ops'], pt['total_ops'], pct=True)} |",
        f"| Avg ops / cycle | {st['avg_ops_per_cycle']:.2f} | {pt['avg_ops_per_cycle']:.2f} | {fmt_fdelta(st['avg_ops_per_cycle'], pt['avg_ops_per_cycle'])} |",
        f"| Avg halfwords / cycle | {st['avg_words_per_cycle']:.2f} | {pt['avg_words_per_cycle']:.2f} | {fmt_fdelta(st['avg_words_per_cycle'], pt['avg_words_per_cycle'])} |",
        f"| A/M compute ops | {st['am_ops']:,} | {pt['am_ops']:,} | {fmt_delta(st['am_ops'], pt['am_ops'])} |",
        f"| B-unit ops | {st['b_ops']:,} | {pt['b_ops']:,} | {fmt_delta(st['b_ops'], pt['b_ops'])} |",
        f"| C/cond/bookend ops | {st['c_ops']:,} | {pt['c_ops']:,} | {fmt_delta(st['c_ops'], pt['c_ops'])} |",
        f"| Loads (`ld*`) | {st['loads']:,} | {pt['loads']:,} | {fmt_delta(st['loads'], pt['loads'])} |",
        f"| Stores (`st*`) | {st['stores']:,} | {pt['stores']:,} | {fmt_delta(st['stores'], pt['stores'])} |",
        f"| Poked relocations | {st['poked']:,} | {pt['poked']:,} | {fmt_delta(st['poked'], pt['poked'])} |",
        f"| Raw / NOP ops | {st['raw']:,} / {st['nops']:,} | {pt['raw']:,} / {pt['nops']:,} | {fmt_delta(st['raw'], pt['raw'])} / {fmt_delta(st['nops'], pt['nops'])} |",
        "",
        "_Generated artifact (untracked under `mc-1r1/target/dsp-stats/`)._",
        "",
    ]
    return "\n".join(lines)


def load_port_words_and_poked(asm_path: Path) -> tuple[list[int], int]:
    if asm_path.suffix == ".json":
        data = json.loads(asm_path.read_text())
        words = [int(w) & 0xFFFF for w in data["words"]]
        poked = len(data.get("poked_relocations") or data.get("poked_relocs") or [])
        if poked == 0:
            poked = len(h.extract_poked_slots(words))
        return words, poked
    words, _ = h.load_program(str(asm_path))
    return words, len(h.extract_poked_slots(words))


def main() -> int:
    ap = argparse.ArgumentParser(description="Generate per-segment stock vs semantic stats Markdown.")
    ap.add_argument("--seg", type=int, required=True, help="Stock segment ID (e.g. 1458)")
    ap.add_argument("--asm", required=True, help="Path to compiled semantic artifact (.asm.json / .s / .bin / .hex)")
    ap.add_argument("--name", default=None, help="Semantic port name (defaults to artifact stem)")
    ap.add_argument("--out", default=None, help="Output markdown path (defaults to target/dsp-stats/seg<id>_<name>.md)")
    args = ap.parse_args()

    asm_path = Path(args.asm)
    if not asm_path.is_absolute():
        asm_path = (Path.cwd() / asm_path).resolve()
    port_name = args.name or asm_path.name.split(".", 1)[0]

    table = isa.Table.load(quarantine="off")
    stock_words, chan = h.load_stock_segment(args.seg)
    port_words, port_poked = load_port_words_and_poked(asm_path)

    st = analyze_words(stock_words, table, f"STOCK_{args.seg}")
    pt = analyze_words(port_words, table, port_name.upper(), poked_count=port_poked)
    md = render_markdown(args.seg, chan, port_name, st, pt)

    out_path = Path(args.out) if args.out else ROOT / "target" / "dsp-stats" / f"seg{args.seg}_{port_name}.md"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(md)
    print(f"Wrote {os.path.relpath(out_path, ROOT)}")
    print(md)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
