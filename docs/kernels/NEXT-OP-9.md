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
