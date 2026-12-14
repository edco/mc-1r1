# NEXT-OP-9 — iteration 12 seed (post P6-Q6)

Anchors: mc-1r1 HEAD c7dc08f, roland-plugout-reveng HEAD 70c4fd1,
isa_sha 6c4fe0858693e49c, journal 8,820 rows. P6-Q6 closed: 1 lattice
cut (0x2c0,11 per-length cert), 0 rung promotions, 3 G-LAW2 PASS, 1 new
law (halved-write alias dest). Pivot condition NOT triggered (a cut
landed).

## Protocol notes (carried, with one PROPOSAL)

- Promote-gate before/after every isa.json touch; partition full must
  be 0 violations; never weaken promote_gate. Class/slot-array framing
  is closed (268/268 silicon-certified, ROM synthesis live). No
  MANAGER-LOG appends. Evidence in variant `evidence` arrays.
- PROPOSAL (needs manager sign-off before use as a gate): determinism
  gates move to PRIMARY-CELL equality (value-level). Q6 evidence:
  130/460 repeats differ ONLY in the register-pair extension cell
  (subnormal bus noise); primary cell was deterministic in every mac
  pair (c2r 72/72, c1-cert 24/24). Keep pair-identical as a strict
  side-view. Until sign-off, report BOTH (as gen_probe_q6 does).
- NO-ld staging remains the clean path for grids; ld-forced pairs
  ((0x2c0,11),(0x558,12),(0x128,11),(0x270,12)) carry mandatory repeats.
- Grids must not toggle zero-inert bits; teeth assertions at generation.
- Cond harvest mask bits 15-14 only; D>=8 alias floors at inferred.

## Track 1 — dest-law lattice: halved-write alias dest (the Q6 discovery)

Q6: at wc1 (0x2a0,9) NO-ld, alias dest nibbles (d9,d13,d14,d15) write
P/2; plain nibbles write P; r0 dests off-law. Grid the alias tier on
the remaining carriers (construction-first, zero bench):
1. (0x90,4) c1-cand: alias INERT (0 moved) — plain-only word; record.
2. (0x270,12) c2r (ld-forced): d ∈ {9,13,14,15} × 12 seeds, dual-tier
   {P, P/2}: does halving ride the LSB tier (halve the LSB-tiered
   value, or the raw P)?
3. (0x2a0,9) wc1 stage-b: halving on the ALIAS cell with X-override
   (XPROBE) to pin WHICH input halves (whole result vs per-product).
4. (0x128,11) c3r alias d9: halving vs LSB-tier interaction.
Gate G-ALIAS2: per carrier, alias tier hits ONE tier >=20/24; explicit
plain-dest control >=20/24. Budget ~384 rows (no repeats on NO-ld).

## Track 2 — certification closure (the two Q6 near-misses)

1. (0x90,4) c1 rD=rX*imm+rW: 24/24 law + 24/24 VALUE repeats (pair
   23/24). Re-run 24 rows + 48 repeats; certify under value-level
   determinism ONLY if the protocol proposal is approved; else record
   as value-certified, pair-open.
2. (0x2a0,9) wc1 NO-ld 22/24: isolate the 2 staging rows (seed8/g1,
   seed4/f): dump full 8-cell out, diff against clean seeds — identify
   the contaminated cell; if a plane cell collides with a co-slot,
   re-space the preload map and rerun 24+48.
Budget ~216 rows.

## Track 3 — c2r LSB law: pin the offset law

Q6 fit: offset = obs − P grows with Y (median 0 at Y=0 within ±1 ULP;
−3.2e-6 at Y=3). Pre-register the hypothesis family, then adjudicate:
  H1 offset = −lsb_step(P) * (Y − 1)   (accumulator keeps lsb(Y) copies)
  H2 offset = −lsb_step(P) * floor(Y)  (integer accumulation count)
  H3 offset = −lsb_step(C*Y) * k
Grid: (0x270,12), C=1.25 fixed, Y ∈ {0,1,2,3,5,7} × P-exponent tier
(X ∈ {1.0, 2^-5, 2^5}) → lsb_step(P) separated from Y: 108 value rows
+ 2×108 repeats (ld-forced). Gate G-LSB2: one hypothesis explains
>=100/108 exactly.

## Track 4 — c3r + wp2c0y law shape

1. c3r (0x128,11): LSB-tier with P-exponent sweep (same hypothesis
   family as Track 3): 54 value rows + repeats. Sign fork CLOSED (do
   not re-open: Q6 23/24 out-of-tier).
2. wp2c0y: fit dest = f(Y, r3) on the ref-store pairs: plane cell r3 ∈
   {1.0, 0.0, 0.5} × Y ∈ {0, 1.25, 2.5} at (0x88,6),(0xa0,5),(0x118,9)
   NO-ld: 54 rows, no repeats EXCEPT (0x118,9) g1 (2 true value-NEQ
   repeats in Q6): that pair carries 2× repeats per row.
Budget ~378 rows.

## Track 5 — F1 tail: macp10 diverging word

a_base hit 5/6: identify the diverging seed (obs list in verdict
f1.a_base.dests vs macp10b law replay), one-sentence ruling: seed-
specific staging or law exception. Zero-grid: offline only.

## Gate table (pre-registered)

| gate | rows | bar | control |
|---|---|---|---|
| G-ALIAS2 (4 carriers) | 384 | >=20/24 one tier per alias point + plain control | yes |
| G-CERT (2 pairs) | 216 | 24/24 law + 24/24 determinism (level per protocol ruling) | n/a |
| G-LSB2 | 108 | one hypothesis >=100/108 | y0 tier |
| G-LSB3 (c3r) | 54 | one hypothesis >=50/54 | y0 tier |
| G-FIT3 (wp2c0y f(Y,r3)) | 54 | one closed form >=48/54 | r3=0 tier |
| G-DET (all repeats) | — | PRIMARY-CELL equal (strict pair view recorded) | n/a |

Budget: ~1,032 rows (+ ~624 repeats ≈ 1,656 total). Cap: 2 grids per
family. Window runner: prepare → commit pre-registration → execute.

## Stop conditions

- Q7 closes with 0 promotions AND 0 lattice cuts → PIVOT to the
  operator (kernel compile path) per MANAGER-LOG; mac-family probes
  freeze at the recorded evidence.
- Any promote-gate violation → revert the isa.json change, record, stop.

## Dated corrections + manager rulings (2026-12-14 audit of P6-Q6) — READ FIRST

1. **Item 0 (offline, before any bench):** fix the report layer. `gen_probe_q6.py --report`
   overstates: wc1 G-LAW2 must adjudicate EVERY d>=8 point as pre-registered (d8 = 0/24
   -> FAIL); t4b value-level must reproduce 71/72 from the journal (base-row comparison:
   every repeat vs its value row — never rep-chain, never store-key overwrite by repeats);
   evidence strings in ISA-GAPS/SURVEY/isa.json tags must cite ONLY points present in the
   machine-computed verdict tables (the d13 phantom came from prose, not tables — add a
   self-check that every `dNN`/`N/M` token in a disposition exists in the computed dict).
2. **Benched alias nibbles at (0x2a0,9) = d9, d14, d15** (no d13 anywhere). Track 1:
   pre-register d13 explicitly if the grid needs it; carry the d14 sentinel caveat
   (halving claim at d14 rides unmoved dests).
3. **Value-level G-DET proposal: APPROVED PROSPECTIVELY** (base-row semantics, pair view
   recorded, every value-NEQ attributed, NEVER retroactive: (0x90,4) stays pair-open,
   q5 certs unchanged). Premise corrected: 258 q6 repeats, 5 ext-only, 7 value diverges;
   c2r 71/72; wc1 cert pair value-level 22/24.
4. **Stagnation trigger is ACTIVE (3 windows, 0 rung promotions + 0 lattice cuts; the
   (0x2c0,11) cert is a grammar admission, not a lattice cut).** Q7 = NEXT-OP-9 is the
   LAST mac-family window under its own stop condition: Q7 closing with 0 promotions
   AND 0 lattice cuts => PIVOT to the kernel-compile path, mac probes freeze.
5. **Track 0 (mandatory, licenses already earned):** ship the **alu_b D>=8 un-quarantine
   proposal** — G-LAW2 alu PASS (shl1/shr1/shrn1, alias 24/24 + controls >=23/24 +
   sentinels 12/12, NO-ld) pre-registered exactly this license on 2026-12-14. Quarantine
   53 -> 40 (post-ldb5ds) with the measured dest law (alias tier d=8 geometry per the q6 geometry
   finding); partition full + promote_gate must stay 0; golden zero-diff at 64 samples.
6. Evidence goes in variant `evidence` arrays ONLY — no `$`-prefixed ad-hoc keys
   (0x558 q5, 0x2C0 q6: second offense; prefer the pattern in the P6-Q6 CORRECTION entry).


---

## Results (2026-12-14) — P6-Q7

## Addendum 2026-12-14 (P6-Q7) — G-ALIAS2 carriers, cert closure, LSB hypothesis grids, wp2c0y f(Y,r3)

- halved-write alias dest at (0x2a0,9): alias d9 and d15 write P/2 of the whole result (24/24 each, both imm stages, XPROBE-pinned); plain dests write P (24/24, 24/24)
- c2r (0x270,12): no clean tier - alias d9 top tier 13/24, controls d1 13/24, d7 0/24; dests move (sentinels 12/12) but values are off-manifold
- c3r (0x128,11): every tier count 0 on 24 rows/point - law value unresolved (LSB layer), alias question blocked
- (0x90,4) c1: law rX*imm + rW bit-exact 24/24 at value level; base-row value determinism 22/24 - certification stays PROPOSED (pair-open)
- (0x2a0,9) wc1 isolation: law 24/24 and value determinism 24/24 on full 8-cell dumps; repeat-NEQ cells span 7 of 8 cells - GLOBAL preload-map collision, q6 value-NEQ rows did not reproduce, the 0.5-pin re-spacing is worse (22/24 determinism)
- LSB-offset hypotheses (H1/H2/H3): c2r best 25 of 108, c3r 0 hits - family exhausted, LSB-offset law unresolved
- wp2c0y f(Y,r3): best closed form 1 of 54 - dest off-manifold for all 5 pre-registered linear forms; family exhausted
- F1 tail (Track 5, one-sentence ruling): the diverging q6 anchor row (diverging base rows q6/f1/a_base/seed2, a_base 5/6) is staging nondeterminism on the diverging seed's repeats, NOT a law exception
- **G-ALIAS2 c2r (0x270,12) (FAIL [FAIL: the plain controls themselves miss the 20-of-24 bar (stage-mixed tier hits), so no alias tier story is licensed on c2r; dests move (sentinel evidence), the value law is off-manifold]):** alias d9 top tier 13/24, d14 1/24, d15 0/24; plain control d1 13/24, d7 0/24; sentinels moved 12/12
- **G-ALIAS2 wc1 XPROBE (0x2a0,9) (PASS [PASS: carrier gate licenses the halved-write alias dest law at (0x2a0,9) - recorded finding; the per-product halving tier is NOT needed (P/2 of the whole result hits); family promotion is a separate promote-gate protocol action]):** alias d9 24/24 and d15 24/24 at the P/2 tier; plain control d1 24/24 and d7 24/24 at P; sentinels moved 12/12; NO-ld staging
- **G-ALIAS2 c3r (0x128,11) (FAIL [FAIL: the f32-chain prediction P is off-tier on EVERY point (controls 0/24) - the c3r law value itself is unresolved (LSB-offset layer), so the alias tier question is blocked on c3r]):** alias d9 0/24, plain control d1 0/24, d7 0/24; sentinels moved 12/12
- **G-CERT-C1 (0x90,4) value-level (FAIL [FAIL as certification: 2 base rows value-NEQ under repeats (staging nondeterminism, cells distributed) - certification stays PROPOSED, pair-open, value level (never retroactive on the q6 run)]):** law 24/24; base-row value determinism 22/24 (pair view 22/24)
- **G-CERT-WC1 (0x2a0,9) re-spaced (FAIL [FAIL on the re-spaced set (the 0.5 pin made determinism worse). The contamination is GLOBAL: the per-cell census spans 7 of 8 register cells - no single-cell preload fix exists. The unpinned full-dump rerun reaches 24 law hits AND 24/24 value determinism: wc1 law + determinism certified at value level by the isolation rerun; q6 value-NEQ base rows did not reproduce]):** clobber-pinned rerun: law 24/24, value determinism 22/24; unpinned full-dump rerun: law 24/24, value determinism 24/24; repeat-NEQ cells span 7 cells
- **G-LSB2 c2r (0x270,12) (FAIL [FAIL: no hypothesis reaches the 100-of-108 bar (best 25 of 108); the LSB-offset law is unresolved and the f32-chain baseline is itself off-tier on most rows (see G-ALIAS2 c2r) - the hypothesis family is exhausted]):** H1 17/108, H2 17/108, H3 25/108; value determinism 103/108
- **G-LSB3 c3r (0x128,11) (FAIL [FAIL: 0 hits on every hypothesis - the baseline P is off on every row (the c3r law-value block recorded at G-ALIAS2 c3r); grid not discriminating, no re-run without a law-value fix]):** H1 0/54, H2 0/54, H3 0/54; value determinism 52/54
- **G-FIT3 wp2c0y f(Y,r3) (FAIL [FAIL: no pre-registered closed form explains wp2c0y (best 1 of 54 - coincidence level); the dest is off-manifold for linear f(Y,r3); the 5-form family is exhausted]):** F1_Y-r3 1/54; F2_Y 0/54; F3_Y+r3 0/54; F4_-r3 1/54; F5_Y-r3C 0/54
- **G-DET (all window repeats) (PASS [value-level base-row semantics PRIMARY (manager ruling, prospective); pair-identical recorded side-by-side; every value-NEQ row attributed in the verdict tables]):** 888 repeat rows: 605/888 word-identical, 264/888 cell-NEQ window-equal, 19/888 value-NEQ (19 base rows, all attributed)
- **Track 0 alu_b D>=8 un-quarantine (pre-window) (PASS [SHIPPED: first promotion of this loop generation (isa_sha 6c4fe0858693e49c -> a624f33b5c42d382)]):** 13 twins un-quarantined at inferred; quarantine 53 now 40; promote-gate 0 partition violations; golden A/B 136 segments grammar-changed, regenerated; replay suite green
- **Stagnation trigger (NEXT-OP-9 ratified) (FAIL [TRIGGER FIRES: Q7 closes with 0 promotions and 0 cuts (the Track 0 promotion is pre-window and isa-layer) - PIVOT to the kernel-compile path, mac-family probes freeze at recorded evidence]):** 0 rung promotions in-window, 0 lattice axis cuts
