# NEXT-OP-8 — Iteration-11 plan (seeded by P6-Q5, mc-1r1 `8883825`+ / reveng isa_sha `ae1bcc64813040bf`)

Scoreboard at handoff: raw 4,671 | roundtrip 1561/1561 | quarantined 54 |
exact 238,598 / measured 64,770 / inferred 6,656 | promote-gate PASS
(0 partition violations). P6-Q5 benched 1,272 rows, 0 crashes, journal → 7,566.

## Track 1 — D>=8 dest-law grid with CLEAN staging (the un-quarantine path)
P6-Q5 G-VIS proved D>=8 alias writes are visible at the read-back cell
r(D-8) (76/96 rows). G-LAW failed: the value law is unestablished (eqP 3/96)
because the c2r constructed carrier is staging-contaminated (control 4/72,
macp10-recorded) — NOT a law refutation.
- Build the value grid on NO-LD constructions only (pure mac templates,
  co-units = scratch stores, no `ld` co-unit: the contamination law says
  `ld` reads live cell state; the F1 base rows show clean templates pass
  6/6 exact).
- Grid: carrier families with D-nibble sweep d in {0..15}, 12 seeds x 2
  stages, pred = the D<8 law value P (alias law) and P/2 (*_1 halving) as a
  dual-tier `blend` pred; gate G-LAW2: >= 20/24 rows per (family, d) hit one
  tier exactly, control d<8 >= 20/24 exact (the control gate was the q5
  failure mode: require an UNcontaminated control first).
- Per family x d-tier pass -> proposal: un-quarantine that family's D>=8
  variant with the measured dest law; partition + promote-gate must stay 0.
- Cap: 2 grids/family, 12 families max (the 36 mac + 15 alu_b D>=8 twins).

## Track 2 — wc1 pair certification extension + the unlisted-class promotion law
P6-Q5 certified mac_p1wc1 at (0x2c0,11) and (0x558,12) (24/24 + 24/24).
(0x2c0) is UNLISTED: adding a class entry re-splits the program-walk
segmentation (3,269 partition moves) — a structural blocker, recorded.
- Design the layout-scoped admission: a class entry whose layout admits
  EXACTLY the certified body_len (prefix-exact layout, no immediate-tail
  widening), verified by partition full = 0 violations on the trial patch
  (offline, no bench).
- Extend certification to the remaining wc1 pairs (0x90,5), (0x140,7),
  (0x2a0,9) (det 22/24 = ld-staging: use no-ld template variants), then
  promote per (class, len) with named evidence.
- Same pattern seeds the (0x90,4) c1 candidate hit (rD = rX*imm + rW):
  scan c1's 3 pairs with the candidate law (benchable, 36 rows x 2).

## Track 3 — the c3r accumulator-sign fork (0x128,11)
obs = -D + X*Y + K*C at a c3r class (law says +D). 24/24 rows moved
together: a REAL pair-level law, not noise.
- Grid: c3r pairs x {+D, -D} dual-tier pred (blend), 12 seeds x 2 stages.
  If (0x128,11) is -D-exact and (0x158,10) is +D-exact, the family boundary
  is per-class: promote per-pair laws (evidence tags), consider a variant
  split in isa.json (codec ordering) ONLY with a 0-violation partition proof.
- Cap 2 grids.

## Track 4 — declared forks (priority order)
1. wp2c0y law rebuild: candidate (Y - r3) REFUTED at the top 3 pairs
   (0-2/24). New grid: 2 stages x 12 seeds with plane-cell preload
   (r3 = 1.0 probe, like the wp2c3r plane grid) — 48 ref-store rows +
   offline atom fit over ALL ref rows (macp10b 48 + q5 144).
2. c2r (0x270,12) LSB tier: 13 exact + 11 rows at 1-10 LSB on canonical
   renders — the macp10 leak signature scales with C; grid with C fixed at
   1.25 and Y swept (12 seeds): if LSB tracks C*Y (not Y), the law is the
   24-bit-truncated-imm model (documented): fit offline from the rows.
3. The 16 trailing-C measured classes: OUT OF SCOPE (unchanged law).
4. F1 follow-up: the wc1 staging divergence is word-specific (base 6/6
   exact): re-run the exact macp10 g2/y diverging words (journal
   `macp10b/mac_p1wc1/g2/y/*`) as-is, 6 seeds x 5 inert co-unit variants.

## Protocol reminders (do not regress)
- Determinism repeats mandatory on ld-carrying constructions; ALL-ONES
  recorded never gated; pre-registration = the generator docstring +
  `run_window.py prepare` prereg sha; gates need explicit control rows.
- status_by_length promotes (class,len) PAIRS ONLY; class floors never lift
  from probe evidence (promote_gate enforces 0 partition violations);
  unlisted classes need the Track-2 layout-scoped design BEFORE any entry.
- Ground-truth consumers run quarantine="off" + NSAMPLES=64.
- Import from tools/probe_lib (raw_encode, decode_raw_imm, extract_slot_imms,
  seeds, check_unique_ids); windows via tools/run_window.py prepare/execute.
- The cond harvest mask is bits 15-14 ONLY (cc = bits 13-9): never widen
  it to 15-12; jmp bits 15-12 are free (tag 11-4, slot 3-0).
- D>=8 alias text is r(D&7) with bit 15 via `.free`; decodes carrying a
  harvest bit floor at `inferred` (disasm._status) — never present them
  as measured.
