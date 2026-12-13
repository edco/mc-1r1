# NEXT-OP-7 — Iteration-10 plan (seeded 2026-12-14, after iteration-9 Track 4)

Anchors: mc-1r1 HEAD (this commit), roland-plugout-reveng isa_sha
`59cfd4dcc95172e0`. Scoreboard: exact 238,448 | measured 64,686 |
inferred 6,656 | raw 4,902 | quarantined 54.

## Track 1 — Grammar harvest of the register-out-of-range raw bucket (~456 lines) + `D >= 8` check

**Manager audit correction (2026-12-14):** P6-Q4R's `read_off = 0x18` probe ran `LEGACY_POSTAMBLE` (`shared/src/dspprobe.rs:129-135`), which only stores `r0..r7` to `0x10..0x17` and reads unpopulated scratch RAM `0x18..0x1f`. Do **not** treat `D >= 8` as proven invisible from `read_off = 0x18`; verify `D >= 8` visibility only via explicit `st` or visible `r(D - 8)` reads before writing off the 52 `D >= 8` quarantined variants.

1. `isa.json`: mask the unit-word D nibble (bits 15-12) in the class
   patterns that carry it (B-class 0x050-family units, M-class MAC
   units, T transfer units) so D>=8 words decode as the family
   mnemonic with the alias dest text. Roundtrip-census gain:
   causes `register-out-of-range r8..r15` = 456 lines (114+87+76+69
   +55+38+17).
2. Status: `status_by_length` per (class, body_len) ONLY where the
   length constants are certified (0x3b0 grammar). Keep the 52 `D >= 8`
   quarantined variants quarantined until their `r(D - 8)` / explicit-`st`
   dest law is adjudicated (do not un-quarantine on decode surface alone).
3. Gates: promote_gate full, collisions, roundtrip census delta,
   partition 0 violations.

## Track 2 — cond/jmp high-bit harvest (~150+ word-diff lines)

P6-Q4H: short-form branch-unit bits 15-12 are dest-INERT on silicon
(24/24 + 8/9 pair rows; toggle words decode raw). Harvest:
1. Extend the short-form C/T header pattern masks to accept bits
   15-12 (evidence-tag: q4h pair law). Causes `word-diff slots [..]`
   = ~270 lines to triage.
2. Open: the 0x3b0/len6 `.free` bit-12 toggle test on a certified
   6-word-body cond program (the Track-1 lattice programs; the q4h
   shape was 2-4 word short-form).
3. Branch-first short programs are dest-transparent (exit-before-
   write): probes on them ride PAIR laws only — record in the probe
   discipline notes.

## Track 3 — per-(class, body_len) certification program (from Track 2, iteration 9)

Seed: 8 mac families at `inferred` (6,656 ops) need per-(class,
body_len) probe certification to reach `measured` (mac_p1p2c2r 3,656
ops, mac_p1wc1 850, mac_p1p2c3r 773, mac_p1p2wp2c0y 647,
mac_p1p2c1 450, ...). Protocol: per (class, body_len): 12 seeds
value-fit on the family law (c3r + wp2c1 laws CONFIRMED on silicon,
isa.json EVIDENCE status inferred); promote per length where fit is
clean; the 792-line partition law forbids class-level promotion.
Cap: 2 grids/family; diverge rows -> recorded forks.

## Track 4 — declared forks (take in priority order, cap per session)

1. `mac_p1wc1` staging contamination: 2 canonical-render rows MOVED
   between grids (non-deterministic co-unit staging): staging-control
   probe (rep x 5, vary inert co-units) to separate law-miss from
   contamination.
2. `mac_p1p2c1` law-shape refutation: 0/48 — re-derive the c1 term
   from the c3r/wp2c1 laws (hidden-plane hypothesis).
3. `mac_p1p2wp2c3r` plane atom: 48 ref-store rows, no law candidate.
4. `mac_p1p2wp2c0y` rebuild (construction refused: op1=7 modeY
   grammar): word-scan of the c0y plane.
5. `c2r` f32-grid-imm LSB tier (13 misses at 1-10 LSB above 64).
6. A-op unrounded-tie rows (10); lattice residual axes 32/2/2/2.

## Discipline (unchanged)

prepare (commit prereg) -> execute; determinism repeat per probe row;
ALL-ONES recorded never gated; per checkpoint: promote-gate (0
violations), refresh-census, lint, test, validate_journal, verdict
JSON + render_window_docs --apply, MANAGER-LOG, commit reveng then
mc-1r1. Never weaken gates; never promote inferred->measured without
per-(class, body_len) certification; do not touch the 16 trailing-C
measured classes.
