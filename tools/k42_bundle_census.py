#!/usr/bin/env python3
"""Static bundle census: k42_dsp5 asm.json vs stock seg42 disassembly.

Acceptance scoreboard for the raw-bundle-count goal (k42-optimisation.md):
  sec0: k42 `k42_dsp5` entry  <  stock sec0 (stream sections of seg42.s)
  sec1: k42 `sec1_*` entries  <  stock sec1 (the delay-clear tail)

Stock sections are the runs separated by `.class 0x0000` + `raw` terminators
in `disasm/seg42.s` (one bundle per `; (measured|exact|inferred)` line);
sec0 = the two stream sections (1,598), sec1 = the clear-loop tail + its raw
terminator (10), total = 1,608 (seg42.s header's own instruction count).
k42 counts use the word-stream bundle law (header word's low 5 bits = bundle
length) per `entries[]` section, same as k42_cycle_probe.py.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
STOCK_S = REPO / "mc-1r1/target/dsp-artifacts/disasm/seg42.s"
K42_JSON = REPO / "mc-1r1/target/dsp-edsl/k42_dsp5.asm.json"

MARKER = re.compile(r"; \((measured|exact|inferred)\)")


def stock_sections(path: Path) -> list[list[str]]:
    """Split the disassembly into sections at `.class 0x0000` terminators."""
    secs: list[list[str]] = [[]]
    for line in path.read_text().splitlines():
        s = line.strip()
        if MARKER.search(s):
            secs[-1].append(s)
        elif s.startswith(".class 0x0000"):
            secs.append([])
    return [s for s in secs if s]


def count_bundles(words: list[int]) -> int:
    """Word-stream bundle law, verified on the stock cert binary
    (`stock42_cert_patched.bin`, 15,685 words walk exactly to the end):
    the header's low 5 bits are the bundle's TOTAL word count (header
    included), so the stream advances max(n, 1) per bundle. Same law as
    k42_cycle_probe.py."""
    cycles, i = 0, 0
    while i < len(words):
        n = words[i] & 0x1F
        i += max(n, 1)
        cycles += 1
    return cycles


def census(stock_s: Path = STOCK_S, k42_json: Path = K42_JSON) -> dict:
    stock = stock_sections(stock_s)
    # seg42.s layout (2026-12-22): [main stream, stream tail] = sec0;
    # [clear loop, raw terminator] = sec1. Assert the pinned structure.
    assert len(stock) == 4, [len(s) for s in stock]
    stock_sec0 = sum(len(s) for s in stock[:2])
    stock_sec1 = sum(len(s) for s in stock[2:])

    d = json.loads(k42_json.read_text())
    words = d["words"]
    k42_sec0 = k42_sec1 = 0
    parts: dict[str, int] = {}
    for e in d["entries"]:
        n = count_bundles(words[e["offset_hw"]: e["offset_hw"] + e["word_count"]])
        parts[e["name"]] = n
        if e["name"] == "k42_dsp5":
            k42_sec0 = n
        elif e["name"].startswith("sec1"):
            k42_sec1 += n

    return {
        "stock": {"sec0": stock_sec0, "sec1": stock_sec1,
                  "total": stock_sec0 + stock_sec1},
        "k42": {"sec0": k42_sec0, "sec1": k42_sec1,
                "total": k42_sec0 + k42_sec1, "parts": parts},
        "gap": {"sec0": k42_sec0 - stock_sec0, "sec1": k42_sec1 - stock_sec1,
                "total": (k42_sec0 + k42_sec1) - (stock_sec0 + stock_sec1)},
    }


def main() -> int:
    paths = sys.argv[1:]
    k42 = Path(paths[0]) if paths else K42_JSON
    c = census(STOCK_S, k42)
    print(f"{'Section':<8} {'stock:42':>9} {'k42':>9} {'gap':>6}")
    for sec in ("sec0", "sec1", "total"):
        g = c["gap"][sec]
        print(f"{sec:<8} {c['stock'][sec]:>9} {c['k42'][sec]:>9} {g:>+6}")
    win0 = c["k42"]["sec0"] < c["stock"]["sec0"]
    win1 = c["k42"]["sec1"] < c["stock"]["sec1"]
    print(f"targets: sec0 < {c['stock']['sec0']}: {'PASS' if win0 else 'FAIL'}"
          f" | sec1 < {c['stock']['sec1']}: {'PASS' if win1 else 'FAIL'}")
    print("k42 per-section:", ", ".join(f"{k}={v}" for k, v in c["k42"]["parts"].items()))
    return 0 if (win0 and win1) else 1


if __name__ == "__main__":
    raise SystemExit(main())
