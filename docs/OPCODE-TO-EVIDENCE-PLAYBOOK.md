# Opcodes-to-Evidence Playbook — the repeatable promotion loop

How to take non-`measured`/`exact` ops to measured/exact, one family per
iteration. Distilled from the seg-1458 `mac_p1wc3r` session. Total for that
op: one session, `inferred →
measured`, with ~25 min of avoidable waste — the rules below are that waste
made impossible.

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
   (pattern: `k579_eq.rs` / `k1458_fx.rs`). Trace dataflow: if every consumer of
   the op's output is visible in the segment, the signal path constrains the
   law (that refuted inertness for seg 1458). Translate the actual decoded ops
   and coefficients faithfully — keep `#0` runtime-poked RAM slots as runtime
   parameters rather than guessing constants. Declare gaps; never assume.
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
5. **Queue, don't run.** Two bench paths, both append to the one journal:
   numbered campaigns merge into `probe_campaign` (it merges
   `docs/kernels/p6_*_probes.json` patterns); FILE-form agendas run via
   `tools/run_agenda_bench.py --agenda <json...>` — idempotent (ids
   already `done` are skipped), crash → journal `crash` → recovery
   registry → continue only if healed, and it computes the
   **pre-registered predictions live** (MATCH/DIVERGE per point). Batch
   N families per bench window — bench time is user-owned and is the
   scarce resource.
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

8. **Datapath tier — scan, prune, repeat (free until the last step).**
   Once a family has a measured expression law, the arithmetic questions
   (ports, alignment, accumulator grid, rounding modes) move to the
   hypothesis lattice (`dsp-model/src/numfmt`): journal rows →
   `tools/journal_to_vectors.py` (RAW-word vectors, hidden operands
   recovered by solving the measured law) → `dsp-profile-solver` → an
   equivalence class of surviving profiles. Base probes constrain the
   expression, NOT the datapath — axis cuts come from targeted probes
   (first: `one_minus_y` 7→5 at the exp-1 quantization probe;
   706,440 → 501,312 of 1,110,120). Sweep is ~1.5 s/1.1M profiles;
   the solver emits CSV-ready probes with predicted bucket
   distributions; construction tier turns them into agenda entries
   (`tools/solver_probes_to_agenda.py`, fidelity-flagged). A bit-exact
   0-match that is 1-LSB-clean under `--value-eq` locates a
   REPRESENTATION question, not a datapath one — the axes are separable,
   keep them so. Lattice profile match = law-fit, never understanding:
   promotion protocol (step 7) applies unchanged.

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
  **CLOSED 2026-12-13 (P6-MACPH5):** disasm now reports per-UNIT
  statuses and `kernel_stats.json` (stats_ver 2) prints BOTH views —
  instruction floors (64,406 exact / 39,146 measured / 12,468
  inferred / 4,982 raw) and word level per decoded unit (235,223 /
  56,096 / 10,088 / 35,771). Word-level promotions propagate in the
  WORD view; the floor view clamps them to the weakest unit on a line.
  Quote the view you mean; retire the old TODO, the new caveat is
  "two views, name the one you cite".
- `softop_cohort.json` is a snapshot — regenerate via `tools/softop_report.py`
  after every promotion (checked 2026-12-13: wc2r/wc3r show `measured` ✓ —
  regenerate AFTER each promotion and the caveat renews itself honestly).
  Post-P6-MACP2 soft-floor landscape (2026-12-12): mac family ~8.6k ops,
  dominated by the p1p2 forms (~9.2k fresh tally) awaiting the hidden-operand-plane
  probe; ymacd/tnop/T-corner/structural items next; f7 + slot-double-claim
  last. Verified 522–535 cohort claim: REFUTED (they carry 23 measured-
  floor ops × 8 families × 14 segs — verify cohort claims, don't inherit them).
  **Refresh (2026-12-13, per the verify rule):** the p1p2 "hidden-plane
  probe" gap is substantially RESOLVED offline + on silicon — the plane is
  the 4th-operand select + polarity on T-word-3's coefficient nibble
  (decoded offline, confirmed 16/16), with the term-routing law and
  mod-512 wrap measured. The p1p2 floor is NOT promotable on this alone:
  the exact gate dies at the LSB/rounding datapath — that is now lattice
  territory (step 8), not expression-law territory.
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

## Standing lessons (2026-12-13, iteration 4: lattice + Phase C)

- **WORD DOMAIN (scan-pair evidence):** poked cells are IEEE bit
  patterns, `raw_value(f32bits(v)) != v`, and the datapath sees the
  CANONICAL format word of the poked value — canonical `raw_encode(v)`
  operands match 706,440 profiles, IEEE-bit-pattern operands match
  ZERO. Feed solvers/bridges format words, never IEEE bits.
- **PRELOAD MAPPING is per-template, decode it from b-stage evidence:**
  for wp2c3r the operand cell is ops[0].reg = canon_regs[2] and it IS
  D (in-place accumulator) — the b4 convention's `D = 7.0` seeding
  silently OVERWROTE probe operand values in the first build. Custom
  regs: decode the cell roles, guard the D collision.
- **FIDELITY FLAGS, never silent:** staged imms quantize to the imm
  grid (`staged_ok` adjudicates nonzero renders); register preloads
  quantize to f32 poke precision (29-bit LSB values don't survive).
  Record rendered/poked values per entry, evaluate the law on values
  ACTUALLY staged/poked; predictions on requested values go stale —
  say so on the entry.
- **The construction tier is an OFFLINE PROBE:** its disasm asserts
  (check_point: mnemonic + co-unit invariance + operand drift) decode
  device-only fields with zero bench — the wp2c3r 4th-operand
  selector (register + polarity nibble) was fully decoded offline and
  then confirmed 16/16 on silicon. Sweep through the asserts BEFORE
  queueing: the bench then confirms decoded law, it does not shop for it.
- **Pre-register the prediction INTO the agenda and let the driver
  judge:** predicted dests/shape pairs in the entry, live
  MATCH/DIVERGE/EXACT/CHAIN verdicts at the window. A prediction
  mismatch discovered mid-window (the c2 'bound carrier' form was
  the a2 sweep point, not canonical) is recorded as a design flaw,
  fit offline from the journal — the 8 rows became a new fitted law
  (`dest = r5·C − r6·Y`, term-routing), not a patched expectation.

## Asset map

| asset | role |
|---|---|
| `tools/kernel_stats.py` | per-segment decode tally, cached |
| `tools/softop_report.py` + `docs/kernels/softop_cohort.json` | step-1 extraction: per-segment soft-op families, cohort report, per-family floor tallies |
| `tools/solver_probes_to_agenda.py` + `docs/kernels/p6_macph_solver_probes.json` | solver probe CSV -> agenda: construction tier adjudicates stageability; per-probe fidelity flags (imm-grid, f32-poke precision) |
| `dsp-model/src/numfmt/` + `tools/journal_to_vectors.py` + `traces/` | datapath hypothesis lattice (Q63.64-exact, VERIFY-ON-SILICON axes) + journal->solver bridge; sweeps are FREE offline (1.1M profiles ~1.5 s); LSB near-miss deltas name the missing axis; `--value-eq` separates datapath from writeback-representation questions; solver exit code 2 = zero matches (machine-detectable unmodeled quirk) |
| `dsp-model/src/bin/dsp-profile-solver.rs` | lattice CLI: joint multi-opcode profile sweep, axis convergence readout, probe recommendations with predicted bucket distributions (CSV-ready for the agenda builders) |
| `tools/run_agenda_bench.py` | file-agenda bench driver: idempotent id-skip, journal-format rows, crash→recovery→continue-if-healed, LIVE verdicts against pre-registered predictions |
| `tools/gen_probe_macph.py --phasec` + `docs/kernels/p6_macphc_probes.json` + `macph_c_results.json` | iteration-4 exemplar: construction-tier offline decode (selector + polarity nibble) -> pre-registered agenda -> confirmed 16/16; design-flaw recording (c2 form law fit offline) |
| `docs/kernels/NEXT-OP-*.md` | iteration handoff: pick + rationale + pre-registered gates; its verdict's `next` field seeds iteration N+1 (live: NEXT-OP-2.md; p6_macph_verdict.json carries 6 `next` items) |
| `tools/gen_crosslock_vectors.py` + `dsp-model/tests/data/word_vectors.txt` | gauge-law lock: Rust `DspWord` codec vs Python `isa.raw_encode/raw_decode`, 78 grid-exact vectors, in `make test` — convention drift fails a test, not a scan |
| `docs/kernels/PROBE-P6-MACNULL-WC3R.md` | design+results exemplar |
| `docs/kernels/PROBE-P6-MACP2*.md` / `p6_macp2_verdict.json` | iteration-2 exemplar: family-split promotion, co-unit contamination law, gate-shape refinement |
| `tools/gen_probe_macnull.py` | generator template: layout selftest + stages + law grid + gates |
| `tools/probe_campaign.py` | agenda merge, per-probe regs preload+restore, preflight canary, journal resume, `--selftest` |
| `tools/silicon_recovery.py` / `tools/recover.py` | one command for stuck silicon (registry) |
| `tools/probe_g9_5.py` | rig substrate (`Mc101Probe`, `raw_value` number-format decoder) |
| `docs/kernels/ISA-GAPS.md` + `isa_gaps.json` | gap register of record |
| `docs/BENCH.md` (tail addendum) | bench laws, recovery consolidation |
| `docs/KERNELS-SURVEY-1.md` §16–18 | the loop executed, end to end |

## Addendum (2026-12-13): bench is NOT a rationed commodity

Operator policy update, supersedes step 5's "bench time is user-owned
and is the scarce resource" clause. With the recovery registry
(`0a02 ff70`) curing stuck silicon, hard lockups are exceedingly rare
(macp5 window: 488 probes, zero crashes; Phase C: 35, zero), and the
operator's only mandatory presence is a power-cycle IF recovery fails.

Consequences for every future iteration:
- Size agendas by INFORMATION VALUE, not by window budget: grid
  density, solver entropy gain, control/repeat rows — include them.
  "Budget ~N probes" framing is retired; state expected information
  gain instead.
- Run bench windows as often as the work is ready; do not queue
  probes waiting for a consolidated mega-window. One window per
  iteration-ready design is fine.
- UNCHANGED (these were never about scarcity): mandatory preflight;
  crash -> journal `crash` -> recovery -> continue only if healed;
  pre-registration of predictions BEFORE any bench call; append-only
  journal; ALL-ONES carve-outs; validation slice first.

## Standing lessons (2026-12-13, iteration 6: channel gate, staging inertness)

- **CELL IDENTITY = (addr, bank).** Co-addressed cells are keyed by
  the pair ([AAAA]@B): `st [0012]@1` never stages `ld [0012]@2`.
  Channel/staging acceptance tests must match the TUPLE, and the
  staging target must be OUTSIDE the harness store-back cells
  (0x0010-0x0017 = DT40 readback, DT40[0x10+i] = r_i).
- **A gate record must ADJUDICATE the pre-registered acceptance
  against the hit** (tuple, slot order). A near-miss hit is FORK B
  under the recorded fork rule, recorded as such - not FORK A on a
  re-read acceptance.
- **STAGED and RENDERED imm byte sites can be DISJOINT:** c2r/wc3r
  stage Y@6 INERT (dest ignores it) while the C@coefreg site stages
  live. Decode the RENDER site (construction tier, zero bench)
  before staging any immediate. Zero-surface in a staging probe is
  not a device refutation: first verify the staged value CAN reach
  the datapath (site/bank identity), then attribute.
- **Repeat controls are mandatory on any construction carrying a
  co `ld` from a scratch cell** - store-back dependence makes the
  operand history-dependent (the macp6 m9 flip: caught by the
  control, exactly as designed).

## Standing lessons (2026-12-13, PROCESS-REVIEW-1 M1/M2)

- **Decode immediates from slot-array bytes via `tools/probe_lib/numfmt.py`
  (`extract_slot_imms` / `decode_raw_imm`), never hand-roll `_imm_val` or
  `raw_encode`:** `#raw.<hex>@off:width` tokens are MSB-aligned (`<< (32 -
  width)`). Missing that shift hid `mac_p1p2c0y`'s `W = -2^-8` immediate for
  4+ iterations (336/337 journal rows, incl. 24/24 `a1` `W`-sweep rows, fit
  `rX*Y + Z + W` once decoded properly). Test the ISA-documented equation
  first before brute-forcing ad-hoc constant pools.
- **Never let a weak proxy override an explicit control:** P6-MACP7 declared
  channel confirmation on `len(set(dests)) == 2` from one non-reproducing
  glitch row (`j1/p7`) while explaining away `j3/b` (no-prefix control) ==
  `j3/a` (`0xC7010000`). Pre-registered channel gates must require explicit
  control separation (`staged != no-prefix baseline`), not mere cardinality.
- **Never narrate a causal explanation for an empty search unless the tool
  logged the per-candidate rejection reasons:** a 1-char typo
  (`regs[i][0] != regs[i][0]`) made `dmap` empty and generated a false
  architectural explanation in `ISA-GAPS.md` / `SURVEY-1`. `make lint` now
  runs `tools/py_tool_lint.py` and `make test` runs `tools/test_probe_lib.py`.
- **Use the fast orchestrators:** `make refresh-census` (corpus freshness),
  `make promote-gate` (~25–30 s full protocol, zero weakening),
  `tools/run_window.py` (`prepare` pre-registration barrier -> `execute`),
  `tools/render_window_docs.py` (verdict JSON -> append-only doc addenda).

## Standing lessons (2026-12-13/14, Instruction Framing — Solved & Measured)

Instruction framing (headers, class layouts, and `N`/`R`/`I` slot-array wiring)
is **completely measured and governed by four uniform rules** — there are **no**
ad-hoc class exceptions in silicon (`0x3b0` is regular; `0x2ff`/`0x37f`/`0x014`
were desync artifacts from `0x001F` and have been removed):

1. **16-bit header word (`reveng 894b1c9`, 168/168 live classes on DSP4):**
   - `bits 15..8` (`cls >> 3`): lexicographical `{M, A, B, C, T}` multiset
     index for `k = 1..5` under `(#M + #A) <= 2` or `(#M + #A == 3 and #C >= 1)`
     (8-slot alignment jump `0x640..0x678` before `{B,C,T}^5` at `0x680`).
   - `bits 7..6` (`cls & 6`): `+0/+1/+2/+3` extra `T` units on `k = 5`
     (`cls >= 0x400`); ignored on `k = 1..4` (aliases `+0`).
   - `bit 5` (`cls & 1`): ignored on silicon (10-bit class decode).
   - `bits 4..0` (`w0 & 0x1F`): 5-bit instruction word length (`0x001F` =
     1-word barrier, not 31 words).
2. **Uniform `N`/`R`/`I` slot-array law (`reveng c817707`, 268/268 corpus pairs):**
   For any instruction with unit prefix `pref` (`P = len(pref)`), `body[P:]`
   is the slot array: `N` words occupy `array[0 .. #M-1]`; `R`/`jmp` words are
   pointer-driven (`@k` encoded in bits `3..1` of `T`/`jmp`, any `k >= #M`);
   and `I` is the MSB-first immediate stream over the slot array (sequential
   reads step over `R` words).
3. **Automatic synthesis in `asm` and `disasm` (`reveng 185f11c`):**
   `isa.synthesize_class(units)` / `isa.synthesize_layout(cls)` /
   `asm.Assembler(synthesize=True|synthesize_only=True)` /
   `disasm.program(..., synthesize=True)` handle every valid hardware ROM
   class directly — probe builders never need to hunt `isa.json` for host
   classes.
4. **Remaining work is purely per-unit opcode semantics:**
   All 268 corpus `(class, body_len)` slot arrays are silicon-verified (`0`
   failures; `0x1e0`/`0x4a8`/`0x6d4` promoted to `measured` in `185f11c`,
   `0x3b0` kept at `{"6": "measured"}` only because its `len=5` fixture carries
   an unverified `ldb5h7` combination). `promote_gate.py` enforces **0**
   partition violations.
- **Do NOT use `0x00a8` (`tnop`) as a `T`-slot filler in multi-transfer probes:**
  silicon testing on `0x6f0` (`BTTTT`) and 109 multi-`T` `(class, body_len)`
  pairs showed `0x00a8` in a later `T` slot suppresses earlier `T` slots
  (whereas `0xffe0` `st r7, [filler]@0` leaves all sibling `T` slots active).
- **8-deep `DT40` register read window (`r0..r7` only):** `r8..r15` are
  structurally unreadable via `DT40` (`D >= 8` value semantics are
  protocol-unadjudicable on the rig; close via decode-grammar mask harvest,
  not `r8..r15` value probes).
- **`0x001F` is a sub-program delimiter, not EOF:** post-`0x001F` blocks
  (e.g., Bank-0/Bank-1 ring clearers in `seg0001`/`seg0002`, or the 34-word
  clearing stub in `seg0004`/`0025`/`0028`/`0042`) are separately dispatched
  housekeeping microcode, not unreachable audio code.
