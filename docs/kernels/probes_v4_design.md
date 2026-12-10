# Probes v4 — design and pre-registered expectations (2026-12-10)

Design-session inputs: the probe3 corpus + fit-session-3 verdicts
(`probe3_fit10_verdicts.json`, `probe3_fit_{1,7,8,9,minor}` outputs), the
probes-v4 named gap list (`docs/BENCH.md`), the per-length promotion record
(reveng `e18f7c6`/`f47232b` + task_G9_5 audit entries), the cure law and rig
laws (BENCH.md trip-3 section + law audit), `docs/KERNELS.md` (board
1,560/1,567; 7 deferred `0x001F`; ledger exact 64,406 · measured 36,047 ·
inferred 15,482 · raw 5,067), and the probe2→probe3 harness lineage
(`probes_v2/v3_design.md`, `probe_campaign.py`).

**Expectation law (inherited, binding):** every expectation is written HERE,
pre-bench. Verdicts are comparisons (match / mismatch-signature /
inconclusive), never discoveries. Probes certify at most `measured`;
per-length statuses per the new grammar; S1/S8 baseline divergences are
`S1-RE-DIVERGENCE`.

## 0. Bench-trip scope declaration (user gates)

Panel P1–P5 stays GATED behind 100% ISA coverage (user directive 2026-12-10).
Honest ledger: coverage closes at 15,482 `inferred` + 5,067 `raw`. v4 cannot
close all of it — declared position: **trip #4 is probes-only**; the panel
collector tool is the FIRST item of the offline queue after v4, and v4's
success criteria (§4) are defined to maximize the coverage delta so the gate
opens as early as the data allows. No panel agenda rows.

## 1. Rig discipline (VERIFIED laws, binding on every agenda row)

1. **Poison classes (VERIFIED):** `0a02 ff71` (system-start shape) and
   in-slot executor forms of the unitB family (8f60 — the "safe control"
   reading is REFUTED; scheduled program-slot executor) latch the slot
   scheduler off for the boot; `0x8EE0`-band + `0xEE00` bank-7 reads latch
   shallow (serial reopen recovers). Consequence: agenda rows executing any
   poison-class form are GROUPED AT THE TAIL, after the valid corpus, cure
   automated.
2. **Cure law (VERIFIED ×3):** `0a02 ff70` fully restores the unitB poison
   class (`tools/bench3_cure.py`; supervisor pattern auto-cures at STOP and
   gates resume on 12/12 seed controls).
3. **Decay = HYPOTHESIS** (law audit): probe3 controls green at 8,496 probes;
   all-zero reads are explained by poison forms and register-clobber physics.
   Discriminator stays armed cause-agnostic: all-zero + fresh-poke control
   zeros = STOP, human power-cycle.
4. **Decay-arm control law (trip #3 amendment):** controls run on a FRESH
   seed poke (register-writing batteries legally clobber mid-seed).
5. **Stage law:** ≤32 probe words, preamble+probe+postamble ≤128 halfwords
   (both enforced at build; `stage_words()` refuses).
6. **Quarantines:** `E0E0` bank-7 read stays quarantined. Cold-boot first
   probe absorbs `cold_boot_init`. Stale-sha: firmware rebuilt from the
   certified tree, `ver` sha recorded at preflight.

## 2. Batteries (question — design — PRE-REGISTERED expectation)

### #1 Shadow-window tail battery (v3-fit item #1b)
Q: the window tail law — fit-recorded sub-law says window words 0-3 =
r0..r3, tail = shadow slot, cell-0x790-driven; register lane 5/7 = model
12/12 (NO-SHADOW baseline survives on the register lane).
D: window-write programs, 0x790 cell-value sweep, full register + window
readback, 12 seeds, sentinel grids.
E: the recorded sub-law reproduces (words 0-3 = r0..r3 for every seed); the
tail law is NOT pre-registered (unknown by design) — success criterion is
data in which the tail law is separable (12-seed value pattern), not a
specific value.

### #2 E-cell battery (v3-fit item #7b — gates lift 3c)
Q: the E-bank write law (fit found register lane 12/12 model-clean; the
bank lane sat in the poison band, law unresolved).
D: E-cell write forms executed on the REGISTER LANE (clean, per fit record)
+ bank targets via SAFE bank-7 windows (13-bit field, NOT the 0x8EE0/0xEE00
poison band — per §1.1), 12 seeds, full readback.
E: the current model write-set is the recorded baseline (it matched the
register lane 12/12 on v3 forms); bank-lane outcome is the open measurement;
success = a write law separable from 12-seed data (offline fit, then 3c).

### #3 0x3b0 len5/len7 certification battery
Q: the last un-certified lengths of the first per-length-promoted class
(len6 = measured 12/12; len5 4/12 and len7 1/12 transfer-REFUTED).
D: the 100 corpus len5 forms + 13 len7 forms (census `03b0/5`, `03b0/7`),
boundary forms, sentinel-driven fields per fitted layout, 12 seeds.
E: layout-DB fitted layout (the `inferred` claim) is the falsifiable
baseline. Verdict routing: match-12/12 → per-length `measured` promotion
(sanctioned transition + census/partition/collision gates, the len6
precedent); mismatch → per-variant law-fit material.

### #4 0x001F split-law battery (gates the 7 deferred ports)
Q: runtime behavior at `0x001F` + zero-length headers (loader walk law is
VERIFIED; runtime is open; v3 #11 verdict on record).
D: staged streams with `0x001F` at positions 0..3, zero-length-header forms,
postamble present, 12 seeds (extends v3 #11).
E: v3 #11's recorded outcome generalizes (pre-registered from the v3
verdict, not from the model); a STOP/continue flip at any form = per-form
signature recorded. Success = the golden-walker split law becomes
device-certified for the 7 segments.

### #5 unitB / xfer family closure (v3 items #3/#4/#5)
Q: sentinel-grid law fits for the recorded families (xfer mode-3 `r0 = 0.0`
claim; x9by_c9b3 over/under-predict; unitB visible writes).
D: sentinel grids, mid-program dumps, safe slot positions (NO in-slot
executor forms before the tail group, §1.1), 12 seeds.
E: probe3 recorded laws reproduce on sentinels (xfer mode-3 writes r0 = 0.0
on the sweep; x9by write-set = the recorded set-difference); divergence =
per-word signatures recorded.

### #6 Coverage-tail battery (the 281 undetermined #10 variants)
Q: maximize the coverage ladder. D: rank the 281 value-identity variants
from `probe3_fit10_verdicts.json` by corpus line-count × fit-ability, take
the top stratum (target: the families covering most of the 15,482 inferred
lines), sentinel-driven, 12 seeds, per-variant layout-DB baseline
expectation.
E: layout-DB per variant; match-12/12 → per-length promotion; the thin-27
(low-confidence) variants run as a control stratum (predicted divergent).

### #7 newton d0..d5 closure (v3 #8 open: INERT prediction REFUTED, pair
writes observed, law unfitted)
D: d0..d5 register forms, sentinel X/r0 grids, full readback, 12 seeds.
E: the v3-observed write pattern (S1-style pair writes — expectation now
FLIPPED from v3 by the recorded divergence) reproduces on sentinels;
success = write law fittable offline.

## 3. Harness + bench plan

- `agenda4()` + `--selftest4` (offline, model predictions per row, expectation
  metadata, agenda determinism, 0 truncation violations, BLOCKED rows
  fail-loud) — green BEFORE the bench, selftest3 untouched.
- Agenda order: controls → #1 → #3 → #6 → #4 → #5 → #7 → #2 →
  **poison-group TAIL** (executor forms per §1.1) → controls end.
- Supervisor: auto-`ff70` cure at STOP, 12/12 resume gate, journal
  `probe4_journal.jsonl` append-only, resume by row id.
- Preflight: firmware rebuild, `ver` sha, cold-boot absorb, 12/12 start
  controls. Data-quality law (BENCH.md) applies to every fit: cure-window
  sidecar rows excluded.
- Sessions do NOT fit/promote; scoring vs frozen §2 expectations only.

## 4. Success criteria (post-bench fit, for the record)

1. #3: per-length promotions of 0x3b0 lengths that certify 12/12 — the
   per-length ladder exercised a second time (coverage + corpus-weighted).
2. #2: E-cell law fitted → lift rung 3c (Thru canary) unblocked.
3. #6: coverage delta — inferred block shrinks by the ranked stratum's
   corpus weight; every remaining line carries a named reason (v5 list).
4. #4: 7 deferred segments' split law certified → re-port attempt queue.
5. #1/#5/#7: fittable laws from sentinel grids (shadow tail, families,
   newton writes) or per-row signatures.
6. The 100%-coverage gate trajectory is recomputed post-fit: what remains
   is enumerated per-class with its missing probe (v5) — the panel gate
   opens on measured facts, never on optimism.
