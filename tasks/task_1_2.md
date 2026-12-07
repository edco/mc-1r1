# Task 1.2 — Wave ROM & PCMX Instrument Table Parsers (`wpf_muse_*`, `spf_muse_*`, `inst_pcmx_*`, `wromInfo`)

- **Files:** new `mc-1r1/shared/src/wave_table.rs` (declare `pub mod wave_table;` in `mc-1r1/shared/src/lib.rs`)
- **Depends on:** Task 1.1 (`qspi_toc.rs` for locating table slices / stream offsets)
- **Vendor Oracle:** `FileRecRead35Chain` (`0x0110_D54A`), `FileRecReadType3` (`0x0110_D5F0`), `AppSvcKickA` (`0x0110_D6C0`), `CurveParamApply` (`0x0110_D96A`), `CurveParamCalc` (`0x0110_D9B8`), `WromKy022SlotRead` (`0x0110_DA1A`), `WromKy022SlotCnt` (`0x0110_DA4A`), `InstPcmxSlotRead` (`0x0110_DCC6`), `Core1PostInitB` (`0x0110_E2C8`), `PatchDspProgLaneWrite` (`0x0110_A106`), `PatchRecParamCurveA` (`0x0110_4F06`), `PatchRecParamCurveB` (`0x0110_5D1E`)
- **Reference Specs:** `mc-101-re/docs/muse_pcmx_sound_table_formats.md` (§2–§5, §7), `mc-101-re/docs/update_pack_file_formats.md` (§3, §5), `mc-1r1/docs/AUDIO_AND_DSP.md` (§3)

## Goal 1 — Common `0x1C` Table Container & Chunk Chaining (`metronome.bin`)

### Vendor Ground Truth & Pitfalls
- **Common 28-byte (`0x1C`) LE container header** used by ALL `wpf_*`, `spf_*`, `inst_*`, `tone_*`, `kit_*`, `metronome.bin` files (copied verbatim as 7 `u32` words by `AppSvcKickA`):
  - `+0x00`: `table_type: u16` (`1`=WPF, `2`=SPF, `3`=INST, `4`=TONE, `5`=KIT).
  - `+0x02`: `version: u16` (`0x11` WPF, `0x20` SPF, `0x12` INST/KIT, `0x14` TONE PCMX, `0x17` TONE PCM-EX).
  - `+0x04`: `header_size: u32` (always `0x10`).
  - `+0x08`: `body_size: u32` (`0x0C + record_count * record_size`; note tail padding of `0..12` zero bytes may follow the payload in QSPI).
  - `+0x0C`: `sub_flags: u32` (`0x00` Muse, `0x1D` PCMX, `0x27` PCM-EX).
  - `+0x10`: `record_count: u16`; `+0x12`: `reserved: u16` (`0`, or `2` in `inst_pcmx_rpg68.bin`).
  - `+0x14`: `data_offset: u32` (relative to `header_size`; always `0x0C`, placing records at `header_size + data_offset = 0x1C`).
  - `+0x18`: `record_size: u32` (`0x24` WPF, `0x110` SPF, `0xD8` INST, `0x598`/`0x660` TONE, `0xD00` KIT).
- **Chaining (`FileRecRead35Chain 0x0110_D54A`):** `metronome.bin` (`len = 0x1908`) stores a Type-3 INST chunk (`14 × 0xD8`, `body_size = 0xBDC`) at `+0x0000`, immediately followed at `0x10 + body_size = 0x0BEC` by a Type-5 KIT chunk (`1 × 0xD00`, `body_size = 0xD0C`, ending at `0x0BEC + 0x10 + 0xD0C = 0x1908`). `FileRecRead35Chain` hops `+0x10 + body_size` whenever `table_type == 3` to locate the chained Type-5 chunk.
- **Record base offset formula:** `rec_base = chunk_off + header_size + data_offset`; record `i` sits at `rec_base + i * record_size`.

### Rust Design
- `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum TableType { Wpf = 1, Spf = 2, Inst = 3, Tone = 4, Kit = 5 }`
- `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum TableError { Truncated, BadHeader, TypeMismatch, BadRecordSize, OutOfBounds }`
- `pub struct TableHeader { pub table_type: TableType, pub version: u16, pub header_size: u32, pub body_size: u32, pub sub_flags: u32, pub record_count: u16, pub reserved: u16, pub data_offset: u32, pub record_size: u32 }`
  - `TableHeader::parse(buf: &[u8]) -> Result<Self, TableError>`
  - `pub fn records_start(&self) -> usize` (`(self.header_size + self.data_offset) as usize`)
  - `pub fn next_chunk_offset(&self) -> usize` (`(self.header_size + self.body_size) as usize`) — supports `metronome.bin` Type-3 → Type-5 chain parsing (`TableHeader::find_chained_type(buf, TableType::Kit)`).

## Goal 2 — Zero-Copy Parsers for `wpf_muse_*`, `spf_muse_*`, `inst_pcmx_*` & `wromInfo`

### Vendor Ground Truth & Pitfalls
- **`wpf_muse_*` (`0x24` = 36 B/record, 0-based indexing in `CurveParamApply 0x0110_D96A`):**
  - `+0x00` `dsp_ctrl: u32` (written as `dsp_ctrl | 0x800` to `0x4118_4000`; bit 27 `0x0800_0000`=Fwd, bit 28 `0x1000_0000`=Rev, bit 11 `0x800`=ROM compressed, bit 8 `0x100`=one-shot vs loop).
  - `+0x04` `wave_start: u32`, `+0x08` `loop_start: u32`, `+0x0C` `wave_end: u32` — **24.8 fixed-point byte offsets** (`byte_off = field >> 8`; 1 unit = 1 byte, NOT 1 sample).
  - `+0x10` `rom_bank: u8` (local 16 MiB bank: `addr = partition_base + (rom_bank as u32) * 0x0100_0000` → `0x4118_4004`).
  - `+0x11` `root_key: u8` (MIDI note `17..=127`; subtracted as `root_key * 1000` in pitch math).
  - `+0x12` `gain: u16` (amplitude scale multiplied into `0x411C_C010`).
  - `+0x14` `dsp_param: u32` (written to `0x411C_C018`, e.g. `0x1000_B500` in `cmn`, `0x1000_0000` in `rpg68`).
  - `+0x18` `fine_tune_1: i16`, `+0x1A` `fine_tune_2: i16` (in **0.1-cent / 0.001-semitone** units; both summed in `PatchDspProgLaneWrite`).
  - `+0x1C` `reserved_1c: u32` (`0`), `+0x20` `reserved_20: u32` (`0x0021_0278`).
- **`spf_muse_*` (`0x110` = 272 B/record, 1-based indexing in `CurveParamCalc 0x0110_D9B8`):**
  - **Pitfall:** `CurveParamCalc` rejects `index == 0` and computes `slot_idx = index - 1` (`0 < index <= record_count`).
  - `+0x00..+0x0F`: `name: [u8; 16]` (NUL-padded ASCII).
  - `+0x10..+0x10F`: `key_to_wpf: [u16; 128]` (LE; maps MIDI note `0..=127` → **0-based** `wpf_muse` index).
- **Muse bank ID table (`AppSvcKickA` `0x612D_619C`, stride 7, 36 slots `0..=35`):**
  - Shipped C1C banks: `4`=`metro`, `8`=`cmn`, `10`=`snsyn`, `11` (`0x0B`)=`ax_jd`, `21` (`0x15`)=`rpg68`.
  - **Pitfall (`PatchRecParamCurveA` & `B`):** For bank `10` (`snsyn`), when `wave_num_r != 0`, firmware adds **`+100`** to `wave_num_r` before `CurveParamCalc` lookup!
  - **Wave-Bus partition bases (`SdAppInitCore 0x6107_6B14` + `Core1PostInitB 0x0110_E2C8` + `0x612B_A82C` + `0x612B_A2CC`):**
    - `SdAppInitCore` scans a 24-entry table at `0x612B_A82C` (`{u16 group, u16 sub_idx, u32 wave_bus_base}`: group `0` ERAM `0x0000_0000..0x0E00_0000` step `0x0200_0000`, group `1` CS1 Wave ROM `0x1000_0000, 0x1200_0000, 0x1400_0000, 0x1600_0000`, group `2` `0x1800_0000..0x1E00_0000`, group `3` `0x2000_0000..0x2E00_0000`), matching Wave ROM partition signatures against the 29-entry descriptor table at `0x612B_A2CC` (stride `0x30`, including `"ITGR7 WRom01..15"`, entry 17 `"RolandKY022"`, entry 24 `"RolandRPG68"`), and stores the matched partition ID per slot in `g_dwSdAppInitCoreA[0..23]`. `Core1PostInitB` (`0x0110_E2C8`) then populates `g_dwCurveSel04[0..31]` (`0x6140_0004`) via `KernelTabSearchSvc` (`0x6107_6B9A`) / `KernelObjSlotAddrSvc` (`0x6107_6AF2`).
    - Valid Wave-Bus bounds (MUST check before writing `0x4118_4004`, else bus latches until power cycle): ERAM `0x0000_0000..=0x03FF_FFFF`, Wave ROM CS1 `0x1000_0000..=0x17FF_FFFF` (CS2 `0x1800_0000..=0x1FFF_FFFF` per `0x612B_A82C`).
    - Bank `8` (`cmn`) → `0x1400_0000` (`RolandPCMX`, 4 banks `0..=3`, `0x1400_0000..0x17FF_FFFF`).
    - Bank `10` (`snsyn`, also referenced by `inst_pcmx_metro.bin` waves `245..248`) → `0x1000_0000 + wromInfo[0].offset` (`0x1000_0000`, `RolandPCM-EX`).
    - Bank `11` (`ax_jd`) → `0x1000_0000 + wromInfo[1].offset` (`0x11D0_0000`, `RolandPCM-EX`).
    - Banks `4` (`metro`, `wpf_muse_metro.bin` 13 clicks spanning `0x028A91`) and `21` (`rpg68`, `wpf_muse_rpg68.bin` 2 local banks `0..=1` spanning `0xFCC8EE`): resolved dynamically at Core 1 boot by scanning the verified `0x612B_A82C` CS1/CS2 Wave ROM slots (`0x1000_0000..=0x1E00_0000` step `0x0200_0000`) against `"RolandRPG68"` (`0x612B_A2CC` entry 24) and the metronome partition signature, matching `SdAppInitCore` / `Core1PostInitB` verbatim instead of hardcoding slot offsets.
- **`inst_pcmx_*` (`0xD8` = 216 B/record, 0-based in `InstPcmxSlotRead 0x0110_DCC6`, `kind == 0`):**
  - `+0x00..+0x0F`: `name: [u8; 16]` (space-padded ASCII; index `0` is `"Off             "`).
  - `+0x10` `category: u8`, `+0x11` `inst_level: u8` (`0..=127`), `+0x12` `coarse_tune: i8` (`60` = C4), `+0x13` `fine_tune: i8` (scaled `×10` → `0.1` cent).
  - `+0x14..+0x19` `common_params: [u8; 6]`, `+0x1A` `vel_range_sw: u8` (`1`=eval velocity windows), `+0x1B` `pad_1b: u8`.
  - `+0x1C..+0x8B`: `partials: [InstPartial; 4]`, each `0x1C` (28) bytes:
    - `+0x00` `enable: u8` (`0`/`1`), `+0x01` `wave_src: u8` (`0`=ROM SPF/WPF, `1`=VA, `2`=user sample, `3`=off).
    - `+0x02` `wave_bank: i16`, `+0x04` `wave_num_l: i16` (**1-based** SPF), `+0x06` `wave_num_r: i16` (**1-based** SPF, `0`=mono).
    - `+0x08` `wave_gain: i8` (`(val - 3)` = 6 dB shift; `3` = 0 dB), `+0x09..+0x0B` `wave_flags: [u8; 3]`.
    - `+0x0C` `coarse_tune: i8`, `+0x0D` `fine_tune: i8` (`×10` → 0.1 cent), `+0x0E..+0x10` `tune_pan: [u8; 3]`.
    - `+0x11` `level: u8` (`0..=127`), `+0x12..+0x17` `env_filter_ofst: [u8; 6]`.
    - `+0x18` `vel_lower: u8` (`1..=127`), `+0x19` `vel_upper: u8` (`1..=127`), `+0x1A` `vel_fade_lower: u8`, `+0x1B` `vel_fade_upper: u8`.
  - `+0x8C..+0xD7`: `synth_params: [u8; 76]` (velocity curve `+0x95`/`+0x96`, envelopes, filter, pan/out).
- **`wromInfo_KY022.bin` (64 B — NOT a `0x1C` §3 header! Doc correction vs `update_pack_file_formats.md` §5):**
  - Verified directly from `AppSvcKickA` (`0x0110_D6C0`), `WromKy022SlotRead` (`0x0110_DA1A`), and raw `RPG69_C1C` bytes (`0x20 + 0x1000`):
  - Header (16 B at `+0x00`): `+0x00` `record_count: u32` (low `u16` = `2`), `+0x04` `record_size: u32` (`0x10`), `+0x08` `data_offset: u32` (`0x20`), `+0x0C` `reserved: u32` (`0`). Bytes `+0x10..+0x1F` are zero padding.
  - Records at `+0x20` (`record_count × 16 B`): `{ id: u32, partition_offset: u32, rsv0: u32, rsv1: u32 }`. Shipped values: `[0] = { id: 0, partition_offset: 0x0000_0000 }`, `[1] = { id: 1, partition_offset: 0x01D0_0000 }`. `Core1PostInitB` reads `partition_offset` (`+0x04`) into `g_dwCurveSel84[0..1]`.

### Rust Design
- Pure `#![no_std]`, zero `unsafe`, zero allocation. Provide both typed table slice wrappers (`WpfTable<'a>`, `SpfTable<'a>`, `InstTable<'a>`, `WromInfoTable<'a>`) AND per-record `parse(&[u8])` constructors (for streaming single records from QSPI flash without loading the whole file):
  - `pub struct WpfRecord` (all 12 fields) + `WpfRecord::parse(&[u8]) -> Result<Self, TableError>` + `pub fn wave_bus_addr(&self, partition_base: u32) -> Option<u32>` (validates `0x0000_0000..=0x03FF_FFFF` or `0x1000_0000..=0x1FFF_FFFF` and `wave_start <= wave_end`, returning `None` on out-of-range so callers cannot trip the `0x4110_00E4` latch).
  - `pub struct SpfRecord<'a>` (zero-copy borrow of 272 B slice) with `name_str(&self) -> &str`, `wpf_index(&self, midi_note: u8) -> Option<u16>`. `SpfTable::get_one_based(&self, idx_1based: u16) -> Option<SpfRecord<'a>>` (enforcing `idx != 0`).
  - `pub struct InstPartial` + `pub struct InstRecord` (`parse(&[u8]) -> Result<Self, TableError>`), `pub fn effective_spf_r(wave_bank: i16, wave_num_r: i16) -> Option<u16>` (applies `+100` rule when `wave_bank == 10 && wave_num_r > 0`).
  - `pub struct WromInfoEntry { pub id: u32, pub partition_offset: u32 }` + `pub struct WromInfoTable<'a>` (`parse(&[u8])`, `len()`, `get(idx: usize) -> Option<WromInfoEntry>`).
  - `pub enum MuseBank { Metro = 4, Cmn = 8, Snsyn = 10, AxJd = 11, Rpg68 = 21 }` with `from_id(i16) -> Option<Self>` and `file_suffix(&self) -> &'static str`.

## Verification & Unit Tests
- **Header & chaining tests:** parse headers matching `wpf_muse_cmn` (`type=1, ver=0x11, cnt=4857, sz=0x24`), `spf_muse_cmn` (`type=2, ver=0x20, cnt=963, sz=0x110`), `inst_pcmx_cmn` (`type=3, ver=0x12, cnt=711, sz=0xD8`), and chained `metronome.bin` (`chunk1 type=3 @ 0x0`, `chunk2 type=5 @ 0xBEC`).
- **`wpf_muse_cmn` fixture tests (exact bytes from `RPG69_C1C`):**
  - `cmn[0]`: `dsp_ctrl=0x0800_0900`, `wave_start=0x187C_E000`, `loop_start=0x1936_BB00`, `wave_end=0x197A_3B00`, `rom_bank=1`, `root_key=33`, `gain=0x6722`, `dsp_param=0x1000_B500`, `fine_tune_1=-42`, `fine_tune_2=0`.
  - `cmn[9]` (Grand Piano E2): `rom_bank=0`, `root_key=40`, `gain=0x61C7`, `fine_tune_1=-3`; `wave_bus_addr(0x1400_0000) == Some(0x1400_0000)`; out-of-range base `0x6180_0000` returns `None`.
- **`spf_muse_cmn` indexing test:** `get_one_based(0) == None`; `get_one_based(1)` returns `"Piano 1 L"` with `wpf_index(60) == Some(39)`; `get_one_based(count + 1) == None`.
- **`inst_pcmx_cmn[1]` (`"Jazz Kick 1"`) test:** `category=1`, `inst_level=127`, `coarse_tune=60`, `fine_tune=0`, `vel_range_sw=1`, `partials[0]`: `enable=1, wave_src=0, wave_bank=8, wave_num_l=533, wave_num_r=0, wave_gain=3, coarse_tune=-1, level=127, vel=1..=127`; test `effective_spf_r(10, 5) == Some(105)` vs `effective_spf_r(10, 0) == None` vs `effective_spf_r(8, 5) == Some(5)`.
- **`wromInfo_KY022.bin` 64-byte exact fixture test:** `len() == 2`, `get(0) == Some(WromInfoEntry { id: 0, partition_offset: 0 })`, `get(1) == Some(WromInfoEntry { id: 1, partition_offset: 0x01D0_0000 })`, `get(2) == None`.
