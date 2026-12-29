#!/usr/bin/env python3
"""Pre-implementation readiness scan for any stock MC-101 DSP segment.

Factual extraction only (does not match against BACKLOG.md). Reports:
  - segment metadata (chan, halfwords, bundles/cycles, ops, class statuses)
  - every unique mnemonic sorted with non-`both`/inferred/quarantined/raw first
  - memory footprint by real BMC data bank (Bank 0..7)
  - h-register, indexed/post-inc, control-flow, and raw/0x001F word locations

Usage:
    python3 mc-1r1/tools/segment_scan.py 42
    python3 mc-1r1/tools/segment_scan.py 42 --out mc-1r1/target/dsp-stats/seg42_scan.md
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import tomllib
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
RPR = ROOT.parent / "roland-plugout-reveng"

sys.path.insert(0, str(RPR / "asm"))
sys.path.insert(0, str(HERE))

import disasm  # noqa: E402
import dsp_silicon_harness as harness  # noqa: E402
import isa  # noqa: E402

ISA_JSON = RPR / "asm" / "isa.json"
BRIDGE_TOML = RPR / "sdk" / "bmc_edsl" / "isa_bridge.toml"

BANK_NAMES = {
    0: "Bank 0 (0x0-1)",
    1: "Bank 1 (0x2-3, DT1)",
    2: "Bank 2 (0x4-5)",
    3: "Bank 3 (0x6-7, IOMD0)",
    4: "Bank 4 (0x8-9, MXM/delay)",
    5: "Bank 5 (0xA-B)",
    6: "Bank 6 (0xC-D, coef)",
    7: "Bank 7 (0xE-F, const)",
}

MEM_ADDR_RE = re.compile(r"\[([0-9a-fA-F]{4})\](?:@\d+)?")
CALL_TARGET_RE = re.compile(r"\bcall\s+0x([0-9a-fA-F]{1,4})(?:@\d+)?")
JMP_ABS_RE = re.compile(r"\bjmp_abs\s+0x([0-9a-fA-F]{1,4})(?:@\d+)?")
HREG_RE = re.compile(r"\b(h[4-7])\b")
STATUS_COMMENT_RE = re.compile(r";\s*\((exact|measured|inferred|raw)\)\s*(.*)$")


def load_bridge_policies() -> dict[str, set[str]]:
    bridge = tomllib.loads(BRIDGE_TOML.read_text())
    policies: dict[str, set[str]] = {"nop": {"both"}}
    for rule in bridge.get("rules", []):
        mn = rule.get("mnemonic")
        if isinstance(mn, str):
            policies.setdefault(mn, set()).add(rule.get("policy", "both"))
    return policies


def load_isa_variant_meta() -> dict[str, tuple[str, bool]]:
    data = json.loads(ISA_JSON.read_text())
    meta: dict[str, tuple[str, bool]] = {"nop": ("exact", False)}

    def walk(obj: object) -> None:
        if isinstance(obj, dict):
            mn = obj.get("mnemonic")
            if isinstance(mn, str):
                status = str(obj.get("status", "?"))
                quarantine = bool(obj.get("quarantine"))
                prev = meta.get(mn)
                if prev is None or (prev[0] != "measured" and status == "measured"):
                    meta[mn] = (status, quarantine)
            for v in obj.values():
                walk(v)
        elif isinstance(obj, list):
            for x in obj:
                walk(x)

    walk(data)
    return meta


def policy_label(policies: set[str] | None) -> str:
    if not policies:
        return "missing"
    return "+".join(sorted(policies))


def readiness_rank(mnem: str, pol: str, status: str, quarantine: bool) -> int:
    if mnem == "raw" or status == "raw":
        return 0
    if pol == "missing":
        return 1
    if quarantine:
        return 2
    if pol == "lift_only":
        return 3
    if status == "inferred":
        return 4
    if pol != "both":
        return 5
    return 6


def scan_segment(seg_id: int) -> str:
    table = isa.Table.load(quarantine="off")
    words, chan = harness.load_stock_segment(seg_id)
    txt = disasm.program(words, table, f"SEG{seg_id} (DSP{chan})")[0]

    policies = load_bridge_policies()
    var_meta = load_isa_variant_meta()

    bundles = 0
    total_ops = 0
    class_status = Counter()
    mnems = Counter()
    bank_reads = Counter()
    bank_writes = Counter()
    bank3_addrs = Counter()
    bank4_addrs = Counter()
    hregs = Counter()
    raw_hits: list[tuple[int, int, str]] = []
    barrier_hits: list[tuple[int, int]] = []
    section_bundles: list[int] = [0]
    inferred_class_hits: list[tuple[int, str]] = []
    indexed_mnems = Counter()
    ctrl_mnems = Counter()
    call_targets: list[tuple[int, int]] = []
    jmp_abs_targets: list[tuple[int, int]] = []
    hw_cursor = 0
    first_barrier_hw: int | None = None

    for line_no, raw_line in enumerate(txt.splitlines(), start=1):
        s = raw_line.strip()
        if s.lower() == ".words 001f":
            barrier_hits.append((bundles, line_no))
            if first_barrier_hw is None:
                first_barrier_hw = hw_cursor
            hw_cursor += 1
            section_bundles.append(0)
            continue
        if not s or s.startswith(";") or s.startswith(".") or s.endswith(":"):
            continue
        m_st = STATUS_COMMENT_RE.search(s)
        c_status = m_st.group(1) if m_st else "?"
        hex_tail = m_st.group(2).strip() if m_st else ""
        code = s.split(";", 1)[0].strip()
        if not code:
            continue

        bundles += 1
        section_bundles[-1] += 1
        class_status[c_status] += 1
        hw_cursor += len(hex_tail.split()) if hex_tail else 0
        if c_status == "inferred" and len(inferred_class_hits) < 12:
            inferred_class_hits.append((bundles - 1, code))

        for part in code.split("|"):
            slot = part.strip()
            if not slot:
                continue
            mnem = slot.split()[0]
            total_ops += 1
            mnems[mnem] += 1

            if mnem == "raw":
                raw_hits.append((bundles - 1, line_no, hex_tail))
            if mnem in ("cond", "jmp", "jmp_abs", "call", "ret", "setflags", "cmp"):
                ctrl_mnems[mnem] += 1
            if mnem == "call":
                for cm in CALL_TARGET_RE.findall(slot):
                    call_targets.append((bundles - 1, int(cm, 16)))
            if mnem == "jmp_abs":
                for jm in JMP_ABS_RE.findall(slot):
                    jmp_abs_targets.append((bundles - 1, int(jm, 16)))
            if "idx" in mnem or mnem in ("ldb5h7", "stb2_8c", "ldb2_8a", "stb2_8a"):
                indexed_mnems[mnem] += 1
            for hm in HREG_RE.findall(slot):
                hregs[hm] += 1

            for addr_hex in MEM_ADDR_RE.findall(slot):
                addr = int(addr_hex, 16)
                bank = addr >> 13
                if mnem.startswith(("st", "std", "stf", "stb", "streg")):
                    bank_writes[bank] += 1
                    if bank == 3:
                        bank3_addrs[f"0x{addr:04x}"] += 1
                    elif bank == 4:
                        bank4_addrs[f"0x{addr:04x}"] += 1
                elif mnem.startswith(("ld", "ldd", "ldf", "ldb", "ldreg")):
                    bank_reads[bank] += 1
                    if bank == 3:
                        bank3_addrs[f"0x{addr:04x}"] += 1
                    elif bank == 4:
                        bank4_addrs[f"0x{addr:04x}"] += 1

    lines: list[str] = []
    lines.append(f"# Pre-implementation scan: `stock:{seg_id}` (DSP{chan})")
    lines.append("")
    lines.append(f"- **Halfwords:** {len(words):,}")
    lines.append(f"- **Bundles / cycles:** {bundles:,}")
    lines.append(f"- **Total ops:** {total_ops:,} (avg {total_ops / bundles:.2f} ops/cycle)" if bundles else "- **Total ops:** 0")
    st_summary = ", ".join(f"{k} {class_status[k]:,}" for k in ("exact", "measured", "inferred", "raw", "?") if class_status[k])
    lines.append(f"- **Bundle class status:** {st_summary}")
    if barrier_hits:
        sec_desc = ", ".join(f"sec{i}: {cnt} bundles" for i, cnt in enumerate(section_bundles))
        lines.append(f"- **Sections (`0x001F` barriers):** {len(section_bundles)} ({sec_desc})")
    lines.append("")

    # Opcode readiness table (blockers first)
    rows = []
    flagged = 0
    for mn, cnt in mnems.items():
        pol = policy_label(policies.get(mn))
        st, q = var_meta.get(mn, ("?", False))
        rk = readiness_rank(mn, pol, st, q)
        if rk < 6:
            flagged += 1
        rows.append((rk, -cnt, mn, cnt, st, q, pol))
    rows.sort()

    lines.append(f"## Opcode readiness ({len(mnems)} unique, {flagged} flagged)")
    lines.append("")
    lines.append("| Mnemonic | Count | `isa.json` | Quarantine | `isa_bridge.toml` |")
    lines.append("| :--- | ---: | :--- | :---: | :--- |")
    for _rk, _neg, mn, cnt, st, q, pol in rows:
        lines.append(f"| `{mn}` | {cnt:,} | `{st}` | {'yes' if q else 'no'} | `{pol}` |")
    lines.append("")

    # Memory footprint
    lines.append("## Memory & bank footprint (direct `[addr]` ops)")
    lines.append("")
    lines.append("| Bank | Reads | Writes |")
    lines.append("| :--- | ---: | ---: |")
    for b in range(8):
        if bank_reads[b] or bank_writes[b]:
            lines.append(f"| {BANK_NAMES[b]} | {bank_reads[b]:,} | {bank_writes[b]:,} |")
    lines.append("")

    if bank3_addrs:
        top3 = ", ".join(f"{a} ({c}x)" for a, c in sorted(bank3_addrs.items())[:10])
        lines.append(f"- **Bank 3 (`IOMD0`) addresses ({len(bank3_addrs)} unique):** {top3}")
    if bank4_addrs:
        top4 = ", ".join(f"{a} ({c}x)" for a, c in sorted(bank4_addrs.items())[:10])
        lines.append(f"- **Bank 4 (`MXM`/delay) addresses ({len(bank4_addrs)} unique):** {top4}")
    if hregs:
        lines.append("- **H-registers referenced:** " + ", ".join(f"`{k}` ({v}x)" for k, v in sorted(hregs.items())))
    if indexed_mnems:
        lines.append("- **Indexed/indirect ops:** " + ", ".join(f"`{k}` ({v}x)" for k, v in indexed_mnems.most_common()))
    if ctrl_mnems:
        lines.append("- **Control ops:** " + ", ".join(f"`{k}` ({v}x)" for k, v in ctrl_mnems.most_common()))
    if call_targets:
        cross = [
            (b, t) for b, t in call_targets
            if first_barrier_hw is not None and t >= first_barrier_hw
        ]
        uniq = ", ".join(f"0x{t:04x}" for t in sorted({t for _, t in call_targets}))
        tag = f" ({len(cross)} cross-`0x001F` barrier)" if cross else ""
        lines.append(f"- **`call` targets ({len(call_targets)} call(s){tag}):** {uniq}")
    if jmp_abs_targets:
        cross = [
            (b, t) for b, t in jmp_abs_targets
            if first_barrier_hw is not None and t >= first_barrier_hw
        ]
        uniq = ", ".join(f"0x{t:04x}" for t in sorted({t for _, t in jmp_abs_targets}))
        tag = f" ({len(cross)} cross-`0x001F` barrier)" if cross else ""
        lines.append(f"- **`jmp_abs` targets ({len(jmp_abs_targets)} jump(s){tag}):** {uniq}")
    if bank3_addrs or bank4_addrs or hregs or indexed_mnems or ctrl_mnems:
        lines.append("")

    # Raw & inferred class locations
    lines.append(
        f"## Anomalies / split cues (`0x001F` barriers: {len(barrier_hits)}, `raw`: {len(raw_hits)}, `inferred`-class bundles: {class_status['inferred']})"
    )
    lines.append("")
    if barrier_hits:
        lines.append("- **`0x001F` barriers:** " + ", ".join(f"before bundle {b} (L{ln})" for b, ln in barrier_hits))
    if raw_hits:
        lines.append("- **`raw` bundles:** " + ", ".join(f"bundle {b} (L{ln}: `{hx}`)" for b, ln, hx in raw_hits[:20]))
    if inferred_class_hits:
        lines.append("- **Sample `inferred`-class bundles:**")
        for b, code in inferred_class_hits:
            lines.append(f"  - bundle {b}: `{code}`")
    if not barrier_hits and not raw_hits and not inferred_class_hits:
        lines.append("- None.")
    lines.append("")
    return "\n".join(lines)


def main() -> int:
    ap = argparse.ArgumentParser(description="Pre-implementation readiness scan for a stock DSP segment.")
    ap.add_argument("seg", type=int, help="Stock segment ID (e.g. 42)")
    ap.add_argument("--out", type=Path, help="Optional Markdown output path")
    args = ap.parse_args()

    md = scan_segment(args.seg)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(md)
        print(f"wrote {args.out}")
    else:
        print(md, end="")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
