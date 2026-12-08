# Task G1.5 — Project / Track / Clip / Scene Data-Model Completeness

- **Severity:** P0
- **Relates to:** Phase 1 (no existing task owns “the schema of a project”) → incremented ID
- **Depends on:** 1.3, 3.1, 3.2
- **Blocks:** G2.2, G2.4, G3.1, G3.4, G3.6, G3.12, G4.4, G4.7, G5.1, G5.4, G6.1, G8.1
- **Files:** `shared/src/synth_state.rs`, `shared/src/sequencer.rs`, `shared/src/project_fmt.rs`
- **Spec sources:** manual §Project Operations (`COMMON`, `PC IN`, `COLOR`), §Track
  Operations (GEN/EQ/MIDI), §Editing a Clip's Settings, §Saving and Recalling a Scene,
  §Tempo Settings & Metronome, §System Settings

## Gap in current code

The model is missing whole families of project state:

| Manual requirement | Current state |
| :--- | :--- |
| Project `Proj Level`, `MstrTune` (415.3–466.2 Hz), `First Scene`, `WAV Prv.Lv`, `Key`, `Scale` | `ProjectState` = `name`, `tracks`, `bpm_tenths`, `swing_pct`, `master_level`, `total_fx` (`synth_state.rs:261-295`) — none of these |
| `PC Level` 0–255, `PC Pan`, `PC Dly Send`, `PC Rev Send` | absent entirely |
| `COLOR` (Note / Octave / Play / Stay / Stop, 19 colors) | `TrackColor` has 9 values (`synth_state.rs:869-879`); no pad-mode color assignments |
| Tempo `MstrScale`, `MstrStepLen` 2–128 (governs clip switching + scene changes) | `MasterClock` has fields; `ProjectState` exposes none, no UI path |
| Track GEN `Sound Src`, `Color`, `Insert` (1.71), `BPM Sync` (1.71) | `SoundSrc` exists; `Insert`/`BpmSync` absent |
| Track MIDI `TxMIDI Out`, `TxUSB`, `Tx Note/CC/PC`, `Tx FILTER/MOD/FX CC Number`, `Rx ModWheel…Rx P.Bend` (1.80) | no Tx/Rx flags per track anywhere |
| Track EQ = 3-band + input gain | `TrackState.eq` is a 5-band `MasterEq5` (`synth_state.rs:209-227`) — wrong shape |
| Clip: name, `Key`/`Scale` (1.80), `Tx PC` (+bank MSB/LSB), `Scale`, `Step Length`, `Mode`, `Shuffle`, `NEXT CLIP`, `LENGTH`, `Transpose`, `Bend Mute` | `ClipConfig` (`sequencer.rs:443-466`) has scale/step_len/first/last/mode/shuffle/transpose/bend_mute/sqtz/next_clip/chain_len — **no name, no Key/Scale, no Tx PC** |
| Scene = 8 scenes × 16 banks, chain `LENGTH`/`CHAIN`, first-scene-on-load | `Scene { clips: [u8; 4], chain_bars: u8 }` (`sequencer.rs:559-578`) |
| Pad mutes per track / per clip; `Rec Meas`, `RecSource`, per-clip looper state | absent from `Sequencer` (`sequencer.rs:644-663`) |

Also: `MAX_STEPS = 128` with `NOTE_SLOTS = 16` per step, and 4×16 clips, is
materialized in SDRAM at `0x6040_0000` (`core0/src/app.rs:67-74`) — the layout must be
settled **before** `.mpj` serialization (G3.4) is designed, not after.

## Required behavior

1. Extend `ProjectState` with `common`, `pc_in`, `colors`, `tempo` sub-structs whose
   fields and ranges come from the manual tables verbatim; every field clamped in
   `clamp_fields()`; all encoded in the persistent project blob.
2. Replace `TrackState.eq: MasterEq5` with `TrackEq { switch, input_gain, low_gain,
   low_freq, mid_gain, mid_freq, mid_q, high_gain, high_freq }`.
3. Add `TrackMidi { tx_out, tx_usb, tx_note, tx_cc, tx_pc, tx_filter_cc, tx_mod_cc,
   tx_fx_cc, rx: RxFlags }` with the 1.80 `Rx` set (`ModWheel`, `BrthCtrl`, `FootCtrl`,
   `Volume`, `Pan`, `Exp`, `Hold-1`, `RevSend`, `ChoDlySend`, `ChPress`, `P.Bend`).
4. Add `TrackGen { sound_src, color, insert: InsertSrc, bpm_sync }` (MC-707-ready:
   `Insert` enum includes `TRACK1–3`, i.e. “lower-numbered tracks” → parameterize on
   `NUM_TRACKS`).
5. Add clip `name: [u8; 16]`, `key: Option<u8>`, `scale: ClipScale`, `tx_pc: TxPc`
   (`Default | Off | Pc(u8)` + bank `MSB`/`LSB`), and per-clip motion flags.
6. Add `Sequencer` per-track pad-mute bitmaps (track-wide and per-clip), per-track
   looper record state, and master-clock cycle state (scale + step length) used for
   clip/scene commit timing.
7. Keep `NUM_TRACKS` parameterization (Design Law 5) throughout; no `0..=3` literals.

## Acceptance gates

- [ ] Host: for each new struct, `encode → decode → assert_eq` and out-of-range input
      clamps to the manual's documented bounds (e.g. `MstrTune` 4153..4662,
      `PC Level` 0..255, `MstrStepLen` 2..128, `LENGTH` 0/1..512).
- [ ] Host: `Scale` triplets (`1/4T`, `1/8T`, `1/16T`) enforce `Step Length ≤ 96`
      (manual: max 96 on triplet scales) and reject 97–128.
- [ ] Host: 19-color pad palette enum maps to the vendor LED RGB words
      (cross-check against the 100-ch LED map in `DISPLAY.md`).
- [ ] Device: project set/get console round-trip survives reboot
      (`Load Proj: LAST`) and prints `MstrTune`, `Key`, `Scale`, `MstrScale`,
      `MstrStepLen` on the TEMPO/SETTING screens (screen work is G5.4).
