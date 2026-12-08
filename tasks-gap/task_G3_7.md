# Task G3.7 — SMF Import/Export Wiring + `.mvc` Clip Container (New Codec)

- **Severity:** P1
- **Relates to:** Task 3.3 (`shared/src/smf.rs`) — same scope; the `.mvc` codec has
  no existing module at all → new file `shared/src/clip_fmt.rs`
- **Depends on:** 3.3, G1.5
- **Blocks:** G3.4 (clip region parity), G3.11, G7.3
- **Files:** `shared/src/smf.rs`, new `shared/src/clip_fmt.rs`, `core0/src/app.rs`
- **Spec sources:** manual §Importing & Exporting (Standard MIDI Files;
  `ROLAND/GROOVEBOX/MIDI/*.mid`), §Creating a Clip / §Saving a Clip (`.mvc` in
  `CLIP/TONE`, `CLIP/DRUM`, `CLIP/LOOPER`), §MC-101/MC-707/MV-1 clip-file
  compatibility; `mc-101-re/docs/update_pack_file_formats.md` (clip block
  `0x5C40`)

## What already exists (verified)

- `shared/src/smf.rs` (543 lines): `parse_smf_header`, `SmfTrackIter`
  (VLQ, running status, 16 channels), `import_smf_to_clip(smf, clip, scale)`,
  `export_clip_to_smf(clip, bpm_x100, out)` and one host test.
  **Zero firmware references** (grep `smf::` in `core0/` + `core1/`: 0 hits), so
  `[IMPORT]`/`[EXPORT]` do not exist on the device.
- **No `.mvc` codec exists** (no `mvc.rs`, no `clip_fmt.rs`; grep `mvc` in
  `shared/src`: 0 hits). The reusable pieces live in `project_fmt.rs`:
  `MPJ_CLIP_SIZE = 0x5C40`, `parse_clip_block` / `write_clip_block`
  (`:468`/`:513`), `prja_clip_off`, USDA name/sample-header helpers,
  WAV header parse/write — all uncalled by firmware.

## Gap in current code

1. **SMF is host-only**: no SD path → parse → clip pipeline, no channel→track
   assignment UI, no tempo/key-signature policy, no multi-track mapping rules,
   no export from the panel, no `.mid` directory (`ROLAND/GROOVEBOX/MIDI`, G7.1).
2. **`.mvc` is absent**: nothing writes the clip container the manual documents
   for `CLIP/TONE`, `CLIP/DRUM`, `CLIP/LOOPER`, and nothing reads it, so
   `SAVE CLIP` / `LOAD CLIP` / `CLIP IMPORT` / `EXPORT CLIP` (G7.3) are
   unimplementable.
3. **Clip-block coverage**: `write_clip_block` writes a partial block
   (`buf[0x12]` kind/active, `buf[0xAC] = 9`, `buf[0xAD] = 32`, …) —
   the full 128-step × 16-slot + 8-motion-lane + clip-config layout must be
   completed and verified against stock files (shared with G3.4’s region work,
   one code path for both `.mpj` and `.mvc`).
4. **Import mapping rules are undefined in code**: which channel → which track,
   program change → clip `Tx PC` (only when allowed), notes beyond the clip
   `LENGTH` (truncate + prompt), note range clamp to 0..127, velocity
   passthrough, CC → motion lanes for the assignable subset (G3.10),
   SMPTE/tempo meta handling, and triplet `Scale` grid selection.
5. **Buffer law**: an SMF can be hundreds of KB; import must stream (≤ 8 KiB
   windows) like the `.mpj` loader — `import_smf_to_clip` currently takes a whole
   `&[u8]` slice, so the caller needs a streaming design (chunked track iterator
   feeding one clip at a time).

## Required behavior

1. **`clip_fmt.rs`**: `.mvc` container encode/decode on top of the shared
   clip-block code — header (magic, version, kind: TONE/DRUM/LOOPER, USDA clip
   name), the `0x5C40` clip block, and the embedded tone/kit record when
   `Sound Src: CLIP` (the manual: the imported clip brings its sound, with the
   `Sound Src CLIP → OK / Cancel` prompt).
2. **SMF pipeline in firmware**: `IMPORT` (`MIDI/` browser → channel-assign
   screen → clip writes, journal barrier via G3.2, dirty + Core 1 sync) and
   `EXPORT` (clip/track selection → Format 1 with tempo + time signature +
   track names → SD write), streaming, bounded memory.
3. Documented, tested import rules: BPM from the tempo meta (clamped to the
   manual’s 40–300), `Scale` selection default `1/16` (triplet when the SMF
   shows a triplet grid), notes clamped/truncated with the manual’s prompt,
   CC lanes → motion lanes for assignable parameters, notes > 16 bars truncated
   to `LENGTH`.
4. Shared clip-block codec between `.mpj` (G3.4) and `.mvc` (this task) —
   one implementation, verified byte-exact against stock `.mvc` captures.
5. `.mvc` interoperability across MC-101 / MC-707 / MV-1 as the manual’s
   compatibility wording implies: unknown/foreign fields must survive
   round-trip (opaque-region policy, G3.4 §2).

## Acceptance gates

- [ ] Host: SMF round-trip on vendor fixtures (Format 0, Format 1 multi-track):
      parse → clips → export → parse yields identical event lists.
- [ ] Host: streaming import — a 400 KB SMF imports with peak extra RAM ≤ 16 KiB
      (measured in the host harness), correct truncation at `LENGTH`.
- [ ] Host: `.mvc` byte-exact round-trip vs stock captures for all three kinds
      (tone/drum/looper), with embedded tone and with `Sound Src: TRACK`.
- [ ] Host: 16-channel SMF → 4 tracks is deterministic for a given assignment
      vector (golden clip state per assignment).
- [ ] Device: `SAVE CLIP` writes `CLIP/TONE/…mvc` that the **stock MC-101**
      loads into a clip and plays (same step LEDs, same sound); a stock `.mvc`
      loads here.
- [ ] Device: export a clip as `.mid` → opens in a DAW with the right tempo and
      notes; import a 4-bar DAW export and reproduce the step grid.
- [ ] Device: MC-707-authored `.mvc` imports (compatibility claim verified on
      hardware, G8.2).
