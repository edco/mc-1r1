# Task G5.6 — Performance Screens: SCENE, SCATTER, NOTE SETTING (+ARP), CHORD DESIGNER, MOTION, COPY, FIRST/LAST STEP

- **Severity:** P1
- **Relates to:** Task 5.2 (screen layer) — new increment inside phase 5
- **Depends on:** G5.2, G5.3, G3.5, G3.6, G3.8, G3.9, G3.10, G3.11, G3.12
- **Blocks:** G8.2
- **Files:** new `shared/src/ui/screens_perf.rs`, `shared/src/ui_model.rs`
- **Spec sources:** manual §Saving and Recalling a Scene, §Scene Chain,
  §Using Scatter Mode, §Making Note Mode Settings, §Arpeggiator,
  §Chord Designer, §Recording Knob Movement in Steps (MOTION) + MOTION DESIGNER,
  §Copying the Sound or Phrase of a Clip (COPY/PASTE), §Specifying First Step and
  Last Step, §Step Edit, §Complete List of Shortcut Keys

## Gap in current code

The performance screens are the thinnest part of the UI:

- **SCENE**: `CoreView::Scene { bank, chain_edit }` (`ui_model.rs:167`) renders a
  bank page (bank set by pads 8–15, `:700`) and emits `RecallScene`/`StoreScene`
  (dropped in the app, G5.3). **No chain editing UI** (`chain_edit: true` is never
  reachable through parameter editing, G5.2), no scene clear/copy.
- **SCATTER**: pad mode is a no-op (`ui_model.rs:725` `PadMode::Scatter => {}`) and
  there is **no scatter screen** for `pos/split/scale/length/measure/loop_hold/
  mfx1/mfx2` or the 64-entry per-pad parameter table.
- **NOTE SETTING** (`[SHIFT]`+`[NOTE]`): absent (no view) — `Pad Velo`, `Octave`,
  `Transpose`, `SCALE` (G3.12) and the **`ARP` tab** (G3.9) unreachable.
- **CHORD DESIGNER** (`[SHIFT]`+`[FILTER]` in CHORD mode): absent (G3.8) —
  `KEY/SCALE/ROOT/SPREAD/>>WRITE PAD/WRITE ALL TYP1/TYP2`.
- **MOTION / MOTION DESIGNER**: motion lanes exist in data, the app consumes
  `MotionParam` (`app.rs:161-172`), and the manual’s MOTION page is inside step
  edit (G5.4) — but there is **no MOTION screen, no designer graph, and no
  MOTION clear suite** (`CLEAR ALL/SOUND/FILTER/MOD/FX`) (G3.10).
- **COPY** (`[SHIFT]`+`[FX]`): no screen, no model (G3.11) — the copy menu the
  manual draws (`COPY:` + source/dest lines) does not exist.
- **FIRST/LAST STEP** (`[SHIFT]`+`PAD [SEQ]`): no mode, no screen, no LED states
  (G3.11).

## Required behavior

Build on the G5.2 frame contract (rows = descriptors, `[VALUE]` select/edit,
tabs, golden snapshots), each screen owning its model, not duplicating it:

1. **SCENE**: bank paging (16 banks × 8 scenes), recall/store/clear/copy,
   chain editor (`chain_bars` per scene, chain start/stop, live progress),
   first-scene display; LED conventions from the manual. (Model: G3.6.)
2. **SCATTER**: bus page (`pos`, `split`, `scale`, `length`, `measure`,
   `loop_hold`, `MFX1/2`), pad-group page (per-pad `SPRMask`/`SPRVal`
   parameters, incl. v1.71 MFX1/2 and v1.80 `MIX LEVEL`), variation selection,
   and the step sub-mode (`MOMENTARY`/`ALTERNATE`). (Model: G3.5.)
3. **NOTE SETTING**: tabs `PAD` (`Pad Velo`, `Octave`, `Transpose`, `SCALE`)
   and `ARP` (`MOTIF`, `VARIATION`, `OCTAVE`, `HOLD`). (Models: G3.12, G3.9.)
4. **CHORD DESIGNER**: 13 slots × `KEY`/`SCALE`/`ROOT`/`SPREAD`,
   `>>WRITE PAD`, `WRITE ALL TYP1`, `WRITE ALL TYP2`, `[SOUND]` preview,
   `[SOUND]`+pad save. (Model: G3.8.)
5. **MOTION**: per-lane view (8 lanes) with the 4 groups (`SOUND/FILTER/MOD/FX`),
   the designer (step grid editor: values, insert/delete/copy lane),
   `CLEAR ALL/SOUND/FILTER/MOD/FX`, per-step erase, `MOTION ON/OFF`.
   (Model: G3.10.)
6. **COPY**: source (clip phrase / sound / drum pad / single step) → destination
   selection with the manual’s on-screen text, paste, and confirmation on
   destructive paste. (Model: G3.11.)
7. **FIRST/LAST STEP**: the mode’s screen + pad interactions, orange/green LED
   states, `[SHIFT]`+`[PROJECT]` clear-both.
8. Every screen is reachable by the manual’s exact key path, and every key path
   in the manual’s shortcut table has an owner (the table is the checklist;
   G5.7 owns the table).

## Acceptance gates

- [ ] Host: golden 16×2 snapshots per screen (defaults + a scripted non-default
      state) using the manual’s wording.
- [ ] Host: each screen’s writes mutate the shared model (scene table, scatter
      bus, note setting, chord slots, motion lanes, clipboard) and survive
      `.mpj` encode → decode (G3.4).
- [ ] Host: reachability test — every key path in the manual’s shortcut table
      resolves to a view in the UI state machine (generated list, no gaps).
- [ ] Device: full scene workflow (store → bank page → recall → chain 4 scenes
      → clear → undo), scatter workflow (per-pad parameter edit audible via
      slices), chord workflow, arpeggiator workflow, motion workflow
      (sweep → designer edit → `CLEAR FILTER` → undo), copy workflow,
      first/last step workflow — all completable on the panel.
- [ ] Device: A/B each screen’s parameter effect against a stock MC-101 (G8.2).
