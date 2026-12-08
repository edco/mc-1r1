# Task G5.3 — Core 0 App Integration: Apply Every `UiAction`, Real Storage Requests, Error Surfacing

- **Severity:** P0
- **Relates to:** Task 5.3 (`core0/src/app.rs`) — same scope, unfinished depth
- **Depends on:** G5.2, G3.4
- **Blocks:** G7.1, G7.3, G7.4, every G5.4–G5.7 screen
- **Files:** `core0/src/app.rs`, `core0/src/fs.rs`, `shared/src/ui/errors.rs`
- **Spec sources:** manual §Project Operations, §Saving/Recalling a Scene,
  §Creating a Clip, §Maintenance, §Error Message List, §Common Section 1
  (shifted-key semantics)

## Gap in current code

**Most UI actions are discarded.** The app’s action match handles 10 of the 23
`UiAction` variants (`core0/src/app.rs:228-291`: `TogglePlay`, `RestartPattern`,
`PanicAllNotesOff`, `TriggerNote`, `ReleaseNote`, `SetTrackFader`,
`SetKnobParam` (broken, G5.1), `SetBpmX100`, `BrowseDir`, `LoadBrowserItem`) and
ends with **`_ => {}` at `app.rs:292`**, swallowing `ToggleRecArm`,
`SelectTrack`, `ToggleStep`, `QueueClip`, `RecallScene`, `StoreScene`,
`ToggleMetronome`, `ToggleKnobTrk`, `ToggleChain`, `AssignKnob`, `Undo`, `Redo`,
and `ConfirmDestructive`. `LoadBrowserItem` is handled but mis-routed (below).

**Storage is partly fake:**

- `LoadProject` / `SaveProject` work (SD, `ROLAND/GROOVEBOX/PROJECT`, 64 KiB
  chunks) but with the **bespoke `M1R1` codec** (`app.rs:407`, `app.rs:432`) →
  not vendor-readable (G3.4), and they serialize `ProjectState` only (no scenes,
  clips’ text, kit slots, scatter, mutes — G1.5).
- `LoadBrowserItem { source: _, name }` **ignores `source` and always issues
  `StorageReq::LoadProject(name)`** (`app.rs:287-289`) → selecting a sample,
  preset, clip file, or pack loads it as a project.
- **`FormatSd` is a stub that reports an error** (`app.rs:458-460`:
  `StorageReq::FormatSd => { try_send(StorageError(FormatError)) }`) —
  the manual’s `SD CARD FORMAT` does not exist.
- **`FactoryReset` only resets RAM** (`app.rs:451-457`: `factory_init()` +
  `SystemConfig::new()`), no write-through, no license-clear semantics
  (manual: `License Error` clears only via FACTORY RESET, G7.2).
- No `SAVE/LOAD SAMPLE`, no clip save/load/import/export, no WAV preview,
  no directory creation (`ROLAND/GROOVEBOX/SAMPLE/EXPORT` etc., G7.1), no
  write-protect / full-card handling, and file names are fixed 16-byte buffers
  with `from_utf8(...).unwrap_or("NEW PRJ.MPJ")` (a corrupted name silently
  becomes a fixed file).
- **Errors**: `ui/errors.rs` has all 14 vendor strings, and load failures map to
  `ClipNotFound`/`FormatError` (semantically wrong for a bad project:
  the manual has `Bad Project Format!`), with no queue depth policy
  (`UI_NOTIFY_CH.try_send` drops silently when full).

## Required behavior

1. **Exhaustive action application**: replace `_ => {}` with an exhaustive match
   (no wildcard) covering every `UiAction`, each with an explicit owner:
   transport (`TogglePlay`, `ToggleRecArm`, `RestartPattern`, panic),
   sequencer (`ToggleStep`, `QueueClip`, `ToggleChain`, scene recall/store),
   undo/redo (G3.2), knob assign (G5.1), metronome (G4.8), and the
   project/storage group. Add a compile-time exhaustiveness test (a host test
   enumerating variants through the app function).
2. **Storage request set** aligned with the manual: `LoadProject`/`SaveProject`
   (`.mpj`, G3.4), `NewProject`, `Load/SaveSysConfig`, `BrowseDir(source)` with
   **source-honest dispatch** (project / clip / sample / preset / pack each routed
   to its own handler), `LoadSample` (into a drum instrument or looper track),
   `SaveSample`, `ExportClip`, `ImportClip`, `SaveClip`, `LoadClip`,
   `ExportWav`, `FormatSd`, `FactoryReset`, `OptimizeLooper` (G7.4),
   `InstallLicense` (G7.2).
3. **Real `SD CARD FORMAT`** (FAT32 format of the volume + create the
   `ROLAND/GROOVEBOX/...` tree, G7.1) behind the manual’s double-confirmation
   flow, with progress on the LCD and the vendor’s error strings.
4. **Real `FACTORY RESET`** variants (the manual lists the scopes), including
   license-area clearing, and persistence of the reset result.
5. **Error discipline**: one mapping table `(storage result → UiError)`,
   byte-exact vendor strings, and a non-dropping notify policy (coalesce, never
   lose a `Memory Full!` / `License Error`).
6. **Dirty + autosave**: mark the project dirty on every mutation, periodic
   autosave to the internal flash cache (existing flash slot), and the
   manual’s `Load Proj: LAST` boot path (with `INIT` from `init.lzs`, G1.1).
7. **Yield/latency law**: every storage operation runs on the storage task with
   `yield_now()` between 64 KiB chunks (existing law), never holds the SD mutex
   across an app-state lock, and never blocks audio (bench: no audio glitch
   during `.mpj` load/save).

## Acceptance gates

- [ ] Host: exhaustive-dispatch test — a synthetic `UiAction` per variant runs
      through the app handler (pure core, host-instantiated) and asserts the
      observable effect (state change, posted IPC, posted storage request).
- [ ] Host: source-honest routing — selecting a `.mvc` from the clip source
      issues `LoadClip`, not `LoadProject`; a `.wav` issues `LoadSample`.
- [ ] Host: 16-byte name inputs (empty, non-UTF8, embedded NUL, 13-char,
      long-extension) map to deterministic 8.3 names (no fixed-name fallback).
- [ ] Device: each of the 14 vendor errors is reachable on-device once, and the
      string on the LCD matches the manual byte-for-byte (G8.2 checklist).
- [ ] Device: format the SD card from the panel → the PC shows a FAT32 volume
      with the `ROLAND/GROOVEBOX/...` tree; saving a project right after works.
- [ ] Device: factory reset clears settings + license area (a licensed `.sdz`
      that showed `License Error` becomes loadable/installable per the manual).
- [ ] Device: 4 `.mpj` saves/loads back-to-back while playing: no audio dropout,
      no mutex priority inversion, autosave restores the last state after a
      power cut.
