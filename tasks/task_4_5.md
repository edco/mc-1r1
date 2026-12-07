# Task 4.5 — ERAM User Samples, Looper Playback & Audio Capture / Resampling

- **Files:** `mc-1r1/shared/src/eram_alloc.rs` (declare in `lib.rs`), `mc-1r1/core0/src/fs.rs`, `mc-1r1/core1/src/eram.rs`, `mc-1r1/core1/src/looper.rs`, `mc-1r1/dsp/dsp4_mix.rs`
- **Depends on:** Task 1.4 (IPC staging window & `TriggerPcm`/`LooperCtl`), Task 3.3 (WAV & `.mpj` `USDa`/`LPDa` `DIK0` codecs), Task 4.1–4.2 (Core 1 runtime & Hardware PCM driver)
- **Vendor Oracle:** `KernelDmaAddrWrite` (`0x6033_E8D4`), `KernelSwiCallArgs` (`0x0102_C138`), `KernelMemReadHalfword` (`0x0101_1D5E`), `KernelSwiPostValue` (`0x0101_1D28`), `KernelSmplCtlInit` (`0x6033_59C8`), `KernelSdramGeomQuery` (`0x6033_E91C`), `PatchRecSlotWalk` (`0x6100_2AA0`), `PatchDspLaneBoot` (`0x0110_A610`), `ImportWavPcmExtract` (`0x0102_3370`), `CFspDspTest::TestEram` (`0x610D_F920` / `DspCoefProbeMsgSvc` `0x6104_4A8A`), `WavGeomEntryFetchSvc` (`0x6004_F880`)
- **Reference Specs:** `mc-1r1/docs/AUDIO_AND_DSP.md` (§3), `mc-101-re/docs/muse_pcmx_sound_table_formats.md` (§7.2), `mc101-rex-8track/8-track/8-TRACK.md` (§9.3–§9.4, §12)

---

## Goal 1 — ERAM Arena Allocator, `LOOPER OPTIMIZE` Compaction & SD/Project Sample Streaming

### Vendor Ground Truth & Pitfalls
- **Hardware-Verified ERAM Protocol (`0x0000_0000..=0x03FF_FFFF`, 64 MiB CS0 — `KernelSdramGeomQuery = 0x0400_0000`):**
  - **Burst Write (`KernelDmaAddrWrite` `0x6033_E8D4`, `KernelSwiCallArgs` `0x0102_C138`):**
    1. Write 4-byte-aligned ERAM byte address to `0x4110_00E0` (`SWI_REQ`).
    2. Stream sequential LE `u32` words (2 × `i16` PCM samples per word) to `0x4110_00F8` (`SWI_ARG_WINDOW`; auto-increments by 4 B).
    3. Spin until `(0x4110_00E4 & 0x8000_0000) == 0` (`SWI_STAT` busy clear).
  - **Halfword Read (`KernelMemReadHalfword` `0x0101_1D5E`, `KernelSwiPostValue` `0x0101_1D28`):**
    1. Write even ERAM byte address to `0x4110_00E0`, write `0` to `0x4110_00E8` (`SWI_NUM`), `dmb()`.
    2. Spin until `(0x4110_00E4 & 0x8000_0000) == 0`.
    3. Read `0x4110_00E8 & 0xFFFF` (`i16` sample).
  - **Ownership / Concurrency Pitfall:** Both Core 0 (`KernelDmaAddrWrite`) and Core 1 (`DspParamPush*`) touch `0x4110_00E0/E4/E8/F8` in vendor firmware under a lock; in `mc-1r1`, make **Core 1 the sole MMIO owner of `0x4110_00E0..F8`** so Wave ROM reads and ERAM writes never race! Core 0 streams SD chunks through a shared-SDRAM staging buffer via Window B IPC.
- **Vendor Page Geometry & Padding (`SmplDmaAddrWriteAlpha` `0x6033_59F4`, `PatchRecSlotWalk` `0x6100_2AA0`, `ImportWavPcmExtract` `0x0102_3370`):**
  - ERAM is partitioned into **2,048 pages of 32 KiB (`0x8000` B)** (`page_addr = page_idx << 15`, `0..2048`).
  - Every sample channel (mono = 1 contiguous span; stereo = L span + R span, non-interleaved!) MUST begin with **64 bytes (`0x40` B = 32 zero `i16` samples) lead-in padding** and end with **≥ 64 bytes trailing zero padding** (`PatchRecSlotWalk` adds `+0x40` to `start`/`loop`, `+0x3E` to `end`) so the Hardware PCM interpolator never reads garbage or trips the Wave-Bus latch.
  - **Bit-depth conversion on import (`ImportWavPcmExtract` `0x0102_3370`):** 16-bit PCM copies directly; 24-bit takes top 16 bits; 32-bit int takes top 16 bits; 32-bit float multiplies by `32768.0` and clamps to `[-32768, 32767]`.

### Rust Design
- **Pure `#![no_std]` ERAM Arena Allocator (`mc-1r1/shared/src/eram_alloc.rs`):**
  - `pub const ERAM_BYTES: u32 = 0x0400_0000;` `pub const ERAM_PAGE_SIZE: u32 = 0x8000;` `pub const ERAM_PAGES: usize = 2048;`
  - `pub struct SampleHandle { pub id: u16, pub page_l: u16, pub page_r: Option<u16>, pub page_count_per_ch: u16, pub num_frames: u32, pub sample_rate: u32, pub root_key: u8, pub loop_mode: LoopMode, pub start_frame: u32, pub loop_frame: u32, pub end_frame: u32 }`.
  - `pub struct EramAllocator`: bitmap/extent table over 2,048 pages (`alloc_contiguous(pages)`, `free(handle)`, `free_pages()`, `plan_compaction() -> ArrayVec<PageMove, N>` for `LOOPER OPTIMIZE` — emits ordered non-overlapping `(src_page, dst_page, len_pages)` moves that Core 1 executes via a 32 KiB SDRAM bounce buffer while muting affected looper tracks).
- **Core 1 ERAM driver (`core1/src/eram.rs`):**
  - `pub unsafe fn eram_write_burst(eram_addr: u32, words: &[u32]) -> Result<(), EramError>` (validates `eram_addr & 3 == 0` and `eram_addr + words.len()*4 <= 0x0400_0000` before touching `0x4110_00E0`).
  - `pub unsafe fn eram_read_halfwords(eram_addr: u32, out: &mut [u16]) -> Result<(), EramError>` (validates even addr & bounds).
  - `pub unsafe fn write_sample_with_padding(page: u16, pcm_i16: &[i16])` (writes 32 zero `i16` lead-in, payload packed as LE `u32`, and 32 zero `i16` tail).
- **Core 0 ↔ Core 1 SD streaming (`core0/src/fs.rs` + Window B):** Stream 16 KiB/32 KiB chunks from SD WAV or `.mpj` `USDa`/`LPDa` (`DIK0`) into shared-SDRAM staging window, send `C0Cmd` ERAM-write chunk command, await `C1Event::CmdAck`.

---

## Goal 2 — Looper Track Playback (Hardware PCM + Time-Stretch, Pitch, Reverse, Bar Sync)

### Vendor Ground Truth & Pitfalls
- **Verified Hardware PCM ERAM Playback (`PatchDspLaneBoot` `0x0110_A610`, `PatchRecSlotWalk` `0x6100_2AA0`):**
  - **`ctrl` (`0x4118_4000`):** bit 11 (`0x800`) **MUST BE CLEAR** (16-bit linear PCM). 4 modes:
    - `0` Fwd One-Shot: `0x0800_0100`, Status `0x8400_0000`
    - `1` Fwd Loop: `0x0800_0000`, Status `0x8400_0000`
    - `2` Rev One-Shot: `0x1000_0100`, Status `0x8800_0000` (swap `start`/`end`)
    - `3` Rev Loop: `0x1000_0000`, Status `0x8800_0000`
  - **Stereo Looper lanes (`PatchDspLaneBoot`):** Uses paired voice lanes `L`/`R` feeding adjacent `MXM0` slots (vendor uses `0x1F8..0x1FB` → `MXM0[0x1FD..0x1FF]`).
  - **Exact 4.28 pitch/rate formula (`PatchDspLaneBoot`):** `rate_4_28 = round((sample_rate / 44100.0) * 2^((coarse*100 + fine)/1200.0) * 0x1000_0000)`.
  - **Mandatory Wave-Bus safety guard:** Enforce `end - start >= 0x10` bytes (`8` samples) and `end - loop >= 0x10` bytes (`PatchRecSlotWalk`) on every start/reverse/trim edit to prevent `0x4110_00E4` latch.
  - **MC-101 Looper constraints (`PatLooperTrkOpDispatchSvc` `0x6005_42CC`, reference manual):** Max 60 s total across project (~10.6 MiB stereo @ 44.1 kHz, well within 64 MiB ERAM); bar-synced loop length (`1, 2, 4, 8, 16` bars at recorded BPM).
- **BPM Time-Stretch:** Hardware PCM alone couples pitch & tempo. To decouple tempo (`project_bpm / clip_bpm`) from pitch (`pitch_semi + pitch_fine`), run a **dual-lane granular/overlap-add (OLA) time-stretcher** driven by Core 1 at 1 kHz:
  - Alternate two overlapping Hardware PCM lane pairs (`A` and `B`) per Looper track with 20–40 ms Hann-windowed crossfades (`ENV0`/`DPC0` or PCM gain word), stepping grain read-heads at `tempo_ratio` while holding each lane's Hardware PCM `pitch_rate` at `pitch_ratio`!
  - When `tempo_ratio == 1.0 && pitch_ratio == 1.0`, bypass OLA and run a single Hardware PCM stereo pair directly (zero artifacts, bit-exact playback).

### Rust Design
- **Core 1 Looper controller (`core1/src/looper.rs`):**
  - `pub struct LooperTrackRuntime { pub handle: Option<SampleHandle>, pub clip_bpm_x100: u32, pub pitch_cents: i16, pub reverse: bool, pub playing: bool, pub playhead_frames: f32, pub grain_phase: f32, pub lane_a: (u16, u16), pub lane_b: (u16, u16) }`.
  - Bar-sync trigger on `C0Cmd::SetTransport` / `C0Cmd::LooperCtl` (quantizes start/stop/retrigger to bar/measure boundary).
  - `tick_1khz(project_bpm_x100)`: advances `playhead_frames`, wraps cleanly on `[start_frame, end_frame)`, schedules OLA grain crossfade when time-stretch is active, updates Hardware PCM `rate_4_28` & crossfade gains.

---

## Goal 3 — Live Audio Capture / Resampling (`PC` USB-IN / `TRK1..N` / `MIXOUT` → ERAM) & SD WAV Export

### Vendor Ground Truth & Pitfalls
- **No external analog ADC on MC-101 (`8-TRACK.md` §9.4):** MC-101 has no physical line/mic input jacks; `EXT IN` is silent. Valid `RecSource` (`GPID 0x23F`, `KnobParamMsgSendSvc` `0x6006_F258`) values on MC-101 are **`PC` (USB Audio OUT from host), `TRK1..TRK{NUM_TRACKS}`, and `MIXOUT`**.
- **Audio Capture → ERAM Path (decompiled `SmplStartStateRun` `0x6033_74AE` + hardware-verified ERAM burst):**
  - `SmplStartStateRun` (`0x6033_74AE`) accesses `0x4005_5000` (`+0x08` ctl, `+0x48` trig bit 0, `+0x4C` 24-bit read pos, `+0x68` signed 24-bit write offset), which is the vendor's **sample-stream FIFO watermark / rate-sync controller** (NOT a direct DSP→ERAM capture DMA). USB-IN (`EP13`) return enters `DSP4` via the `IOMD0[6080..60A1]` DAI bridge slots verified in Task 6.1.
  - **Production clean-room capture path (100% deterministic, hardware-verified burst registers):**
    1. `DSP4` taps the selected stereo capture source (`MIXOUT`, `TRK[k]`, or `PC` via Task 6.1 USB-IN) and writes stereo samples into a small circular buffer in **`DT40` / `IOMD0` (or `IDM`/`EDM`)** (e.g., 128 stereo frames = ~2.9 ms).
    2. Core 1 drains ~44–45 stereo frames per 1 ms SysTick from DSP RAM into a 2 × 512-frame SDRAM double-buffer (converting `f32` → clamped `i16` non-interleaved L and R).
    3. Whenever 512 frames (1 KiB/channel) accumulate, Core 1 writes them into the pre-allocated ERAM Looper L/R pages using the **hardware-verified `0x4110_00E0`/`0x4110_00F8` burst writer** (512 × 2 B = 256 `u32` writes takes < 50 µs), prepending `0x40` B zero lead-in at record start and appending `0x40` B zero tail at record stop.
- **SD WAV Export (`DspUsrSmplExportRun6005ece0` `0x6005_ECE0`):**
  - Core 1 reads ERAM L/R pages in 16 KiB chunks via verified `0x4110_00E0`/`0x4110_00E8` halfword port into shared-SDRAM staging (interleaving L/R for stereo 16-bit WAV), signals Core 0 via Window A, and Core 0 writes the RIFF/PCM WAV header + data chunks to `/ROLAND/EXPORT/` via `core0/src/fs.rs` + Task 3.3 WAV encoder.

### Rust Design
- **Core 1 Capture state machine (`core1/src/looper.rs`):**
  - `pub enum CaptureState { Idle, ArmedWaitBar { bars: u8, src: RecSource }, Recording { handle: SampleHandle, frames_captured: u32, max_frames: u32 }, Finishing }`.
  - Pre-allocates exact ERAM pages for `bars` at `bpm_x100` (plus `0x40` B lead-in/tail) before arming so recording never fails mid-take or triggers allocation in the 1 kHz tick.
  - Exposes `C0Cmd::LooperCtl { track, op: RecordArm | Stop | Play | ExportStart | Optimize, src, bars }` and `C1Event::CmdAck` progress/completion.

---

## Verification & Unit Tests
- **Host tests (`make -C mc-1r1 test`):**
  - `eram_alloc_fragmentation_and_optimize`: allocate 5 handles, free #1 and #3, verify `plan_compaction()` produces non-overlapping moves that reclaim 100% contiguous free space without exceeding `2048` pages.
  - `eram_padding_and_guard_bounds`: verify every `SampleHandle` enforces `0x40` lead-in, `0x40` tail, `end - start >= 0x10` bytes, and `page_end * 0x8000 <= 0x0400_0000`.
  - `looper_pitch_and_ola_step`: verify `tempo_ratio = 1.0, pitch = 0` uses direct single-lane mode; `tempo_ratio = 1.25` advances playhead 1.25× while keeping pitch rate `0x1000_0000`.
- **On-device verification (MC-101):**
  - Burst-write a 44.1 kHz 16-bit stereo WAV from SD into ERAM (`0x0000_0000+`), verify halfword readback CRC32 matches SD source, and play back audibly via Hardware PCM (`ctrl = 0x0800_0000`) with zero clicks and `0x4110_00E4 & 0xC000_0000 == 0`.
  - Resample a 2-bar internal `MIXOUT` beat into a Looper track, play back tempo-synced + reversed + pitch-shifted, run `LOOPER OPTIMIZE`, and export to SD WAV; confirm exported WAV plays identically on host PC.
