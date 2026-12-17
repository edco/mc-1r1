#!/usr/bin/env python3
"""Copy the packaged mc1r1 images (target/dist) onto the mounted MC-101 SD
card (firmware/mc1r1/). Refuses to run if the card is not mounted. Run
`make package` first.  Cold power-cycle REQUIRED to boot the new images.
"""
from __future__ import annotations

import os
import sys
from pathlib import Path

PROJ = Path(__file__).resolve().parent.parent
DIST = PROJ / "target" / "dist"
CARD = Path("/run/media/ecoffey/MC-101")
IMAGES = {
    "MC1R1.C0A": "firmware/mc1r1/MC1R1.C0A",
    "MC1R1.C1A": "firmware/mc1r1/MC1R1.C1A",
}


def main() -> int:
    if not CARD.is_dir():
        print(f"card not mounted at {CARD}", file=sys.stderr)
        return 1
    for name, rel in IMAGES.items():
        src = DIST / name
        if not src.is_file():
            print(f"missing {src} - run `make package` first", file=sys.stderr)
            return 1
        dst = CARD / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_bytes(src.read_bytes())
        ok = dst.stat().st_size == src.stat().st_size
        print(f"{name} -> {rel}: {src.stat().st_size} B "
              f"{'OK' if ok else 'SIZE MISMATCH'}")
    os.sync()
    print("synced - COLD power-cycle the rig to boot the new images")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
