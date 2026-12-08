# Task G3.4 — Native `.mpj` (PRJA) Project Read / Write

- **Severity:** P0
- **Relates to:** Task 3.3 (`project_fmt.rs`) — same scope, unfinished depth
- **Depends on:** G1.5, G3.7
- **Blocks:** G5.3, G7.1, G7.2, G7.3, G8.1
- **Files:** `shared/src/project_fmt.rs`, `core0/src/app.rs`
- **Spec sources:** `mc707-toolbox/src/core/mpj.js` (+ `mpj-read.js`, `mpj-write.js`);
  `mc-101-re/docs/update_pack_file_formats.md`; manual §Project Operations
  (`SAVE`/`LOAD PROJECT`, `.mpj`), §Saving a Sample, §Browser Compatibility Matrix

## What already exists (verified)

`project_fmt.rs` (≈740 lines) has **two** layers:

1. **The format the firmware uses**: `MAGIC = b"M1R1"` (`:17`),
   `FORMAT_VERSION = 1`, `encode_project` (`:106`) / `decode_project_into` (`:198`)
   — a bespoke container (12-byte header, `ProjectState` + 4 track records +
   sparse active-step list, CRC-32 footer). Its own module doc says it targets
   `/ROLAND/MC1R1/*.m1p`, yet the app writes it to
   `ROLAND/GROOVEBOX/PROJECT/<name>.MPJ` (`app.rs:398`, `:437`) — the file
   extension lies about its contents.
2. **Vendor-layout helpers, unused by firmware** (grep: zero callers outside this
   file): `MPJ_CLIP_SIZE = 0x5C40` (`:306`), offset functions
   `prja_track_off` / `prja_clip_off` (`0x10F0 + (t*17+k)*0x5C40`) /
   `prja_tone_off` (`0x31_12F0 + t*0x6C60 + slot*0x660`) / `prja_kit_off` /
   `prja_keys_off` (`:392-406`), `parse_prja_header` / `write_prja_header`
   (`:408`, `:443`, the latter writing scene clip indices at `+0x90 + s`),
   `parse_clip_block` / `write_clip_block` (`:468`, `:513`), USDA sample
   header parse (`:562/572`), `dik0_to_i16` / `i16_to_dik0` sample coding
   (`:594/605`), WAV header parse/write (`:625/674`), PCM16/24 codecs (`:704+`).

**There is no complete `.mpj` codec**: no whole-file decoder, no whole-file
encoder, and no wiring. So mc-1r1 saves files the stock MC-101 cannot read, and
cannot open projects, packs, the factory project, `.mvc` clips, or samples.
The vendor-format helpers cover header + clip blocks + offsets + sample/WAV
primitives; the rest of the container (tone/kit slot regions, MFX/COMP/EQ/
REVERB/DELAY blocks, common block, key/scale, tempo, colors, pad mutes,
scatter, looper refs) is unimplemented.

## Required behavior

1. **Complete `PRJA` codec** on top of the existing helpers, byte-faithful to
   `mpj.js`: `decode_mpj(&[u8], &mut ProjectState, &mut Sequencer) -> MpjInfo`
   and `encode_mpj(&ProjectState, &Sequencer, &mut [u8]) -> usize`, covering
   header (+ magic/version/size fields as the vendor writes them),
   4 track blocks (kind, GEN, MIDI, EQ, scene table at `+0x90+s`),
   the 4×17 clip region via `prja_clip_off` (clip config + 128 steps × 16 slots
   + 8 motion lanes, `0xFF` padding policy per region), the tone/kit/keys slot
   regions via `prja_tone_off`/`prja_kit_off`/`prja_keys_off` (aligned with the
   SysEx slot stride `t*17+k` so project ↔ SysEx round-trip is consistent),
   the total-FX block, common/PC-IN block, tempo/key/scale, colors, pad mutes,
   scatter, chord slots, arpeggio state, looper references.
2. **Round-trip discipline**: `encode(decode(bytes)) == bytes` for captured stock
   files (byte-exact, including the regions the model does not model yet), and
   `decode(encode(state)) == state` for model state. Unknown/opaque regions are
   preserved verbatim (list them in a table in the file header; the vendor SD
   ecosystem is bidirectional — losing bytes is data loss).
3. **Replace the firmware path**: `app.rs` save/load must call the
   `PRJA` codec (extension `.MPJ` now truthful). `M1R1` stays only as the
   internal-flash autosave cache (fast, versioned), with an explicit magic check
   so an `M1R1` file on SD is rejected with the vendor string
   `Bad Project Format!`.
4. **Field coverage gates**: a generated table of every `ProjectState`/
   `Sequencer` field ↔ its `.mpj` offset (compile-time constant table) so a new
   field (G1.5) cannot be added without a serialization entry; the host test
   fails on any uncovered field.
5. **Load-time side effects**: dirty-seq mark, `sync_project_to_core1`, apply
   `First Scene` (G3.6), clip names → LEDs, sample-reference resolution with
   `Load Sample: ASK/NO` (G7.1), and the `Sound Src: CLIP` tone-copy semantics
   (G1.2: the clip keeps a full copy of its tone).
6. **Streaming law**: decode/encode run in ≤ 8 KiB windows over the existing
   64 KiB-chunk `fs` reader (a project is ~4 MB: 68 clip blocks × 23 KiB +
   tone slots) — no full-file buffering in SDRAM; document the window plan and
   the worst-case load time (the manual’s load UX: progress + no audio dropout).

## Acceptance gates

- [ ] Host: byte-exact round-trip for ≥ 3 stock captures (factory `init`,
      a user project with CLIP sounds + scatter, a project with Looper sample
      refs), plus every field covered by the coverage table.
- [ ] Host: field-by-field diff against `mc707-toolbox` `mpj-read.js` output for
      the same files (drive the JS over a fixture list, compare JSON),
      including clip stride sensitivity (a 1-byte shift must fail).
- [ ] Host: `M1R1` detection on SD → `Bad Project Format!`; flash-cache magic
      checked; truncated/oversized/garbage files rejected without panic.
- [ ] Device: `SAVE PROJECT 1` produces a `.mpj` the **stock MC-101** opens and
      plays; mc-1r1 opens a stock `.mpj` (incl. one from a vendor pack) with
      names, scenes, sounds, and clip content matching.
- [ ] Device: save → power-cycle → `Load Proj: LAST` restores everything
      (scenes, clip names, mutes, knob assigns, scatter).
- [ ] Device: load of a full 4 MB project while playing: no audio dropout,
      completes within the documented budget, progress shown.
