# Probes v3 — design and pre-registered expectations (2026-12-10)

Design session input: the consolidated probes-v3 input list #1–#9
(`docs/BENCH.md`, fit session 2026-12-10), the v2 corpus
(`probe2c_journal.jsonl`, 4,969 rows), the v2 design
(`probes_v2_design.md` — rig substrate, §1, VERIFIED, inherited whole),
the fit-session verdicts (task_G9_5 items 1–8 + follow-ups A–C),
`inferred_layouts.json`, `isa_promotion_residue.json`, the reference
core (`examples/from_scratch/emu/dspcore.h` via `dspref.py`).

**Expectation law (inherited, binding):** every probe's expectation is
written HERE, before any bench run. Verdicts are comparisons
(match / mismatch / inconclusive), never discoveries. Probe verdicts
certify at most `measured`. A divergence from an S1/S8 baseline
hypothesis is recorded as `S1-RE-DIVERGENCE` (ground premise, v2 §0:
identical silicon, peripheral pairing differs).

**Goal (user-set, 2026-12-10):** 100% ISA coverage of the firmware
footprint — every class the catalog uses at `measured` (or kept at
`inferred`/`raw` with a named missing datum). Current ledger:
exact 64,406 · measured 36,016 · inferred 15,513 · raw 5,067.
The battery plan below maps every residue family to exactly one of:
a v3 battery, an offline grammar/encoder task, or a named record.

---

## 0. Non-probe residue — explicitly OUT of the bench agenda

These close offline (reveng grammar / mc-1r1 encoders), and NO probe is
reserved for them (a probe that cannot change the verdict is agenda
padding):

- `0x6d4`/len8 body grammar (mask mechanism cannot separate — unit
  prefix below template; reveng grammar step).
- XB5 mnemonic syntax (listing-only gap; core decodes).
- 30 param-window scale-law cells (GtrAmp lift contract; s1cc encoder).
- MAC 30-inferred mnemonic emission (`allow_inferred` policy entries;
  syntax only, semantics ride battery #10 where the class is probed).

## 1. Rig discipline (VERIFIED rig laws, binding on every agenda row)

1. **Rig decay:** HYPOTHESIS (demoted from VERIFIED by the 2026-12-10
   law audit, `docs/BENCH.md` decay section annotation: the probe2
   "decay" died AT the ff71 poison row `unitB_ff71/s0`, row 389 —
   388 live, then zeros; the long-session correlation is an artifact
   of seed-0 agenda order; probe2c ran 4,969 ff71-free probes clean).
   **PRE-REGISTERED for this campaign (the discriminator):** this
   agenda is poison-free until the §2.6 terminus, so: (a) every
   control row (start, mid) matches 12-seed bit-exact through the
   full 8,496-probe session = decay REFUTED at this scale; (b) any
   all-zero control row in a session with no poison row executed =
   decay REVIVED, tagged `measured`, with the row id and probe count
   recorded. Operationally the stop law is cause-agnostic and
   binding either way: all-zero read = STOP, human power-cycle
   (12-seed bit-exactness controls at start and mid-agenda).
2. **Rig poison:** `0a02 ff71` mutes the DPC4 preload path for the
   whole boot (VERIFIED ×2). All ff71 rows are agenda-LAST (battery
   #6, campaign terminates after them; see §2.6). `0a02 fe81`
   (asm-table gap class) is inert-safe (ran 19× in the port path).
3. **Cold boot:** first probe of a boot reads zeros (one-shot
   `cold_boot_init` mute); seed's first probe absorbs it (v1 law).
4. **Staged-program limits:** probe words ≤ 32 (silent core1
   truncation), total staged ≤ 52 (buffer 128) — harness refuses.
5. **Quarantines carried from v2:** `E0E0` bank-7 read stays
   quarantined (benign hw counters; no agenda row needs it).
6. Seeds: 12 (v1/v2 set), bank-addressed readback (v2 plan),
   append-only `probe3_journal.jsonl`, report `probe3_campaign_report.json`.

## 2. Batteries (each: question, design, PRE-REGISTERED expectation)

### #1 Shadow-register battery (gates: 4 undetermined B1 rows; ~2/3 of
all model mismatch words; the top model-growth case)
Design: seeded visible DRAM window (bank 0, known grid values);
programs: load-count sweep 0..4 into targets incl. {5,7} and pairs,
store-side sweep from {5,7}, RAW lane per word, IEEE lane readback;
full r0..r7 + bank readback per row.
Expectation (fit-recorded sub-laws, falsifiable): `ld r7` fills BOTH
shadow positions (12/12); RAW-lane load-result = load-result grid
words, IEEE[5] pad-sensitive; store probes read (1st, 3rd)-from-last;
`0x079x` store window clobbers the source register. The NO-SHADOW
model is predicted to FAIL at indices 5/7 on every row with a
load-to-{5,7}; the sub-law composite is predicted to match on every
row. Success = data sufficient to fit a shadow model offline (law, not
patch; 12/12 or it stays a record).

### #2 0x1e0/len3 decode battery (AAT + 0x00fd 31-stream split family)
Design: all 0x1e0/len3 word forms from the catalog + boundary forms;
sentinel registers; 12 seeds.
Expectation: **all-register broadcast V(seed)** (the 12/12 run-fit from
item 4-5); the model's syntax refusal (len3 undecodable) is predicted
to be a MODEL gap, not silicon behavior. 0x00fd: expect the 31-stream
split family to behave as the loader walk law predicts.

### #3 unitB_8f60 arithmetic (unit-B no-visible-effect family)
Design: sentinel register loads; unit-B forms at each slot position;
mid-program register dump postamble (v2 F3 pin law).
Expectation: visible silicon writes (VERIFIED in v2 badforms — the
"no visible effect" reading was REFUTED on MC-101); model's write-set
predicted to diverge on at least one word (fit found no law). Success
= the write law becomes fittable from the sentinel grid.

### #4 xfer mode-3 address law
Design: xfer mode-3 family, address-field sweep, sentinel cells.
Expectation: device writes `r0 = 0.0` (single 12/12 observation
generalizes) — falsifiable on the sweep; model predicts per layout-DB.

### #5 x9by_c9b3 write family
Design: sentinel window + full bank readback, all instances of the
family.
Expectation: model over/under-predicts writes (VERIFIED pattern);
direction per word pre-registered from `inferred_layouts.json`
predictions; verdict = per-word set-difference.

### #6 ff71 (0xFF71) read law — agenda-LAST, campaign-terminating
Design: EXACTLY ONE ff71 read row, final row of the final seed, bank
readback (postamble uses stores, not the DPC4 preload path, so the
readback survives the poison). Harness: after this row, campaign
TERMINATES (no further rows; seed 0..10 run a NON-poison placeholder
`0a02 8f60` control in the same slot so the row shape is measured
11×). The poison recurrence is itself a PRE-REGISTERED expectation:
every probe after the ff71 row must read zeros (VERIFIED law ×2);
observing zeros = the row COMPLETED, not crashed. Human power-cycle
resumes the session; journal is append-only across boots.
Expectation: model treats 0xFF71 as a read address; value semantics
unknown → battery answer recorded raw, no promotion.

### #7 E-cell (E-bank) write law — Thru `0a02 8e93` (gates lift 3c)
Design: E-cell write forms, sentinel values, address sweep, bank
readback (E rows = bank 7, off 0E00 band, 13-bit field per v2 law).
Expectation: the CURRENT model write-set (the one that diverged
11/12 wholesale on the 3c canary) is pre-registered as the thing
expected to FAIL; success = 12-seed data in which the true write law
is separable (offline fit → 3c unblocks). This battery also feeds the
isa.json E-class status (no promotion by agenda — fit only).

### #8 newton register-form d0..d5 (device-difference closure)
Design: `newton dN, r0` register forms, d = 0..6, 12 seeds, d6/d7
controls (d7 = inert VERIFIED 12/12).
Expectation: S1/S8 baseline hypothesis = pair writes at d0..d5
(SYSTEM-8 master law) → pre-register it to FAIL: MC-101 register form
predicted **INERT for all d** (generalizing the d7 finding). Any
observed write at any d = `S1-RE-DIVERGENCE` evidence, recorded with
the writing form. Plus the catalog `0x7081` (y=1) instance vector row.

### #9 B1 f1 r0 side-write battery (74/77 classes; 0x450/slot3 B-law
row rides along)
Design: sentinel register loads (distinct known values, non-grid where
encodable); unit-position sweep of the f1 form; mid-program register
dump; full bank readback.
Expectation: the r0 writes are **bus-residue shaped** (saturation
forms 511.75 / −511.125 / 8191/2048 observed; seeded-register
arithmetic excluded at least for large values — fit-session finding,
falsifiable): predicted = r0 value is NOT a function of the sentinel
values (bus/last-transfer residue); the sentinel sweep shows r0
independent of sentinel arithmetic. The 0x450 B-law (r3 = |r3|+r1
12/12) is predicted to hold in every row (clean law control).

### #10 Program-context class battery (NEW, 2026-12-10 — the coverage
battery: 15,513 `inferred` insns live here)
Problem this fixes: B1 evidence is **slot-domain** (the slot
interpreter's treatment of slot words). The fit-session adjudication
(77/77) deliberately promoted NOTHING globally. The 118 mask-promoted
layout-DB classes stay `inferred` for program-context semantics —
and program semantics are what the 1,530 ports execute. Closure
requires classes exercised **as program instructions in an
instruction stream**.
Design: for each of the 202 promoted (class, len) variants + the 30
MAC-inferred variants (the ones with syntax) + bic's 19-floor
instances' form: staged probe program = preamble + ONE class word
with fields driven by sentinels (per `inferred_layouts.json` fitted
fields; unclassified bits swept over their fitted interval endpoints)
+ register/bank readback postamble. 12 seeds. ~232 variants × 12 =
~2,800 rows (v2 scale, proven harness: 4,969).
Expectation per variant: the layout-DB fitted layout (that is what
`inferred` encodes — the model decodes per it; the golden path IS the
core decoder). Verdict per variant = match → eligible for
`inferred → measured` (fit protocol + partition/collision checkers +
census re-run, the bic/mac_p1c1 precedent); mismatch → layout
correction candidate (offline fit); a field whose swept endpoints show
no effect → mask-candidate (feeds reveng grammar: mask narrowing is
promotable offline).
Expected aggregate: most mask-promoted variants MATCH (they were fit
from 5,160 catalog instances); the thin-variant 27 (low-confidence
flag) are the predicted divergence cluster.

### #11 0x001F stream-terminator law (gates: 7 deferred segments +
SEG 675 span-walk + the 5,143-insn size-bound gap)
Design: staged programs with `0x001F` at positions 0..3 mid-stream,
postamble present; sentinel + dump.
Expectation: `0x001F` executes as a 1-word NOP and the interpreter
CONTINUES to the postamble (model law: 1-word, decode-clean). If the
staged postamble does NOT run, 0x001F is an interpreter STOP in
context — that verdict rewrites the loader split law (loader
zero-length-header stop is a VERIFIED walk law; runtime behavior is
what is open). The span-walk question (execute past segment size) is
NOT rig-answerable (rig stages directly, no ProgListPkt); recorded as
out-of-agenda with the reason.

## 3. Harness + bench plan

- `tools/probe_campaign.py`: `agenda3()` + `--selftest3`
  (selftest runs the model, asserts every §2 expectation's
  model-side prediction is computed; green BEFORE the bench — v2
  law). Quarantine list load-bearing: agenda rows carry ids;
  `--skip` honored.
- Agenda order: controls → #1 → #10 → #2/#3/#4/#5/#9/#11 → #8 → #7 →
  (mid-agenda decay control) → #10 tail → #6 ff71 LAST
  (campaign-terminating).
- Bench trip #3 co-agenda (user-attended, NOT probe sessions):
  panel P1–P5 collector run (device-side collector tool built
  offline first — the P1–P5 rows are the type↔segment binding axis,
  they move no isa.json status; the tool ships with the agenda kit).
- Stop law: probe-slot respawn (VERIFIED ×1,225) bounds crashes;
  hung-slave recovery is OPEN → any hang = STOP, human power-cycle;
  journal-resume by row id.
- Sessions do NOT fit/promote (data collection only; the fit session
  owns all promotions, v2 discipline).

## 4. Success criteria (post-bench fit, for the record)

1. #10 match-verified variants → promoted `measured` (census gate,
   1,561/1,561 byte-identical + partition/collision) — the 100%
   coverage ladder: 15,513 → target < 5,000 inferred, with the
   residue explicitly named.
2. #1/#7/#9 → fittable laws (shadow model, E-cell law → 3c,
   r0-residue closure of the 74/77 rows).
3. #8 → S1-RE scorecard row (baseline hypothesis falsified or not).
4. Everything undetermined leaves with a NAMED missing probe (v4
   input list), never a silent gap.

---

**AMENDMENT 2026-12-10 (implementation, pre-bench, §1.4 staging law):**
§1.4 pins "total staged ≤ 52 (buffer 128)". The 52 bound is v1-era
(register mode: 26 preamble + 2 probe + 24 postamble = 52). The VERIFIED
v2 rig substrate (probes_v2_design §1, bench 2026-12-09/10) runs
bank-mode rows with a 58-word read postamble: v2's 4,962-probe campaign
was green with staged spans up to 103 halfwords (probe2c journal). The
binding law is core1's probe-slot buffer: **preamble + probe + postamble
≤ 128 halfwords, probe words ≤ 32** (both enforced at agenda-build time;
`stage_words()` refuses). The v3 agenda enforces the 128 bound; no v3
row exceeds 116. No expectation is touched by this amendment.
