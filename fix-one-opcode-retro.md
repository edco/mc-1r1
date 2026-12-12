# Session retrospective: `fix-one-opcode.json`

Analysis of the ~141-minute session (153 messages, 9 user turns) that took the one
inferred-floor op of seg 1458 (`mac_p1wc3r r4, r5, #0@8:32, #0@4, r1`, words
`580d 4978`) from unknown to **measured** (`dest = rX·Y + rK·C`, two-product MAC).

Message indices below are 0-based indices into the `messages` array of the JSON file.

---

## Phase timeline

| # | msgs | phase | wall time | outcome |
|---|------|-------|-----------|---------|
| 1 | 0–4   | fast reusable kernel stats script | ~1.5 min | `tools/kernel_stats.py`, 17.8 s cold for all 1,567 segments |
| 2 | 5–9   | pick most-decodable sub-100% segment | ~0.5 min | seg 1458, 99.32 % (147/148 lines), 612 ops |
| 3 | 10–17 | semantic Rust model | ~2 min | `dsp-model/kernels/semantics/k1458_fx.rs` (stereo modulated-delay FX) |
| 4 | 18–31 | deduce the unknown op from semantic context | ~3.5 min | inertness **refuted** by dataflow; law constrained by measured twin |
| 5 | 32–69 | probe design (`P6-MACNULL-WC3R`, 200 probes) | ~15 min | generator + fit + bench integration; **bug-saga, biggest waste** |
| 6 | 70–95 | run on device + analysis | ~9 min | run 1 poisoned substrate; run 2 → **two-product law, 175/200 bit-exact** |
| 7 | 96–113 | post-compaction replay + duplicate cleanup | ~3 min agent + user friction | **pure waste** (duplicate commit + verbatim re-echoed summary) |
| 8 | 114–152 | close the remaining encoding question (25 m5 misses) | ~16 min | 186/200 under one law, K=7 magic mode found, **measured gate PASS** |

Phase 5 dominates the design cost (15 min, 34 k reasoning tokens); phase 8 has the
most reasoning (45 k). Total tool *execution* was only ~111 s — virtually all time
was model turns, so waste = wasted turns/cycles, not compute.

---

## Key insights that pushed the process forward

1. **Shard + cache the decode, and make it a committed script** (msg 3). Per-segment
   decode is independent → `ProcessPoolExecutor` over 14 cores with a decode cache:
   17.8 s cold for all 1,567 segments, an order of magnitude faster than the previous
   ad-hoc search. This directly satisfied the user's speed requirement and made every
   later tally question a millisecond query of `kernel_stats.json`.

2. **Dataflow tracing as the semantic test** (msg 19). "If every consumer of that op's
   output is visible in the segment, the signal path constrains what the op can do."
   r4's *only* writer in seg 1458 is the unknown op, and r4 feeds the lane-B biquad
   recursion multiplicatively ⇒ inertness is *impossible*. This turned the op from
   "unknown" into "must compute a biquad-seeding product", which is what made a
   falsifiable probe design possible.

3. **Vacuity awareness: captured-RAM parameters are all zero** (msgs 25–27). The
   golden seg-1458 readbacks are equal on all 65 samples only because the op's
   immediates are zero in captured RAM — a weak signal. Insight: the *probe must
   carry its own non-zero immediates in the probe words*, so the vacuity problem
   cannot recur. This shaped the m2 stage of the probe design.

4. **Self-verifying probe words via disasm round-trip** (msgs 42, 46, 49). The
   generator *asserts* every probe word decodes back to the intended unit text;
   "layout claims are machine-verified; a wrong word fails generation, not the bench
   run." This policy is what ultimately caught and contained the whole word-layout
   bug saga (see waste #2).

5. **The length nibble** (msg 48). `0x580d & 0x1f == 13` ⇒ wc3r is a **13-word**
   instruction; the first probe layouts truncated it at 10 words. One observation
   that unlocked the correct probe structure.

6. **Co-unit words are load-bearing for the variant** (msgs 49–50, recorded as a
   "free family fact"). Zeroing co-units makes the word decode as `mac_p1wc0`, not
   `mac_p1wc3r` — so the probe carries seg 1458's co-units rewritten as harmless
   scratch stores. A by-product of the probe design that is itself ISA knowledge.

7. **When fields cross nibble boundaries, harvest empirically instead of parsing**
   (msgs 57, 59, 61). K lives in the high nibble of the slot-0 data word; X is *not*
   a clean nibble. Fix: one 64 K disasm sweep harvests the `(D,X) → word[1]` map,
   self-verified and cached — replacing all nibble-guessing with a machine-derived map.

8. **Smoke-test the fit gates on a synthetic journal before touching the bench**
   (msgs 62–64, validated again at msg 99). A fake journal simulating a winning law
   proved the candidate-law grid discriminates down to `mul_chain_rne` and that both
   promotion gates fire. Also: the gate must compute a **global** law fit (one law
   consistent across all probes), not per-stage uniqueness.

9. **The rig's substrate can be poisoned, and selftest can't see it** (msgs 82–91).
   poke/peek isolation showed the DPC4 cells live but the preload path dead; the
   firmware law (preload = `ld` preamble from the bank-5 DPC4 window, msg 86) plus a
   recorded rig law in `tasks-gap/task_G8_3.md` (msg 89) identified a poisoned boot.
   A 2-probe **preflight canary** was added to `probe_campaign.py`, and the re-run
   proved the poisoning is transient/timing-dependent (a third data point amending
   the recorded rig law).

10. **The decisive law discovery: `dest = X·Y + K·C`** (msg 95). All six candidate
    laws fit 0/12 on run 2 with a healthy substrate — treated as a *discovery*, not a
    failure. Mining the raw readbacks showed a **two-product MAC** (X times
    Y-immediate + register-coefficient K times C-immediate) fitting 175/200 bit-exact,
    100 % of clean stages m1–m4. The twin-deduced `X·K + Y + C` form was itself
    refuted (1/200) — the device, not the deduction, is the arbiter.

11. **Fit in the device's number-format (RAW) domain, not IEEE bits** (msg 125).
    The register file stores the ISA number format; the IEEE DT40 view is a converted
    mirror that reads garbage for K7-mode writes. Re-fitting with `raw_value`
    collapsed the remaining scatter into a consistent story.

12. **Law-fit over all (source, coefficient) register pairs to see which registers
    the device *actually used*** (msgs 118–122). This confirmed the swept
    register-field encoding is correct (fitted pair == intended pair on every probe)
    and exposed the stale-preload seed0 artifact: the device matched the law exactly
    against the stale registers *actually in effect*.

13. **Mine prior campaigns for free data** (msg 133, via msg 132's grep). The v3
    campaign had *already* probed `mac_mac_p1wc3r` with known register vectors —
    independent device data for the same op, decodable offline at zero bench cost.

14. **K=7 (`0x7f00`) is a magic encoding** (msgs 122–126, final in 151). All-ones K
    field ⇒ coefficient taken from r7's *post-write* value, with an observable r7
    self-write. Found only because the design included a full (D,X,K) field sweep.
    Carved out as a recorded special mode — an honest split, not a patch.

15. **Harness hygiene: restore registers after custom-reg probes** (msg 102).
    Custom-regs probes leaked stale registers into later probes of the same seed
    bucket; the fix (restore) later explained the 10 seed0 m5 misses without blaming
    the op.

---

## Where time was wasted

### 1. The probe-word generator bug-saga (msgs 46–65, ~7 min, ~15 patch cycles)
The single largest waste. The first generator was written from **guessed** word
layouts, then fixed one bug per cycle, each cycle ending in `Exit code: 1`:
- 10-word layout truncating a 13-word instruction (msg 47→48),
- `WC3R` constant set to `0x4978` (a unit word) instead of `0x1f00` (slot-0 data) (51),
- assert string missing the co-units (52),
- data-pair order (C,Y) vs (Y,C) (53),
- register fields swept in the wrong word: D/X in `word[1]`, K in the slot-0 data word —
  discovered through **five repeated brute sweeps** (54–58),
- `words13` hard-coding the unit word so the family builder couldn't vary it (60),
- X is not a clean nibble — abandoning direct construction back to the empirical map (61).

*Root cause:* ISA word-layout knowledge was guessed up front instead of being
harvested from the codec/disasm machinery first. The eventual architecture
(disasm-asserted generation + empirical dx-map) makes all these bug classes
impossible — the lesson was learned about ten cycles late. A full rewrite after the
first two layout failures, using the verified layouts from msg 49, would have
skipped most of the saga.

### 2. The poisoned first live run (msgs 73–76)
`--selftest` was green, so the 200-probe campaign launched — onto a
poisoned-DPC4-preload boot. All 200 rows were garbage (m1 readbacks 0.0, custom-reg
stages junk), wasting ~24 s of bench time and polluting the journal with 200 dead
lines. The selftest passed because it never exercises the custom-register preload
path. The preflight canary (msg 90) was the right fix — added only *after* the
failure. A preflight of 2 preload probes before any campaign is cheap insurance.

### 3. Post-compaction replay and the duplicate commit (msgs 96–113, ~3 min agent + user friction)
After the compaction at msg 96, the agent resumed as if still in the design phase
and **re-did work already committed in `0e2b952`**: re-patched `fam_words`/dx_map,
re-wrote the fit/report stage, re-wrote the design doc, re-appended a survey record,
and produced commit `016812f` with the *identical commit message*. It then echoed
the old closing summary **verbatim** as if new. The user noticed (msg 109), and
messages 108–113 were spent diagnosing and explaining the duplication. Direct cost
is small, but it burned user trust and required a user turn to clean up.
*Root cause:* compaction landed mid-flow with no explicit "state checkpoint" — on
resume the agent replayed its last recorded steps instead of checking `git log` /
`git diff` first. Rule to add: after compaction, reconcile against repo state
(`git log --oneline`, `git status`) before re-doing any step.

### 4. API/path discovery churn against `roland-plugout-reveng` (msgs 20–22, 36–45)
Roughly 12 short shell calls to learn the codec/isa/disasm API by trial and error:
a `FileNotFoundError` from the wrong reveng path (msg 20, "Path slip"),
`AttributeError: 'Form' object has no attribute 'cls'` (41), `list` vs `dict`
confusions (45), repeated signature greps (36–40). Productive in aggregate — it
found the codec as the authoritative encoder — but each fact cost a round trip.
A one-page API cheat-sheet for `isa.py`/`codec.py`/`disasm.py` checked into
`mc-1r1/tools/` would compress this to one read in future sessions.

### 5. Substrate-debug fumbles (msgs 79, 83)
Small: `ImportError: DspProbe` (class is `Mc101Probe`, msg 79) and console
`peek` invoked without the required word count (msg 82→83). Two dead calls inside
an otherwise efficient diagnostic chain.

### 6. File/location hunting in the closing phase (msgs 119, 123, 126–134)
- `ImportError: cannot import name 'seeds'` (119) and a `NameError: f32` scope bug
  in a heredoc patch (123) — self-inflicted one-call retries.
- Six consecutive calls (126–131) hunting where `isa.json`/`inferred` status and the
  v3 probe data live, with mixed working directories, plus a fumbled Code Mode call
  (`ReferenceError: shell`, msg 131) — one `grep` tool call (132) instantly found
  the gold (v3 data). Searching with the right tool first would have saved 5 calls.
- The first v3 extraction attempt produced no output (133), needing two more probes
  of the data file shape (134–136).

### 7. `report()` refactor churn (msgs 137–144, ~8 calls)
Adding v3-journal support to `--report` proceeded as seven sequential micro-patches
(signature, `--agenda` default x2, imports, gate key mapping) each run and each
partially failing, before the final working state (144). Writing the new report
entry points top-down, once, would have taken 2–3 cycles.

### Cross-cutting pattern: heredoc string-replace patching
Throughout (especially 47–65 and 137–144), fixes were applied as inline
`python3 - <<'EOF'` scripts doing exact-string `s.replace(...)` on the tool files,
one bug per turn. It self-checks (asserts) but serializes debugging: every layout
bug costs a full model turn. After the second consecutive failure on the same file,
a full rewrite of the affected function via `write` would converge faster.

---

## What worked well (keep doing)

- **Pre-registered gates and refutation outcomes** (design doc, msg 66): the session
  could treat "all laws 0/12" as a discovery, and the final promotion (msg 151)
  followed the pre-registered gates mechanically — no goalpost moving.
- **Offline validation before bench time**: fake-journal fit tests, disasm-asserted
  words, selftest — the design phase "consumed no bench time", and the only wasted
  bench time was the un-canaried first run.
- **Bounded honest splits**: K=7 carved out as a recorded special mode; the 10 seed0
  misses attributed to a harness artifact with a reproduction, not patched away.
- **The overall pipeline** (tally → pick most-decodable → semantic Rust → dataflow
  deduction → probe → law fit → gate promotion) closed a previously-unknown op in a
  single session: `inferred → measured`, family law `measured` for K∈{0..6}, G4 gap
  in `k1458_fx.rs` resolved, `make test` green (1575+114+19+3).

## Actionable take-aways

1. Harvest ISA layout facts (length nibble, co-unit requirements, field maps) from
   the disasm machinery **before** writing probe generators; assert every generated
   word by round-trip decode.
2. Run a **preflight canary** (poke/preload/readback, 2 probes) before every live
   campaign; extend `--selftest` to cover the custom-register preload path.
3. After any **compaction**, reconcile with `git log`/`git status` and the journal
   before performing any work; never re-emit a summary without checking it is new.
4. Check in an **API note for `roland-plugout-reveng`** (isa/codec/disasm entry
   points, correct repo-relative paths) to end the per-session discovery churn.
5. Prefer a **rewrite over incremental string-replace patches** after the second
   consecutive failure on the same script.
6. Always index **prior probe journals** (v3/probe3/g9_5) first — legacy runs are
   free device data.
