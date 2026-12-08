# Task G1.3 — Parameter Metadata Tables (Ranges, Labels, Packing, Curves)

- **Severity:** P0
- **Relates to:** Task 1.3 (`zencore_fmt.rs`, `synth_state.rs`) — same scope, unfinished depth
- **Depends on:** 1.3
- **Blocks:** G2.1, G3.13, G4.3, G4.4, G5.1, G5.2, G5.4, G5.5, G8.1
- **Files:** new `shared/src/param_meta.rs`, `shared/src/zencore_fmt.rs`, `shared/src/synth_state.rs`, `shared/src/fx_params.rs`
- **Spec sources:** `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` (all groups `CMN`, `MFX`,
  `PMT`, `PTL`, `PENV`, `FENV`, `AENV`, `LFO`, `EQ`, `SCMN`, `SPMT`, `SPTL`, `KCMN`,
  `KCMP`, `KPTL`); manual §Parameter List, §MFX Parameters, §Effect Parameters;
  `mc-101-re/docs/mmio_register_map.md` (`ParamTbl<NNN>` services #763/#764)

## Gap in current code

`zencore_fmt.rs` encodes/decodes records field-for-field (verified against the doc,
e.g. `TonePtl` covers all PTL rows), **but nothing describes the parameters**:

- No range, unit, enum-value list, default, or 7-bit/nibble packing metadata per
  parameter. The doc gives all of it (`1`, `2 nibbles +128`, `4 nibbles`, `7-bit +64`).
- No value-label tables, so no screen can print `MONO/POLY`, `LPF/BPF/HPF/PKG/LPF2/LPF3`,
  `TYPE-JP/TYPE-M/TYPE-P`, note values (`1/64T … 4`), `OFF/1–127`, dB strings, etc.
- Part-parameter ids are a 10-entry ad-hoc list (`synth_state.rs:16-24`:
  `OSC_WAVE`, `FILTER_CUTOFF`, `FILTER_RESO`, `AMP_*`, `LFO_RATE_HZ`, `LFO_DEPTH`)
  vs the manual's ~24 assignable Part Parameters.
- `MfxType` has 12 invented values (`fx_params.rs:49-62`) vs 93 effect types
  (00–90 + Ver. 1.80 `Exciter`, `Phonograph`, `JD Multi`); `zencore_fmt.rs:212`
  rejects `mfx_type > 90`, so v1.80 types are unrepresentable.
- MFX per-type parameter sets (the manual lists full parameter lists for all 93)
  have no table at all (`MfxBlock.params: [i16; 32]` is unlabelled).

## Required behavior

1. **`ParamDescriptor` table** generated from `ZENCORE-PARAMETERS.md` columns:
   `{ group, id, name, offset, size_bytes, packed_as, bias, min, max, default,
   enum_labels: &[&str] | None, unit, knob_assignable, mfx_gate }`.
   Must be `const` data (no heap), and round-trip with `zencore_fmt` getters/setters.
2. **Packing codecs** unified: 7-bit, 7-bit `+64`, 2-nibble `+128`, 4-nibble,
   4-nibble `+1024` (matches `sysex::encode_nib2/nib4` — reuse, don't fork).
3. **Part-parameter id table** matching manual §Part Parameter (KNOB CTRL):
   `Level`, `Mix Level`, `Pan`, `Delay Send`, `Reverb Send`, `Coarse Tune`,
   `Fine Tune`, `Mono/Poly`, `Legato`, `VoiceAsgn`, `Bend Range`, `Bend Mode`,
   `Unison Sw`, `Portament`, `Porta Time`, `Cutoff`, `Resonance`, `Attack`, `Decay`,
   `Release`, `Vib Rate`, `Vib Depth`, `Vib Delay`, `Oct Shift`, `Velo Sens`,
   `SYS-Ctrl1–4`, `Pitch Bend` — with value ranges (`-64..+63`, `0..127`, `TONE`
   sentinel handling).
4. **MFX registry**: 93+1 entries (`00`–`90`, `91`–`93` v1.80) each with
   `name`, `param_count`, `ParamDescriptor[≤32]` (name, range, enum labels),
   `MFX CTRL` slot map, and the manual's tempo-sync note-value table
   (22 note values, already in `fx_params::NOTE_LEN_RATIOS` — key it by id).
   Relax `zencore_fmt.rs:212` to `> 127`.
5. **Curve tables as data**: velocity/mod curves `0..7` incl. `g_awModCurveSrc`
   (the shaping table used by `mod_engine::apply_mod_curve`,
   `round(32768*(i/127)^2)` form), env time curve
   `t_ms(x) = 0.5*(2^(x/72)-1)`, cutoff/level scaling — one module, used by
   Phase 4 and the screen renderer.

## Acceptance gates

- [ ] Host: generated table's row count equals the doc's row count per group
      (`CMN`/`PMT`/`PTL`/`PENV`/`FENV`/`AENV`/`LFO`/`EQ`/`SCMN`/`SPMT`/`SPTL`/`KCMN`/`KCMP`/`KPTL`),
      asserted in a build-time const check.
- [ ] Host: for every descriptor, `decode(encode(value)) == value` at `min`, `max`,
      `default`, and the doc's “Sent as” example (e.g. `500` → `00 01 0F 04`).
- [ ] Host: MFX registry has 94 entries, names byte-match the manual index
      (`01 Equalizer` … `90 Phaser 100`, `Exciter`, `Phonograph`, `JD Multi`).
- [ ] Host: `MfxBlock` with `mfx_type = 93` decodes successfully.
- [ ] Device: console `pmeta PTL CUTOFF` prints `0..1023 default 1023 4-nibble`.
