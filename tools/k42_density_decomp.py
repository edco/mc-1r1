#!/usr/bin/env python3
"""Phase-4 lever targeting: decompose stock seg42 sec0 vs the k42 frontier
schedule by BUNDLE DENSITY - transfers per bundle, word count per bundle,
and per-bundle op-class composition. Answers "where are the 96 words?"
(transfer-count deficit vs per-transfer cost deficit).

usage: k42_density_decomp.py [--stock seg42.s] [--k42 k42_dsp5.asm.json]
"""
from __future__ import annotations

import argparse
import collections
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
STOCK_S = REPO / "mc-1r1/target/dsp-artifacts/disasm/seg42.s"
K42_JSON = REPO / "mc-1r1/target/dsp-edsl/k42_dsp5.asm.json"

MARKER = re.compile(r"; \((measured|exact|inferred)\)(.*)$")

TRANSFER = re.compile(r"^(ld|st|ldf|stf|ldb\w*|stb\w*|ldidx\w*|stidx\w*)\b")
MATH = re.compile(r"^(mul|mac\w*|mad\w*|add\w*|sub\w*|and\w*|or\w*|sh\w*|sum8|sfu\w*|abs)\b")
MOV = re.compile(r"^mov\b")
MARK = re.compile(r"^(f6|f7)\b")


def classify(tok: str) -> str:
    tok = tok.strip()
    if TRANSFER.match(tok):
        return "xfer"
    if MARK.match(tok):
        return "marker"
    if MOV.match(tok):
        return "mov"
    if MATH.match(tok):
        return "math"
    return "other"


def stock_sec0(path: Path) -> list[list[str]]:
    """Stock sec0 = all bundle lines up to the delay-clear tail: the census
    law (k42_bundle_census) defines sec0 as the stream sections; take every
    marker line whose bundle words are listed, section-split at `.class
    0x0000`+raw; sec0 = sections before the clear-loop tail (last section)."""
    sections: list[list[str]] = [[]]
    for line in path.read_text().splitlines():
        if line.startswith(".class 0x0000"):
            sections.append([])
            continue
        if MARKER.search(line) and not line.startswith(";"):
            text = line.split(";")[0]
            sections[-1].append(text)
    # sec0 = all sections except the trailing sec1 tail (>=1 bundle each;
    # census: sec0 1,598, sec1 10, total 1,608).
    flat = [b for sec in sections for b in sec]
    return flat[: 1598]


def k42_sec0(path: Path) -> list[list[str]]:
    a = json.load(open(path))
    lines = a["asm"].split("\n")
    bundles: list[list[str]] = []
    for line in lines:
        s = line.strip()
        if s.startswith(".class") or s.startswith(";") or s.startswith("."):
            if "halt" in s:
                break
            continue
        if s:
            bundles.append(s.split(" | "))
    return bundles


def words_per_bundle_stock(line_tokens: list[str], path: Path) -> int:
    # stock word counts come from the hex list after the marker; recompute
    # from the section file by matching text is fiddly: caller passes raw.
    raise NotImplementedError


def stats(bundles: list[list[str]], name: str) -> dict:
    per = collections.Counter()
    comp = collections.Counter()
    for b in bundles:
        toks = [t for t in b if t.strip()]
        cls = [classify(t) for t in toks]
        per[len([c for c in cls if c == "xfer"])] += 1
        for c in cls:
            comp[c] += 1
    tot = sum(per.values())
    print(f"== {name}: {tot} bundles ==")
    print("transfers/bundle  bundles  xfer-total")
    tot_x = 0
    for k in sorted(per):
        tot_x += k * per[k]
        print(f"  {k:2d}            {per[k]:6d}")
    print("op classes:", dict(comp))
    return {"bundles": tot, "xfer": tot_x, "comp": comp}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--stock", default=str(STOCK_S))
    ap.add_argument("--k42", default=str(K42_JSON))
    args = ap.parse_args()

    sb = stock_sec0(Path(args.stock))
    # stock bundle text tokens
    s = stats([b.split(" | ") for b in sb], "stock seg42 sec0")
    kb = k42_sec0(Path(args.k42))
    k = stats(kb, "k42 frontier sec0")

    sw = 1598
    kw = 1694
    print(f"\nwords: stock {sw} / {s['bundles']} bundles = {sw/s['bundles']:.3f} w/bundle")
    print(f"words: k42   {kw} / {k['bundles']} bundles = {kw/k['bundles']:.3f} w/bundle")
    print(f"transfers: stock {s['xfer']} ({s['xfer']/s['bundles']:.3f}/bundle) "
          f"vs k42 {k['xfer']} ({k['xfer']/k['bundles']:.3f}/bundle)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
