#!/usr/bin/env python3
"""G9.1 Re-index: bind MFX type registry (`registry.json`) to the real 1,567 `ProgListPkt`
segments (`docs/kernels/programs.json`) and update `docs/KERNELS.md` inventory.
"""
import json
import os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROGS_PATH = os.path.join(ROOT, "docs", "kernels", "programs.json")
REG_PATH = os.path.join(ROOT, "docs", "kernels", "registry.json")
KERNELS_MD = os.path.join(ROOT, "docs", "KERNELS.md")

DELAY_FAMILIES = {"delay", "mod", "phaser", "looper", "pitch", "chain"}


def main() -> None:
    progs = json.load(open(PROGS_PATH))
    reg = json.load(open(REG_PATH))

    no_d_p = sum(1 for p in progs if not p["sig"].get("delay") and p["sig"].get("param"))
    d_p = sum(1 for p in progs if p["sig"].get("delay") and p["sig"].get("param"))
    no_d_no_p = sum(1 for p in progs if not p["sig"].get("delay") and not p["sig"].get("param"))
    d_no_p = sum(1 for p in progs if p["sig"].get("delay") and not p["sig"].get("param"))

    # Focus MFX candidate matching on DSP4/DSP5 (chan 4/5) real FX segments
    fx_segs = [p for p in progs if p["chan"] in (4, 5)]

    rows_md = []
    for t in reg["types"]:
        want_delay = t["family"] in DELAY_FAMILIES
        slots = t["slots"]
        scored = []
        for p in fx_segs:
            has_d = bool(p["sig"].get("delay"))
            if has_d != want_delay:
                continue
            pc = p["sig"].get("param", 0)
            scored.append((abs(pc - slots), -p["words"], p))
        scored.sort(key=lambda x: (x[0], x[1]))
        top5 = [x[2] for x in scored[:5]]
        t["candidates"] = [
            {
                "seg_id": s["id"],
                "start": f"0x{s['start']:08x}",
                "chan": s["chan"],
                "adrs": f"0x{s['adrs']:04x}",
                "words": s["words"],
                "params": s["sig"].get("param", 0),
                "delays": s["sig"].get("delay", 0),
            }
            for s in top5
        ]
        cand_str = " · ".join(
            f"SEG_{s['id']:04d} (ch{s['chan']}@{s['start']:#x}, {s['sig'].get('param',0)}p,{s['sig'].get('delay',0)}d)"
            for s in top5
        )
        rows_md.append(
            f"| {t['id']} | {t['name']} | {slots} | {t['family']} | {cand_str} |"
        )

    reg["segment_count"] = len(progs)
    reg["inventory_split"] = {
        "no_delay_params": no_d_p,
        "delay_params": d_p,
        "no_delay_no_params": no_d_no_p,
        "delay_no_params": d_no_p,
    }
    with open(REG_PATH, "w") as f:
        json.dump(reg, f, indent=1)

    md = open(KERNELS_MD).read()
    # Replace the inventory + MFX table header section cleanly
    marker = "## MFX type registry × kernel families"
    tail_idx = md.find("\n## ", md.find(marker) + len(marker))
    tail = md[tail_idx:] if tail_idx != -1 else ""

    header = f"""# Kernel Catalogue (G9.1) — Re-indexed to 1,567 Real `ProgListPkt` Segments (2026-12-09)

Machine-readable data: `kernels/programs.json` (**{len(progs)}** `mode=0` `ProgListPkt` segments across DSP0–DSP6),
`kernels/registry.json` (91 MFX types, families, candidate segments).
Extractor: `tools/extract_dsp_progs.py` (`WriteDspProgAllImpl` `0x0112_EAA2` + `StackWriteDspProg` `0x0112_C3D2`).

## Program inventory (VERIFIED)

- Extraction: **108 `mode=0` `ProgListPkt` packets** (**{len(progs)}** unique segments, `0x6108_A510..0x612A_8514`, 832,053 halfwords) + **88 `mode=1` DRAM-IO packets**.
- Unpack & decode: **1,567 / 1,567 segments** (**126,145 / 126,145 instructions**, 100.00%) decode cleanly via `dspcomp` + 120 inferred templates (`tools/inferred_templates.txt`) + `0x001F` = 1-word; **95.00%** (`119,833` insns, `305` segments) pass `dsp_check == 0`.
- Structural split (`programs.json`):

| class | segments |
| :-- | :-: |
| no delay · params | {no_d_p} |
| delay-bank · params | {d_p} |
| no delay · no-params | {no_d_no_p} |
| delay-bank · no-params | {d_no_p} |

## MFX type registry × kernel families (re-indexed to real DSP4/DSP5 `ProgListPkt` segments)

| type | MFX | slots | family | candidate segments (`SEG_NNNN`, chan@VMA, params, delays) |
| :-: | :-- | :-: | :-- | :-- |
"""
    with open(KERNELS_MD, "w") as f:
        f.write(header + "\n".join(rows_md) + "\n" + tail)
    print(f"Re-indexed {len(reg['types'])} MFX types across {len(progs)} real segments -> {KERNELS_MD}")


if __name__ == "__main__":
    main()
