# Task G7.3 — Clip Flows: `CLIP IMPORT`, `LOAD CLIP`, `LOAD MIDI`, `SAVE CLIP`, `EXPORT CLIP`

- **Severity:** P1
- **New phase:** Phase 7 (vendor interop & asset pipeline)
- **Depends on:** G3.7 (`.mvc` + SMF), G7.1 (SD tree), G5.3 (storage dispatch), G4.5 (looper WAV)
- **Blocks:** G8.2 (SD workflow checklist)
- **Files:** `core0/src/app.rs`, `shared/src/clip_fmt.rs` (new, G3.7), `shared/src/ui/browser.rs`
- **Spec sources:** manual §Importing Clips (Clip Browser), §Saving / Exporting
  Clips, §Creating a Clip (empty pad blinks white), §Browser Compatibility Matrix

## Manual contract (verified)

- **`CLIP IMPORT`** (project menu): select source `.mpj` → select source clip →
  select **empty** destination clip.
- **Empty clip pad flow**: in `PAD [CLIP]` mode an empty pad **blinks white**;
  press it, then `[VALUE]` →
  - `LOAD CLIP` → `PROJECT` (`.mpj`) / `SOUND FILE` (MC/MV clip pack `.mcz`) /
    `CLIP FILE` (`.mvc` from MC-101, MC-707, **or MV-1**); on `Sound Src CLIP`
    choose `OK` (use the clip’s sound) or `Cancel` (keep the track’s sound);
  - `LOAD MIDI` (Ver. 1.30) → `MIDI FILE` (`.mid`): **all** MIDI tracks in the
    SMF are **merged** into the target clip.
- **`SAVE CLIP`** (`[SHIFT]`+`[CLIP]` → `SAVE CLIP`, Ver. 1.80): writes `.mvc` to
  `ROLAND/GROOVEBOX/CLIP/[TONE|DRUM|LOOPER]`; **`.sdz`/`.mcz` cannot be
  re-saved**.
- **`EXPORT CLIP`** (`[SHIFT]`+`[SOUND]` → `EXPORT CLIP`, Ver. 1.71): exports the
  Looper clip as WAV to `ROLAND/GROOVEBOX/SAMPLE/EXPORT`.

## Gap in current code

None of these flows exists: the app’s only clip-adjacent paths are
`StorageReq::LoadProject`/`SaveProject`, and `UiAction::LoadBrowserItem`
discards its `source` and always issues `LoadProject` (`app.rs:289-291`, G5.3).
The browser has no clip/SMF/pack source types (G5.2), empty pads have no
“blinks white” state (`ui_model.rs:706-709` computes the 4×4 grid map, G3.12),
and there is no `Sound Src CLIP` prompt, no `.mvc` codec (G3.7), and no WAV
export of looper audio (G4.5).

## Required behavior

1. **Storage request set** (G5.3): `ImportClip { src_project, src_clip,
   dst_track, dst_clip }`, `LoadClip { source: Project | Mcz | Mvc, … }`,
   `LoadMidi { file, dst_track, dst_clip }`, `SaveClip { track, clip }`,
   `ExportClip { track, clip }`, each with a completion notify and a vendor
   error mapping (G5.3 discipline).
2. **`CLIP IMPORT`**: read the source `.mpj` (G3.4) in streaming windows,
   pick a clip, and copy clip config + steps + motion + (optionally) tone into
   an **empty** destination clip, rejecting occupied destinations with the
   vendor message and journaling the change (G3.2).
3. **Empty-pad UX**: empty-clip detection + blinking-white LED (from the
   clip-mode map, G3.12), `[VALUE]` menu with `LOAD CLIP` / `LOAD MIDI`,
   source browsers restricted to the right roots/extensions (G7.1), and the
   `Sound Src CLIP` → `OK`/`Cancel` confirm (`ConfirmKind`, G5.3) implementing
   the copy-vs-keep sound rule (G1.2: a clip keeps a full tone copy).
4. **`LOAD MIDI` merge semantics**: merge **all** SMF channels into one clip
   (not channel-assign): notes unioned into steps, `Scale` chosen per G3.7,
   truncation at `LENGTH` with the manual’s prompt, undo as one entry.
5. **`SAVE CLIP`**: write `.mvc` into the correct per-kind folder
   (`CLIP/TONE`, `CLIP/DRUM`, `CLIP/LOOPER`), refuse for content that came from
   a `.sdz`/`.mcz` pack (the manual’s “cannot be re-saved” rule), and
   `EXPORT CLIP` (looper → WAV, G4.5) into `SAMPLE/EXPORT`.
6. **Cross-model interop**: accept `.mvc` authored by MC-707 and MV-1
   (unknown fields preserved, G3.7 policy), and keep names USDA-encoded (G7.1).
7. Every flow ends with: dirty mark, `sync_project_to_core1`, LED/clip-name
   refresh, and a bounded-runtime guarantee (no allocation; ≤ 8 KiB windows).

## Acceptance gates

- [ ] Host: each flow as a pure function test — `CLIP IMPORT` (empty dest ok,
      occupied dest rejected with the vendor string, tone copy policy both ways),
      `LOAD MIDI` merge (multi-channel merge golden state), `SAVE CLIP`
      byte-exact `.mvc` per kind, `EXPORT CLIP` WAV sample-exact.
- [ ] Host: pack-sourced clip refuses `SAVE CLIP` (flag from G7.2 provenance).
- [ ] Device: press an empty clip pad (blinking white) → `[VALUE]` →
      `LOAD CLIP` → `CLIP FILE` → a stock `.mvc` from an MC-707 card loads,
      and `OK` on `Sound Src CLIP` adopts its sound, `Cancel` keeps the track’s.
- [ ] Device: `CLIP IMPORT` from a stock `.mpj` into an empty clip reproduces the
      phrase and (with `OK`) the sound on the stock-equivalent grid.
- [ ] Device: `LOAD MIDI` of a 6-channel `.mid` merges all channels into one clip
      (compare against the stock unit on the same file, G8.2).
- [ ] Device: `[SHIFT]`+`[CLIP]` → `SAVE CLIP` writes into the right
      `CLIP/[TONE|DRUM|LOOPER]` folder (visible on a PC), and `[SHIFT]`+`[SOUND]`
      → `EXPORT CLIP` writes a playable WAV to `SAMPLE/EXPORT`.
