# Task 5.1 — Core UI Controller, Transport, Pad Modes, Knobs & Clip/Scene Navigation

- **Files:** `mc-1r1/shared/src/ui_model.rs`, `mc-1r1/shared/src/synth_state.rs` (add `KnobAssign`, `KnobMode`, `KnobTrk`, `TrackColor` if not present)
- **Depends on:** Task 1.3 (parameter schema), Task 1.4 (`C0Cmd`), Task 2.3 (hardware button/LED maps & `LED_CH`), Task 3.1 (sequencer), Task 3.2 (motion, clips, scenes, chain, Scatter)
- **Vendor Oracle:** `MsgCmdDispatchSvc` (`0x6001_DA18` cases `5/6/7/9/0x21/0x24/0x25`), `ArmPlayWorker` (`0x6009_6C84`), `SceneCtlViewSetSvc` / `ChainCtlObjInitSvc` (`0x6006_94F8..0x6006_B363`), `DrawStepPageStatus` / `InitStepDetailPage` / `InitScatterPage` (`0x6009_E358..0x6009_F95F`), ROM key table (`0x602C_ABA4`), ROM LED table (`0x602C_AC44` & `0x601D_0554`)
- **Reference Specs:** `manuals/roland_mc_101_reference_manual_firmware_specification.md` (§"Basic Operation", §"Pad Operations", §"Step-Recording", §"Saving and Recalling a Scene", §"KNOB ASSIGN", §"Complete List of Shortcut Keys"), `mc-101-re/docs/mmio_register_map.md` (§34–§35), `mc-1r1/docs/PERIPHERALS.md` (§2)

---

## Goal 1 — Event-Driven UI State Machine, Dirty 2×16 LCD & Direct `0x85` LED Commands

### Vendor Ground Truth & Pitfalls
- **NO `UiDiff` whole-frame diff model:** Vendor firmware uses a **dirty 2×16 LCD buffer** (`g_abDispBuf0` `0x6096_2A34` + dirty byte `g_bDispDirty` `0x602C_C114`, armed by `ArmPlayWorker` `0x6009_6C84`) and **direct per-slot `0x85` LED updates** (`mode 0` = off, `1` = steady, `2..=5` = Sub-CPU blink patterns, `val = 0..=255`). Do NOT compute whole-frame diffs over `UiFrame`.
- **Transient Parameter-Edit & Status Overlays (`MsgCmdDispatchSvc` `0x6001_DA18`):**
  - `PlayRunStep` / `PlayStartStep` (`0x602C_BB58`) temporarily overrides the 2×16 LCD for a timed window, then restores the underlying screen:
    - **`500 ms`**: knob/pot move readout (case `9`, `id 5/6` FX PRM/DEPTH, `id 7..10` C1–C4 knobs, `[SHIFT]+knob` peek without changing), Metronome ON/OFF (`0x6003_9350`).
    - **`1000 ms`**: Clip launch / Scene recall banner (case `0x21`, case `0x24` `"CALL SCENE %d-%d"`).
    - **`1500 ms`**: Error banners (e.g. `PatDispWrongTrkMsgSvc` `0x5DC` = 1500 ms `"Wrong TrackType!"`).
    - **`10000 ms`**: Phantom/Knob-Assign live chooser (case `9` when `g_dwPhantomWd60a94194` is `0..=4`: hold `[MULTI FX]` + turn `FX PRM`/`DEPTH` or hold `[SOUND]`/`[FILTER]`/`[MOD]`/`[FX]` + turn `C1–C4`).
- **CRITICAL Button vs LED ID Pitfall (byte-verified from ROM `0x602C_ABA4` & `0x602C_AC44`):**
  - **Buttons (`0x00..=0x26`):** `0x00 SHIFT`, `0x01 PROJ`, **`0x02 REC`**, `0x03 MEAS_L`, `0x04 MEAS_R`, **`0x05 START`**, `0x06..0x09 SEL1..4`, `0x0A MFX`, `0x0B..0x0E SOUND/FILTER/MOD/FX`, `0x0F TEMPO`, `0x10 EXIT`, `0x11 ENTER` (`[VALUE]` encoder integrated push-switch; its backlight LED is at slot `0x17 VALUE`), `0x12..0x15 CLIP/SEQ/NOTE/SCAT`, `0x16..0x25 PAD1..16`, `0x26 POWER`.
  - **LED slots (`0x00..=0x2F`, 100 PWM ch):** `0x00..0x10` match buttons (`0x02 = REC`, `0x05 = START` — NOTE: `core0/src/panel.rs` currently swaps `PLAY=0x02`/`REC=0x05`; verify/fix in Task 2.3!), then **`0x11..0x14` = `CLIP`/`SEQ`/`NOTE`/`SCAT`** (shifted by −1 from buttons `0x12..=0x15` because the `[VALUE]`/`ENTER` knob LED is at `0x17`), `0x15=FX_PRM`, `0x16=FX_DEPTH`, `0x17=VALUE`, `0x18..0x1B = MEAS_P1..4`, `0x1C..0x1F = Fader 1..4 RGB` (6 ch each: `0x1C + t*6`), `0x20..0x2F = Pad 1..16 RGB` (3 ch each: `0x34 + n*3`).
  - **ADC Pots (`PanelEvent::Pot`):** `0x00` Volume, `0x01..0x04` Faders `1..4`, `0x05` `FX_PRM`, `0x06` `FX_DEPTH`, `0x07..0x0A` Knobs `C1..C4`.
  - **Pressed-key bitmap (`0x605C_40B0` in case `5`/`6`):** Track held keys in a `u64` bitmask (`held_keys`) so chorded shortcuts (`[SHIFT]+X`, `[CLIP]+X`, `[SEQ]+X`, `[NOTE]+X`, `[EXIT]+X`, `[SEL]+X`, `[●]+X`) evaluate cleanly regardless of press order.
- **Parameterize on `NUM_TRACKS`:** All track selectors, mute/solo states, fader RGBs, and clip grids MUST use `NUM_TRACKS` (never hardcode `0..4`).

### Rust Design (`mc1r1-shared/src/ui_model.rs`, `#![no_std]`, zero `unsafe`)
- Replace `UiFrame`-only rendering with:
  - `pub struct LcdBuf { pub lines: [[u8; 16]; 2], pub dirty: bool }` (methods `set_row`, `take_dirty`).
  - `pub struct TransientOverlay { pub lines: [[u8; 16]; 2], pub remaining_ms: u16 }` — ticked by `UiState::tick_ms(dt_ms: u16, ...)` so overlay expiry sets `lcd.dirty = true` and redraws the underlying screen automatically.
  - `pub enum LedCmd { Single { slot: u8, mode: u8, val: u8 }, FaderRgb { track: u8, rgb: Rgb, mode: u8 }, PadRgb { pad: u8, rgb: Rgb, mode: u8 }, Brightness(u8) }` emitted into a small fixed-capacity sink (`UiOut` / `heapless`-free fixed ring `[LedCmd; 64]` + `[UiAction; 16]`) ONLY for slots whose state changed.
  - `pub enum UiInput` covering `KeyDown(u8)`, `KeyUp(u8)`, `Encoder(i8)`, `Pot { id: u8, raw12: u16 }`, `PadHit { pad: u8, velocity: u8 }`, `PadRelease(u8)`, `TickMs(u16)`, `SeqStep { track: u8, step: u8 }`.

---

## Goal 2 — Core Operating Modes, Pad Modes, Knobs & Clip/Scene Navigation

### Vendor Ground Truth & Pitfalls
- **4 Physical Pad-Mode Buttons + Chord Sub-Mode:**
  - **`PAD [CLIP]` (`0x12`):** 4 tracks × 4 visible clips (or selected track 16 clips — check `Clip` view layout; `MEASURE [<]/[>]` pages clips `1..16`). Pressing pad queues quantized clip launch (`MstrStepLen`); `hold [CLIP] + TRACK SEL [t]` stops/starts track's clip.
  - **Scenes & Scene Chain (`SceneCtlViewSetSvc` `0x6006_94F8..0x6006_B363`):**
    - `hold [CLIP] + press PAD[1..8]`: recall Scene `1..8` in current bank (`CALL SCENE b-s`, 1000 ms overlay); **long-press `PAD[1..8]`**: store current clip combination to Scene; `hold [CLIP] + press PAD[9..16]`: switch Scene Bank (`1..16` across 128 scenes); `hold [CLIP] + [▶]`: recall Scene `1-1`.
    - `hold [CLIP] + press [SEQ]`: open dedicated `SCENE` screen; on `SCENE` screen: `[SHIFT] + pad` opens `SCENE CHAIN` (`ChainCtlObjInitSvc`, 800 ms timer), `[SHIFT] + VALUE` toggles Scene Chain ON/OFF.
  - **`PAD [SEQ]` (`0x13`):** 16-step TR-REC / Tone step grid across up to 128 steps (`8` pages of 16 steps; `MEASURE [<]/[>]` switches page, lighting `MEAS_P1..4` `0x18..0x1B` with blink/steady encoding pages 1–4 vs 5–8).
    - **Vendor LCD (`DrawStepPageStatus` `0x6009_E6AC`):** Row 0 `"%cT%d-%02d:    %s"` (`[ENT]` when editable); Row 1 `"[REC] %cSTEP %d"` / `"[EDIT] %cSTEP %d"` or note/pad name (`0x602A_7EB2..0x602A_7EE0`).
    - Shortcuts: `hold [●] + pad` (Tone auto-advance step rec), `hold [SEQ] + pad` (Drum SubStep), `hold [EXIT] + pad` (Drum tie), `hold [SEQ] + [>]` (Duplicate Measure), `[EXIT] + [<]/[>]` (Undo/Redo, v1.80).
  - **`PAD [NOTE]` (`0x14`) & `CHORD`:**
    - Pressing `[NOTE]` while already in `NOTE` mode toggles **`CHORD`** mode (and vice versa).
    - **Tone:** 16-pad chromatic/scale keyboard (`MEASURE [<]/[>]` octave shift; `hold [NOTE] + pad` sets clip transpose). **Drum:** 16 pads (`0x16..=0x25`, fixed/configured pad velocity on MC-101; `hold [SEL] + pad` weak beat or per-track pad mute; `hold [NOTE] + pad` per-clip pad mute). **Looper:** triggers/mutes looper clip.
    - `hold [NOTE]` or `[EXIT] + [NOTE]`: toggles Arpeggiator ON/OFF (v1.60).
  - **`PAD [SCATTER]` (`0x15`, `InitScatterPage` `0x6009_ECC8`):** Pads `1..16` trigger momentary/latched Scatter slots; `[SHIFT] + [PROJ] + pad` clears pad Scatter params.
- **Transport & Panic:** `[▶]` (`START 0x05`) play/stop; `[●]` (`REC 0x02`) rec arm/toggle; `[SHIFT] + [▶]` while playing = force return to pattern start, while stopped = Panic (`AllNotesOff` / `AllSoundOff`).
- **Track Select & Mute (Reference Manual §"Track Operations" & §"Pad Operations"):** MC-101 has **no dedicated `MUTE` button** (unlike MC-707):
  - Press `SEL [1..4]` selects active track (`[SHIFT] + [SEL]` opens Track Settings).
  - Track clip start/stop: `hold [CLIP] + TRACK SEL [1..4]` starts or stops that track's playing clip.
  - Track volume/silencing: physical Level Faders `1..4` (`ADC 0x01..0x04`).
  - Drum per-pad mute (in `NOTE` mode): `hold TRACK SEL + pad` toggles **Track Pad Mute** (all clips on that track); `hold [NOTE] + pad` toggles **Clip Pad Mute** (current clip only; pad LED dimmed/off when muted).
- **Knobs `C1–C4`, `KNOB ASSIGN`, `Knob Mode` & `KnobTrk` (`MsgCmdDispatchSvc` case `9`):**
  - **`KnobTrk` (`SINGLE` vs `MULTI`, toggled by pressing `[SOUND]+[FILTER]+[MOD]+[FX]` together):**
    - `SINGLE`: `C1..C4` control `[SOUND]`, `[FILTER]`, `[MOD]`, `[FX]` of the **selected track** (case `9`: `GetEvQueryValue(4, 0x112) == 1`).
    - `MULTI`: `C1..C4` control the **active knob bank** (`SOUND`/`FILTER`/`MOD`/`FX` LED `0x0B..0x0E`) across Tracks `1..4` (`C1=T1..C4=T4`).
  - **`Knob Mode` (`DIRECT` vs `CATCH`):** In `CATCH`, ignore pot edits until `raw_val` crosses stored parameter value (per `(pot_id, target_track, target_param)` latch, reset on track/bank/clip switch).
  - **`KNOB ASSIGN` (hold `[SOUND]`/`[FILTER]`/`[MOD]`/`[FX]` ≥ 1000 ms + turn `C1–C4`):** maps `val * (n-1) / 127` across the 27 assignable parameters (manual §"KNOB ASSIGN"), showing a `10000 ms` overlay.
  - **`[SHIFT] + turn C1–C4`:** displays current value (`500 ms` overlay) **without modifying** the parameter (case `9` `HwBlkBitTestSvc(0) != 0`).
  - **`hold [●] + turn C1–C4`:** Motion Punch-In recording. `hold [MULTI FX] + turn FX_PRM / FX_DEPTH`: assigns Total FX knob parameter (`10000 ms` overlay).

### Rust Design
- `pub enum PadMode { Clip, Seq, Note, Chord, Scatter }` + `pub enum CoreView { Home, ClipLaunch, Scene { bank: u8, chain_edit: bool }, StepDetail { step: u8 }, Menu(MenuState) }` (`MenuState` defined in Task 5.2).
- `pub struct KnobCatchState { pub caught: [bool; 4], pub last_val: [u8; 4] }` + `pub struct KnobAssignTable` (`[[KnobTarget; 4]; NUM_TRACKS]`).
- `UiState::handle_input(&mut self, input: UiInput, project: &ProjectState, seq: &Sequencer, sys: &SystemConfig, out: &mut UiOut)` — pure deterministic state transitions emitting `UiAction`s + targeted `LedCmd`s + marking `self.lcd.dirty`.

---

## Goal 3 — Host Unit Tests for Core UI

### Rust Design
- Add comprehensive `#[cfg(test)]` suite in `mc-1r1/shared/src/ui_model.rs` (zero hardware mocks needed; pure struct assertions).

---

## Verification & Unit Tests
- **Host tests (`cargo test -p mc1r1-shared --target x86_64-unknown-linux-gnu`):**
  - Dirty-LCD & overlay expiry: move `C1` -> verify 500 ms overlay text and `lcd.dirty == true`; advance `tick_ms(499)` (overlay still active) then `tick_ms(1)` (underlying screen restored, `lcd.dirty == true`).
  - `[SHIFT] + C1` displays current value for 500 ms and emits zero `UiAction` mutations; `KnobMode::Catch` ignores pot values until crossing stored value; `KnobTrk::Single` vs `Multi` routes `C1..C4` correctly; 4-button chord toggles `KnobTrk`.
  - All 4+1 pad modes (`CLIP`, `SEQ` across 8 measure pages / 128 steps, `NOTE` <-> `CHORD` toggle, `SCATTER`), Scene recall/store/bank switch/chain entry, Panic (`[SHIFT]+[▶]` stopped) vs pattern-restart (`[SHIFT]+[▶]` playing), Undo/Redo (`[EXIT]+[<]/[>]`).
  - Verify `LedCmd` emits exact Sub-CPU slot IDs (`0x02 REC`, `0x05 START`, `0x11..0x14` pad modes, `0x18..0x1B` measure LEDs, `0x1C..0x1F` fader RGBs, `0x20..0x2F` pad RGBs) with `mode 0..=5` and zero spurious writes for unchanged slots.
- **On-device verification (after Task 5.3 integration):** Confirm physical LCD updates only on dirty flag and LEDs match stock MC-101 button/mode illumination.
