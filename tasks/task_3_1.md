# Task 3.1 — Multi-Track Step Sequencer, Clock, Quantize & Live Recording

- **Files:** `mc-1r1/shared/src/sequencer.rs` (`#![no_std]`, zero `unsafe`, zero heap)
- **Depends on:** Task 1.3 (`ProjectState`, `TrackKind`, `NUM_TRACKS`), Task 1.4 (`C0Cmd` / `SetTransport` / `MetronomeTrig`)
- **Vendor Oracle:** `SeqTrackActiveSync` (`0x600A_10DC`), `MsgCmdDispatchSvc` (`0x6001_DA18` cases `0x21`/`0x23`), `PatNoteSlotInit15Svc` (`0x6005_1098`), `PatNoteEventSetSvc` (`0x6005_11EC`), `MetronomeKeyToggleSvc` (`0x6003_9350`), `mc707-toolbox/src/zen/zc-seq.js`
- **Reference Specs:** `mc707-toolbox/docs/MC707-SYSEX.md` (§"Clip notes"), `manuals/roland_mc_101_reference_manual_firmware_specification.md` (§"Step-Recording", §"Recording & Quantize", §"Editing a Clip's Settings", §"Tempo Settings & Metronome")

---

## Goal 1 — Master Clock, Scales, Tap Tempo, Count-In, Metronome & External Sync

### Vendor Ground Truth & Pitfalls
- **BPM precision:** `40.00..=300.00` BPM stored as `bpm_x100: u16` (`4000..=30000`; `.mpj` `PRJa + 0x20` & SysEx `10 00 00 10` both use `BPM × 100`).
- **6 Step Scales (`0..=5`, `MC707-SYSEX.md` / `zc-seq.js`):**
  - `0 = 1/8` (12 ticks @ 24 PPQN / **48 @ 96 PPQN**), `1 = 1/16` (6 / **24**), `2 = 1/32` (3 / **12**), `3 = 1/4T` (16 / **64**), `4 = 1/8T` (8 / **32**), `5 = 1/16T` (4 / **16**).
  - Running internally at **96 PPQN** (dividing by 4 for 24 PPQN `0xF8` MIDI Clock Out) keeps every scale an exact integer tick multiple while giving 4× timing resolution for micro-timing, swing, and substeps.
- **`MstrScale` & `MstrStepLen` (`2..=128`):** Master clock cycle length (NOT hardcoded 16 steps!) governs clip-launch quantization, scene switches, and looper rec boundaries.
- **Count-In (`Count-In Stp`: `0..=128`, `0 = OFF`):** Runs pre-roll steps before recording starts; **Metronome sounds automatically during count-in**, and MIDI `Start` (`0xFA`) is transmitted only AFTER count-in completes.
- **Metronome (`MetronomeKeyToggleSvc` `0x6003_9350`, EvQuery `(3, 0xBF)`):** Emits accent click on beat 1 (step 0 of master cycle) and normal click on every quarter-note boundary (`24` ticks @ 24 PPQN / `96` ticks @ 96 PPQN).
- **External Clock (`Sync Src`: `Auto`/`Int`/`Midi`/`Usb`):**
  - `Int`: driven solely by Core 0 timer; ignores external `0xF8`.
  - `Midi` / `Usb`: driven by external `0xF8` (1 external clock = 4 internal 96 PPQN sub-ticks, interpolated from measured `0xF8` interval); tracks BPM from rolling `0xF8` delta.
  - `Auto`: locks to first active external `0xF8` source, falls back to `Int` after timeout (e.g. `> 500 ms` without `0xF8`).
- **Tap Tempo:** `SHIFT + EXIT` ≥ 3 taps; compute `bpm_x100 = 6_000_000 / avg_interval_ms`, reset window if tap gap > 1500 ms (`< 40 BPM`).

### Rust Design
- Define `StepScale` (`Eighth = 0`, `Sixteenth = 1`, `ThirtySecond = 2`, `QuarterTriplet = 3`, `EighthTriplet = 4`, `SixteenthTriplet = 5`) with `pub const fn ticks_96ppqn(self) -> u32` (`[48, 24, 12, 64, 32, 16]`) and `pub const fn max_steps(self) -> u8` (`128` for straight, `96` for triplets per manual `MEAS EDIT`).
- Define `SyncSrc { Auto, Int, Midi, Usb }`, `MasterClock` struct holding `bpm_x100: u16`, `mstr_scale: StepScale`, `mstr_step_len: u8`, `count_in_steps: u8`, `count_in_remaining: u8`, `metronome_on: bool`, `sync_src: SyncSrc`, `tick_96ppqn: u64`, `tap_ring: [u32; 4]`.
- Provide `MasterClock::tick_interval_us(&self) -> u32` (`60_000_000_00 / (bpm_x100 * 96)` in integer math), `tap(&mut self, now_ms: u32) -> Option<u16>`, `ext_clock_pulse(&mut self, port_is_usb: bool, now_us: u64)`.

---

## Goal 2 — `NUM_TRACKS` × 16 Clips × 128 Steps (Vendor 16-Slot Layout)

### Vendor Ground Truth & Pitfalls
- **Exact vendor 16-slot step format (`MC707-SYSEX.md`, `mpj.js`, `zc-seq.js`):**
  - `CLIPS_PER_TRACK = 16`, `MAX_STEPS = 128`, `NOTE_SLOTS = 16` per step.
  - Per-slot fields: `note: u8` (`0..=127`, `0xFF` = empty), `vel: u8` (`1..=127`, empty default `0x50`), `start: i8` (`-50..=+99` hundredths of a step, empty `0`), `end: u8` (`0..=100` hundredths; **`100` = tie** into next step, empty default `0x50`), `substep: u8` (`0=OFF, 1=1/2, 2=1/3, 3=1/4, 4=FLAM`), `mute_prob: u8` (`0` = always plays, `1..=100` = Drum `MTE` mute probability %; byte-verified from decompressed MC-101 `init.lzs`: the `128 × 0x60` step table spans `+0x3C0..+0x33C0` inside the `0x5C40` clip block, where each step's leading `+0x00..+0x0F` holds the 16 `0x00`-default `MTE`/flag bytes immediately before `+0x10` `note` [`+0x3D0 + s*0x60` in `mpj.js`], `+0x20` `vel`, `+0x30` `start`, `+0x40` `end`, `+0x50` `substep`).
- **Tie representation pitfall:** A note spanning multiple steps is stored **again with the same `note` pitch** in EVERY covered step, with `end = 100` in every step except the last. Each pitch appears at most once per step, packed into the lowest slots (`0..16`).
- **CRITICAL Core 0 RAM BUDGET PITFALL:** `4 tracks × 16 clips × 128 steps × 16 slots × 6 B ≈ 786 KiB` (1.57 MiB for 8 tracks) — **DO NOT construct `Sequencer` by value on Core 0's stack or inside internal SRAM!** Design `Sequencer` with `init_in_place(&mut self)` (or SDRAM-backed `static mut` / `&mut ClipBank` slice in Core 0 SDRAM `0x6040_0000+`) so Core 0 never overflows its stack, while `#[cfg(test)]` host tests can box or allocate it trivially.
- **Clip settings (`MEAS EDIT` / `CLIP EDIT`):** `scale: StepScale`, `step_len: u8` (`1..=128`, max `96` on triplets), `first_step: u8`, `last_step: u8` (`0..step_len`), `play_mode: ClipPlayMode` (`Fwd`, `Rev`, `FwdRev`, `Inv`, `Rnd`), `shuffle: i8` (`-50..=+50`), `transpose: i8` (`-12..=+12`, Tone only), `bend_mute: bool` (Tone only), `sqtz_pct: u8` (`0..=100`), `next_clip: NextClip` (`Stay`, `Stop`, `Clip(u8)`), `chain_len: u16` (`0 = OFF`, `1..=512` steps).
- **Looper tracks:** Looper clips hold `step_len` & `reverse` (no MIDI note slots); they emit `SeqEvent::LooperTrig` / `LooperStop` on clip launch / loop boundary.

### Rust Design
- Replace bring-up 1-note `Step` in `shared/src/sequencer.rs` with `NoteSlot` (`6 B`, `#[repr(C)]`) and `StepData { slots: [NoteSlot; 16] }`.
- Expand `Clip` to hold `StepData` × `128` + `ClipConfig` (`scale`, `step_len`, `first_step`, `last_step`, `play_mode`, `shuffle`, `transpose`, `bend_mute`, `sqtz_pct`, `next_clip`, `chain_len`, `looper_reverse`).
- Provide `StepData::upsert_note`, `remove_note`, `find_note`, `compact_slots` (keeps filled slots lowest-first, empty slots canonical `note=0xFF, vel=0x50, start=0, end=0x50, substep=0, mute_prob=0`), plus `Clip::shift_notes_semi(delta)`, `shift_steps(delta)`, `quantize_all()` (`NOTE UTILITY`).

---

## Goal 3 — Step Recording, Live Recording (`record_live_note`) & Playback Engine

### Vendor Ground Truth & Pitfalls
- **Negative micro-timing lookahead pitfall:** A slot on step `s+1` with `start = -25` fires at 75% through step `s`! On every 96 PPQN sub-tick, evaluate BOTH the current step's slots (`start >= 0`) AND the next step's slots (`start < 0`) so negative micro-timing never gets clipped or dropped.
- **Tie playback pitfall:** When a ringing gate's step has `end == 100` and the next step contains a slot with the same `note`, **do NOT emit `NoteOff`/`NoteOn`** — extend the existing `PendingGate` until the final tied step's `end < 100`.
- **Polyphonic gate tracking:** Current `sequencer.rs` has `[PendingGate; NUM_TRACKS]` (monophonic!). Replace with a polyphonic pool (`16` active gates per track = `NUM_TRACKS * 16`) so chords and multi-pad drum hits expire independently; retriggering the same `(track, note)` without a tie emits `NoteOff` then `NoteOn`.
- **Substep firing (`1..=4`):**
  - `1 (1/2)`: 2 hits evenly within step (`0%`, `50%`); `2 (1/3)`: 3 hits (`0%`, `33%`, `66%`); `3 (1/4)`: 4 hits (`0%`, `25%`, `50%`, `75%`); `4 (FLAM)`: grace hit preceding the main hit (`const FLAM_OFFSET_HUNDREDTHS: i8 = -12`, `const FLAM_VEL_NUM: u8 = 3, FLAM_VEL_DEN: u8 = 4` = 75% velocity, clamped `>= 1`, using the negative-start lookahead pass so flams on step `0` still fire cleanly; keep as clean `pub const` values for optional audio A/B tuning against stock).
- **Swing (`shuffle -50..=+50`):** Offsets odd-indexed steps (`step & 1 == 1`) in hundredths of a step (`shuffle` clamped to valid step window).
- **Playback Quantize (`S.Qtz Clip` / `S.Qtz Mstr`):** Effective strength `q = clip.sqtz_pct.max(master_sqtz_pct)`; pulls stored `start` toward zero: `eff_start = (start as i32 * (100 - q as i32)) / 100`.
- **Live recording (`record_live_note`):**
  - `Input Qtz = ON`: snap to nearest step (`phase >= 50` → next step `start = 0`, else current step `start = 0`).
  - `Input Qtz = OFF`: write exact signed `start` (`-50..=+99`) at current step.
  - On live `NoteOff`, match active recording note and write final `end` (plus `end = 100` tie slots across any intermediate steps crossed while held).
- **Mute / Solo & `PatNoteSlotInit15Svc` (`0x6005_1098`):** Respect `project.is_track_audible(t)` before emitting `NoteOn`, while still letting already-sounding gates emit `NoteOff` when a track is muted mid-note (prevents stuck notes!).

### Rust Design
- Extend `SeqEvent` enum: `MidiClock`, `MidiStart`, `MidiStop`, `Metronome { accent: bool }`, `NoteOn { track, note, vel }`, `NoteOff { track, note }`, `ParamLock { track, param_id, value }`, `LooperTrig { track, clip, reverse }`, `LooperStop { track }`.
- `Sequencer::tick_96ppqn(&mut self, project: &ProjectState, out: &mut [SeqEvent]) -> usize`:
  1. Emit `MidiClock` every 4 ticks (`tick % 4 == 0`), handle count-in countdown + `Metronome` triggers (emit `MidiStart` when count-in hits 0).
  2. Expire due polyphonic `PendingGate`s (extending tied gates when next step matches pitch).
  3. On master-cycle boundary (`mstr_step_len`), apply queued clip launches.
  4. For each `t in 0..NUM_TRACKS`, advance track step phase according to `clip.scale` and `clip.play_mode` (`first_step..=last_step`), apply `next_clip` after `chain_len`, roll `mute_prob`, apply swing + `S.Qtz` + substeps + negative-start lookahead, emit events.
- `Sequencer::record_live_note_on(&mut self, track: usize, note: u8, vel: u8, input_qtz: bool)` and `record_live_note_off(&mut self, track: usize, note: u8)` tracking up to 16 live-held notes.

---

## Verification & Unit Tests
- **Host unit tests (`cargo test -p mc1r1-shared`):**
  1. Polyphonic 4-note chord on one step fires all 4 `NoteOn`s and releases each at its distinct `end` tick.
  2. Multi-step tie (`end = 100` on steps 0 & 1, `end = 50` on step 2) emits exactly ONE `NoteOn` and ONE `NoteOff` at step 2 + 50% (zero retrigger).
  3. Substeps `1/2`, `1/3`, `1/4`, `FLAM` emit exact expected hit counts and sub-tick spacing.
  4. Negative micro-timing (`start = -25` on step 1) fires at step 0 + 75%; `shuffle = +25` delays odd steps; `S.Qtz = 100%` collapses `start` to `0`.
  5. `record_live_note_on`/`off` with `Input Qtz = ON` snaps late note (`phase = 70%`) to next step `start = 0`; with `OFF` preserves micro-timing and creates tie slots across barlines.
  6. Count-in (`4` steps) emits 4 steps of metronome clicks BEFORE `MidiStart` and step 0 notes; `Sync Src = Midi` advances strictly on external `0xF8` pulses.
  7. Muting a track mid-gate still emits `NoteOff` (zero hung notes).
