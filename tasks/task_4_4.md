# Task 4.4 — Polyphonic Voice Allocator, Drum Kit Engine & Track Mixer

- **Files:** `mc-1r1/shared/src/synth_state.rs`, `mc-1r1/shared/src/drum_kit.rs` (declare in `lib.rs`), `mc-1r1/core1/src/voice_mgr.rs`, `mc-1r1/dsp/dsp2_filt.rs`, `mc-1r1/dsp/dsp4_mix.rs`
- **Depends on:** Task 1.2 (`inst_pcmx`), Task 1.3 (`zencore_fmt` Tone/Kit/Track structs), Task 4.1–4.3 (Multi-DSP runtime, Oscillators, Partial Engine)
- **Vendor Oracle:** `VoicePresetApply` (`0x0111_0850`), `KitSlotLoadGate` (`0x0111_0972`), `PatchMonoAlloc` (`0x0110_5132`), `PolyVoiceSteal` (`0x0110_FFDE`), `PatchDspProgLaneWrite` (`0x0110_A106`), `CFspRCompCOMP2CH1BAND` (`0x612B_F2B3`)
- **Reference Specs:** `mc-101-re/docs/muse_pcmx_sound_table_formats.md` (§5–§6), `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` (`CMN`, `PMT`, `KCMN`, `KCMP`, `KPTL`, `EQ`)

---

## Goal 1 — 4-Partial Tone Voice Allocator & Dynamic DSP-Budget Stealing

### Vendor Ground Truth & Pitfalls
- **Multi-partial voice allocation (`PatchMonoAlloc` `0x0110_5132`, `PMT`):**
  - One MIDI note on a Tone track spawns `1..4` active partials (each stereo PCM partial consumes 2 Hardware PCM lanes; VA/SuperSAW/Structure partials consume DSP0/1 + DSP2/3 slots).
  - **PMT Gating (`PMT`, `ZENCORE-PARAMETERS.md`):** For each partial `p in 0..4` with `PMT_PTL_SW == 1`:
    - Key range `[KRANGE_LO, KRANGE_UP]` with linear/exp crossfade `[KRANGE_LO - KFADE_LO .. KRANGE_LO]` and `[KRANGE_UP .. KRANGE_UP + KFADE_UP]`.
    - Velocity control `VEL_CTRL`: `0=OFF` (ignore vel range), `1=ON` (evaluate `[VRANGE_LO, VRANGE_UP]` + `VFADE_LO/UP`), `2=RANDOM` (vendor LCG `state = state * 0x497D + 1; v = (state & 0x7F).max(1)` in `PatchMonoAlloc`), `3=CYCLE` (round-robin across enabled partials).
    - `PMT_LEVEL_CRV`: `0=EXP` (squared fade gain), `1=LINEAR`.
- **Voice stealing & DSP budget (`PolyVoiceSteal` `0x0110_FFDE`):**
  - Vendor maintains a per-DSP voice-span budget (`g_wPerfSpanCnt0` / `0x2008_0804` with per-voice span cost `0x1C` and per-part voice reserve `PerformModePtr + part + 0x1C`).
  - Steal preference order:
    1. Releasing voices (`!gate` / flag `0x2000`) whose track exceeds its voice reserve, oldest/quietest first.
    2. Active voices honoring `CMN.PRIORITY`: `0=LAST` (steal oldest held note) vs `1=LOUDEST` (steal lowest current `AENV` output level; ties break by oldest).
    3. Fast fade-out kill (vendor uses `fn00(rec, 0x14, 0)` rapid decay, never hard zero-drop) to avoid clicks.
- **Mono / Legato / Sustain (`CMN` + `PTL`):**
  - `CMN.MONO_POLY == 0` (`MONO`): maintain a per-track held-note stack (capacity ≥ 16, last-note priority). When `LEGATO_SW == 1` and a note is already held, slide pitch (via Portamento) without retriggering envelopes unless interval exceeds `RETRIG_INTVL` (`0..12` semitones, `13=OFF`).
  - `CC 64` (Sustain / Hold-1): if `PTL.RX_HOLD == 1`, NoteOff sets `sustained = true` instead of releasing envelopes; `CC 64 < 64` releases all sustained voices. If `PTL.REDAMP_SW == 1`, pressing `CC 64 >= 64` re-catches voices currently in release (`T4`).
- **Parameterize strictly on `NUM_TRACKS` (`shared/src/synth_state.rs`):** never hardcode `4` tracks.

### Rust Design
- Upgrade `mc-1r1/shared/src/synth_state.rs` (keeping backward-compatible tests or updating unit tests cleanly):
  - `pub struct PartialVoice { pub active: bool, pub gate: bool, pub sustained: bool, pub killing: bool, pub track: u8, pub note: u8, pub key_idx: u8, pub partial_idx: u8, pub mute_group: u8, pub vel: u8, pub age: u32, pub env_level: f32, pub dsp_cost: u8, pub pcm_lane_l: Option<u16>, pub pcm_lane_r: Option<u16>, pub dsp_slot: u8 }`.
  - `pub struct DynamicVoicePool<const MAX_PARTIALS: usize>` (e.g. `MAX_PARTIALS = 32` or `64` matching BMC DSP budget):
    - `alloc_tone_note(track, note, vel, tone_pmt, cmn, track_reserves) -> ArrayVec<usize, 4>`
    - `release_note(track, note, sustain_held: bool)` / `set_sustain(track, down: bool)`
    - `steal_partial(needed_cost: u8, priority: VoicePriority, reserves: &[u8; NUM_TRACKS]) -> Option<usize>`
    - `kill_mute_group(track: u8, mute_group: u8, except_note: u8)` (used by Goal 2).

---

## Goal 2 — 88-Key / 16-Pad Drum Kit Engine & 6-Bus Drum Compressor (`DRUM + COMP`)

### Vendor Ground Truth & Pitfalls
- **Kit loading (`KitSlotLoadGate` `0x0111_0972` & `VoicePresetApply` `0x0111_0850`):**
  - Each Drum Kit (`kit_pcmx_*`, `0xD00` = 3328 B) maps **88 (`0x58`) MIDI notes `21..=108` (`A0..C8`, `key_idx = note - 21`)**. MC-101's 16 drum pads trigger MIDI notes `36..=51` (`C2..D#3`, `key_idx = 15..=30`).
  - `KeySlot[88]` at `+0x0A0` (`0x14` = 20 B each — verified against `PatchDspProgLaneWrite`, `kit_pcmx_cmn.bin`, and `MC707-SYSEX.md`; supersedes outdated `muse_pcmx_sound_table_formats.md` §6): `inst_id` (`+0x00`, `u16`, `0=Off`), `inst_mode` (`+0x02`), `inst_bank` (`+0x04`), `key_level` (`+0x06`), `pan` (`+0x08`, `i8`), `cho_send` (`+0x09`), `rev_send` (`+0x0A`), `mute_group` (`+0x0B`: `0=OFF`, `1..31`), `out_asgn` (`+0x0C`: main/DRY/`COMP1..6`), `key_ofst` (`+0x0D`, `i8` coarse tune), `pit_fine_ofst` (`+0x0E`, `i8` fine tune), `cutoff/reso/atk/dcy/rel` offsets (`+0x0F..+0x13`).
  - `KeyEq[88]` at `+0x780` (`0x10` = 16 B each): `lo/mid/hi` gains (`i16[3]`), `lo/mid/hi` freqs (`u16[3]`, default `200/1000/2000` Hz), `mid_q` (`u16`, default `10` = `1.0`).
  - **User sample mode (`bUV2 == 1` in `VoicePresetApply`):** synthesizes a 1-partial `InstPcmx` record (`partial[0].enable=1`, `wave_src=2`, `wave_num_l=inst_id`, `synth[+0x96]=0x32`).
- **4-Partial Drum Instrument (`inst_pcmx_*`, `0xD8` = 216 B, `PatchDspProgLaneWrite` `0x0110_A106`):**
  - Contains 4 partials (`+0x1C`, `0x1C` = 28 B each) with `vel_range_sw` (`+0x1A`): evaluates `[vel_lower - vel_fade_lower .. vel_upper + vel_fade_upper]` for smooth velocity crossfade (`0x8000` Q15 scale).
  - **Verified vendor gain chain (`0x0110_A106`):** `gain = curve[kit_level] * curve[vel]^2 * curve[inst_level] * curve[key_level] * vel_xfade * curve[partial_level]` shifted by `wave_gain - 3` (`-18..+12 dB` in 6 dB steps).
  - **Mute/choke groups (`PatchMonoAlloc` `+0xAB`):** On NoteOn, if `key_slot.mute_group != 0`, kill all active voices on the same track with matching `mute_group` and `voice.note != incoming_note` (e.g., closed hi-hat MIDI 42 chokes open hi-hat MIDI 46, both group `1`).
  - **Same-note retrigger (`PatchMonoAlloc`):** If `inst` poly/mono flag (`+0x18`) is set, kill prior voices on the exact same `(track, note)` with fast decay (`100` velocity kill) before spawning the new hit.
- **6-Bus Drum Compressor (`KCMP[6]` at `+0x070`, `6 × 8` B = 48 B, `CFspRCompCOMP2CH1BAND` `0x612B_F2B3`):**
  - `KitSlotLoadGate` copies all 6 × 8-byte `KCMP` blocks into DSP comp slots (`g_awModeParamWord1cdc`). Note MC-101 allows assigning drum pads to `DRY`, `MFX`, or `COMP1..6` (`DRUM + COMP` track type).
  - Each `KCMP` block (`ZENCORE-PARAMETERS.md` `KCMP`): `SW` (`0..1`), `ATTCK` (`0.1, 1..100` ms), `RELEASE` (`10..1000` ms), `THRESHOLD` (`-60..0` dB), `RATIO` (`1:1, 2:1, 3:1, 4:1, 8:1, 16:1, 32:1, INF:1`), `KNEE` (`0..30` dB), `POSTGAIN` (`-24..+24` dB in 0.5 dB steps), `OUT_ASGN` (`DRY`/`MFX`).
  - Routing pads to `COMP1..6` uses `KeySlot[k].out_asgn` (`+0x0C`, matching `KPTL` SysEx `OUT_ASGN` in `task_1_3.md`).

### Rust Design
- **Pure `#![no_std]` Drum Kit resolver (`mc-1r1/shared/src/drum_kit.rs`):**
  - `pub struct DrumHitPlan { pub key_idx: u8, pub mute_group: u8, pub comp_bus: Option<u8>, pub partials: [Option<DrumPartialPlan>; 4], pub eq: Eq3Params, pub pan: f32, pub rev_send: f32, pub dly_send: f32, pub to_mfx: bool }`.
  - `pub fn resolve_drum_hit(kit: &DrumKitState, inst: &InstPcmxRecord, note: u8, vel: u8) -> Option<DrumHitPlan>` (pure, host-tested: enforces `21..=108` bounds, computes exact velocity crossfade & gain chain, pitch offsets `key + inst + partial`, mute group).
  - `pub struct Comp1BandCoeffs { pub active: bool, pub atk_alpha: f32, pub rel_alpha: f32, pub thresh_db: f32, pub slope: f32, pub knee_db: f32, pub makeup_lin: f32 }` computed on Core 1 M4F from `KCMP`.
- **BMC DSP2/DSP3 or DSP4 (`COMP1..6`):** 6 stereo feed-forward RMS/peak compressors (one stereo bus each: `s1_log2` / envelope follower / soft-knee gain reduction / `s1_exp2`, summed to track `DRY` or `MFX` bus per `KCMP.OUT_ASGN`).

---

## Goal 3 — Per-Track Stereo Mixer (`0..NUM_TRACKS`)

### Vendor Ground Truth & Pitfalls
- **Signal flow per track `t in 0..NUM_TRACKS`:**
  - Track voices (Tone / Drum + Comp / Looper) → per-track `DRY` + `MFX` split (`OUT_ASGN`) → Track MFX (Task 4.6) → 3-band Track EQ → Track Fader (`0..127` quadratic/dB taper), Pan (`-64..+63`, constant-power `cos/sin` pan law), Mute/Solo gate (`ProjectState::is_track_audible`) → Stereo Master Bus + Send Delay/Chorus Bus + Send Reverb Bus.
  - **Hardware stem readiness (Task 6.1):** Tap each track's post-fader stereo L/R before Master Bus sum so Task 6.1 can expose `10-ch` (MC-101) / `20-ch` (MC-707) USB stems without refactoring the mixer.
  - **Pitfall — Zipper noise on fader/pan/mute:** Always write track mixer gains (`gain_l`, `gain_r`, `send_dly`, `send_rev`) through `WriteDspCoefFloatWithEnv` (`ENV4`, `env_tc = 3..5`, ~5–15 ms ramp) so fader sweeps and Mute/Solo toggles are 100% click-free.

### Rust Design
- **Pure mixer math (`shared/src/synth_state.rs`):**
  - `pub struct TrackMixGains { pub main_l: f32, pub main_r: f32, pub dly_send: f32, pub rev_send: f32 }`.
  - `pub fn compute_track_mix_gains(tracks: &[TrackState; NUM_TRACKS], track: usize, master_level: u8) -> TrackMixGains` (honors solo-overrides-mute across `0..NUM_TRACKS`, constant-power pan, quadratic fader curve).
- **BMC DSP4 mixer kernel (`mc-1r1/dsp/dsp4_mix.rs`):**
  - Reads track stereo buses from `MXM4M` + `DP45` (`DSP5` MFX returns), applies ramped `ENV4` gains (`main_l`/`main_r`, `dly_send`, `rev_send`), runs Track EQ, sums into Master L/R (+ Send FX buses for Task 4.6), writes final stereo pair to `IOMD0[6020]` / `IOMD0[6021]`.

---

## Verification & Unit Tests
- **Host tests (`make -C mc-1r1 test`):**
  - `tone_pmt_key_vel_xfade_and_cycle`: verify `VEL_CTRL` `OFF`/`ON`/`RANDOM`/`CYCLE`, `EXP` vs `LINEAR` fade curves, and 4-partial spawn count.
  - `voice_stealing_priority_and_sustain`: verify `LAST` steals oldest, `LOUDEST` steals quietest `env_level`, released voices steal before held voices, `CC 64` holds & releases properly, and `MONO`/`LEGATO` note stack restores previous held note on release.
  - `drum_kit_mute_group_and_vel_layers`: verify `note < 21 || note > 108` ignored, MIDI 42 chokes MIDI 46 on same mute group (`1`), does NOT choke kick on group `0`, and 4-partial velocity layers crossfade smoothly.
  - `track_mixer_solo_mute_and_pan_law`: verify solo silences non-solo tracks across `0..NUM_TRACKS`, center pan (`0`) gives equal L/R (`~0.707`), hard L (`-64`) mutes R.
- **On-device verification (MC-101):**
  - Trigger a 4-partial ZEN-Core Tone chord exceeding polyphony budget; verify smooth voice stealing with zero clicks.
  - Load a factory `kit_pcmx_*` (e.g., `TR-909 3`), trigger all 16 pads, verify closed hi-hat chokes open hi-hat, velocity layers respond to MIDI velocity, `KCMP` compresses drum bus audibly, and faders/mutes respond cleanly.
