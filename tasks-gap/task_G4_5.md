# Task G4.5 — Looper: Capture, Streaming, Pitch/Stretch, Reverse, Record Source, Optimize

- **Severity:** P0
- **Relates to:** Task 4.5 (`core1/src/looper.rs`) — same scope, unfinished depth
- **Depends on:** 4.5, G1.1, G4.2 (PCM lanes), G4.7 (routing taps)
- **Blocks:** G3.5 (scatter source), G7.3 (`.mvc` looper clips), G7.4 (optimize/export), G5.5
- **Files:** `core1/src/looper.rs`, `shared/src/eram_alloc.rs`, `core0/src/fs.rs`, `core1/src/eram.rs`
- **Spec sources:** manual §Recording Audio on a Looper Track, §LOOPER Track
  (`Rec Source`, `Rec Meas`, pitch pads `OCT-`/`OCT+` `-2..+2`, `BPM Sync` v1.71),
  §LOOPER MENU (`OPTIMIZE`, `EXPORT`, `WAVE FILE` load, `Sound Src: LOOPER`),
  §Error Message List (`Memory Full!`)

## Gap in current code

`core1/src/looper.rs` is **42 lines**: `LooperState` enum, `set_state(track, st)`,
and `ola_window(phase) -> f32` (the overlap-add window math). There is **no
capture path, no ERAM region ownership, no playback voice, no export, no
optimize**. `SeqEvent::LooperTrig` / `LooperStop` are emitted by the sequencer and
dropped in `core0/src/app.rs:173` (`_ => {}`). `shared/src/eram_alloc.rs`
(a bump/region allocator over ERAM) is host-tested and **not referenced by
`core1/`** (grep). So the whole feature is a state machine attached to nothing.

Missing, in the manual’s terms: record arming and `Rec Meas` (measure count),
`Rec Source` selection (input vs internal routing), sample-rate/format decisions,
ERAM budget for looper samples, pitch/loop playback via the PCM engine,
**time-stretch/BPM sync** (v1.71), reverse playback, per-track/per-clip looper
state, WAV export to `ROLAND/GROOVEBOX/SAMPLE/EXPORT`, `OPTIMIZE` (defrag),
`Memory Full!` reporting, and the looper pad layout (pitch pads).

## Required behavior

1. **ERAM ownership**: one allocator policy for looper samples
   (`eram_alloc` regions: factory waves, user samples, looper pool), with a
   documented capacity table (bytes per measure at the chosen rate/depth) and
   `Memory Full!` as a real condition surfaced to Core 0 (G1.4 telemetry).
2. **Capture**: a DMA/`dmac`-fed record path from a routing tap (G4.7) into an
   ERAM ring; arming state machine (`Rec Meas` bars, punch, count-in), input-gain
   /clip behavior, and the vendor’s “recording starts on the next bar/master
   cycle” timing (G3.1).
3. **Playback**: allocate a PCM lane (G4.2) with the captured descriptor;
   loop points from clip length; pitch pads (pads 1/8 = `OCT-`/`OCT+`, `-2..+2`);
   `BPM Sync` (v1.71) via **time-stretch** (OLA with the existing `ola_window`,
   documented quality limits) vs resample; reverse playback (backward read +
   window edges).
4. **WAV export/import**: write the captured region as a vendor-readable WAV
   (the WAV chunk helpers in `project_fmt.rs` are the shared codec) to
   `ROLAND/GROOVEBOX/SAMPLE/EXPORT/`, and `WAVE FILE` load into a looper track
   (`.wav` → ERAM), streaming in ≤8 KB windows (the file-size law used by
   `.mpj` load).
5. **`LOOPER OPTIMIZE`**: compact the ERAM pool (relocate live samples,
   remap owners), non-destructive, power-safe (journal the map before moving
   data), reported by free-bytes telemetry.
6. **Per-clip/per-track state** in the project model (G1.5) and `.mpj` persistence
   (G3.4), including the sample-reference policy (the manual: samples referenced
   by a project must be found in `SAMPLE/`, with `Load Sample: ASK/NO`).
7. **Audio quality law**: no clicks at loop boundaries (windowed edges),
   no ERAM underrun at 16 tracks worst-case (bench soak), no `unsafe` MMIO
   outside `shared/src/mmio/`.

## Acceptance gates

- [ ] Host: capacity table tests (bytes per bar at 44.1 kHz/16-bit for
      `Rec Meas` 1–8 + stereo), `Memory Full!` triggers at the documented budget.
- [ ] Host: stretch math fixtures — 120 BPM loop played at 90/180 BPM stays within
      the documented length tolerance and the OLA window is continuous
      (no discontinuity above a set threshold).
- [ ] Host: WAV export bytes parse as a canonical PCM WAV with the exact sample
      count; import of a stock-exported WAV round-trips (length + samples).
- [ ] Device: record 2 bars from the line input with `Rec Meas: 2` → playback loops
      in time with the sequencer; pitch pads shift ±2 octaves audibly.
- [ ] Device: `BPM Sync: ON` on a 1-bar loop stays locked when project BPM moves
      80→160 (bench: transient positions within 1 ms).
- [ ] Device: exported WAV opens in a DAW and matches the recorded audio;
      `OPTIMIZE` after deletions increases the largest free block
      (telemetry print) and audio keeps playing.
- [ ] Device: 4 looper tracks + poly VA + scatter for 30 min — no underrun,
      no ERAM exhaustion, no stuck lanes.
