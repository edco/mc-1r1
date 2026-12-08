# Task G3.3 — Quantize: Destructive Quantize, Grid Resolution & Parameter Surface

- **Severity:** P1
- **Relates to:** Task 3.1 (`shared/src/sequencer.rs`) — same scope, unfinished depth
- **Depends on:** 3.1, G3.2
- **Blocks:** G3.11, G5.4
- **Files:** new `shared/src/quantize.rs`, `shared/src/sequencer.rs`, `shared/src/ui_model.rs`
- **Spec sources:** manual §Recording & Quantize (`Input Qtz` `OFF/ON`,
  `S.Qtz Clip` `OFF/1–100%`, `S.Qtz Mstr` `OFF/1–100%`, “the higher value between
  Clip and Master takes priority”, not available on Looper tracks), §NOTE UTILITY
  (`QUANTIZE`), §Step Edit (`STA` start timing), §Making a Clip’s Settings (`Scale`)

## What already exists (verified)

Playback quantize **is implemented and tested**: `sequencer.rs:1047` computes
`sqtz = cfg.sqtz_pct.max(self.clock.master_sqtz_pct).min(100)` — the manual’s
priority rule — and `sequencer.rs:1059` / `1131` derive
`eff_start = slot.start * (100 - sqtz)/100 + swing` and fire the note at
`fire_tick = eff_start * step_ticks / 100`. `MasterClock::master_sqtz_pct`
(`sequencer.rs:86`) and `ClipConfig::sqtz_pct` (`:452`) exist, and shuffle is
applied on odd steps. Real-time record quantize is wired as a boolean
`record_live_note_on(..., input_qtz)` (`:1190`, start snapping at `:1199`).

## Gap in current code

1. **Destructive quantize is a stub.** `Clip::quantize_all()` (`sequencer.rs:546-557`)
   only sets `slot.start = 0` for non-empty slots — it never moves notes between
   steps, so it destroys micro-timing without doing grid quantize, and there is no
   strength parameter.
2. **No grid-resolution model.** Quantize works on the flat 128-step grid; the
   manual quantizes to a **scale-derived grid** (`Scale`: `1/8, 1/16, 1/32, 1/4T,
   1/8T, 1/16T`) with triplet grids for triplet scales, bounded by `Step Length`.
   Nothing computes that grid (the triplet grid is the same grid the master clock
   uses, G3.1/G1.5).
3. **No parameter surface.** `Input Qtz`, `S.Qtz Clip`, `S.Qtz Mstr` have **no
   screen, no `UiAction`, and no `param_id`** — the values can only be set by host
   tests; `ProjectState` exposes no master value, and the QUANTIZE screen
   (manual §Recording & Quantize) does not exist (G5.4).
4. **NOTE UTILITY `QUANTIZE`** (the manual’s whole-clip destructive operation with
   undo) has no path; `quantize_all` has one caller: a host test.
5. **Rules not enforced**: Looper tracks must reject quantize; strength is
   `1–100` (with `OFF` = 0) per the manual, unclamped today; collision behavior when
   two notes land on the same grid position is undefined; slot capacity
   (`NOTE_SLOTS = 16`) is not respected by the stub.
6. `STA` (start timing) units are a `0..99` percent-of-step field in the model; the
   vendor grid is in sub-steps — the unit must be pinned down in this task and used
   consistently by import (G3.7), step edit (G3.11), and playback.

## Required behavior

1. `quantize.rs` (pure): `grid_for(scale, step_len) -> Grid` (in the `STA` unit and
   in 96-PPQN ticks) and `quantize_clip(clip, grid, strength_pct)` that moves notes
   to grid positions with strength interpolation, ties across the clip end,
   resolves collisions with a documented tie-break, and keeps `substep`/`end`/
   `mute_prob` coherent; journal-able through G3.2.
2. Keep the existing playback math (it matches the manual) but source
   `sqtz`/`master_sqtz_pct` from the real project/clip fields and screens.
3. Enforce the manual’s constraints: Looper-track rejection (vendor error string),
   strength clamps, triplet grids for triplet scales, `Step Length` bound.
4. Compose correctly with shuffle/swing (the existing odd-step swing model) —
   quantize pulls toward the shuffled grid, verified against a stock behavior fixture.
5. Wire the QUANTIZE screen (model here, screen body G5.4) exposing
   `Input Qtz`, `S.Qtz Clip`, `S.Qtz Mstr`, and the `[SHIFT]`+`[●]` shortcut.

## Acceptance gates

- [ ] Host: grid tests — every `Scale` × `Step Length` yields the expected grid
      positions; `1/16` vs `1/16T` grids differ; triplet grid == master-clock triplet
      cycle (shared code path asserted).
- [ ] Host: destructive quantize at 0/25/50/75/100 % on a fixture clip →
      deterministic expected step/start lists; collisions resolved by the
      documented tie-break; slot count ≤ 16.
- [ ] Host: playback-quantize priority regression kept (`Clip 30` + `Mstr 70` → 70;
      `Clip 90` + `Mstr 10` → 90) plus clamping to `1–100`/`OFF`.
- [ ] Host: quantize on a Looper track → vendor error, data untouched.
- [ ] Device: NOTE UTILITY → `QUANTIZE` tightens a sloppy fill (step LEDs move),
      `UNDO` restores the original timing.
- [ ] Device: `S.Qtz Mstr: 100%` plays an off-grid clip tight **without** rewriting
      the data (export before/after is byte-identical).
