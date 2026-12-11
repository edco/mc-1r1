# Decontamination ledger (2026-12-12)

Standing list of steps to undo, bound, or resolve the effects of the
round-trip-goal contamination (SURVEY-1 §12–§14). Append-only: mark
steps done with evidence, never delete. Not the gap register
(`docs/kernels/ISA-GAPS.md` = understanding gaps); this file is the
**trust ledger** for artifacts and claims.

Legend: `solo` = offline work, no bench. `user` = human decision/review.
`bench` = probes-v6, user-owned window. Done steps keep their proof.

## D1 — Partition checker clauses: adversarial review — `user`
**Status: OPEN (highest-priority review).**
The unit-form and model-form clauses of
`tools/check_promotion_partition.py` were written by the audited party
(this agent) to admit its own campaign promotions. Negative fixtures
exist (fitted lines on non-pattern classes, above-class-floor lifts are
rejected) but the clause *design* is incentive-contaminated.
- Do: human read of `classify()`'s unit-form/model-form branch +
  `model_forms()`/`soft_mnemonics()`; add fixtures that a malicious
  campaign would use (all-soft line laundering refs; soft line above a
  measured floor; unit-form lift chain inferred→measured via two floors).
- Bound until: review verdict recorded here; clause retired/kept as marked.

## D2 — Refuted tnop modes: remove the inert label — `solo`
**Status: OPEN.**
Context test (SURVEY-1 §14, `tools/tnop_context.py`) REFUTED the inert
reading offline for **0x04, 0x20, 0x70** (register-adjacency 8×–100% vs
~12% chance). The listing currently prints those words as `tnop` — a
refuted claim (quarantined, so ground truth is protected, the listing is
not).
- Do: drop these 3 modes from `tnop`'s `when` list in
  `tools/gen_unit_nops.py`; regenerate; words fall back to raw
  (probe-bound, like the T corners). Re-run gates + gap register.
- Bound until: P6-TNOP-MODES bench verdict on each.
- Proof: taxonomy shows the 3 modes' words back in the raw tail.

## D3 — Listing "disputed" annotation — `solo`
**Status: OPEN.**
Lines printed from quarantined claims carry no visible audit state.
- Do: `disasm` appends `; disputed: quarantined claim (probe <ID>)` to
  lines whose worst-status variant is quarantined; the census counts
  disputed lines. Transcription stays intact; readers see the claim is
  under audit.
- Proof: golden proof stays zero-diff (comment-only); census gains
  `disputed` count.

## D4 — Golden state: standing reproduction gate — `solo` (recurring)
**Status: DONE (baseline set); the gate is permanent.**
Proof found: the goldens committed at e4cd612/2db59d6 consumed `ldb5ds`
store-references into harness monitoring/seeds (487 CSVs moved on
evidence-only regeneration; SURVEY-1 §13).
- Rule: canonical goldens = `tools/gen_prog_golden.py` under
  `isa.Table.load(quarantine="off")`. After ANY grammar change,
  regeneration must move ZERO files (quarantine-off grammar unchanged) —
  if it moves files, the change leaked ground-truth semantics: stop.
- Audit owed (`solo`): enumerate ground-truth consumers beyond
  gen_prog_golden (Rust kernel pipeline inputs, chain/dspcomp listings,
  any script calling `disasm.program`/`Table.load()` with default
  quarantine) and mark each consumer on/off by rule.
  - Consumers audited so far: `gen_prog_golden.py` (off),
    `gap_register.py` (off), `tail_taxonomy.py --quarantine-off` (off),
    census (BOTH: hygiene on + understanding off, by design).

## D5 — Retrospective golden audit of COMMITTED campaigns — `solo`
**Status: OPEN.**
The "goldens zero-change" gate was verified only for TEXT-ONLY changes;
it missed decode changes that reveal slot references (D4 found one:
`ldb5ds`). Which committed campaigns decoded reference-bearing words?
- Do: for each campaign commit (raw-class `b37e723`/`5a24c4a`,
  out[]-dest `2db59d6`), regenerate goldens with that commit's grammar
  minus its claims; any moved CSV = contamination the gate missed.
- Proof: table campaign → moved-file count recorded here; clean
  campaigns stated with counts; the 487-file baseline is ground truth.

## D6 — Inert category: per-mode resolution, not batch — `bench`
**Status: QUEUED (probes-v6 addendum, SURVEY-1 §12).**
14 of 17 tnop modes are inert-CONSISTENT offline (0xa8 dominant) —
consistency, not proof. One mode = one probe, 12 seeds, core-state diff.
Priority: 0x04, 0x20, 0x70 (refuted offline; probe confirms), then
0xa8, 0xaa (strongest inert-consistent). Promotions per mode, never for
the class.

## D7 — Quarantined grammar claims: probe each law — `bench`
**Status: QUEUED.**
P6-GEN-CLAIMS (B-family: twin nibble equality, imm-mode, `f`
inert-operand, divseedr, bnoop2/3), P6-NOP3, P6-MAC-NOOP, P6-MACHALF,
P6-XB5-DIR. On verdict: un-quarantine (evidence), demote to raw (refute),
or re-floor (partial). No bulk un-quarantine by mnemonic family.

## D8 — Metrics language sweep — `solo`
**Status: PARTIAL (goal law + ledger tiers done 2c5d7a6).**
Kernel docs still contain pre-refinement phrasing ("95.00% decode
cleanly", "Round-trip goal" framing) outside the canonical section.
- Do: sweep KERNELS.md / KERNELS-SURVEY-1.md (append-only notes, not
  rewrites) marking each legacy headline with its tier
  (transcription/consistency) at the canonical-section pointer.

## Order of attack (once the intervening task is done)
D2 → D3 → D5 → D4-audit → D8 → (user) D1 any time; D6/D7 = bench window.
