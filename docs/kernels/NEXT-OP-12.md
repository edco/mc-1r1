# NEXT-OP-12 — iteration 15 seed (post P8-KC2, CLOSURE REPORT DELIVERED)

Anchors: mc-1r1 HEAD (post P8-KC2), roland-plugout-reveng HEAD 447ac76,
isa_sha a624f33b5c42d382 (unchanged all of iteration 14), journal 10,284
rows, quarantine 40, lattice 86 survivors (5 locked / 4 open,
joint_iter10), **1,567 / 1,567 loader segments replay bit-exact
(0 structural rejects, 0 divergent cells, 93 families)**.

## Closure state

The closure report is delivered (docs/kernels/CLOSURE-REPORT.md) and
the machine case is p8_kc2_verdict.json. Adequacy, precisely stated:
model+toolchain reproduce the device-verified C core cell-for-cell over
the FULL replayable corpus (goldens derive from the same core;
model-vs-core consistency, corpus-frequency weighted) — NOT "semantics
fully known". **The manager rules on closure; iteration 15 is
manager-directed, not self-seeded.** What follows is the carried
residue, probeability-classified, in the priority the closure report
establishes.

## Carried residue (the only substantive work left, all gated)

1. **Structural stub-sequence golden format** (offline, zero bench):
   the 7 ex-structural segs replay as dispatched stubs (13 green ports;
   tests `golden_segNNNN(_sK)`). The census counts a seg replayable on
   ANY green stub. A stub-sequence golden (init-run the housekeeping
   stubs, run the audio stub per sample) would certify the concatenated
   semantics per the dispatch law. 3 stub cores (seg4/28/42 stub 0,
   clearers, imm 768.0/640.0 beyond the RAW grid) stay RECORDED: the
   model interpreter cannot represent RAW-saturating imms — closing
   them means a RAW-clamp arm in the transcription layer (grammar work,
   promote-gate + golden A/B apply).
2. **Lattice 4 open axes** (accumulator, adder_bypass_single_product,
   round_flag_scope, unrounded_mode) at 86 survivors: machine-closed at
   the construction tier (P8-LT1: every solver menu item UNBUILDABLE/
   SKIPPED with recorded reasons). Cuts need a construction domain
   whose staged-I site is live on a NON-ROUNDED template (the tie
   probe point: r5=-1.0, C=+1.0, rH=-2^-29, Y=0.0, pred buckets
   0xB0000000 (83) / 0xB0000001 (3) = the unrounded_mode split).
   Builder route: extend the construction tier with a synthesized
   mac_p1p2wp2c3 program (isa.synthesize_class path, zero-corpus
   co-units, macnull pattern) whose I field is stageable — offline
   construction work FIRST (check_point + staged_ok +
   rendered==requested at generation), then a fresh pre-registered
   lattice window under the standing bench-scope rule (lattice track
   only; mac law grids FROZEN; value-level G-DET; NO-ld 0/24 +
   ld-carrier 19/888 budget).
3. **Quarantine 40**: class (a) 2 word-identity (permanently blocked,
   record-only); class (c) 38 needs-bench — the 36 mac dest-alias twins
   are FROZEN (unfreeze requires a replay divergence implicating the
   family: the census is 0, so the freeze stands); nop3/tnop template
   extensions are probeable and are NOT mac law grids (bench-scope:
   manager call at closure).
4. **wc1 (0x2a0,9) value-level cert**: RECORD-ONLY; shipping requires a
   fresh pre-registered cert window (manager ruling 2026-12-14).
5. **16 trailing-C classes**: out of scope per the iteration-14 brief;
   unchanged.

## Protocol bindings (carried)

- Promote-gate before/after every isa.json touch; partition full 0
  violations; violation -> revert, record, stop.
- Golden protocol at 64 samples with A/B attribution for any grammar
  change (P8-KC2 precedent: NEW-segment goldens = new coverage,
  existing goldens byte-identical, full replay suite green).
- Evidence in isa.json variant `evidence` arrays ONLY; no `$`-prefixed
  keys; no MANAGER-LOG appends by the worker; commit reveng FIRST,
  then mc-1r1.
- probe_lib helpers only; ALL-ONES recorded, never gated; teeth
  assertions at generation; citation self-check on every verdict
  (phantom number = generator failure).
- Append-only docs; verdict JSON -> render_window_docs.py.
- Value-level G-DET PRIMARY, never retroactive.

## Stop conditions

- Any promote-gate violation -> revert, record, stop.
- Closure is the manager's ruling on the delivered case; a self-seeded
  iteration 15 that finds no probeable residue in items 1-3 (per the
  classes above) is itself the closure signal.
