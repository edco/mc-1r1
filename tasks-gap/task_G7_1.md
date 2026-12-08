# Task G7.1 — SD Card Conventions: Full Directory Tree, LFN Write, Hierarchical `SAMPLE/`, WAV Preview

- **Severity:** P1
- **New phase:** Phase 7 (vendor interop & asset pipeline)
- **Depends on:** 3.3 (`fs.rs`), G3.4 (`.mpj`)
- **Blocks:** G5.3, G7.2, G7.3, G7.4
- **Files:** `core0/src/fs.rs`, `shared/src/project_fmt.rs` (name codecs), `shared/src/ui/browser.rs`
- **Spec sources:** manual §Importing & Exporting → **SD Card Directory Structure**,
  §Selecting Sounds (`WAVE FILE`, preview with `[SOUND]`), §Creating a Clip,
  §Browser Compatibility Matrix; `mc-1r1/docs/SD_FAT.md`

## Manual contract (verified)

```
ROLAND/GROOVEBOX/PROJECT/     .mpj projects
ROLAND/GROOVEBOX/SAMPLE/      user .wav (hierarchical subfolders, `F:` in browser)
ROLAND/GROOVEBOX/SAMPLE/EXPORT/   exported Looper clips (.wav)
ROLAND/GROOVEBOX/CLIP/TONE/    .mvc tone clips
ROLAND/GROOVEBOX/CLIP/DRUM/    .mvc drum clips
ROLAND/GROOVEBOX/CLIP/LOOPER/  .mvc looper clips
ROLAND/GROOVEBOX/MIDI/         .mid Standard MIDI Files
ROLAND/SOUND/                  .sdz / .svz / .mcz packs
```

## Gap in current code

- The two storage call sites use **only** `ROLAND/GROOVEBOX/PROJECT`
  (`core0/src/app.rs:398`, `app.rs:437`); nothing creates, lists, or uses the
  other seven paths, and there is no directory-creation code at all.
- **File names are 8.3 only.** `fs.rs` documents it explicitly:
  “Read up to `buf.len()` bytes from an **8.3** file” (`:164`), “Create or
  overwrite an **8.3** file” (`:190`), “Read an **8.3** file at `dirs` + `file_name`
  in ≤ 64 KiB chunks” (`:246`). Long file names are **read**-compatible in the
  directory listing (`list_dir_page`, `:208`) but cannot be created —
  a known TODO in the repo history (commit `81d59f2`). Vendor files have long
  names (`My Song.MPJ`, `Grand Piano.TONE.MVC`), so saves are name-limited and
  mangled (`NEW PRJ.MPJ`).
- **No sub-folder navigation**: the browser is a single 8-entry page (G5.2) and
  `read_path_file` takes a fixed `dirs` array — no path stack, no recursion into
  `SAMPLE/` subfolders, no `F:` folder rows.
- **No WAV handling**: no WAV chunk reader/writer in the storage path
  (`project_fmt.rs` has WAV helpers, unused), no preview playback (G5.2 preview
  action), no sample-pool reference table for `.mpj` sample references
  (the manual’s `Load Sample: ASK/NO`).
- Case handling: lookups are case-sensitive against vendor files that are
  upper-case 8.3 short names + mixed-case LFN long names.

## Required behavior

1. **Path model**: `Path { dirs: &[&str], name: &str }` with the eight vendor
   roots as constants, `ensure_tree()` (create `ROLAND/GROOVEBOX/{PROJECT,SAMPLE,
   SAMPLE/EXPORT,CLIP/TONE,CLIP/DRUM,CLIP/LOOPER,MIDI}` + `ROLAND/SOUND` on
   mount/format), and path-stack navigation for the browser.
2. **LFN write** in `fs.rs`: emit LFN entries (UTF-16LE, 13 chars/entry,
   checksum, sequence, attributes `0x0F`) alongside the 8.3 short name
   (with the vendor’s `~n` tilde-collision rule), correct directory-index
   arithmetic, and `.`/`..`-safe traversal; reads must prefer LFN names and
   fall back to 8.3. Validate against a card prepared on a stock MC-101 and
   on a PC (byte-level directory inspection).
3. **Name codecs in one place**: 8.3 packing, LFN encoding, USDA (the vendor
   name encoding used inside `.mpj`/`.mvc`, `project_fmt.rs`), and the browser’s
   16-byte display names — one module, used by G3.4 (project name), G3.7
   (clip/SMF names), G7.3 (clip files).
4. **WAV I/O**: canonical PCM WAV parse (RIFF/fmt/data, chunk walking, 16/24-bit,
   mono/stereo) with the ≤ 64 KiB streaming law, import into a drum instrument
   or looper track (ERAM, G4.5), export to `SAMPLE/EXPORT/`, and
   `[SOUND]` preview (G5.2).
5. **Sample pool**: per-project sample-reference list, resolution against
   `SAMPLE/` (case-insensitive, LFN-aware), `Load Sample: ASK/NO` prompts,
   and the In-Use marker (G5.7 icons) — the “sample referenced by a project
   must be found” rule from §Project Operations.
6. **Volume robustness**: not-formatted / FAT16 / exFAT / write-protected /
   full-card conditions map to the vendor error strings (G5.3), and every
   write path flushes (existing law) and survives power loss mid-write
   (no partial `.mpj` overwriting a good one: write-temp-then-rename).

## Acceptance gates

- [ ] Host: FAT directory-entry encode/decode tests — LFN sequences (13/26/39/52
      chars), checksum correctness, tilde numbering with collisions,
      round-trip through the on-disk layout; a fixture card image created on a
      stock MC-101 lists the same names as the PC.
- [ ] Host: path tests — the 8 vendor roots resolve, `ensure_tree()` is idempotent,
      deep `SAMPLE/` nesting (5 levels) enumerates with `F:` rows.
- [ ] Host: WAV parse/export fixtures (16-bit mono/stereo, 24-bit, truncated
      chunks, trailing garbage) with exact sample counts.
- [ ] Device: save a project with a long name from the panel → a PC shows the
      long name; the stock MC-101 lists and opens it.
- [ ] Device: a card prepared on a stock unit (projects, `.mvc`s, `.wav`
      subfolders, packs) browses completely: every documented folder is
      reachable, files of the right type are selectable, others are filtered.
- [ ] Device: load a `.wav` from `SAMPLE/Drums/` into a drum pad, preview it with
      `[SOUND]`, export a looper take to `SAMPLE/EXPORT/`, and the exported file
      opens in a DAW; power-cut during save leaves the previous project intact.
