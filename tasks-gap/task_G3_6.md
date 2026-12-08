# Task G3.6 — Scenes: Bank Mapping, Master-Cycle Commit, Chain Rules, CRUD & Persistence

- **Severity:** P1
- **Relates to:** Task 3.1 (`sequencer.rs` scene model) — same scope, unfinished depth
- **Depends on:** G1.5, G3.1
- **Blocks:** G2.2 (scene PC apply), G3.4 (scene region), G5.6
- **Files:** `shared/src/sequencer.rs`, `shared/src/ui_model.rs`, `core0/src/app.rs`
- **Spec sources:** manual §Saving and Recalling a Scene, §Scene Chain,
  §Project Operations (`First Scene`), §System Settings → MIDI (`Control Rx`/`Control Tx`),
  §Complete List of Shortcut Keys

## What already exists (verified)

The scene **table is full size**: `NUM_SCENES = 128` (`sequencer.rs:14`) = 16 banks
× 8 scenes, `scenes: [Scene; 128]` (`:653`), with `Scene { clips: [u8; NUM_TRACKS],
chain_bars }` (`:559`). Bank paging is wired in the UI (`scene_bank` field
`ui_model.rs:318`, bank set by pads 8→15 at `:700`, `CoreView::Scene { bank,
chain_edit }`), and `UiAction::RecallScene { bank, scene }` / `StoreScene { bank,
scene }` are emitted (`ui_model.rs:243-244`). Chain advance exists
(`sequencer.rs:991-1003`: `queued_scene` → `activate_scene`, else
`scene_cycle_count >= chain_bars` → `active_scene + 1`).

## Gap in current code

1. **Every scene action is swallowed in firmware.** `core0/src/app.rs:292`
   `_ => {}` — `RecallScene`/`StoreScene` never reach `Sequencer::queue_scene` /
   the store API, so scenes cannot be recalled or stored on-device.
2. **Commit timing is bar-based, not master-cycle.** `queued_scene` is applied in
   the bar-boundary block (`sequencer.rs:991`); the manual recalls on the next
   master clock cycle (`MstrScale` + `MstrStepLen`) — needs G3.1’s cycle.
3. **Chain is a linear walk with a `u8` bar count.** Chain advances
   `active_scene + 1` unconditionally across all 128 scenes (no per-scene
   chain membership, no chain stop/loop semantics, no chain start), and
   `chain_bars: u8` cannot express the manual’s bar range (verify the vendor
   maximum; the field must widen if it exceeds 255).
4. **No `First Scene`** (project setting; G1.5) and no “scene recall applies all 4
   tracks” test; `activate_scene` does apply all 4 clip indices, unverified against
   the manual’s “all tracks simultaneously” rule.
5. **No scene CRUD beyond store/recall**: no clear scene, no scene copy, no
   journaling (G3.2), and **no `.mpj` persistence** (`project_fmt.rs:420/436`
   touches scenes only in the unused `PRJ5` codec — see G3.4).
6. **No MIDI-driven scene select apply**: Control-Channel bank-LSB + PC decodes to a
   scene in `sysex.rs` (`bank_lsb*8 + pc`) but `RoutedAction::SelectScene` is
   dropped at `midi_din.rs:233` (G2.2), and the decode must be checked against the
   128-scene index space (bank = CC0 bank-LSB, scene = PC).
7. **Chain editing UI** (`chain_edit: true` view exists) has no parameter editing
   (see G5.2: the encoder only moves the cursor, `ui_model.rs:448-458`).

## Required behavior

1. Apply all emitted scene actions in `app.rs`: `RecallScene{bank,scene}` →
   `Sequencer::queue_scene(bank*8 + scene)`, `StoreScene{...}` → store current clip
   selection into that slot + mark dirty (and journal).
2. Re-time commit onto the master-clock cycle (G3.1), including clip commit
   (G3.1) and scene-chain advance.
3. Rework chain into the manual’s model: chain enabled per project, per-scene
   bar count (widen the field to `u16` if the vendor range exceeds 255), stop at
   the last chained scene vs loop, and chain start = recalled scene.
4. Add `clear_scene`, `copy_scene` (with undo barrier), and a `first_scene`
   project field applied on project load (G3.4) and boot.
5. Persistence: serialize all 128 scenes in the `.mpj` scene region (G3.4) with
   byte-exact round-trip, and in the internal flash cache.
6. Bank paging model exposed as an API (`scenes_in_bank(bank)`,
   `scene_index(bank, i)`) so the router, UI, and screens share one mapping.

## Acceptance gates

- [ ] Host: `scene_index(bank, i) == bank*8 + i` for 0..16 × 0..8, and the router
      decode (`bank_lsb`, `pc`) lands on the same index (shared test).
- [ ] Host: chain trace — 3 scenes at 2 bars each over 12 bars advance exactly at
      bar boundaries, then stop/loop per setting; commit at master-cycle boundaries
      (not bar boundaries) when `MstrStepLen` ≠ 32 steps.
- [ ] Host: store/recall/clear/copy round-trip through the `.mpj` codec
      (byte-exact, G3.4 gate).
- [ ] Device: pad-paged banks reach all 16 banks; store a scene, recall it,
      confirm all 4 tracks flip clips simultaneously; scene survives
      `SAVE PROJECT`/power-cycle.
- [ ] Device: Control Channel `CC32=4` + `PC 3` recalls scene 35;
      `Control Tx OUT: ON` emits bank+PC on scene change (G2.4).
- [ ] Device: `[SCENE]` chain runs scenes with the configured bar counts, and
      `UNDO` reverts a store (G3.2).
