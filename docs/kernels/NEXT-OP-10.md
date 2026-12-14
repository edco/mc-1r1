# NEXT-OP-10 — iteration 13 seed (post P6-Q7, PIVOT iteration)

Anchors: mc-1r1 HEAD bb8a81d (P6-Q7 pre-reg; Q7 closes on top of it),
roland-plugout-reveng HEAD 447ac76, isa_sha a624f33b5c42d382, journal
10,284 rows, quarantine 40, lattice 86 survivors (5 locked / 4 open).

P6-Q7 closed 0 in-window rung promotions AND 0 lattice axis cuts. The
NEXT-OP-9 stagnation trigger FIRES (ratified): the mac-family probe
path FREEZES at recorded evidence; the loop PIVOTS to the
kernel-compile path. The one promotion of this generation (Track 0,
13 alu_b D>=8 twins, quarantine 53 -> 40) is pre-window isa-layer work
and does not cancel the trigger.

## Q7 machine record (docs/kernels/p6_q7_verdict.json — cite, do not re-derive)

- G-ALIAS2: wc1 (0x2a0,9) PASS (d9 24/24, d15 24/24 at P/2; controls
  24/24 at P; sentinels 12/12; NO-ld). c2r FAIL (d9 13/24, d14 1/24,
  d15 0/24; controls 13/24 and 0/24). c3r FAIL (all 0/24 — law-value
  block). The halved-write alias dest is carrier-specific to
  (0x2a0,9): recorded, NOT promoted (promotion = promote-gate protocol,
  separate).
- G-CERT-C1 (0x90,4): law 24/24, value determinism 22/24 -> stays
  PROPOSED, pair-open.
- G-CERT-WC1: re-spaced 22/24 (pin made it worse); unpinned full-dump
  rerun 24/24 law + 24/24 determinism -> wc1 certified at value level;
  repeat-NEQ cells span 7 of 8 register cells: GLOBAL preload-map
  collision, not single-cell contamination.
- G-LSB2 (c2r, 108 rows): H1 17, H2 17, H3 25 — family exhausted.
  G-LSB3 (c3r, 54 rows): 0/0/0 — law-value block. G-FIT3 (wp2c0y,
  54 rows): best form 1/54 — all 5 linear forms exhausted.
- G-DET: 888 repeats: 605 word-identical, 264 cell-NEQ window-equal,
  19 value-NEQ, all attributed (staging nondeterminism, ld carriers).
- Track 5 ruling: q6 f1 diverging seed2 = staging nondeterminism, not
  a law exception (a_base 5/6 stands).

## What the freeze means

mac-family law grids (LSB offsets, alias tiers, closed-form fits) are
frozen at the recorded evidence in ISA-GAPS.md. NO new mac grid probes.
Bench access stays open ONLY for: (a) kernel-validation replays,
(b) determinism calibration (repeats on existing constructions, no new
law grids). Class-layout re-verification, the 16 trailing-C classes,
gate weakening: remain out of scope.

## Iteration 13 tracks

0. Anchors + promote-gate on the current tree; refresh-census at
   a624f33b5c42d382; journal validation. (Mechanical.)
1. KERNEL-COMPILE PATH (main track, offline-first): using the model
   ISA + disasm + the golden replay rig, pick the top-coverage segments
   from kernel_stats.json (n_segments 1,567) and build a
   compile->replay loop: synthesize a small kernel with the toolchain
   path in roland-plugout-reveng, run it through the emulator/golden
   pipeline, diff modeled vs replayed cell traces. Deliverable: a
   per-opcode mismatch census — the law-gap list ranked by segment
   coverage. This converts "what is unknown" from probe hypotheses
   into replay-visible divergences with corpus frequency weights.
2. QUARANTINE TRIAGE 40 -> ?. Classify the 40 remaining quarantined
   entries by probeability: (a) word-identity collisions (frexp1/absxi
   class — permanently blocked without a disambiguation protocol),
   (b) family-INDEPENDENT dest-geometry evidence available (Track-0
   pattern: un-quarantine at INFERRED, promote-gate PASS, golden
   regen), (c) needs bench (freeze: NOT benched this iteration —
   mac freeze does not cover non-mac families, but rationing says
   offline triage first). Ship (b) only with the full Track-0 protocol
   (promote-gate 0 violations, golden A/B, replay suite green).
3. LATTICE (offline): re-run tools/joint_bridge.py over the journal
   (Q7 rows are law-layer, expected 0 new eliminations — confirm the
   86-survivor state is stable under the added data) and record the
   joint-iter sweep in the verdict. Bench-free cuts from replay
   vectors (Track 1) count as lattice cuts.
4. DETERMINISM CALIBRATION (bench, repeats only): the 19/888 value-NEQ
   rate on ld carriers is the staging noise floor. Measure it once
   more on the (0x270,12) NO-ld construction tier if one exists;
   otherwise record the floor from Q7 tables (no bench). Goal: a
   defensible per-construction determinism budget for future certs.
5. REPORT: structured p8_kc1_verdict.json (or window tag of the
   manager's choosing) with every pre-registered point adjudicated,
   machine-computed numbers only, evidence self-check pattern reused
   (gen_probe_q7.evidence_selfcheck_q7). render_window_docs.py
   append-only. Seed NEXT-OP-11.md.

## Protocol bindings (carried)

- Promote-gate before/after every isa.json touch; partition full 0
  violations; never weaken promote_gate. Violation -> revert, record,
  stop.
- Golden protocol: NSAMPLES=64 regen + A/B attribution (baseline vs
  promoted table) + regenerate only grammar-changed segments + full
  replay suite (make test) green.
- Evidence in isa.json variant `evidence` arrays ONLY; no
  `$`-prefixed keys; no MANAGER-LOG appends.
- Commit order: roland-plugout-reveng FIRST, then mc-1r1.
- Value-level G-DET is PRIMARY (base-row semantics); pair view
  recorded; never retroactive.
- Import from tools/probe_lib; run_window.py prepare -> commit
  prereg -> execute; determinism repeats on every ld-carrying
  construction.

## Stop conditions (carried + new)

- Any promote-gate violation -> revert, record, stop.
- NEW: if the kernel-compile loop (Track 1) shows zero modeled-vs-
  replay divergences above the staging noise floor on the top-coverage
  segments, the ISA model is corpus-adequate: the loop's remaining
  value is quarantine class-(b) promotion + lattice closure; propose
  the closure report to the manager.
- If Track 1 divergences EXCEED the floor, they define the next probe
  targets — propose unfreezing ONLY those mac families with a
  manager ruling (the freeze is not permanent; it is the default).


---

## Results (2026-12-14) — P8-KC1

## Addendum 2026-12-14 (P8-KC1) — kernel-compile pivot: compile/replay/diff divergence census, quarantine probeability triage, lattice stability, determinism floor

- kernel-compile census: 1560 of 1567 loader segments replay bit-exact on the device-verified C core (NSAMPLES=64); modeled-vs-replayed divergent cells = 0 of 1560 replayable segments (top-coverage included)
- the 7 non-replayable segments are 0x001F-barrier housekeeping stubs the vendor C core structurally rejects (length-0 header / undecodable insn); they are NOT opcode law gaps and carry 0 replay divergences
- the top-coverage inferred-floor mac families (mac_p1p2c2r, mac_p1wc1, mac_p1p2wp2c0y, mac_p1p2c3r, shl1) replay-VALIDATE on their carried segments: the model law reproduces the device-verified core cell-for-cell
- quarantine probeability: (a) word-identity collisions 2 of 40 (absxi, frexp1 - no clean probe form, recorded); (b) family-independent dest-geometry shippable 0 of 40 (the alu_b dest law was consumed by the P6-Q7 Track-0 promotion); (c) needs-bench 38 of 40 (36 mac dest-alias twins FROZEN + nop3/tnop template extensions)
- lattice stability: the joint bridge over the full journal (incl. Q7 law-layer rows) yields 86 of 1173744 profiles surviving, 5 of 9 axes locked, 0 new eliminations - the 86-survivor state is stable
- determinism floor (recorded, no bench): NO-ld tier (wc1 0x2a0,9) value-NEQ 0 of 24 (0.00%); ld-carrier tier value-NEQ 19 of 888, all attributed to staging nondeterminism
- **G-KC-REPLAY (closure criterion) (PASS [PASS: divergence census 0 is at/below the staging floor on every replayable segment incl. top-coverage -> the ISA model is corpus-adequate -> CLOSURE track (propose closure report)]):** 0 divergent cells over 1560 replayable segments (0.00%), floor 19 of 888 (ld) and 0 of 24 (NO-ld)
- **G-KC-STRUCT (structural attribution) (PASS [PASS: all 7 are 0x001F housekeeping stubs the vendor core structurally rejects; 0 opcode law gaps]):** 7 structural rejects (segs 1,2,3,4,25,28,42): length-0 header (0x001F walk) on 3, undecodable-insn on 4
- **G-QTRIAGE (quarantine probeability) (PASS [PASS: no class-(b) entry has family-independent dest-geometry (consumed by Track-0; mac geometry frozen) -> 0 promotions, 0 isa.json touches, quarantine unchanged at 40]):** (a) 2 of 40, (b) 0 of 40, (c) 38 of 40; promotions shipped 0; quarantine 40 -> 40
- **G-LATTICE-STABLE (PASS [PASS: joint_iter10 (394 vectors) reproduces the iter9 86-survivor / 5-locked / 4-open state; Q7 rows are law-layer (0 solver-visible eliminations)]):** 86 of 1173744 profiles survive; 5 of 9 axes locked; 0 new cuts
- **G-DET-FLOOR (recorded, no bench) (PASS [PASS: floor recorded, NO bench run (wc1 value-level cert shipped = fresh pre-registered cert window, manager ruling 2026-12-14; not this window)]):** NO-ld 0 of 24 value-NEQ (0.00%); ld-carrier 19 of 888 value-NEQ, all attributed
- **G-PROMOTE-GATE (no isa touch) (PASS [PASS: zero isa.json touches (no class-(b) promotion) -> isa_sha before == after = a624f33b5c42d382]):** promote-gate PASS 0 violations; isa_sha unchanged a624f33b5c42d382
- **Stagnation-trigger / trajectory (NEXT-OP-10 ratified) (PASS [CLOSURE TRACK: divergence census 0 <= floor -> the ISA model is corpus-adequate on the replayable corpus; remaining value = class-(b) promotions (0 available) + lattice closure (86 survivors, 4 open axes); mac-freeze unfreeze NOT proposed (no replay divergence implicates a mac family)]):** 0 divergent cells on 1560 replayable segments vs floor 19 of 888; lattice 0 cuts, 0 promotions
