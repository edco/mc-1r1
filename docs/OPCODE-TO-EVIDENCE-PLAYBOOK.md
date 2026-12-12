# Opcodes-to-Evidence Playbook — the repeatable promotion loop

How to take non-`measured`/`exact` ops to measured/exact, one family per
iteration. Distilled from the seg-1458 `mac_p1wc3r` session (full retro:
`fix-one-opcode-retro.md`). Total for that op: one session, `inferred →
measured`, with ~25 min of avoidable waste cataloged there — the rules
below are that waste made impossible.

**Unit of work = op family (class), not segment.** Promotions land
class-wide (one law → every occurrence in all 1,567 segments). Segments
are only cohort finders: a segment with 1 soft op shared by 11 segments
means one probe campaign retires 11 segments.

---

## The loop

1. **Tally.** `python3 tools/kernel_stats.py` (17.8 s cold, cached;
   `--quarantine off` for the evidence view). Then extract *which* mnemonics
   carry the soft ops per segment (listing text + floors) → cohort report:
   soft-op count per family, measured-sibling presence, affected segments.
2. **Pick** the family maximizing (soft ops retired) × (device support).
   A *measured sibling variant* in the same family is gold: it constrains
   the law offline (the lane-A twin gave seg 1458's whole probe design).
   Gap type determines the pipeline:
   - **semantic-law gap** → full loop below (the macnull template);
   - **encoding/field-law gap** → observation sweep FIRST (a 64 K disasm
     sweep harvesting field→word maps beats nibble-guessing; disasm text
     does NOT pin device-only bits — the dx_map lesson);
   - **structural decode gap** (imm-past-instruction, sdram1 descriptor)
     → offline only, zero bench;
   - **scheduler/state gap** (f7, slot-double-claim) → hardest tier;
     expect *measured-behavior + recorded*, not `exact`.
3. **Model.** Semantic Rust in `dsp-model/kernels/semantics/kNNNN_*.rs`
   (pattern: k579_eq / k1458_fx). Trace dataflow: if every consumer of the
   op's output is visible in the segment, the signal path constrains the
   law (that refuted inertness for seg 1458). Declare gaps; never assume.
4. **Design probes** (generator: pattern `tools/gen_probe_macnull.py`):
   - **Harvest ISA layout facts from disasm FIRST** (length nibble
     `w0 & 0x1f`, co-unit/variant dependencies, field maps via empirical
     sweeps), then generate. **Every probe word is disasm round-trip
     asserted** at generation — layout errors fail generation, never the
     bench run.
   - Probe words must **carry their own nonzero inputs** (captured-RAM
     params are all-zero — probes of captured state are vacuous).
   - Standard stages: m1 overwrite/inert/accumulate (sentinel preload),
     m2 term inclusion, m3 measured-sibling cross-check, m4 rounding
     (LSB grid, half-way, saturation) with custom regs, m5 field sweep
     incl. alias cases and ALL-ONES field values (that is how K=7 magic
     mode surfaced).
   - Candidate-law grid computed offline; fit on device bits; include
     inert + accumulate so they can be refuted explicitly.
   - **Co-unit/layout invariance across ALL generated variants, incl.
     the field sweeps** (P6-MACP2 VERIFIED law): slot-array data words
     double as co-unit unit/address words — a staged immediate that
     changes the staged decode's co-unit text makes the probe program-
     dependent (co-unit `ld` pulls live bank-cell state into the
     operand plane). Assert co-unit text INVARIANT across every sweep
     point, or build fully-constructed words with zero corpus co-units
     (the macnull pattern). m5 sweeps that move mode words are
     contaminated by construction (macp2 lost its exact gate this way).
5. **Queue, don't run.** Merge the agenda into `probe_campaign` (it merges
   `docs/kernels/p6_*_probes.json` patterns); batch N families per bench
   window — bench time is user-owned and is the scarce resource.
6. **Preflight before the first live probe** (mandatory): the
   `probe_campaign` preflight canary runs `tools/silicon_recovery.py`
   (poison cure `0a02 ff70` → reboot → registry; power-cycle only if the
   registry fails). Selftest does NOT prove a live rig — it never touches
   the preload path.
7. **Fit and promote.** `--report` fits in the **device RAW number-format
   domain** (`probe_g9_5.raw_value`), not IEEE bits (the DT40 IEEE view is
   a converted mirror; garbage for special-mode writes). Gate = ONE law
   globally consistent, 12/12 seeds, per the pre-registered stages.
   Promotion protocol: census 1,561 byte-identical, partition selftest,
   collisions, asm suite, `make test` green, golden zero-diff
   (quarantine-off). Update model gap + SURVEY-1 + verdict JSON.
   Gate-shape refinement (macp2, pre-registration lesson): "exactly 1
   law shape" over-constrains alias cases — repeated registers make
   distinct shapes predict identically; register gates as "nonempty
   intersection over all stage evidence" (the intersection IS one
   prediction).

**All-laws-0/12 is a discovery, not a failure** — that is how
`dest = X·Y + K·C` (two-product) was found after all six pre-registered
laws died. Mine raw readbacks: law-fit over ALL (source, coefficient)
register pairs reveals which registers the device *actually used* (this
confirmed field encodings and exposed harness artifacts by matching
against stale registers).

## Standing rules (from the retro, non-negotiable)

- **Goldens only from model-machine runs.** Laws fit 12/12 against rig/
  device evidence or are RECORDED — never patched. Model-consistency is
  never understanding evidence.
- **Compaction protocol:** on resume, reconcile `git log --oneline` +
  `git status` + journal tail BEFORE any work; never re-emit a summary
  of work you just did (user friction, burned trust, duplicate commit).
- **Index prior journals first** (probe_journal, probe3/v3, g9_5 —
  legacy runs are free device data at zero bench cost).
- **Two consecutive failures on a script → rewrite the function**, don't
  continue serial heredoc string-patches (one bug per model turn is the
  anti-pattern; total tool execution was ~111 s — waste is turns, not compute).
- **Smoke-test fit machinery on synthetic journals** (simulate a
  device obeying each law; prove the grid discriminates and gates fire)
  before bench.
  EQUAL WEIGHT: simulate WORD CONSTRUCTION across the whole agenda
  (every stage, every sweep point) — disasm round-trip + co-unit
  invariance. macp2 validated laws on 4 synthetic worlds and still
  lost the m5 gate to a layout flaw the simulator never exercised.
- Gates must be **global** (one law across all probes), not per-stage.
- **Ledger hygiene:** before writing a mitigation for a rig law, grep
  for its supersessions (the ff71 "power-cycle required" law was
  superseded by the VERIFIED `0a02 ff70` cure).
- Quarantine: ground-truth consumers load `isa.Table.load(quarantine=
  "off")`; quarantined forms are transcription-only and are NOT promotion
  targets — exclude them from soft-op targeting.
- Record honest splits: special modes (K=7 all-ones field = coefficient
  from post-write r7) are carved out and RECORDED, never patched into
  the family law.
- **Family-split promotion is the rule, not the exception**: promote
  the gate-passing members of a family on their own evidence, record
  the rest (macp2: wc2r/wc3r promoted 12/12 while 9 contaminated
  targets + 2 no-law targets were recorded — the family gate FAILED
  and that is the honest outcome, report it as such). A pre-registered
  gate's failure is a RESULT, not a license to redefine the gate;
  documented isa.json claims are targets for device refutation (macp2
  refuted the documented `imm*Z` coefficient reading).

## Known scoreboard caveats

- kernel_stats counts CLASS floors; word-specific promotions (e.g.
  seg 1458's wc3r) don't propagate — the loop can't measure itself until
  a word-level floor hook exists (TODO, first-priority infra item).
- `softop_cohort.json` is a snapshot — regenerate via `tools/softop_report.py`
  after every promotion (it still shows wc2r/wc3r as inferred post-promotion).
  Post-P6-MACP2 soft-floor landscape (2026-12-12): mac family ~8.6k ops,
  dominated by the p1p2 forms (~7.1k) awaiting the hidden-operand-plane
  probe; ymacd/tnop/T-corner/structural items next; f7 + slot-double-claim
  last. Verified 522–535 cohort claim: REFUTED (they carry 23 measured-
  floor ops × 8 families × 14 segs — verify cohort claims, don't inherit them).
- Expect diminishing returns at the scheduler/state tier (~last 10%);
  bank the cheap cohorts first — but VERIFY cohort claims from fresh
  numbers (the inherited "segs 522–535 share 1 inferred op" claim was
  REFUTED in iteration 2).

## Standing lesson (2026-12-13, from the mirror artifact)
Convention checks precede anomaly declarations. A consistent global
flip of an encoding convention (decode+product+pack together) is a
GAUGE SYMMETRY: fit counts are invariant, so scan numbers survive it -
but RELATIVE mismatches (operands in one domain, decoder in another)
fabricate clean-looking device anomalies (a full 'refutation' of a
1.1M-profile space was an artifact of exactly this). Before claiming
any word-level device quirk: verify the word convention against the
ISA raw_value rule and against test constants, on ONE vector, first.

## Asset map

| asset | role |
|---|---|
| `tools/kernel_stats.py` | per-segment decode tally, cached |
| `tools/softop_report.py` + `docs/kernels/softop_cohort.json` | step-1 extraction: per-segment soft-op families, cohort report, per-family floor tallies |
| `tools/solver_probes_to_agenda.py` + `docs/kernels/p6_macph_solver_probes.json` | solver probe CSV -> agenda: construction tier adjudicates stageability; per-probe fidelity flags (imm-grid, f32-poke precision) |
| `dsp-model/src/numfmt/` + `tools/journal_to_vectors.py` + `traces/` | datapath hypothesis lattice (Q63.64-exact, VERIFY-ON-SILICON axes) + journal->solver bridge; sweeps are FREE offline (1.1M profiles ~1.5 s); LSB near-miss deltas name the missing axis |
| `docs/kernels/NEXT-OP-*.md` | iteration handoff: pick + rationale + pre-registered gates; its verdict's `next` field seeds iteration N+1 |
| `docs/kernels/PROBE-P6-MACNULL-WC3R.md` | design+results exemplar |
| `docs/kernels/PROBE-P6-MACP2*.md` / `p6_macp2_verdict.json` | iteration-2 exemplar: family-split promotion, co-unit contamination law, gate-shape refinement |
| `tools/gen_probe_macnull.py` | generator template: layout selftest + stages + law grid + gates |
| `tools/probe_campaign.py` | agenda merge, per-probe regs preload+restore, preflight canary, journal resume, `--selftest` |
| `tools/silicon_recovery.py` / `tools/recover.py` | one command for stuck silicon (registry) |
| `tools/probe_g9_5.py` | rig substrate (`Mc101Probe`, `raw_value` number-format decoder) |
| `docs/kernels/ISA-GAPS.md` + `isa_gaps.json` | gap register of record |
| `docs/BENCH.md` (tail addendum) | bench laws, recovery consolidation |
| `docs/KERNELS-SURVEY-1.md` §16–18 | the loop executed, end to end |
| `fix-one-opcode-retro.md` | the waste catalog this playbook encodes |
