# Probes v2 — design and pre-registered expectations (2026-12-10)

Design session input: the v1 campaign (`probe_campaign_report.json`,
`probe_journal.jsonl`, 1,225 rows), the S1/S8 law corpus
(`roland-plugout-reveng`: `asm/dspsched.py`, `asm/bad_forms.txt`,
Vol. VI §4.1/§4.2), the residue file `tools/isa_promotion_residue.json`,
`docs/kernels/inferred_layouts.json`, the reference core
(`examples/from_scratch/emu/dspcore.h`/`dspdec.h` via `dspref.py`).

**Ground premise (user-supplied, recorded):** the BMC DSP core silicon is
identical between S1/S8 and MC-101 (peripheral pairing differs). Cycle-level
laws measured there are **baseline hypotheses** here: each confirmation is a
falsifiable probe. A divergence is recorded as evidence against the S1/S8
RE (never papered over), tagged `S1-RE-DIVERGENCE`.

**Expectation law:** every probe below has its expectation written in this
document BEFORE the bench run. Verdicts are comparisons (match / mismatch /
inconclusive), never discoveries. Probes certify at most `measured`.

---

## 1. Rig probe-program model (VERIFIED substrate, 2026-12-09)

One `dspprobe <read_off> <n> <words…>` run executes, in DSP4 program slot:

```
core0: poke DPC4 cells (0x4112_4000+i·4) = seed registers
cold_boot_init()                      # first probe of a boot: loads r0..r7
                                      # from bank-5 DPC A000..A007, MUTES
                                      # DPC4 preload (bench law: re-poke)
[26-word rig preamble]  ld r0..r7 <- [A000..A007]; NOP NOP
[staged probe words]    the host's program, ≤ 32 words (core1 truncation)
[postamble]             register mode: NOP NOP + st r0..r7 -> [0x0010..17]
                        bank mode:     ld cells -> r0..r7, st -> 0x0010..
host: reads DT40 IEEE/RAW mirrors at read_base
```

Laws this imposes on v2 specs (all VERIFIED on the bench 2026-12-09):

* staged probe words ≤ 32 (core1 `min(prog_words, 32)` truncation law —
  a longer program is SILENTLY truncated: the harness must refuse it);
* total staged ≤ preamble 26 + probe + postamble ≤ 52 (buffer 128);
* transfer encoding `R<<12 | 0xFE<<4 | Y`, reference = slot word
  `Y>>1`, full 16-bit `bank<<13|off` reference (VERIFIED bank reads);
* bank-0/1/5 cell addressing repeats every 0x800 (bank-0 alias band
  VERIFIED on silicon); banks 2..4/6/7 use the 13-bit field;
* first probe after a cold boot reads zeros (one-shot `cold_boot_init`
  mute law) — the campaign re-`set_regs`s per seed and the seed's first
  probe absorbs the init (v1 law, exercised 1,225×).

## 2. v1 diagnosis (mechanical, from the journal — why 58 slots read inert)

Recomputed from `probe_campaign_report.json` + `inferred_layouts.json`:

* all 77 probed (class, slot) rows place `0x3CC1` at a template letter
  **A** inside the unit prefix — the probe word decodes as a full ALU op
  (d=3, op=1, x=3, mode=0, y=1) at the slot's word position;
* **58 `inactive`**: r3 = r3_initial at every seed — the instruction's
  net effect on r3 was ZERO. Signatures show two mechanisms:
  (a) the word at the slot is a unit word whose op the rig's flags/mode
  gate mutes (multi-unit classes: the other unit words are all-zero,
  and a zero C/T/M word can gate), and (b) the slot's true unit is not
  the layout-DB letter A (a layout hypothesis, not measured);
* **18 `?`**: r3 = 0.0 at every seed (exact-zero writes: the instruction
  wrote a zero source to r3 — unseeded cells);
* the single `B` (`0x450/slot3`) proves the AB mechanism is sound.

Headline: v1 observed **one register (r3/r4) with unseeded inputs**;
the transport is proven good (bit-exact backward-compat rows), so the
58 inert rows are probe-design blindness, not device silence. v2 fixes
both blindnesses: **seeded input cells** (bank-0 preamble, §4) and
**bank-region readback** (the lift-exemplar mechanism, VERIFIED
non-zero on `c1f4`), plus full r0..r7 observation.

## 3. Expectation machinery (offline, committed pre-bench)

Expectations are generated mechanically by the reference model
`dspref.Machine` (the C core, `dsp_exec1`): the harness builds each probe
program (seed preamble + probe + rig postamble), runs it in the simulator
with the seed values, and records the expected IEEE words for every read
word, per seed. Refusals (`dspref.check` reason non-None, newton-d7
IndexError) record `expected = refused:<reason>` — the device answer
defines reality; the model never over-claims.

Classification per probe (pre-registered):
* **match** — every read word IEEE-equal (±1e-9 float) to the expectation;
* **mismatch** — any word deviates: recorded with raw words, verbatim;
* **inconclusive** — observation equals the no-effect baseline for all
  seeds (probe blind): recorded, never promoted.

## 4. Battery B1 — slot discrimination v2 (77 rows × 12 seeds)

For every (class, slot) row of the v1 report, three probe families:

**F1 `full-obs`** — v1 word set (`0x3CC1` at slot p, zeros elsewhere,
class header) with `read_off 0x10, read_words 8` (all registers, not
just r3/r4). Expectation: the dspref decode of the layout hypothesis.
Pre-registered per-row: `A-law` (r3 = r3+r1) iff the dspref decode of
the row's layout words is the A-unit add; `refused:<reason>` for rows
`dsp_check` refuses; `no-effect` for rows whose decode writes no
register.

**F2 `mode-sweep`** — F1 with the slot word's mode field swept:
`0x3CC1 | (m<<4)`, m = 1,2,3. Pre-registered expectation (Vol. II
immediate law, `isa.json immediate`): mode 1 = 16-bit immediate read
at byte Y of the slot array, mode 2 = 24-bit, mode 3 = 32-bit:
with the following slot words zero, expected r3 = r3 + imm = **r3
(no change) for all three modes** — a mode-coded inert is NOT a
layout-A refutation (distinguishes v1 mechanism (a) from (b)).

**F3 `seeded-write`** — probe program (self-seeding, rig-independent):
```
.class <C>  raw <instance words 1..len-1>     # real catalog instance
```
preceded by the seed preamble `st r0..r3 -> [0790..0793]` (4 stores,
12 words: the rig seeds the REGISTERS per seed, so the preamble seeds
the CELLS from them), the probe instruction's result stored to the
witness cell `st r3 -> [079e]` (3 words), and register read r0..r7
(rows whose instance + preamble + witness exceed the 32-word staging
cap get no F3 — recorded by omission). Where the class's first
catalog instance carries reference slot words (T letters), the harness
also emits a **bank-mode read** of each referenced window (the lift
mechanism, same instance, `read_off` = the reference cell).
Pre-registered expectation: the dspref simulation of the whole program
(cells 0x0790.. seeded; referenced windows seeded with the cell-index
value `c` so any write is distinguishable).

Budget (agenda as built, `--selftest2` verified): **4,803 probes** —
B1 4,620 (77 rows × 12 seeds × {f1, f2×3, f3}), B2 48, B3 60, B4 72,
B0 1, L7 2; 3,843 with numeric model expectations, 960 model-refused
(`selftest2` runs the whole fake campaign: agenda determinism, 100%
match classification, resume, crash-pause). ≈ 1.7 h at v1's measured
~1.3 s/probe, fully resumable. Deliverables: this doc (pre-bench
commit), harness

## 5. Battery B2 — residue discriminators

**B2a `0x1e0` vs `0x170`** (collision pair, `isa_promotion_residue.json`):
probe the measured `0x170` exemplar `2e05 0403 4503 afe0 8404` and the
layout-DB `0x1e0/len3` exact word `4005 00fd e9cd` (and len4 instances),
each as its own probe, register read r0..r7 + bank read of referenced
cells. Pre-registered expectations:
* `0x170` (measured AAT): the dspref decode of the exemplar — VERIFIED
  semantics; expectation = the simulated registers (exact words);
* `0x1e0/len3`: dspref refuses it (`undecodable instruction` per the
  residue evidence: the class is not in the measured template table) →
  expectation = `refused:undecodable`; the device answer defines the
  semantics (this is the discrimination: if the device runs it and the
  words match the 0x170-law decode family, the 0x170-shape reading is
  CONFIRMED for those instances; if it hangs, record crash-pause).
* discriminator pair (pre-registered): words that the 0x1e0 mask pattern
  pins (`[[0xBFC8,0],[0x8000,0],…]`) run at both headers; equal device
  results on both headers ⇒ the classes are functionally identical =
  alias; differing ⇒ distinct encodings, promotion stays excluded.

**B2b `0x0d0` mac coefficient mode** (layout AA, 37+20+4 instances;
fields d 5..14, op 4..7 = MAC forms): probes sweep the coefficient
selector (op1 bit pattern, Vol. II §7: op1 bit0 negates P1, bit1 adds
W, bit2 adds P2; op2 = 001 multiplies in the W modes) with X, Y, Z, C,
W cells seeded (`mac` reads immY/immC/immW from slot bytes).
Pre-registered expectation: `dspref` mac-exact path (128-bit integer,
truncate toward zero on the RAW grid — `mac_exact`): expected register
words computed per seed, bit-exact (this is the silicon's truncation
law; a one-LSB deviation is a MISMATCH row, recorded verbatim).

**B2c `0x440` / `0x320` amp classes** (fitting exemplars): re-run the v1
exemplars with the bank reads v1 ran (`c1f4 8`) — v1 VERIFIED the
non-zero stable read `bce00000/87000000`; v2 adds the register read
(seed-preamble + full r0..r7) and the exemplar's other windows
(`c1f4+0x14i` law). Expectation: dspref simulation (status `fitted`
semantics — these certify at most `measured`).

**B2d Thru E-cell (v1 `e930` read zero)**: v1 probe `0a02 8ee0` is a
2-word truncation of a 3-word reference class (`0x050/len3`): the
store's reference slot word is ABSENT, so the store target is
undefined — v1's zero read is explained (recorded). v2 probes the full
catalog instances of class `0x050` (the `0x0EE0`-style store words with
their reference words), enumerating the E-region target cells decoded
from the instance references; reads each target window in bank mode.
Pre-registered: dspref simulates the store to the decoded cell
(expect the seeded value there; the rest of the E window keeps its
seed pattern).

## 6. Battery B3 — refusal-family representatives

The 7 `dsp_check` families, counted over the catalog this session
(`dspref.check`, noop_w = 0xFF70): **4,045 refused of 121,002 catalog
instructions**. Family totals (mechanical): unit-B-no-visible-effect
**2,130**, transfer-mode-not-measured **1,849**, f5Y-counter **34**,
undecodable **16**, X9bY-from-skippable **16**. (The handoff's 6,298
population is a census figure under a different aggregation; the
reconciliation is a fit-session item, recorded, not adjusted here.
The divseed/sqrt-split/40TY/delay-tap families score 0 in the catalog
decode at this noop_w: they get synthetic representative vectors.)

| family | reps | representative vector set |
| --- | :-: | --- |
| `f5Y counter (reads 0 on the master)` | 30 | `ff59` exemplar `2c04 0406 1446 ff59`, multi-seed |
| `unit-B form with no visible effect` | 2,130 | `0a02 ff71` (1,106 of the family) |
| `transfer mode not measured` | 1,849 | `b809 1ed0 7c0e 0a80 …` (1ed0/0a80 pair), `3e07 0ff0 …` |
| `X9bY from a unit a condition can skip` | 16 | the seg58 row `96ce … c9b3 …` |
| `undecodable instruction` | 16 | newton d7 (v1 ×12 ran; `dspcore.h:323`), + the 0x1e0/len3 word (B2a) |
| `divseed with Y on r(d)/r(d+1)` | 0 (synthetic) | divseed word, y = d field |
| `sqrt split Y on r(d+1)/r(d+3)` | 0 (synthetic) | sqrt-split exemplar |
| `40TY with an imm32 (reads 0)` | 0 (synthetic) | `40ty` + imm32 slot |
| `delay-tap request with a store register` | 0 (synthetic) | `A9..` store-reg form |

One representative per family, 12 seeds, register read r0..r7.
Pre-registered expectation: `refused:<reason>` = the model performs it
"best effort" and flags it; the expectation recorded for classification
is the **model's simulated effect** (dspref runs it; the reason marks it
unmeasured), so a device match = **the model's best-effort effect is
measured-confirmed** (promotion-eligible to `measured` by the fit
session); a device hang = crash-pause (these are catalog instructions
that run in vendor segments: expected non-hang; a hang is a first-class
observation, recorded verbatim).

## 7. Battery B4 — scheduling-law confirmations (S1/S8 baseline hypotheses)

Each row: probe design + the S1/S8 evidence it re-tests + the
pre-registered expectation. Divergence ⇒ tag `S1-RE-DIVERGENCE` with the
raw words; never adjust expectations mid-run.

**L1 flag-write → condition gate (same instruction uses OLD flags).**
`program.rs:341` evaluates all conds from `self.flags` BEFORE unit
execution; flag updates merge at instruction end (`program.rs:453`).
Probes (class 0x3a8 `ACCTR` shape, condition at slot 2, A-unit at
slot 1, instruction pair so the flag producer is the PRE-instruction):
* P0: flag set by instruction 1 (A-unit `3cc1`), cond gates slot 1 on
  that flag → r3 = r3 (gated) — expectation: gate uses the producer's
  flags, i.e. gating takes effect in the instruction AFTER the writer;
* P1: same cond, flag cleared by instruction 1 → r3 = r3 + r1.
The pair (P0, P1) is self-calibrating; the law claim is the
**distance-1 producer→gate behavior** (VERIFIED on S1 per
`dspsched.py` cond semantics).

**L2 `HSET_HOLD = 2`** (S1 rule §4.2-2: an indexed load uses the
register its `hset` named **as it is at load time**; do not write it
between). Probes: `hset h6, r1` ; `mov/write r1` ; `ldidx r0, 3` at
distances 1 and 2. Expectation (from `dspsched.py hset_src`): a write
to the source register between `hset` and the indexed load changes the
index — probe pair (no-write / write-at-distance-1) must show
**different** index results; equal results falsify the law here.

**L3 `HSET_DIST = 2`** (S1 rule §4.2-5: distance `hset`→indexed load
= 2 suffices): `hset h6, r1` + `ldidx r0, 3` at distance 2 →
expectation: indexed load uses h6 as set (dspref: base = h6·16384 +
off, bank 5, `0xA000 | (ia & 0x3FF)` wrap law — the exact expected
cell value per seed).

**L4 single indexed load per instruction** (S1 rule §4.2-3: `ldidx
r1, 0 | ldidx r2, 1` gives BOTH the word of the second): probe the
pair, expect both r1, r2 = the second load's cell (S1 signature;
MC-101 equal-cell answer = CONFIRMED; distinct answers = divergence
recorded).

**L5 `LAT2 = 0`** (S1 rule §4.2-5: loads and the SFU at distance 1
are fine; the LAT2=1 2-cycle option was never needed on S1): probe
`ld r1, [cell]` → consumer A-unit `r3 = r3 + r1` at distance 1 (no
NOP pad). Cell 0x0791 is first re-stored with r0's seed, so the fresh
value (= seed r0) and the stale register value (= seed r1) differ.
Expectation: consumer sees the FRESH value (dspref
sequential semantics). Fresh ⇒ LAT2=0 CONFIRMED (scheduler default
stands for MC-101); stale ⇒ `S1-RE-DIVERGENCE` (MC-101 wants LAT2=1).

**L6 bank-0 wrap perspective probe** (S1 §4.2-6: DSP-A slave bank 0
wraps at 0x0400; MC-101 DSP4 VERIFIED the 0x800-repeat alias 2026-12-09):
store `0x0410`, read `0x0C10` in the same probe → MC-101 expects the
written value (0x800 law). A 0 ⇒ MC-101 follows the slave 0x400 law =
evidence the 12-09 alias VERIFIED row must be re-read; this probe
disambiguates.

**L7 bad-forms sweep (CRASHY, gated on B0).** The 18 forbidden groups
of `asm/bad_forms.txt` (max|max, min+min, ph_* pairs, family:minmax
pairs, e/shift/sfu/abs/macp2 same-family pairs, `mac_*c[123]:* + *:*`,
`mac_p1:imm/i32 + *:imm/i32`), assembled to real words (verified
encodable: e.g. `1903 d442 e483` = max|max fused). Pre-registered
expectation: **the group hangs the DSP4 slot** (the S1 law transfers
under the identical-silicon premise); per group the outcome is
hang(crash) / runs(mismatch = MC-101 tolerance evidence, recorded).

## 8. Battery B0 — respawn verification (gates B4/L7)

One controlled known-bad probe (the `max|max` group, `1903 d442 e483`)
→ expect a hang (crash-pause). Then, after the user power-cycles:
rerun the identical v1 sanity vector → expect PASS (the slot re-spawn
law proven ×1,225 on clean probes now tested against a REAL hang).
If the respawn fails (device dead, sanity fails, the slot wedged),
**L7 is CANCELLED**, the crashy agenda stays gated, and the rest of
the batteries proceed.

> **B0 gate result (2026-12-10 bench, recorded after the pre-registration
> above):** the gate probe `1903 d442 e483` (max|max) did NOT hang: it
> ran and answered, leaving every register at its seed value (inert);
> the model predicts r5/r6 writes → MISMATCH. Verdict: the S1
> forbidden-form hang does not transfer to MC-101 for this group
> (`S1-RE-DIVERGENCE`, inert-on-silicon reading); B0's respawn question
> is moot (no hang occurred), the slot stays healthy, and L7 proceeds
> as a SAFE 12-seed battery (crash-pause armed as ever).

## 9. Battery B5 — fitted confirmations

The census fitted population (1,281 instructions, `roundtrip_census.json`)
and the isa.json `fitted` class variant (`bic` family,
`instructions[1].variants[16]`: `b11_8 = 14`, e_family 1, D ≥ 8):
`bic r3, r1, r2` → `0a02 be42` (written into the witness register r3;
VERIFIED-assemblable). Probes: the
fitted semantics (`rD = rX & ~rY`-family law per the fitted entry) at
12 seeds, register read. Expectation: dspref's simulated effect for
the fitted variant (its semantics are the fitted model): a match
promotes the census class `fitted → measured` in the FIT session only
(this session records, never promotes).

## 10. Harness v2 (`tools/probe_campaign.py` extension)

* `--build2`: emit the v2 agenda (JSON) from the v1 report +
  `inferred_layouts.json` + catalog instances (`gen_prog_golden.program_insns`)
  + `dspref` expectations (lazily imported; offline).
* Journal: `docs/kernels/probe2_journal.jsonl`, same laws (append-only,
  done/crash lines, resume, crash-pause exit 3, journal NEVER edited).
* Runner: same seed-grouped loop, same cold-boot law (re-`set_regs` per
  seed group); refuses any probe program > 32 staged words at BUILD time.
* Classification at `--report2`: per probe `match` / `mismatch` /
  `inconclusive` against the recorded expectations; per battery rollups
  (slot verdicts, family verdicts, law CONFIRMED / S1-RE-DIVERGENCE).
* `--selftest` v2: FakeProbe serves the recorded expectations (so the
  selftest passes 100% match offline); the crash-pause and resume paths
  re-exercised on the v2 agenda; mismatch/inconclusive classification
  checked with a rigged fake.
* `--skip <id>`: quarantine law — a probe that crashes twice is
  recorded in task_G9_5 and skipped via `--skip` on rerun.

## 11. Run order, budget, deliverables

Bench order: preflight (console sha vs HEAD, sanity) → B0 (gate) →
B1 slot v2 → B2 residues → B3 refusal reps → B4 laws L1–L6 → L7
(if B0 passed) → B5 fitted → `--report2` → task/board entries.
Deliverables: this doc (pre-bench commit), harness
v2 + selftest, `probe2_journal.jsonl` + `probe2_campaign_report.json`,
per-battery verdict entries, board sync. **Fit/promotion is NOT this
session**: the report feeds the offline promotion session
(isa.json `inferred → measured`, `dspcore.h` refusal extensions,
encoders for the lift classes).
