# Task 3.2 — Motion Recording, Clips/Scenes/Chain & Scatter Engine

- **Files:** `mc-1r1/shared/src/sequencer.rs`, new `mc-1r1/shared/src/scatter.rs` (MUST declare `pub mod scatter;` in `mc-1r1/shared/src/lib.rs`)
- **Depends on:** Task 3.1 (96 PPQN master clock, `NUM_TRACKS × 16` clips × `128` steps, `SeqEvent`), Task 1.4 (`C0Cmd::SetParam`, `C0Cmd::ScatterCtl`)
- **Vendor Oracle:** `SceneCtlViewSetSvc` (`0x6006_9AEC`), `PatSceneRecToDispSvc` (`0x6006_A738`), `SceneSlotKeyRecallSvc` (`0x6006_B0C4`), `ChainCtlObjInitSvc` (`0x6006_94F8`), `ChainCtlModeKeySvc` (`0x6006_95F4`), `DrawCreateMotionPage` (`0x6007_9E6A`, table `0x6021_EB38`, strings `0x602C_45E0`), `InitScatterPage` (`0x6009_ECC8`), `KeySwitchGateScatterSvc` (`0x6009_EC7C`), `EvQueryScatterRefreshSvc` (`0x6009_EB3C`), `DrawScatterStatusLine` (`0x6009_EB84`), `MsgCmdDispatchSvc` (`0x6001_DA18` cases `0x24`/`0x25`)
- **Reference Specs:** `mc707-toolbox/docs/MC707-SYSEX.md` (§"Clip notes" Motion, §"Scenes"), `mc707-toolbox/src/zen/zc-motion.js`, `zc-scenes.js`, `manuals/roland_mc_101_reference_manual_firmware_specification.md` (§"MOTION", §"Scene", §"SCATTER")

---

## Goal 1 — Per-Step Motion Recording, Motion Designer & Ver. 1.80 MIDI Motion

### Vendor Ground Truth & Pitfalls
- **Exact SysEx motion grid (`MC707-SYSEX.md` / `zc-motion.js`):**
  - **8 motion lanes** per clip (`MOTION_LANES = 8`), **8 sub-step values per step** (`MOTION_PER_STEP = 8` → 1/8-step resolution for smooth curves, `0..=127` or **`0xFF` = unchanged**).
  - Lanes `0..4` correspond to the 4 assignable knobs (`KNOB ASSIGN` at SysEx `descriptor + 01 00 00 + 29 + knob * 3C`): SysEx lane indices `0..3` are `0 = FILTER, 1 = MOD, 2 = FX, 3 = SOUND` (`zc-motion.js::MOTION_LANES`), while MC-101's physical front-panel knob row is `C1 = SOUND, C2 = FILTER, C3 = MOD, C4 = FX` (Reference Manual `Motion Page: C1:SND, C2:FLT, C3:MOD, C4:FX`). Store lanes in canonical SysEx order `0..8` and map panel knobs `[C1, C2, C3, C4]` via `pub const PANEL_KNOB_TO_SYSEX_LANE: [u8; 4] = [3, 0, 1, 2];`. Lanes `4..8` store Ver. 1.80 external MIDI CC motion; Pitch Bend lives in a dedicated lane (SysEx `descriptor + 05 00 00`, gated by clip `bend_mute`).
  - **Thinning rule (`zc-motion.js::motionThin`):** Consecutive identical values are stored as `0xFF` (no change); playback only emits parameter updates when a sub-step slot is `<= 127`.
  - **RAM budget pitfall:** `4 tracks × 16 clips × 128 steps × 8 lanes × 8 sub-steps = 524 KiB` (1 MiB for 8 tracks). Store alongside clip storage in Core 0 SDRAM (`init_in_place`), NEVER on stack!
- **Motion Designer (`DrawCreateMotionPage` `0x6007_9E6A`, row table `0x6021_EB38`):**
  - 6 parameters: `FORM TYPE` (`SAW`, `ARC`, `SQR`, `SIN`, `COS`, `TRI`, `RND`), `STEP LEN` (stored 0-based, displayed `+1`, `1..=128`), `MIN VALUE` (`0..=127`), `MAX VALUE` (`0..=127`), `DEST KNOB` (`SND`/`FLT`/`MOD`/`FX`), `>>EXEC`.
- **Controls & Punch-In:** `motion_enabled: bool` globally/per-clip gates playback; `CLEAR ALL` / `CLEAR LANE(0..8)` fills with `0xFF`; holding `[●]` while turning a knob punches in over the current sub-step; turning a knob while NOT recording overrides immediately until the next non-`0xFF` motion point.
- **`.mpj` clip motion offset (byte-verified from decompressed MC-101 `RPG69_C0C/init.lzs`):** Inside each `0x5C40`-byte clip block, the `0x2800`-byte (`10,240 B`, 100% `0xFF`-initialized) Motion + Pitch-Bend region sits immediately after the `128 × 0x60` step table (`+0x3C0..+0x33C0`) at **`+0x33C0 .. +0x5BC0`**: **`+0x33C0 .. +0x53C0`** (`0x2000` = 8,192 B = 128 steps × 8 lanes × 8 substeps, `0xFF` = `MOTION_NONE`) followed by **`+0x53C0 .. +0x5BC0`** (`0x800` = 2,048 B = 128 steps × 8 substeps × 2 B Pitch Bend, `0xFFFF` = none).

### Rust Design
- Add to `mc-1r1/shared/src/sequencer.rs`:
  ```rust
  pub const MOTION_LANES: usize = 8;
  pub const MOTION_SUBSTEPS: usize = 8;
  pub const MOTION_NONE: u8 = 0xFF;

  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum MotionForm { Tri, Sin, Saw, Arc, Sqr, Cos, Rnd }

  pub struct MotionLane {
      pub target_param: u16, // knob-assign param_id or MIDI CC (0x8000 | cc)
      pub smooth: bool,      // true = interpolate between non-0xFF points, false = stepped
      pub values: [[u8; MOTION_SUBSTEPS]; MAX_STEPS],
  }
  ```
- Implement `MotionLane::clear()`, `record_value(step, sub, val)`, `thin()` (replace repeats with `MOTION_NONE`), `sample(step, sub) -> Option<u8>` (stepped or linear-interpolated between surrounding anchors), and `generate_form(form: MotionForm, step_len: u8, min: u8, max: u8, rng_seed: u32)`.
- Extend `Sequencer::tick_96ppqn`: evaluate motion at each `1/8`-step sub-index when `motion_enabled`, emitting `SeqEvent::MotionParam { track, lane, param_id, value }` (and `SeqEvent::PitchBend` for pitch-bend lane when `!clip.bend_mute`). Add `record_midi_cc_motion(track, cc, val)` for Ver. 1.80 MIDI Motion Recording (allocates/reuses lane `4..8` matching `cc`).

---

## Goal 2 — Quantized Clip Launching, 128-Slot Scene Table & Scene Chain

### Vendor Ground Truth & Pitfalls
- **128 Scenes (`MC707-SYSEX.md` §"Scenes", `zc-scenes.js`, `mpj.js`):**
  - `NUM_SCENES = 128` (`0..=127`). Each scene holds `clips: [u8; NUM_TRACKS]` (`0` = no clip / stop track, `1..=16` = clip `1..16`) and `chain_bars: u8` (`0 = OFF` stays forever, `1..=127` = number of **`MstrStepLen`** cycles before auto-advancing to `scene + 1`).
  - **Scene bank naming (`MsgCmdDispatchSvc` `0x6001_DA18` case `0x24`):** EvQuery `(4, 0x113)` chooses bank geometry: `== 1` (MC-101) → **16 banks × 8 scenes** (`(s >> 3) + 1`, `(s & 7) + 1`: `1-1..16-8`); `== 0` (MC-707) → **8 banks × 16 scenes** (`(s >> 4) + 1`, `(s & 15) + 1`: `1-1..8-16`).
- **Quantization rule:** Both individual clip launches (`queue_clip`) and scene recalls (`queue_scene`) execute on the next **`MstrStepLen`** master clock cycle boundary (immediate if stopped).
- **Scene Chain auto-advance:** When `chain_enabled == true` and playing, count completed `MstrStepLen` cycles on the current scene. When `cycles >= cur_scene.chain_bars` (`chain_bars > 0`), advance to `cur_scene + 1` (if `< 128`) and switch all tracks' clips atomically on the boundary. Landing on a scene with `chain_bars == 0` (`OFF`) halts chain advancement without stopping playback.
- **Track-kind guard (`ChainCtlModeKeySvc` `0x6006_95F4`):** Copying/chaining clips across mismatched `TrackKind` (Tone vs Drum vs Looper) MUST be rejected (`Err(SeqError::WrongTrackType)`).

### Rust Design
- Add to `mc-1r1/shared/src/sequencer.rs`:
  ```rust
  pub const NUM_SCENES: usize = 128;
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub struct Scene {
      pub clips: [u8; NUM_TRACKS], // 0 = stop/none, 1..=16 = clip index + 1
      pub chain_bars: u8,          // 0 = OFF, 1..=127 master cycles
  }
  ```
- On `Sequencer`: `scenes: [Scene; NUM_SCENES]`, `active_scene: u8`, `queued_scene: Option<u8>`, `chain_enabled: bool`, `scene_cycle_count: u8`, plus `store_scene(idx)`, `recall_scene(idx)`, `delete_scene(idx)`, `format_scene_id(idx, bank_size_8: bool) -> (u8, u8)`.
- Emit `SeqEvent::SceneChanged { scene: u8 }` when a scene activates (drives `Control Tx OUT`/`USB` Program Change and UI refresh).

---

## Goal 3 — 16-Pad Scatter State Machine (`mc-1r1/shared/src/scatter.rs`)

### Vendor Ground Truth & Pitfalls
- **External MIDI Scatter (`MsgCmdDispatchSvc` `0x6001_DA18` case `0x25`):**
  - Gated by `RX Scatter` (`EvQuery(4, 0x114) != 0`). Accepts notes **`60..=75` (`0x3C..=0x4B`)** on `Control Channel`, mapping to Scatter pads `1..=16` (`EvQuery(0xC, 0x48F) = note - 0x3B`, `0` = off).
  - **Release pitfall (verified in case `0x25`):** Note-Off (`vel == 0`) clears the active Scatter pad ONLY if `active_pad == note - 0x3B`! Releasing an older pad after pressing a newer pad MUST NOT cancel the newer pad.
- **Scatter Step Sequencer (`InitScatterPage` `0x6009_ECC8`, `DrawScatterStatusLine` `0x6009_EB84`):**
  - `EvQuery(0xC, 0x490)` = Scatter step-seq ON/OFF; `0x48F` = active pad (`0..=16`). Both 0 → `"SCATTER"`, else `"SCATTER SEQ ON"`.
- **Full Ver. 1.80 parameter set (manual §"SCATTER"):**
  - **Global:** `position: ScatterPos` (`Pc`, `Track(u8)`, `MixOut`), `split: u8` (`1..=16`), `loop_hold: bool`, `scale: StepScale`, `length: u8` (`1..=16`), `measure: u8` (`1..=8`), `mode: ScatterBtnMode` (`Momentary`, `Alternate`), `mfx1_on: bool`, `mfx2_on: bool`.
  - **Per-Pad / Per-Step (16 pads × 16 steps):** `color: u8` (`0..=18`), `mask: bool`, `size: u8` (`1..=16`), `mute: bool`, `reverse: bool`, `retrig: u8` (`1..=32`), `retrig_glide: i8` (`-32..=+32` + `Inf`), `hold: u8` (`0=OFF, 1..=16`), `chromatic: i8` (`-24..=+24`), `pitch_fine: i8` (`-100..=+100`), `pitch_bend: u16` (`1..=400`), `pitch_glide: i16` (`-400..=+400`), `pan: i16` (`-128..=+127`), `pan_glide: i8` (`-16..=+16`), `level: u8` (`0..=255`), `level_glide: i16` (`-255..=+255`), `mfx1_send: u8`, `mfx2_send: u8`, `dry_level: u8`, `attack_ms: u16` (`0..=1000`), `decay_ms: u16` (`0..=1000`), `grain: ScatterGrain` (`Default`, `Fixed(1..=16)`, `Random(1..=8)`), `quantize: u8` (`0=OFF, 1..=16`), `pos_override: Option<ScatterPos>`.
  - **`Random1..=Random8` grain sets:** `Random1` = all `1..=16`, `Random2` = odd (`1,3,5,..`), `Random3` = every 3rd, `Random4` = `1,5,9,13`, ..., `Random8` = `1,9` (step stride `n`, 1-based `1 + k*n <= 16`).
- **Core 1 DSP boundary (aligned with Task 1.4 opcode `0x0052` & Task 4.6):** Pure `scatter.rs` computes per-step slice schedules (`ScatterSliceAction`: active bus `pos_override.unwrap_or(global.position)`, slice index, reverse, retrig rate, pitch ratio, pan, dry/mfx1/mfx2 gains, attack/decay) and emits `C0Cmd::ScatterCtl { active: bool, pad: u8, step: u8, track_mask: u32, fx_flags: u32 }` (opcode `0x0052` in Task 1.4), pushing detailed slice parameters via `C0Cmd::SetParam` (`SCOPE_SCATTER`) when active.

### Rust Design
- Create `mc-1r1/shared/src/scatter.rs` (`#![no_std]`, zero `unsafe`, declare `pub mod scatter;` in `lib.rs`):
  - `ScatterGlobal`, `ScatterStepParam`, `ScatterPad { steps: [ScatterStepParam; 16], ... }`, `ScatterEngine { global, pads: [ScatterPad; 16], active_pad: Option<u8>, queued_pad: Option<u8>, seq_on: bool, step: u8, hold_remaining: u8, mask_remaining: u8, rng: u32 }`.
  - Methods: `pad_press(pad, current_step)`, `pad_release(pad)`, `midi_note(note, vel, rx_scatter_on)` (implements exact `60..=75` + last-pad-wins release guard), `tick_step(step_in_bar) -> Option<ScatterSliceAction>` (resolves `quantize`, `hold`, `mask`, `grain` selection, `pos_override`, and glide ramps).

---

## Verification & Unit Tests
- **Host unit tests (`cargo test -p mc1r1-shared`):**
  1. Motion playback: stepped vs smooth interpolation across `0xFF` gaps, `motionThin` round-trip, `MotionForm` (`TRI`/`SIN`/`SAW`/`ARC`/`SQR`/`COS`/`RND`) bounds within `[min, max]`, punch-in overwrite & live-knob override, Ver. 1.80 MIDI CC lane allocation (`4..8`).
  2. Scenes & Chain: store/recall 128 scenes, bank formatting (`16×8` vs `8×16`), quantized switch on `MstrStepLen` (e.g., 12 or 32 steps, not just 16), Scene Chain auto-advance through `[len=2, len=1, len=0(OFF)]` stopping cleanly on scene 3.
  3. Scatter: `midi_note(60, 100)` activates pad 0; `midi_note(61, 100)` switches to pad 1; releasing note `60` does NOT cancel pad 1; `quantize`, `mask`, `hold`, `pos_override`, and `Grain::Random1..8` emit expected `ScatterSliceAction` schedules.
