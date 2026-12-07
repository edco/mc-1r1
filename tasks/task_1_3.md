# Task 1.3 — ZEN-Core Tone, Drum Kit, MFX & Project Parameter Schema (`tone_pcmx_*`, `kit_pcmx_*`)

- **Files:** new `mc-1r1/shared/src/zencore_fmt.rs` (declare `pub mod zencore_fmt;` in `mc-1r1/shared/src/lib.rs`), `mc-1r1/shared/src/synth_state.rs`
- **Depends on:** Task 1.2 (`wave_table.rs` `TableHeader` for `type=4` Tone / `type=5` Kit containers)
- **Vendor Oracle:** `TonePcmExSlotRead` (`0x0110_DA9A`), `KitPcmxSlotRead` (`0x0110_DCE0`), `KitSlotLoadGate` (`0x0111_0972`), `VoicePresetApply` (`0x0111_0850`), `PatchDspProgLaneWrite` (`0x0110_A106`), `RecDescOpen/Commit/Set` (`0x0101_8A28..0x0101_8B6C`)
- **Reference Specs:** `mc707-toolbox/docs/ZENCORE-PARAMETERS.md`, `mc707-toolbox/src/zen/zc-factory.js`, `mc707-toolbox/src/zen/zc-mfx-data.js`, `mc707-toolbox/docs/MC707-SYSEX.md`, `mc-101-re/docs/update_pack_file_formats.md` (§3–§4)

## Goal 1 — ZEN-Core Tone Struct & Factory Binary Decoder (`0x598` PCMX / `0x660` PCM-EX)

### Vendor Ground Truth & Pitfalls
- **Two factory record sizes share the EXACT same prefix (`0..1432` = `0x598`):**
  - `tone_pcmx_cmn.bin` / `tone_pcmx_test.bin` (`type=4, ver=0x14, rec_size=0x598 = 1432 B`): `CMN`..`EQ` only (no VA synth blocks; default `SCMN`/`SPMT`/`4×SPTL` to init values).
  - `tone_pcmEx_*.bin` (`ky022`, `rpg68`, `slgnd`, `snsyn`, `i5080`; `type=4, ver=0x17, rec_size=0x660 = 1632 B`): full C struct including `SCMN` (`1432`), `SPMT` (`1440`), `4×SPTL` (`1488..1632`).
- **Exact little-endian C struct block layout (`zc-factory.js` `FW_MAP`, byte-verified on 1,151 SysEx params on v1.82):**
  - `CMN` (`+0`, 64 B): `name[16]` (`0`), `category: u8` (`16`, `0..=49`), `level: u8` (`20`, `0..=127`), `pan: i8` (`21`, `-64..=63`), `priority: u8` (`24`), `pit_crs: i8` (`25`, `-48..=48`), `pit_fine: i8` (`26`, `-50..=50`), `octave: i8` (`27`, `-3..=3`), `stretch: u8` (`28`), `analog_feel: u8` (`29`), `mono_poly: u8` (`30`), `legato_sw: u8` (`31`), `retrig_intvl: u8` (`32`), `porta_sw: u8` (`33`), `porta_mode: u8` (`34`), `porta_type: u8` (`35`), `porta_start: u8` (`37`), `porta_time: u16` (`38`, `0..=1023`), `bend_range_up: u8` (`40`), `bend_range_dw: u8` (`41`), `bend_mode: u8` (`42`), `soft_level_sens: u8` (`43`), `porta_crv: u8` (`48`), `ptl_lfo_lock: u8` (`49`). **Pitfall:** bytes `44..=47` are reserved phrase fields (NOT `porta_crv`/`ptl_lfo_lock`).
  - `MFX` (`+64`, 80 B): `mfx_type: u8` (`0`, `0..=90`), `mfx_switch: u8` (`1`), `cho_send: u8` (`2`), `rev_send: u8` (`3`), `ctrl_src[4]: u8` + `ctrl_sens[4]: i8` interleaved at `4..11`, `ctrl_asgn[4]: u8` (`12..15`), `params[32]: i16` (`16..79`, `-20000..=20000`).
  - `PMT` (`+144`, 56 B): `vel_ctrl: u8` (`4`), `level_crv: u8` (`5`), then 4 partials stride `12` from `+8`: `ptl_sw: u8` (`+0`), `krange_lo/up` (`+4/+5`), `kfade_lo/up` (`+6/+7`), `vrange_lo/up` (`+8/+9`), `vfade_lo/up` (`+10/+11`).
  - `PTL[4]` (`+200`, stride `124` = `0x7C`, ends `696`): `level: u8` (`0`), `pit_crs: i8` (`2`), `pit_fine: i8` (`3`), `pit_rnd: u16` (`4`), `pan: i8` (`6`), `pan_kf: i8` (`7`), `pan_rnd: u8` (`8`), `pan_alt: i8` (`9`), `env_mode: u8` (`10`), `delay_mode: u8` (`11`), `dly_time_sync: u8` (`12`), `dly_time_note: u8` (`13`), `dly_time: u16` (`14`), `cho_send: u8` (`16`), `rev_send: u8` (`17`), `rx_bend/expr/hold/redamp_sw: u8` (`18..21`), `out_asgn: u8` (`22`), `wav_gtype: u8` (`23`), `wav_gid: u16` (`24`), `wav_num_l: u16` (`26`), `wav_num_r: u16` (`28`), `wav_gain: u8` (`30`), `fxm_sw/color/depth: u8` (`31..33`), `pit_kf: i16` (`34`), `soft_eq_sens: u8` (`36`), `filter_type: u8` (`37`), `cutoff: u16` (`40`), `cutoff_kf: i16` (`42`), `cutoff_vcrv: u8` (`44`), `cutoff_vsens: i8` (`45`), `reso: u16` (`46`), `reso_vsens: i8` (`48`), `bias_level: i8` (`49`), `bias_pos: u8` (`50`), `bias_dir: u8` (`51`), `level_vcrv: u8` (`52`), `level_vsens: i8` (`53`), `penv/fenv/aenv_tkf: i8` (`54..56`), `vib_pit/cut/amp_sens: i8` (`57..59`), 4× `MCTL` stride `12` from `60` (`src: u8`, `4×(dst: u8, sens: i8)` = 9 B + 3 pad), `damp_free: u8` (`108`), `stereo_width: u8` (`109`), `stereo_detn: i8` (`110`), `df_dcy_ofst: i8` (`111`), `tempo_sync: u8` (`112`).
  - `PENV[4]` (`+696`, stride `24`): `depth/vsens/t1_vsens/t4_vsens: i8` (`0..3`), `t[4]: u16` (`4..11`), `l[5]: i16` (`12..21`, `-511..=511`), `vcrv: u8` (`22`).
  - `FENV[4]` (`+792`, stride `24`): `depth: i8` (`0`), `vcrv: u8` (`1`), `vsens/t1_vsens/t4_vsens: i8` (`2..4`), `t[4]: u16` (`6..13`), `l[5]: u16` (`14..23`, `0..=1023`).
  - `AENV[4]` (`+888`, stride `16`): `t1_vsens/t4_vsens: i8` (`0..1`), `t[4]: u16` (`2..9`), `l[3]: u16` (`10..15`, `L1..L3`).
  - `LFO[4]` (`+952`, stride `104`): `LFO1` (`+0`, 52 B) and `LFO2` (`+52`, 52 B), each: `form/rate_sync/rate_note/step_max: u8` (`0..3`), `rate: u16` (`4`), `ofst: i8` (`6`), `rate_detn: u8` (`7`), `delay: u16` (`8`), `delay_kf: i8` (`10`), `fade_mode: u8` (`11`), `fade: u16` (`12`), `key_trig: u8` (`14`), `pit/tvf/tva/pan_depth: i8` (`15..18`), `phase_pos: u8` (`19`), `steps[16]: i8` (`20..35`, `-72..=72`), `step_curves[16]: u8` (`36..51`, `0..=36`).
  - `EQ[4]` (`+1368`, stride `16`): `lo/mid/hi_gain: i16` (`0/2/4`, `-240..=240` tenths dB), `lo/mid/hi_freq: u16` (`6/8/10`, `20..=16000` Hz), `mid_q: u8` (`12`, `5..=160` tenths), `sw: u8` (`13`).
  - `SCMN` (`+1432`, 9 B): `unison_sw: u8` (`0`), `unison_size: u8` (`1`, `2..=8`), `unison_detn: u8` (`2`), **pad at `3`**, `bend_range_fine_up: u8` (`4`), `bend_range_fine_dw: u8` (`5`), `rnd_pit_val: u8` (`6`), `rnd_pit_num: u8` (`7`), `condition: u8` (`8`).
  - `SPMT` (`+1440`, 48 B): `struct12/34: u8` (`12/13`), `ring12/34_level: u8` (`16/17`), `ring_osc_level[4]: u8` (`18..21`), `xmod12/34_depth: u16` (`24/26`), `xmod_osc_level[4]: u8` (`28..31`), `ptl_phs_lock: u8` (`32`), `xmod2_12/34_depth: u8` (`33/34`).
  - `SPTL[4]` (`+1488`, stride `36`): `osc_type: u8` (`0`), `va_form: u8` (`1`), `sync_wav_num: u16` (`2`), `pw: u8` (`4`), `pwm_depth: i8` (`5`), `ssaw_detune: u8` (`6`), `click_type: u8` (`7`), `hpf_cutoff: u16` (`8`), `filter_type: u8` (`10`, `0=TVF, 1=VCF`), `filter_slope: u8` (`11`), `adsr_env_sw: u8` (`12`), `fat: u8` (`13`), `vcf_type: u8` (`14`), `osc_att: u8` (`15`), `cutoff_kf_bp: u8` (`16`), `va_invert_sw: u8` (`17`), `fenv_fine_depth: i8` (`18`), `penv/fenv/aenv_lfo_trig_sw: u8` (`19..21`), `pitch_down_depth: u8` (`22`), `vcf_gc: u8` (`23`).
- **`TonePcmExSlotRead` (`0x0110_DA9A`) quirk:** When `ver < 0x23` (`ver = 0x17`), firmware copies into a `0x650` buffer and overwrites 4 bytes (`+0x2CE, +0x2E6, +0x2FE, +0x316`, i.e., `696 + i*24 + 22` = `PENV[0..4].vcrv`) to `1`! Force `penv[i].vcrv = 1` when loading `ver < 0x23` records.

### Rust Design
- Define `#[derive(Clone, Debug, PartialEq, Eq)]` `#![no_std]` structs with `Default` matching `ZENCORE-PARAMETERS.md` `Init` values:
  - `ZenTone` containing `cmn: ToneCmn`, `mfx: MfxBlock`, `pmt: TonePmt`, `partials: [TonePartial; 4]` (grouping `ptl`, `penv`, `fenv`, `aenv`, `lfo: [PartialLfo; 2]`, `eq: PartialEq3`, `sptl`), `scmn: ToneScmn`, `spmt: ToneSpmt`.
  - `ZenTone::from_pcmx_bytes(buf: &[u8]) -> Result<Self, FmtError>` (accepts `0x598` or `0x660`; for `0x598` initializes `scmn`/`spmt`/`sptl` to defaults; for `0x660` with `ver < 0x23` applies `penv[i].vcrv = 1` override helper).
  - `ZenTone::to_pcmex_bytes(&self, out: &mut [u8; 0x660])` (round-trip serializer for `.mpj` / Core 0 → Core 1 staging).

## Goal 2 — ZEN-Core Drum Kit Struct & Factory Binary Decoder (`0xD00` = 3328 B)

### Vendor Ground Truth & Pitfalls
- **Exact `kit_pcmx_*` record layout (`0xD00` = 3328 B, verified in `KitSlotLoadGate` + `RPG69_C0C` binary dump):**
  - `KCMN` (`+0x000`, 28 B): `name[16]` (`0..15`), pad `0xCD` (`16..17`), `phrase: u16` (`18..19`), `level: u8` (`20`, `0..=127`), `phrase_vel_rate: u8` (`23`, `1..=200`, init `100`), `phrase_vel_shift: i8` (`24`, `-100..=100`). (Bytes `21..22`, `25..27` = pad/`0xCD`).
  - `MFX` (`+0x01C` = 28, 84 B aligned; payload 80 B identical to Tone `MFX` layout).
  - `KCMP[6]` (`+0x070` = 112, 48 B = `6 × 8` B): per compressor: `sw: u8` (`0`), `attack: u8` (`1`, `0..=100`), `release: u8` (`2`, `0..=99`), `threshold: i8` (`3`, `-60..=0`), `ratio: u8` (`4`, `0..=7`), `knee: u8` (`5`, `0..=30`), `post_gain: i8` (`6`, `-48..=48`), `out_asgn: u8` (`7`, `0=DRY, 1=MFX`).
  - `KPTL[88]` (`+0x0A0` = 160, 1760 B = `88 × 20` B, MIDI notes `21..=108`, index `i = note - 21`):
    - **DOC CORRECTION (`muse_pcmx_sound_table_formats.md` §6 was wrong on `+0x08..+0x13`! Verified against `PatchDspProgLaneWrite` + `kit_pcmx_cmn.bin` + `MC707-SYSEX.md`):**
      `+0x00` `inst_num: u16` (`0`=Off), `+0x02` `inst_gtype: u8` (`0`=ROM, `1`=User, `2`=Exp), `+0x03` pad (`0xCD`), `+0x04` `inst_gid: i16`, `+0x06` `level: u8` (`0..=127`), `+0x07` pad (`0xCD`), `+0x08` `pan: i8` (`-64..=63`), `+0x09` `cho_send: u8`, `+0x0A` `rev_send: u8`, `+0x0B` `mute_grp: u8` (`0..=31`), `+0x0C` `out_asgn: u8` (`0=DRY, 1=MFX, 2..7=COMP1..6`), `+0x0D` `key_ofst: i8` (`-24..=24`), `+0x0E` `pit_fine_ofst: i8` (`-50..=50`), `+0x0F` `cutoff_ofst: i8` (`-100..=100`), `+0x10` `reso_ofst: i8`, `+0x11` `tva_atk_ofst: i8`, `+0x12` `tva_dcy_ofst: i8`, `+0x13` `tva_rel_ofst: i8`.
  - `KEQ[88]` (`+0x780` = 1920, 1408 B = `88 × 16` B): identical layout to Tone `PartialEq3` (`lo/mid/hi_gain: i16` at `+0/+2/+4`, `lo/mid/hi_freq: u16` at `+6/+8/+10`, `mid_q: u8` at `+12`, **`sw: u8` at `+13` (`+0x0D`)**, `+14..+15` reserved `0x00, 0x00` — byte-verified across factory `kit_pcmx_cmn.bin` & `kit_pcmx_rpg68.bin`, e.g. `Standard Kit` key 23 has `0a 01 00 00` at `+12..+15` with EQ enabled vs `Room Kit` key 40 `0a 00 00 00` with EQ disabled).

### Rust Design
- `pub const KIT_NUM_KEYS: usize = 88;` / `pub const KIT_FIRST_MIDI_NOTE: u8 = 21;` / `pub const KIT_REC_SIZE: usize = 0xD00;`
- `pub struct KitCmn`, `pub struct KitComp` (`[KitComp; 6]`), `pub struct KitKeySlot`, `pub struct ZenKit` (`cmn`, `mfx: MfxBlock`, `comps: [KitComp; 6]`, `keys: [KitKeySlot; 88]`, `eqs: [PartialEq3; 88]`).
- `ZenKit::from_bytes(buf: &[u8]) -> Result<Self, FmtError>` and `ZenKit::to_bytes(&self, out: &mut [u8; 0xD00])`.

## Goal 3 — Project, Track & Total FX Parameter Blocks (`synth_state.rs` + `zencore_fmt.rs`)

### Vendor Ground Truth & Pitfalls
- **Parameterize all track arrays on `NUM_TRACKS`** (`4` on MC-101, `8`-ready for MC-707).
- **Project/Track/Total FX layouts (verified from `MC707-SYSEX.md` & reference manual):**
  - **Project header:** `name: [u8; 16]`, `bpm_x100: u16` (`4000..=30000`, note `synth_state.rs` currently stores `bpm_tenths` — keep compatible or add `bpm_x100` accessor), `master_level: u8` (`0..=127`, default `100`).
  - **Track settings (`[TrackSettings; NUM_TRACKS]`):** `kind: TrackKind` (`Tone`/`Drum`/`DrumComp`/`Looper`/`None`), `sound_src: SoundSrc` (`Track=0`/`Clip=1`), `midi_channel: u8`, `mix: TrackMix`, `eq: MasterEq5` (5-band: `sw`, `input_gain`, `lo/m1/m2/m3/hi_gain` `-24..=24`, freqs, 3 mid Qs).
  - **Total FX:** `project_mfx: [MfxBlock; 3]` (index `0` = Master Multi FX), `delay_chorus: DelayChorusBlock` (`sw`, `effect_type: 0..=9`, `level`, `rev_send`, `params: [i16; 20]`), `reverb: ReverbBlock` (`sw`, `effect_type: 0..=7`, `level`, `params: [i16; 20]`), `master_eq: MasterEq5`, `master_comp: MasterComp3Band` (`sw`, 3 bands × `{attack, release, threshold, ratio, knee, gain}`, `split_freq: [u8; 2]`, `release_sync: [u8; 3]`).
- **Keep existing `SynthPatch` / `ProjectState` / `VoiceAllocator` public API intact** in `synth_state.rs` so existing tests and `core0`/`core1` builds do not break; attach/integrate the new typed FX/track config structs cleanly.

### Rust Design
- Put binary-format codecs & parameter descriptors (`ZenTone`, `ZenKit`, `MfxBlock`, `DelayChorusBlock`, `ReverbBlock`, `MasterEq5`, `MasterComp3Band`, `FmtError`) in `zencore_fmt.rs`.
- Extend `synth_state.rs` with `TotalFxState` and `TrackEq` / `SoundSrc` (parameterized on `NUM_TRACKS`), plus `#[derive(Clone, Copy)]` where stack-safe (note `ZenTone` ~1.6 KB and `ZenKit` ~3.3 KB should be passed by `&` / `&mut` or staged in static/SDRAM buffers, never copied casually on small ARM task stacks).

## Verification & Unit Tests
- **Tone `0x598` & `0x660` fixture tests:** decode embedded byte slices of `tone_pcmx_cmn[0]` (`"Piano 1"`, `cat=1, lvl=75, mfxType=0`) and `tone_pcmEx_ky022[0]` (`"AX Classic Lead"`, `cat=34, lvl=80, mfxType=39, scmn.unison_size=4, unison_detn=20`); verify `ZenTone::to_pcmex_bytes` → `from_pcmx_bytes` exact round-trip across all 1,151 parameter fields, including negative signed values (`pan=-64`, `penv.l0=-511`, `mfx.params[0]=-20000`).
- **Drum Kit `0xD00` fixture test:** decode `kit_pcmx_rpg68[0]` (`"TR-909 3"`, `kcmn.level=120`), verify key 36 (`idx=15`, `inst=49, lvl=127, rev=30, out=1`), key 42/46 (`mute_grp=1`), key 48 (`pan=+20`), key EQ (`lo=200, mid=1000, hi=2000, q=10`), and exact `to_bytes` round-trip.
- **Range validation tests:** reject truncated slices (`< 0x598`, `< 0xD00`), out-of-range `category > 49` / `level > 127` / `mfx_type > 90`.
- **Total FX & `NUM_TRACKS` test:** default `TotalFxState` values match `MC707-SYSEX.md` flat defaults (gains `0`, master level `100`, 3-band comp off).
