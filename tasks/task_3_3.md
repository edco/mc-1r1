# Task 3.3 — Native Roland `.mpj` (`"PRJ5"`), WAV & SMF (`.mid`) Storage Codecs

- **Files:** `mc-1r1/shared/src/project_fmt.rs`, new `mc-1r1/shared/src/smf.rs` (MUST declare `pub mod smf;` in `mc-1r1/shared/src/lib.rs`)
- **Depends on:** Task 1.3 (ZEN-Core Tone `0x660` B, Drum Kit `0xD00` B, Drum Inst `0xD8` B codecs), Task 3.1 & 3.2 (`Sequencer`, 128 scenes, 16-slot steps)
- **Vendor Oracle:** `PatProjInitSvc` (`0x6005_13C6`), `ProjOpenBootSvc` (`0x600A_11B0`), `ProjOpenReloadSvc` (`0x600A_1264`), `PatExpWriteGateSvc` (`0x600A_0F08`), `SdzImportLoadGateSvc` (`0x600A_0F48`), `SongHdrParseSvc` (`0x6004_5450`), `FileFmtPostSvc` (`0x6004_7780`), `mc707-toolbox/src/core/mpj.js` & `mpj-write.js`
- **Reference Specs:** `mc707-toolbox/docs/MC707-SYSEX.md` (§"Project files (.mpj)"), `manuals/roland_mc_101_reference_manual_firmware_specification.md` (§"SD Card Directory Structure", §"Importing & Exporting")

---

## Goal 1 — Native Roland `.mpj` (`"PRJ5"`) Project Codec (`project_fmt.rs`)

### Vendor Ground Truth & Pitfalls
- **Top-level container (all little-endian, `mpj.js` / `mpj-write.js`):**
  - **Bytes `0..2` (`u16` LE, byte-verified from MC-101 `RPG69_C0C/init.lzs` & `.mpj` template):** equals **`toc_end_offset - 2`** (the byte span from byte `2` `"PRJ5"` to the start of `PRJa`): `0x007E` (`0x80 - 2`) in 7-section `init.lzs`, `0x009E` (`0xA0 - 2`) in 9-section `.mpj` (`+DIFa`/`+DUMY`). Bytes `2..6`: magic **`"PRJ5"`**.
  - Section table at `+0x10`, up to 32 × 16-byte entries until tag == `"DUMY"`: `[tag: 4 B, model: 4 B, offset: u32 LE, size: u32 LE]`. Tags: `PRJa`, `STPa`, `SYSa`, `USRa`, `LPPa`, `LPDa`, `USDa`, `DIFa`.
  - **Model tag (byte-verified from MC-101 `App1_Main 0x601D_03CC` `"PRJ5\0MC77\0SYSa\0PRJa\0STPa\0USRa\0LPPa\0LPDa\0USDa\0DIFa\0"` and MC-101 `init.lzs`):** MC-101 writes **`"MC77"`** (identical to MC-707) in every section TOC entry; emit `"MC77"` on write and accept `"MC77"` / `"MC1*"` on read.
- **`PRJa` section layout (base `P`, always 8 track slots on disk even on 4-track MC-101):**
  - `P + 0x10`: Project name (16 B ASCII, space-padded; `"NEW PRJ"` / `"NEW PRJ.MPJ"` per `PatProjInitSvc` `0x6005_13C6`).
  - `P + 0x20`: `u16` LE tempo = `BPM × 100` (`2000..=30000`).
  - `P + 0x50 + s` (`s = 0..128`): Scene `s` chain length in bars (`0` = OFF, `1..=127`).
  - `P + 0x143`: Scene Chain ON flag (`1` = ON, `0` = OFF). (`P + 0xD0` holds legacy MV-1 8×8 scenes; leave zeroed/untouched.)
  - `P + 0x200 + t * 0x100` (`t = 0..8`): `+0x14` track kind (`0`=Tone, `1`=Drum, `2`=Looper, `0xFF`=empty), `+0x15` Sound Source (`0`=TRACK, `1`=CLIP), `+0x90 + s` (`s = 0..128`) clip number played in scene `s` (`1..=16`, `0`=none).
  - **Clip blocks:** `P + 0x10F0 + (t * 17 + k) * 0x5C40` (`k = 0..16` clips, `k = 16` = track's own sound):
    - `+0x00`: 16 B clip/sound name.
    - **`+0x12` ACTIVE CLIP PITFALL (`mpj-write.js::CLIP_ON`):** Empty clips have `+0x12 = 0xFF` — stock firmware treats any clip with `+0x12 == 0xFF` as EMPTY regardless of step data! Active clips MUST write `+0x12 = 0` (Tone) or `1` (Drum) and header sentinels `{0xAC:9, 0xAD:32, 0xF4:12(drum)/160(tone), 0xF5:32, 0x13C:20, 0x13D:32, 0x184:2(drum)/12(tone), 0x185:32}`.
    - `+0x300`: `step_scale` (`0..=5`), `+0x301`: `step_len` (`1..=128`).
    - **Step table (`+0x3C0 .. +0x33C0`, `128 × 0x60` B, byte-verified in MC-101 `init.lzs`):** `+0x00` 16× `mute_prob`/flags (`0x00` empty), `+0x10` 16× `note` (`0xFF` empty — note `mpj.js` began at `+0x3D0`, skipping the leading `+0x00` MTE row!), `+0x20` 16× `vel` (`0x50` empty), `+0x30` 16× `start` (signed `i8`), `+0x40` 16× `end` (`100`=tie, `0x50` empty), `+0x50` 16× `substep` (`0..=4`).
    - **Motion + Pitch-Bend block (`+0x33C0 .. +0x5BC0`, `0x2800` = 10,240 B, byte-verified `0xFF`-initialized in MC-101 `init.lzs`):** `+0x33C0 .. +0x53C0` (`0x2000` B = 128 steps × 8 lanes × 8 substeps, `0xFF` = none) + `+0x53C0 .. +0x5BC0` (`0x800` B = 128 steps × 8 substeps × 2 B Pitch Bend, `0xFFFF` = none), followed by a `0x80`-byte clip tail (`+0x5BC0..+0x5C40`, default `+0x5BC3 = 0x50`).
  - **Embedded sound pools in `PRJa`:**
    - Tones: `P + 0x3112F0 + t * 0x6C60 + slot * 0x660` (`17 × 1632 B/track`).
    - Drum Kits: `P + 0x3475F0 + t * 0xDD00 + slot * 0xD00` (`17 × 3328 B/track`).
    - Drum Key Insts: `P + 0x3B5DF0 + t * 0x4EE40 + slot * 0x4A40` (`17 × (88 × 216 B)/track`).
- **`USDa` (User Samples):** `0x30`-byte `"SMPh"` header, then sequential `"SMPd"` entries: `+0x04` `u16` header_size (`0x30`), `+0x06` `u16` channels (`1..=2`), `+0x08` `u32` data_size (padded to 1 KiB), `+0x0C` `u32` total_sample_count, `+0x10` 16 B name, `+0x20` `u32` number, `+0x24` `u32` rate, followed by 16-bit LE signed PCM at `+header_size`.
- **`LPDa` (Looper Audio):** `LPDa + 0x10` = `"DIK0"`, then at `DIK0 + 0x10` up to 256 × 16-byte entries `[bytes: u32 LE, off_from_DIK0: u32 LE, reserved: 8 B]` (index = `t * 16 + clip`, deduplicate identical offsets).
  - **CRITICAL SIGN-MAGNITUDE PITFALL (`mpj.js:183`):** `DIK0` audio is **32-bit LE mono @ 44.1 kHz SIGN-MAGNITUDE** (bit 31 = sign, bits 30..0 = unsigned magnitude) — NOT two's complement `i32`! Reading as two's complement turns quiet negative samples into full-scale static!
- **`STPa`/`SYSa`/`USRa`/`LPPa`/`DIFa` section subheaders (byte-verified from MC-101 `init.lzs` & `.mpj` template):** Every section starts with a 16-byte inner header `{u32 count, u32 payload_size, u32 hdr_size, u32 rsv}`: `STPa` (`0x210` B, `count=1, payload=0x200`), `SYSa` (`0x210` B, `count=1, payload=0x200`), `USRa` (`0x191420` B, `count=1`, `"InitTone        "` user tone pool), `LPPa` (`0x810` B, `count=128, payload=0x10`, default `0xFFFF_FFFF` entries), `DIFa` (`0x30` B, 32 B diff/hash). Preserve raw spans verbatim on load/save or seed minimal valid subheaders from the factory `init.lzs` template.
- **No-heap streaming requirement:** Full `.mpj` files exceed 6 MiB. NEVER require a single full-file stack buffer; expose section-level & block-level zero-copy parsers/writers operating on fixed chunk slices (Core 0 streams to/from SD or SDRAM `0x6040_0000+`).

### Rust Design
- Replace the placeholder `"M1R1"` codec in `mc-1r1/shared/src/project_fmt.rs` with:
  - `MpjSection { tag: [u8; 4], model: [u8; 4], offset: u32, size: u32 }` and `MpjToc::parse(hdr: &[u8]) -> Result<MpjToc, FmtError>` / `encode(&self, out: &mut [u8])`.
  - Address calculators (`prja_track_off`, `prja_clip_off`, `prja_tone_off`, `prja_kit_off`, `prja_keys_off`) + block codecs: `parse_prja_header` / `write_prja_header` (name, BPM, 128 scenes, chain flag, 8 track headers), `parse_clip_block` / `write_clip_block` (header sentinels + 128 × `0x60` steps).
  - `parse_usda_entry(buf)` / `write_usda_header(...)` (`"SMPh"` / `"SMPd"`).
  - `parse_lpda_toc(dik0_hdr)` + `dik0_to_i16(word: u32) -> i16` and `i16_to_dik0(sample: i16) -> u32` (sign-magnitude conversion!).
  - Directory constants matching `FileFmtPostSvc` (`0x6004_7780`) & manual: `/ROLAND/GROOVEBOX/{PROJECT,SAMPLE,SAMPLE/EXPORT,CLIP/TONE,CLIP/DRUM,CLIP/LOOPER,MIDI}`.

---

## Goal 2 — `#![no_std]` RIFF/PCM WAV Codec (`project_fmt.rs`)

### Vendor Ground Truth & Pitfalls
- **Chunk-walk pitfall:** Real-world WAVs often insert `JUNK`, `LIST`/`INFO`, `bext`, `smpl`, or `fact` chunks before `data`, and odd-length chunks require 1-byte pad alignment (`(len + 1) & !1`). NEVER hardcode `data` at offset 44 on read!
- **Supported formats:** Uncompressed PCM (`format_tag == 1`, or `0xFFFE` WAVE_FORMAT_EXTENSIBLE with PCM GUID), `channels` `1..=2`, `bits_per_sample` `16` or `24`, native `44_100` Hz (return parsed `sample_rate` so callers can reject or resample non-44.1 kHz files).
- **24-bit packing:** Tightly packed 3-byte LE signed integers (`[lo, mid, hi]`), sign-extended to `i32` via `((lo | (mid << 8) | (hi << 16)) << 8) >> 8`.

### Rust Design
- Add to `project_fmt.rs`:
  - `WavInfo { channels: u16, sample_rate: u32, bits_per_sample: u16, data_offset: usize, data_len: usize, num_frames: u32 }`.
  - `parse_wav_header(buf: &[u8]) -> Result<WavInfo, FmtError>` (walks RIFF/WAVE chunks cleanly, validates bounds with checked arithmetic).
  - `write_wav_header(channels: u16, sample_rate: u32, bits_per_sample: u16, num_frames: u32, out: &mut [u8; 44]) -> Result<(), FmtError>`.
  - Sample helpers: `read_pcm16_le`, `read_pcm24_le`, `write_pcm16_le`, `write_pcm24_le` for zero-alloc streaming into ERAM (Task 4.5) and Looper WAV export (`DIK0` → WAV).

---

## Goal 3 — `#![no_std]` Standard MIDI File (`.mid` Type 0/1) Codec (`smf.rs`)

### Vendor Ground Truth & Pitfalls
- **`SongHdrParseSvc` (`0x6004_5450`) contract:**
  - Validates `"MThd"` (4 B), BE `u32` header length (`>= 6`), BE `u16` `format` (`0` or `1`), BE `u16` `num_tracks`, BE `u16` `division`.
  - **SMPTE rejection:** `division >= 0x8000` (SMPTE timecode) returns error (`-1`). Only PPQN (`1..=0x7FFF`) is accepted.
  - Default tempo `120 BPM` (`500_000` µs/quarter = `0x07A120`), default 4/4, `bar_ticks = division * 4`.
- **Track (`"MTrk"`) parsing pitfalls:**
  - Variable-length quantities (VLQ): 1..4 bytes (`bit 7` = continue); reject > 4 bytes to prevent infinite loops on corrupt files.
  - **Running status:** Data byte `< 0x80` reuses last channel status (`0x80..=0xEF`); Meta (`0xFF`) and SysEx (`0xF0`/`0xF7`) cancel running status.
  - Normalize `NoteOn(vel == 0)` to `NoteOff`; parse `FF 51 03 tt tt tt` (Set Tempo) and `FF 2F 00` (End of Track); safely skip all other meta/SysEx events by declared VLQ length.
- **Clip import/export rules (manual §"LOAD MIDI"):**
  - Type 1 SMFs merge ALL tracks into the single destination `Clip` (converting tick positions using `division` and target `clip.scale` into `(step, start_hundredths, end_hundredths)` + `end = 100` tie chains across steps, capped at `MAX_STEPS = 128` and `16` note slots/step).
  - Exporter emits canonical Type 0 SMF (`MThd` `format=0, ntrks=1, div=96` + `MTrk` with `FF 51 03` tempo, chronologically sorted NoteOn/NoteOff + CC events, and `FF 2F 00`).

### Rust Design
- Create `mc-1r1/shared/src/smf.rs` (`#![no_std]`, zero `unsafe`, declare `pub mod smf;` in `lib.rs`):
  - `SmfError`, `SmfHeader { format: u16, num_tracks: u16, division: u16 }`, `SmfEvent { abs_tick: u32, kind: SmfEventKind }`.
  - `parse_smf_header(buf: &[u8]) -> Result<(SmfHeader, usize), SmfError>`, `SmfTrackIter<'a>` (zero-alloc VLQ + running-status iterator over one `MTrk`).
  - `import_smf_to_clip(smf: &[u8], clip: &mut Clip, scale: StepScale) -> Result<u16, SmfError>` (returns detected `bpm_x100` or default `12000`; merges Type 0/1 tracks, resolves NoteOn→NoteOff pairs into `start`/`end` + tie chains).
  - `export_clip_to_smf(clip: &Clip, bpm_x100: u16, out: &mut [u8]) -> Result<usize, SmfError>`.

---

## Verification & Unit Tests
- **Host unit tests (`cargo test -p mc1r1-shared`):**
  1. `.mpj` TOC parse/write (`"PRJ5"`, `"DUMY"` terminator, truncated/corrupt rejection), `PRJa` header + 128 scenes + clip block (`CLIP_ON` sentinels + 16-slot polyphonic/tied steps) round-trip, `USDa` `"SMPh"`/`"SMPd"` parse, and `LPDa` `"DIK0"` sign-magnitude `0x8000_0001` / `0x7FFF_FFFF` / `0x8000_0000` conversion tests (explicitly asserting quiet negative samples do NOT produce full-scale static).
  2. WAV parser handles `JUNK`/`LIST` pre-`data` chunks, odd-byte padding, 16-bit & 24-bit mono/stereo round-trips, and rejects compressed (`format != 1`) or truncated files.
  3. SMF parser/exporter: Type 0 & Type 1 multi-track merge, running status + interleaved meta/SysEx reset, `vel == 0` NoteOff, SMPTE `division = 0xE728` rejection, multi-step tied note import/export round-trip preserving pitches, velocities, and timing.
  4. Cross-check against a real MC-101/MC-707 `.mpj` fixture (if present) or synthetic `mc707-toolbox` `mpjFill` output.
