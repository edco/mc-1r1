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

## Known scoreboard caveats

- kernel_stats counts CLASS floors; word-specific promotions (e.g.
  seg 1458's wc3r) don't propagate — the loop can't measure itself until
  a word-level floor hook exists (TODO, first-priority infra item).
- Expect diminishing returns at the scheduler/state tier (~last 10%);
  plan iterations to bank the cheap cohorts first (segs 522–535 share 1
  inferred op: one campaign, 11 segments retired).

## Asset map

| asset | role |
|---|---|
| `tools/kernel_stats.py` | per-segment decode tally, cached |
| `tools/gen_probe_macnull.py` | generator template: layout selftest + stages + law grid + gates |
| `tools/probe_campaign.py` | agenda merge, per-probe regs preload+restore, preflight canary, journal resume, `--selftest` |
| `tools/silicon_recovery.py` / `tools/recover.py` | one command for stuck silicon (registry) |
| `tools/probe_g9_5.py` | rig substrate (`Mc101Probe`, `raw_value` number-format decoder) |
| `docs/kernels/ISA-GAPS.md` + `isa_gaps.json` | gap register of record |
| `docs/kernels/PROBE-P6-MACNULL-WC3R.md` | design+results exemplar |
| `docs/BENCH.md` (tail addendum) | bench laws, recovery consolidation |
| `docs/KERNELS-SURVEY-1.md` §16–18 | the loop executed, end to end |
| `fix-one-opcode-retro.md` | the waste catalog this playbook encodes |
