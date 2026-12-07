#!/usr/bin/env python3
"""Module-declaration lint: every .rs file under a crate's src/ tree must be
reachable from the crate root.

The audio_router module (ledger #777..#781) shipped for five ledgers without
`pub mod audio_router;` in `mmio/mod.rs`, so the file was dead: its "host-tested"
tests never ran. rustc never notices (a file nothing `mod`s is invisible), so the
gate lives here.

Usage:
    python3 tools/mod_decl_lint.py [crate-root ...]     # default: mc-1r1/shared, mc-1r1/xtask
    python3 tools/mod_decl_lint.py test                 # self-test

Rule: for each `src/**/*.rs` file `dir/name.rs` (name not lib/main/mod/build),
some ancestor `dir/mod.rs` (walking up, stopping at src/lib.rs / src/main.rs)
must contain a `mod name;` declaration (any visibility). Nested directory
modules (`dir/name/mod.rs`) are declared by `dir/mod.rs` as `mod name;`.
"""
from __future__ import annotations
import re
import sys
from pathlib import Path

DECL = re.compile(r"^\s*(?:pub(\([A-Za-z_]+\))?(\s+))*mod\s+(\w+)\s*;", re.MULTILINE)


def check_crate(crate: Path) -> list[str]:
    src = crate / "src"
    if not src.is_dir():
        return []
    problems: list[str] = []
    roots = [p for p in (src / "lib.rs", src / "main.rs") if p.is_file()]
    if not roots:
        return [f"{crate}: no src/lib.rs or src/main.rs (cannot resolve module tree)"]
    declared: set[Path] = set()

    def scan(f: Path) -> None:
        text = f.read_text(encoding="utf-8")
        base = f.parent
        for m in DECL.finditer(text):
            name = m.group(3)
            # Resolution: f = .../mod.rs -> sibling name.rs; f = .../lib.rs -> src/name.rs
            anchor = f.parent if f.name == "mod.rs" else f.parent
            cand = [anchor / f"{name}.rs", anchor / name / "mod.rs"]
            for c in cand:
                if c.is_file():
                    declared.add(c.resolve())
                    scan(c)

    for r in roots:
        declared.add(r.resolve())
        scan(r)

    for f in sorted(src.rglob("*.rs")):
        if f.name == "build.rs":
            continue
        if f.resolve() not in declared:
            problems.append(f"{f.relative_to(crate.parent)}: never declared by any `mod` (dead file, never compiled)")
    return problems


def self_test(tmp: Path) -> list[str]:
    notes: list[str] = []
    ok = tmp / "okcrate"
    (ok / "src" / "mmio").mkdir(parents=True)
    (ok / "src" / "lib.rs").write_text("pub mod mmio;\n")
    (ok / "src" / "mmio" / "mod.rs").write_text("pub mod thing;\n")
    (ok / "src" / "mmio" / "thing.rs").write_text("")
    if check_crate(ok):
        notes.append("FAIL: clean crate reported problems")
    bad = tmp / "badcrate"
    (bad / "src" / "mmio").mkdir(parents=True)
    (bad / "src" / "lib.rs").write_text("pub mod mmio;\n")
    (bad / "src" / "mmio" / "mod.rs").write_text("")
    (bad / "src" / "mmio" / "ghost.rs").write_text("")
    got = check_crate(bad)
    if not any("ghost.rs" in g for g in got):
        notes.append(f"FAIL: undeclared file not caught: {got}")
    return notes


def main() -> int:
    args = sys.argv[1:]
    if args and args[0] == "test":
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            notes = self_test(Path(d))
        print("MOD-DECL SELF-TEST:", "PASS" if not notes else "FAIL " + "; ".join(notes))
        return 0 if not notes else 1
    crates = [Path(a) for a in args] or [Path("mc-1r1/shared"), Path("mc-1r1/xtask")]
    problems: list[str] = []
    for c in crates:
        if c.is_dir():
            problems.extend(check_crate(c))
        else:
            problems.append(f"{c}: crate root missing")
    if problems:
        print("MOD-DECL LINT FAIL")
        for p in problems:
            print("  " + p)
        return 1
    print("MOD-DECL LINT PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
