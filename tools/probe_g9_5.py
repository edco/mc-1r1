#!/usr/bin/env python3
"""
Task G9.5 — Live MC-101 DSP4 Hardware Probe Runner via `dspprobe` console command.

Uses `DPC4` (`0x4112_4000..4112_401C`, `A000..A007`) to preload `r0..r7` with `REGS`,
executes the instruction(s) under test on DSP4, stores `r0..r7` to `DT40[0010..0017]`,
and reads back exact IEEE-754 + RAW 32-bit words via Core 1 `DspProbe`.

Read specs (G9.5 rig substrate): `read_off` is a full 16-bit DSP data
reference (bits 15-13 = bank, Vol. II ch.6 §1). Bank 0 = the historic
register read above. Bank-addressed `read_off` (e.g. `0xC1F4` param
window, `0xE930` hardware region, `0xA010` DPC window) switches Core 1
to the bank-mode postamble: the probe loads the exact cells into
`r0..r7`, stores them to the scratch cells, and the same ieee/raw pairs
come back — at most 8 words per probe (see `shared/src/dspprobe.rs`
for the encoding + normalization law and the bank-read legality notes).
"""

import argparse
import json
import re
import struct
import sys
import time
from pathlib import Path
import serial

ROOT = Path(__file__).resolve().parent.parent
REPO = ROOT.parent
REVENG_RE = REPO / "roland-plugout-reveng" / "examples" / "from_scratch" / "re"

REGS = [0.5, 0.25, 0.125, -0.375, 0.0625, -0.75, 0.875, -0.0625]


def f32_to_u32(v: float) -> int:
    return struct.unpack("<I", struct.pack("<f", v))[0]


def u32_to_f32(w: int) -> float:
    return struct.unpack("<f", struct.pack("<I", w))[0]


def raw_value(w: int) -> float:
    s = (w >> 29) & 3
    v = (w & 0x1FFF_FFFF) / (2 ** (32 - 4 * s))
    return -v if (w >> 31) else v


class Mc101Probe:
    def __init__(self, port="/dev/ttyACM0", baud=115200):
        self.s = serial.Serial(port, baud, timeout=1.0)
        self.s.write(b"\r\n")
        time.sleep(0.1)
        self.s.reset_input_buffer()

    def set_regs(self, regs=REGS):
        for i, v in enumerate(regs):
            u = f32_to_u32(v)
            self.s.write(f"poke {0x41124000 + i * 4:08x} {u:08x}\r\n".encode())
            time.sleep(0.015)
        time.sleep(0.03)
        self.s.reset_input_buffer()

    def run_words(self, test_hw: list[int], read_off=0x10, read_words=8):
        hex_str = " ".join(f"{w:04x}" for w in test_hw)
        cmd = f"dspprobe {read_off:x} {read_words} {hex_str}\r\n"
        self.s.reset_input_buffer()
        self.s.write(cmd.encode())
        deadline = time.time() + 1.5
        while time.time() < deadline:
            line = self.s.readline().decode(errors="replace").strip()
            if line.startswith("OK dspprobe"):
                parts = line.split()[3:]
                out = []
                for p in parts:
                    ieee_s, raw_s = p.split("/")
                    out.append((int(ieee_s, 16), int(raw_s, 16)))
                return out
            if line.startswith("ERR"):
                raise RuntimeError(line)
        raise TimeoutError("dspprobe timed out")

    def run_bank(self, test_hw: list[int], cell: int, n_words: int = 8):
        """Run `test_hw`, then read the bank-addressed cells `cell..`
        (n_words <= 8; bank-mode postamble, see module docstring)."""
        assert cell >> 13, "run_bank is for bank-addressed reads"
        assert 1 <= n_words <= 8, "bank reads are register-limited (r0..r7)"
        return self.run_words(test_hw, read_off=cell, read_words=n_words)

    # ---- probes-v5 runner hooks (design §5(a)/§5(b)): the ARM console
    # channel on the SAME CDC-ACM port. `tone` = the poly4-saw engine
    # (core0 Cmd::Tone -> core1 cold_boot_init + set_test_tone; the rig
    # enable syntax is `tone <hz 20..20000>`, disable `tone off` —
    # design amendment 2026-12-11). `peek` = the guarded ARM word read
    # (allowlist 0x4000_0000..0x5000_0000 covers the v5-7 peek list).

    def console(self, line: str, timeout: float = 1.5) -> list[str]:
        """Send one ASCII console line, collect reply lines (terminates on
        an OK/ERR line, a blank read, or the deadline)."""
        self.s.reset_input_buffer()
        self.s.write((line + "\r\n").encode())
        lines: list[str] = []
        deadline = time.time() + timeout
        while time.time() < deadline:
            raw = self.s.readline().decode(errors="replace").strip()
            if not raw:
                break
            lines.append(raw)
            if raw.startswith(("OK", "ERR")):
                break
        return lines

    def recover(self) -> bool:
        """Stuck-silicon recovery sweep (tools/silicon_recovery registry):
        sanity canary -> 0a02 ff70 poison cure -> console reboot -> ...
        THE entry point when the rig behaves dead.  True = healthy."""
        import silicon_recovery
        return silicon_recovery.recover(self)

    def reboot(self) -> bool:
        """Console reboot + recovery sweep: reboot alone does NOT heal
        the unitB-slot poison class (boot soft reset misses the poison
        domain, VERIFIED), so reboot() always runs the cure registry
        afterwards.  True = rig live after."""
        self.console("reboot")
        import time
        time.sleep(3.0)
        import silicon_recovery
        return silicon_recovery.recover(self)

    def tone(self, on: bool, freq_hz: int = 440) -> list[str]:
        """Phase hook: start/stop the resident poly4-saw engine
        (`tone <hz>` / `tone off`)."""
        return self.console(f"tone {freq_hz}" if on else "tone off")

    def peek(self, addr: int, words: int) -> list[tuple[int, int]]:
        """Evidence hook: guarded ARM MMIO words (`peek <addr> <words>`);
        returns [(addr, value)] for the `XXXXXXXX=YYYYYYYY` reply lines."""
        out: list[tuple[int, int]] = []
        for line in self.console(f"peek {addr:08x} {words}", timeout=2.0):
            m = re.match(r"^([0-9A-Fa-f]{8})=([0-9A-Fa-f]{8})$", line)
            if m:
                out.append((int(m.group(1), 16), int(m.group(2), 16)))
        return out


def probe_001f(pk: Mc101Probe):
    pk.set_regs(REGS)
    base = pk.run_words([0x0001])
    res = pk.run_words([0x001F])
    print("=== Probe 0x001F ===")
    for r, ((b_i, b_r), (a_i, a_r)) in enumerate(zip(base, res)):
        bv, av = u32_to_f32(b_i), u32_to_f32(a_i)
        mark = " <-- CHANGED" if a_r != b_r else ""
        print(f"  r{r}: {bv:+.6g} (raw {b_r:08x}) -> {av:+.6g} (raw {a_r:08x}){mark}")


def probe_inferred_classes(pk: Mc101Probe, limit: int | None = None):
    inf_path = ROOT / "tools" / "inferred_templates.txt"
    entries = []
    for line in inf_path.read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split()
        entries.append((int(parts[0], 16), int(parts[1]), parts[2], parts[3]))
    if limit:
        entries = entries[:limit]

    pk.set_regs(REGS)
    results = []
    for cls, length, raw_pat, tpl in entries:
        hdr = (cls << 5) | length
        # Test each A/B slot with 0x3cc1 (unit A: r3 = r3+r1 = -0.125, unit B: r3 = |r3|+r1 = +0.625)
        # and each slot position for basic liveness
        slot_obs = {}
        for p_idx, ch in enumerate(tpl, start=1):
            if ch in ("A", "B"):
                body = [0x0000] * (length - 1)
                body[p_idx - 1] = 0x3CC1
                out = pk.run_words([hdr] + body, read_off=0x13, read_words=2)
                r3_val = u32_to_f32(out[0][0])
                if abs(r3_val - (-0.125)) < 1e-5:
                    slot_obs[p_idx] = "A"
                elif abs(r3_val - 0.625) < 1e-5:
                    slot_obs[p_idx] = "B"
                else:
                    slot_obs[p_idx] = f"?({r3_val:.4g})"
        results.append({
            "class": f"0x{cls:03x}",
            "len": length,
            "template": tpl,
            "ab_probe": slot_obs,
        })
        print(f"  0x{cls:03x} len={length:2d} tpl={tpl:14s} ab={slot_obs}", flush=True)
    return results


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="/dev/ttyACM0")
    ap.add_argument("--test-001f", action="store_true")
    ap.add_argument("--probe-classes", action="store_true")
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--out", type=Path, default=None)
    args = ap.parse_args()

    pk = Mc101Probe(args.port)
    # Sanity check: 0x0902 0x3C01 -> unit A: r3 = r0 + r1 = 0.5 + 0.25 = 0.75
    pk.set_regs(REGS)
    chk = pk.run_words([0x0902, 0x3C01])
    r3 = u32_to_f32(chk[3][0])
    print(f"Sanity check (0x0902 0x3C01): r3={r3:+.6g} (expected +0.75)")
    if abs(r3 - 0.75) > 1e-5:
        raise RuntimeError(f"Sanity check failed: got r3={r3}")

    if args.test_001f:
        probe_001f(pk)

    if args.probe_classes:
        res = probe_inferred_classes(pk, args.limit)
        if args.out:
            args.out.write_text(json.dumps(res, indent=2) + "\n")
            print(f"Wrote {args.out}")


if __name__ == "__main__":
    main()
