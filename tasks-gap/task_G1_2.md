# Task G1.2 — Preset Tone / Drum Kit / Wave Catalog Model

- **Severity:** P1
- **Relates to:** Task 1.2 (`wave_table.rs`) — same scope, unfinished depth
- **Depends on:** G1.1
- **Blocks:** G3.13, G5.5, G7.4 (browser `PRESET`), G4.2 (wave group numbering)
- **Files:** `shared/src/wave_table.rs`, new `shared/src/preset_cat.rs`, `shared/src/ui/browser.rs`
- **Spec sources:** `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` (`CMN`, `KCMN`, `MFX types`);
  manual §Selecting Sounds & Random Tone Designer (`PRESET`: `All Number`,
  `All Alphabet`, instrument categories), §Browser Compatibility Matrix

## Gap in current code

- `shared/src/wave_table.rs` (814 lines, 5 tests) decodes wave tables, curve params
  (`CurveParamApply` `0x0110_D96A`, `CurveParamCalc` `0x0110_D9B8`), `InstPcmxSlotRead`
  `0x0110_DCC6` semantics, and `wromInfo_KY022.bin` — **zero references from
  `core0/` or `core1/`** (verified by grep): the ROM truth is host-only.
- No **catalog/browse** model: nothing represents preset banks (A/B/C…), tone numbers,
  alphabetic ordering, instrument categories, kit banks, or drum-instrument categories.
- No mapping from a chosen preset to a `ZenTone`/`ZenKit` copy (the MC-101 has **no
  factory tone number** at runtime — `MC707-SYSEX.md` §“No factory tone number”: a clip
  keeps a full copy of the tone). Nothing implements that copy.

## Required behavior

1. `preset_cat.rs`: pure model over QSPI tone/kit record arrays:
   `bank(char) × index → entry`, `All Number` ordering, `All Alphabet` ordering
   (ASCII, space-padded names per ZEN doc §Values), category filter
   (piano/keys/bass/lead/pad/percussion/sfx…), per-entry name (16 chars, space padded),
   partial count, mono/poly flag, drum-kit pad map preview.
2. Preset → project copy API: `clone_preset_tone(cat, idx) -> ZenTone` /
   `clone_preset_kit(...) -> ZenKit`, i.e. the whole-record copy the manual implies
   (“selecting preset tones and drum kits” loads the sound into the track/clip).
3. Wave-number space for the engine: `PTL.WAV_GTYPE` (`INT`/`EXP`/`SAMP`/`MSAMP`),
   `WAV_GID`, `WAV_NUM_L/R` (ZEN doc §PTL offsets `0x1B..0x24`) resolved through
   `wave_table` so Phase 4 can program PCM lanes with validated ROM addresses.
4. `ui/browser.rs` gains typed items (`PresetTone{bank,idx}`, `PresetKit{...}`,
   `Category(...)`) instead of the current `[[u8; 16]; 8]` name slab, with the
   manual's two sort modes as first-class view modes.

## Design sketch

```rust
pub struct PresetCatalog { tones: ToneRegion, kits: KitRegion }
impl PresetCatalog {
    pub fn tone_count(&self) -> usize;
    pub fn tone(&self, i: usize) -> Option<PresetRef>;
    pub fn by_bank(&self, bank: u8) -> impl Iterator<Item = PresetRef>;
    pub fn by_category(&self, cat: InstrumentCategory) -> impl Iterator<Item = PresetRef>;
    pub fn alpha_sorted(&self) -> AlphaIndex;      // precomputed rank table
}
pub fn clone_tone_record(cat: &PresetCatalog, i: usize, dst: &mut ZenTone) -> Result<(), FmtError>;
```

## Acceptance gates

- [ ] Host: catalog counts + names for `tone_pcmx_cmn.bin` / `kit_pcmx_rpg68.bin`
      fixtures match a stock MC-101 listing (sample: Grand Piano, brass, rhythm kit).
- [ ] Host: `All Alphabet` ordering is byte-ordering of the space-padded name
      (tie-broken by index), verified against the vendor's own browse fixture.
- [ ] Host: `clone_tone_record` output re-encodes byte-identical to the source record.
- [ ] Device: console `preset list tone 0 16` prints 16 names; `preset tone 5`
      prints decoded `CMN`/`PTL` for that record.
