#!/usr/bin/env python3
"""WET-1458 console publish of the Core1 image (Phase-2c deploy).

Publish law (Session 2, measured): buffered `send` is safe ONLY in the
root dir; boot ini `/firmware/firmware.ini` (52 B, root paths) is
ALREADY correct (points /MC1R1A.C0A + /MC1R1A.C1A) - Phase-2c changes
Core1 only, so ONE send_file `/MC1R1A.C1A` + `reboot` deploys. Boot
proof: `dspscanpin` answers (scan-pin build presence test), INI_BUF
(0x2000_0120) residue shows boot read the ini, and the V27 probe's
lane-5 PRG readback proves the new Core1 program.

Rollback: /tmp/opencode/wet1458_p2/ROLLBACK_MC1R1.C1A (git-43d5cd3 =
the exact firmware currently on the rig) via the same send_file path.
Run: `python3 tools/wet1458_publish_c1a.py` (rig must be booted).
"""
from __future__ import annotations

import os
import sys
import time
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import dsp_silicon_harness as H  # noqa: E402

DIST = Path(HERE).parent / "target" / "dist" / "MC1R1.C1A"
REMOTE = "/MC1R1A.C1A"
INI_BUF = 0x2000_0120


def main() -> int:
    h = H.Mc101Harness()
    if not DIST.is_file():
        print(f"missing {DIST} - run `make package` first", file=sys.stderr)
        return 1
    print("ver:", h.ver())
    ls = h.cmd("ls")
    print("root ls:", ls.replace("\r\n", " | ")[:200])

    print("sending", DIST, DIST.stat().st_size, "B")
    resp = h.send_file(REMOTE, DIST)
    print("send:", resp)
    ls = h.cmd("ls")
    print("post ls:", ls.replace("\r\n", " | ")[:200])

    print("rebooting...")
    h.cmd("reboot", timeout=5.0)
    h.close()

    # Console is down through the boot; poll for the port to answer.
    for i in range(24):
        time.sleep(5.0)
        try:
            h = H.Mc101Harness()
            v = h.ver()
            print(f"boot +{(i + 1) * 5}s ver:", v)
            sp = h.cmd("dspscanpin 6 310 00000000 off", timeout=3.0)
            print("presence (dspscanpin):", sp)
            ini = h.peek(INI_BUF, 13)
            txt = b"".join(
                w.to_bytes(4, "little") for w in ini).split(b"\x00")[0]
            print("INI_BUF residue:", txt)
            ok = sp.startswith("OK") and b"MC1R1A" in txt
            print("PUBLISH:", "BOOTED, NEW CORE1 PRESENT" if ok
                  else "check manually")
            h.close()
            return 0 if ok else 2
        except Exception as e:  # noqa: BLE001
            print(f"  +{(i + 1) * 5}s: {type(e).__name__}")
    print("PUBLISH: console never came back - physical visit needed")
    return 3


if __name__ == "__main__":
    sys.exit(main())
