# Task G8.1 — Vendor Parity Harness: Golden Vectors for Every Observable Output

- **Severity:** P0
- **New phase:** Phase 8 (parity harness, bench probes, open RE items)
- **Depends on:** G1.3, G2.1, G3.4 (first consumers)
- **Blocks:** every `G*` task’s Done gate (TASKS-GAP §12 law 1)
- **Files:** new `shared/tests/parity/`, new `xtask/src/parity.rs`, new `tools/parity.py`, `mc-1r1/docs/PARITY.md`
- **Spec sources:** `mc-1r1/TASKS.md` Design Law 1 (bit-identical observable
  output); `mc707-toolbox/docs/MC707-SYSEX.md`; `mc707-toolbox/src/*` (JS
  reference decoders); manual (tables used as label/range truth)

## Gap in current code

There is **no parity contract**. The 103 host tests assert **self-consistency**
(round-trip, invariants, “no panic”, plausible values) — nothing is pinned
against **stock MC-101 / MC-707 output**. Concretely:

- No golden SysEx captures (RQ1 → DT1 byte sequences, block-crossing splits,
  relabelled reply addresses, quirk timings).
- No stock `.mpj` / `.mvc` / `.sdz` fixtures to diff the vendor codecs against.
- No MIDI TX traces (clock rate, PC/bank order, CC numbers) to pin G2.4.
- No LCD/LED frame snapshots (16×2 text + 100-channel LED stream + icon rows) —
  the UI has 20+ tasks (G5.x) whose only ground truth is prose in the manual.
- No DSP coefficient / math vectors (env time curve, SVF coefficients, LFO
  shapes, mod-matrix gains, comp/EQ coeffs, oscillator spectra, PCM rate words).
- No fixture policy: what is committed, what is hash-only, how a fixture is
  regenerated, and how a fixture failure is triaged.

Without this harness every `G*` task’s “Done” is an opinion (TASKS-GAP §12
requires an observable-output golden per task).

## Required behavior

1. **Fixture layout** (`shared/tests/parity/`): `sysex/` (request/reply pairs as
   hex + metadata JSON), `project/` (stock `.mpj`/`.mvc`/pack files,
   licensed content **not committed** — record SHA-256 + size + a regeneration
   recipe), `midi_tx/` (timestamped byte streams per flag combination),
   `display/` (16×2 text frames + LED frames + icon rows as structured JSON),
   `dsp/` (coefficient vectors, math fixtures, per-kernel impulse/sweep
   responses — the **kernel A/B category**: per G9.1 catalogue entry, the
   vendor kernel's impulse/swept-sine/noise/level-sweep captures at
   documented param settings, consumed as the Done gate of every
   `tasks-gap/kernels/*.md` spec in G9.3), `panel_wire/` (recorded Ch 4
   RX/TX traffic logs consumed by the G8.4 completeness freeze test),
   `params/` (descriptor tables extracted from the manual +
   `ZENCORE-PARAMETERS.md` as machine-readable data).
2. **Reference-decoder cross-check**: run the MC707-Toolbox JS (`mpj-read.js`,
   `zen/*`) over fixtures and compare with the Rust decoders field-by-field
   (`tools/parity.py` shells out to `node` in CI; the JS is the second
   independent implementation of the same formats).
3. **Manual-derived tables**: a generator that parses the manual’s parameter
   tables into `params/*.json`, consumed by G1.3’s descriptor build and by the
   G5.x screen snapshot tests (so label/range drift fails CI, not the bench).
4. **`cargo xtask parity`**: one command that (a) verifies every fixture’s
   hash/size, (b) runs all golden tests, (c) reports per-category coverage, and
   (d) fails on drift with a readable diff (hex/JSON diff, not a panic).
5. **Bench capture kit** (`tools/parity.py` subcommands): `capture sysex`
   (serial/USB MIDI sniffer with the ≥30 ms reply-pacing rules), `capture midi-tx`
   (DIN + USB, timestamped), `capture audio` (loopback via the DAW, level/
   spectrum normalization documented), `capture display` (panel-trace log →
   frame reconstruction using the existing LCD trace taps), and a documented
   A/B rig (stock MC-101 ↔ mc-1r1 on the same MIDI clock / audio interface).
6. **Coverage gate in CI**: each `G*` task in `TASKS-GAP.md` must list its
   fixture path in a table (`.github`-style check or an `xtask parity
   --coverage` report); a task without a fixture is reported as not-parity-tested.
7. **Determinism law**: fixtures are byte-stable, tests are order-independent,
   no network access in CI, no licensed bytes committed, and float comparisons
   use documented tolerances (per category, e.g. coefficients ≤ 1e-6 relative,
   audio landmarks ≤ 3 %).

## Acceptance gates

- [ ] Repo: the fixture layout exists, is documented in `docs/PARITY.md`, and
      `xtask parity` runs in `make test` (or as an explicit `make parity`) with
      a coverage report naming every `G*` task.
- [ ] Host: ≥ 20 SysEx golden pairs (incl. mid-parameter request → silence,
      block-crossing → 2 packets, relabelled collisions, MFX-type write →
      params zeroed at t+150 ms).
- [ ] Host: ≥ 3 stock `.mpj` + ≥ 3 `.mvc` fixtures with byte-exact round-trip and
      JS cross-check passing.
- [ ] Host: MIDI TX golden traces for all 6 TX flag combinations at 2 tempos,
      matching the captured stock streams.
- [ ] Host: DSP math vectors (env curve, SVF, LFO table, mod matrix, comp/EQ,
      PCM rate word) pinned within tolerance; oscillator spectra with documented
      band-limit metrics.
- [ ] Host: `panel_wire/` capture fixtures decode through `panel.rs`/`display.rs`
      with zero unmodelled commands (feeds G8.4’s completeness freeze test).
- [ ] Host: kernel A/B vectors exist for every G9.1 catalogue family
      (`xtask parity --coverage` lists kernel families alongside G tasks;
      a family without fixtures is reported as not-parity-tested).
- [ ] Device: the A/B rig procedure is written down and executed once end-to-end
      (one tone, one kit, one MFX, one clip), with results recorded in
      `tasks-gap/task_G8_2.md` under the parity section.
