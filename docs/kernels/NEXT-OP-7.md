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

- **Silicon note (2026-12-14):** `0x00a8` (`tnop`) in a later `T` slot
  suppresses earlier `T` slots on silicon (`0x6f0` `BTTTT` + 109 multi-`T`
  pairs); use `0xffe0` (`st r7` to a scratch filler cell) rather than `0x00a8`
  when filling unused `T` slots in multi-transfer probes.
- prepare (commit prereg) -> execute; determinism repeat per probe row;
ALL-ONES recorded never gated; per checkpoint: promote-gate (0
violations), refresh-census, lint, test, validate_journal, verdict
JSON + render_window_docs --apply, MANAGER-LOG, commit reveng then
mc-1r1. Never weaken gates; never promote inferred->measured without
per-(class, body_len) certification; do not touch the 16 trailing-C
measured classes.


---

## Results (2026-12-14) — P6-Q5

## Addendum 2026-12-14 (P6-Q5) — grammar harvest (D-nibble/branch masks, 356 lines raw->inferred) + D>=8 alias VISIBILITY + per-(class,body_len) mac certification: 2 wc1 pairs PASS, c1 candidate law hits at (0x90,4)

- mac_p1wc1 rD <- rX*Y + imm16*Z: certified at pairs (0x2c0,11) and (0x558,12) (24/24 exact, repeats 24/24)
- mac_p1p2c1 candidate rD <- rX*imm16 + rW: 24/24 exact at (0x90,4) (repeat 23/24 blocks certification), 0/24 at (0x40,3) - layout-dependent
- D>=8 harvest decodes alias to r(D&7) text; writes ARE visible at the alias cell; the written VALUE law is unestablished (quarantine retained)
- cond short-form harvest mask = bits 15-14 (bits 13-12 are the top of the cc operand, bits 8-0 = neg/skip fields); jmp harvest = bits 15-12 (tag = bits 11-4, slot = bits 3-0)
- **G-VIS (PASS [PASS - D>=8 writes are protocol-VISIBLE at the alias cell; the q4r 'invisible' reading is a postamble artifact (audit confirmed)]):** 76/96 visible (d15 24/24, d14 22/24, d9 22/24, d8 8/24)
- **G-LAW (FAIL [RECORDED - dest law for D>=8 NOT established (neither P nor P/2); the 52 quarantined D>=8 twins keep dest-law authority; harvest stays decode-surface (inferred floor)]):** eqP 3/96, eqP/2 0/96; control d<8 hits 4/72 (the c2r constructed template is staging-contaminated, macp10-recorded)
- **G-PAIR12 (FAIL [RECORDED - grid design flaw (vacuous toggles); pair law at (0x3b0,6) protocol-unreachable in this shape; grammar correction: cond harvest mask = bits 15-14 (cc = bits 13-9 protected by the decode)]):** 8/12 EQ - the canonical cond word (0x00D0) has high nibble 0: the clears were identity toggles; dest rides a live-cell ld (contamination noise)
- **G-PAIRCC (FAIL [RECORDED - dest insensitive on this line: no teeth, no certification]):** 5/24 differ
- **G-FIT/T3 (PASS [2 pairs certified (mac_p1wc1); forks recorded]):** PASS: mac_p1wc1 (0x2c0,11) 24/24 + 24/24, (0x558,12) 24/24 + 24/24; mac_p1p2c1 candidate rD=rX*imm+rW 24/24 at (0x90,4) but det 23/24; c2r (0x270,12) 13/24 (1-10 LSB tier on canonical renders = fork); c3r (0x128,11) accumulator NEGATED (wp2-shape signature at a c3r pair); c1 (0x40,3) 0/24 candidate refuted; wp2c0y 3 pairs ref-stored, candidate Y-r3 REFUTED (0-2/24)
- **F1-wc1-staging (PASS [RECORDED - staging contamination is word-specific, not template-generic]):** a_base 6/6 EXACT + 6/6 EQ (macp10 g2/y divergence did NOT reproduce on the canonical template); selector+1 0/6 (rendering artifact)
- **promote-gate (PASS [PASS]):** PASS in 23.7s at isa_sha ae1bcc64813040bf; harvest 356 lines raw->inferred, 0 measured lifts
