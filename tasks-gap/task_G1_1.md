# Task G1.1 — QSPI Asset Extraction, LZSS Decode & Factory Seed

- **Severity:** P0
- **Relates to:** Task 1.1 (`qspi_toc.rs`) — same scope, unfinished depth
- **Depends on:** 1.1
- **Blocks:** G1.2, G3.4, G4.2, G4.3, G7.2, G7.4
- **Files:** new `shared/src/lzss.rs` (declare in `shared/src/lib.rs`), `shared/src/qspi_toc.rs`, `core0/src/qspi0.rs`, new `core0/src/assets.rs`
- **Spec sources:** `mc-101-re/docs/update_pack_file_formats.md` §2–§3, §5–§7; `mc-1r1/docs/PERIPHERALS.md` (QSPI0 read-only law); manual §Introduction (`init` project), §Browser

## Gap in current code

- `shared/src/qspi_toc.rs` parses the TOC and locates `init.lzs` (`find_init_lzs`,
  line 246), `tone_pcmx_cmn.bin`, `kit_pcmx_rpg68.bin`, `wromInfo_KY022.bin` — **only
  in host tests**. Grep: `qspi_toc` is referenced once in firmware
  (`core0/src/main.rs:1038`, boot census print) and never used to load a payload.
- **No LZSS decoder exists** anywhere (`grep -i lzss|inflate` → only TOC name matching).
  `init.lzs` (969,045 B, factory project seed) is therefore unreadable.
- No reader streams payloads at all: `core0/src/qspi0.rs` (142 lines) reads the first
  ~1 KB TOC region only; there is no bounded, interrupt-safe chunked reader.
- Consequence: **no factory tones, no drum kits, no wave ROM metadata, no factory
  project** — the browser has nothing to show, and `zencore_fmt.rs` has no data source.

## Required behavior

1. **Chunked payload reader** (`core0/src/assets.rs`): `read_entry(qspi_base, name,
   buf, offset)` streams a TOC entry in ≤4 KB chunks; validates `sum16le` over the
   **padded region** `[offset_i, next_offset)` per Task 1.1's law; never reads
   `< 0x0100_0000` (minefield: `App0`/`mc-101-boot` live there).
2. **LZSS decoder** (`shared/src/lzss.rs`, pure, `#![no_std]`, zero `unsafe`, zero
   allocation, in-place-safe): vendor `init.lzs` header + ring-buffer match copy.
   Must stream (caller supplies output buffer + `feed()`), because `init.lzs` expands
   beyond SDRAM budget in one shot. Decode must reproduce the vendor length field
   exactly (verify against the 969,045 B `sum16le` = `0x6BE9` region-sum fixture).
3. **Asset catalog builder:** enumerate `tone_pcmx_*` (record size `0x598`),
   `tone_pcmEx_*` (`0x660`), `kit_pcmx_*` (`0xD00`), `wromInfo_*`, and hand offsets
   to `zencore_fmt`/`wave_table` for lazy, zero-copy access through the QSPI
   window (no SDRAM copy of tone records).
4. **Factory project seed:** decode `init.lzs` → the stock initial project, and use
   it for `Load Proj: INIT` and first-boot with no SD card (manual: `SYSTEM` →
   `Load Proj` `LAST`/`INIT`).
5. **`wromInfo_*` → wave bus validation:** feed the wave-ROM info table into
   `osc_math::validate_pcm_desc` bounds so the `0x4110_00E4` latch minefield is
   enforced from data, not constants.

## Design sketch

```rust
// shared/src/lzss.rs
pub struct LzssDecoder<'a> { out: &'a mut [u8], .. }
impl<'a> LzssDecoder<'a> {
    pub fn new(header: &[u8], out: &'a mut [u8]) -> Result<Self, LzssError>;
    pub fn feed(&mut self, src: &[u8]) -> Result<usize, LzssError>;
    pub fn finished(&self) -> bool;
    pub fn out_len(&self) -> usize;
}
// core0/src/assets.rs
pub async fn read_toc_entry(sd_unused: (), name: &str, dst: &mut [u8]) -> Result<usize, AssetError>;
pub async fn decode_init_lzs(dst: &mut [u8]) -> Result<usize, AssetError>;
```

## Acceptance gates

- [ ] Host: LZSS fixture decodes `init.lzs` sample to a known 4 KiB prefix (hash) and
      a byte-exact length.
- [ ] Host: `sum16le` region-sum verified for `qspi_ver_def.h` (`0x5235`) and
      `init.lzs` (`0x6BE9`), and `len`-only sums rejected.
- [ ] Device: `assets tone` console command lists tone records with names, `0x598`
      size, and a decoded `CMN.NAME`; `assets init` prints the decoded project name.
- [ ] Device: decode of `init.lzs` runs under 3 s and never touches QSPI `< 0x0100_0000`
      (assert in code + census print).
