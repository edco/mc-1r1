# Task G5.5 — Sound Screens: TONE EDIT (+PARTIAL/MFX), KIT EDIT, DRUM COMP, LOOPER MENU, TOTAL FX (MFX/COMP/EQ/REVERB/DELAY)

- **Severity:** P1
- **Relates to:** Task 5.2 (screen layer) — new increment inside phase 5
- **Depends on:** G5.2, G5.3, G1.3, G4.3, G4.6
- **Blocks:** G3.13, G4.4 (part-parameter editing UX), G8.2
- **Files:** new `shared/src/ui/screens_sound.rs`, `shared/src/ui_model.rs`
- **Spec sources:** manual §Tone Track Partial Parameters, §Part Parameter,
  §Drum Kit Tone Parameters (+ `PAD CTRL`/`PAD EQ`, `DRUM COMP 1–6`),
  §Total Effects (`[SHIFT]`+`[MULTI FX]`, edit MFX/COMP/EQ/REVERB/DELAY),
  §Effect Parameters (full parameter tables), §LOOPER Track / §LOOPER MENU,
  §Selecting Sounds (browser), §MFX Parameters (index + 22 note values)

## Gap in current code

No sound-editing screen exists (see G5.4 for the `CoreView` inventory). The
parameters exist only as record fields in `zencore_fmt.rs` (correct layout) and
as descriptors after G1.3 — **nothing on the device can read or write them**.
Consequently: factory/SD presets can be selected (G1.2) but never tuned;
MFX types/parameters (G4.6) are unselectable; the drum kit’s per-pad
`PAD CTRL`/`PAD EQ`/`DRUM COMP` sets are invisible; and the TOTAL FX section
(MFX, 3-band COMP, 5-band EQ, REVERB, DELAY) has no entry point at all,
even though `UiAction`/`CoreView` for MFX exists only as the `[MFX]` key’s
knob bank (`ui_model.rs:647`, `knob_bank`).

## Required behavior

Rows come from the G1.3 descriptor tables; **labels, order, ranges, units, and
defaults are the manual’s, byte-exact**; writes go through the G5.2 `ValueSink`
(project → `.mpj` + Core 1 push, G1.4).

1. **`TONE EDIT`** (tone track, `[SOUND]`-family entry per manual):
   tabs `COMMON` (`CMN`: partial count, mono/poly, tune, key shift, `MFX`
   on/type/params), `MOD` (`PMT` switch/key range/vel range/fade, `MCTL1–4`
   source/destination/sens with the 109-value source and 49-value destination
   lists), `PARTIAL 1..n` (`PTL`: level/pan/coarse/fine/random, wave group +
   number through the G1.2 catalog, `PENV`/`FENV`/`AENV` stages, `LFO1/2`
   form/rate/offset/detune/`LFO_LOCK`, `EQ`), `MFX` (per-type parameter set),
   and the **`KNOB CTRL`** view of the assignable part parameters (G5.1).
2. **`KIT EDIT`** (drum track): `KCMN` (kit common), `KCMP` (kit comp,
   the `DRUM COMP 1–6` parameter set: Attack/Release/Thres/Ratio/Knee/Gain/
   `Out Asgn`), per-instrument (`KPTL`, `KEQ`, level/pan/tune/mute group),
   the 16 pad map, `PAD CTRL` and `PAD EQ` (per pad), and the wave/sample
   reference for each instrument (WAVE FILE browser, G7.1).
3. **`TOTAL FX`** (`[SHIFT]`+`[MULTI FX]`, hold to edit): five sub-screens
   exactly as the manual groups them — `MFX` (type + parameters + `MFX CTRL
   Src1–4/Dst1–4/Sens1–4`), `COMP` (3-band, per-band attack/release/
   release-sync/threshold/ratio/knee/output-gain + split freqs + per-band GR
   meters, v1.60), `EQ` (5-band, `EQ Input Gain`, Low/Mid1–3/High, Q),
   `REVERB` (7 types × their parameter sets), `DELAY` (9 chorus/delay types ×
   their parameter sets, tempo-sync note values from `NOTE_LEN_RATIOS`).
4. **`LOOPER MENU`**: `Rec Source`, `Rec Meas`, `BPM Sync`, `Reverse`, pitch
   parameters (`Pitch Chrom/Fine/Shift`), `WAVE FILE` load, `EXPORT`,
   `OPTIMIZE`, `Clear`, with the manual’s prompts and the vendor errors
   (`Memory Full!`, `Wrong TrackType!`, `Clip Not Found!`).
5. **Context rules**: partial tabs appear only for existing partials; MFX
   parameter rows only when `Switch: ON`; `DRUM COMP` only on `DRUM + COMP`
   tracks; Looper rows only on Looper tracks; a preview voice (`[SOUND]`,
   G5.2) so edits are audible while editing.
6. **MFX type paging** for 94 types with the manual’s category grouping
   (Filter / Modulation / Chorus / Dynamics / Delay / Lo-fi / Pitch /
   Combination / Other) and v1.80 entries visible (registry from G4.6).

## Acceptance gates

- [ ] Host: golden snapshots for each screen at defaults (title + rows, 16×2
      byte-exact) and for a stock tone/kit record loaded from G1.1 fixtures.
- [ ] Host: full-coverage test — every descriptor in the G1.3 tables for
      `CMN/MFX/PMT/PTL/PENV/FENV/AENV/LFO/EQ/SCMN/SPMT/SPTL/KCMN/KCMP/KPTL/KEQ`
      is reachable from at least one screen (a generated reachability matrix).
- [ ] Host: write path — every screen row write round-trips through `.mpj`
      (G3.4) and posts the matching Core 1 command (G1.4).
- [ ] Device: edit `Cutoff`/`Attack`/`LFO Rate` on a factory tone and hear it
      (G4.3 link); select MFX `29 Overdrive` and set drive/level (G4.6 link).
- [ ] Device: TOTAL FX: pick a reverb type, set `Pre Delay`/`Time`; the 3-band
      comp’s GR meters move; the 5-band EQ’s Mid2 Q edits (verify vs a stock
      unit by capture, G8.2).
- [ ] Device: KIT EDIT: change a pad’s level/pan/tune and its comp;
      `PAD CTRL` maps a knob to that pad; the kit survives save/load.
- [ ] Device: LOOPER MENU reaches `EXPORT`/`OPTIMIZE` (G4.5) and shows
      `Memory Full!` when the pool is exhausted.
