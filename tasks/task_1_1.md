# Task 1.1 — Roland `"QSPI"` Archive & `qspi_ver_def.h` Parser

- **Files:** new `mc-1r1/shared/src/qspi_toc.rs` (declare `pub mod qspi_toc;` in `mc-1r1/shared/src/lib.rs`)
- **Depends on:** None (Phase 1 leaf module)
- **Vendor Oracle:** `AppSvcReady` (`0x0112_3ADC`), `FileQspiRecRead` (`0x0112_3B4A`), `FileQspiNameCmpI` (`0x0112_3B70`), `FileOpenFind` (`0x0112_3BD0`), `FileRecStreamRead` (`0x0112_3EC4`), `SvcInitLateA` (`0x0112_415C`), `FileRecCopy` (`0x0112_442E`)
- **Reference Specs:** `mc-101-re/docs/update_pack_file_formats.md` (§1–§2, §6–§7), `mc-101-re/docs/firmware_format_and_contents.md` (§2–§3, §5)

## Goal 1 — Zero-Copy `"QSPI"` Archive Header, TOC Lookup & `sum16le` Verification

### Vendor Ground Truth & Pitfalls
- **Outer 32-byte wrapper (`0x20` shift):** BOTH raw flash partitions (`QSPI0 0x0100_0000` `C0C`, `QSPI1 0x0040_0000` `C1C`) AND `RPG69_*_up.bin` files start with a 32-byte wrapper (`u32 LE payload_len` at `+0x00`, 28 zero bytes `+0x04..+0x1F`) before `"QSPI"` at `+0x20`. All TOC `offset` values are relative to the `"QSPI"` header (`base = qspi_off`, i.e., `0x20` when wrapped, `0x00` if unwrapped).
- **16-byte `"QSPI"` header (`qspi_off + 0x00..+0x0F`, all LE `u32`):**
  - `+0x00`: magic `b"QSPI"` (`[0x51, 0x53, 0x50, 0x49]`).
  - `+0x04`: `header_size` (`0x20` in `C0C`/`C1A`/`C1C`; `AppSvcReady` ignores this field).
  - `+0x08`: `entry_size` (MUST equal `0x20`; validated by `AppSvcReady`/`FileOpenFind`).
  - `+0x0C`: `num_files` (MUST be `> 0`; `12` in `C0C`, `2` in `C1A`, `16` in `C1C`). **Pitfall:** existing `core0/src/main.rs:1017` reads `+0x04` instead of `+0x0C`—do not copy that bug!
- **TOC array starts at `qspi_off + 0x10`** (NOT `+0x20`, verified in `AppSvcReady`: `g_dwQspiRecDataPos = 0x10`). Each entry is `0x20` (32) bytes:
  - `+0x00..+0x0F`: `name: [u8; 16]` (ASCII, NUL-padded if `< 16` B; **NOT NUL-terminated** if `>= 16` B—truncated to 16 B, e.g., `"tone_pcmx_cmn.bi"`, `"kit_pcmx_rpg68.b"`, `"wromInfo_KY022.b"`).
  - `+0x10..+0x13`: `offset: u32` (relative to `qspi_off`, typically `0x1000`-aligned).
  - `+0x14..+0x17`: `length: u32` (exact file byte length, may be odd e.g. `123` / `969045`).
  - `+0x18..+0x1B`: `checksum: u32` (low 16 bits = `sum16le`).
  - `+0x1C..+0x1F`: `reserved: u32` (`0`).
- **Filename matching (`FileQspiNameCmpI 0x0112_3B70`):** Compare up to `16` bytes (`0..16`). Normalize each raw byte `b`:
  - `'a'..='z'` (`0x61..=0x7A`) → `b - 0x20` (uppercase),
  - `0x20..=0x7E` (other printable ASCII) → `b`,
  - everything else (`< 0x20` incl. `0x00`, or `>= 0x7F`) → `b'_'` (`0x5F`).
  - If `norm(lhs) != norm(rhs)`, mismatch. If equal AND **`lhs_raw == 0`**, return equal immediately. After 16 matching bytes, return equal (so querying `"tone_pcmx_cmn.bin"` matches TOC `"tone_pcmx_cmn.bi"`). **Pitfall:** query strings shorter than 16 B must be NUL-padded to compare cleanly; an empty raw byte `0x00` normalizes to `'_'` (`0x5F`), matching another `0x00` (or literal `'_'` if `lhs_raw != 0`).
- **`sum16le` checksum span:** Wrapping sum of LE `u16` words over the **full padded region `[offset_i, next_offset)`** relative to `qspi_off` (NOT `[offset_i, offset_i + length)`). For the final entry (`i == num_files - 1`), `next_offset` is the end of the QSPI payload (excluding the 52-byte `*_up.bin` CRC32+stamp trailer, i.e., `file_len - 0x34 - qspi_off`). Verified on `qspi_ver_def.h` (`len=123`: region sum `0x5235` matches TOC, `len`-only sum `0x522B` fails) and `init.lzs` (`len=969045`: region sum `0x6BE9` matches, `len`-only `0x6BD5` fails).
- **Update trailer (`*_up.bin` only):** Final 52 (`0x34`) bytes = `u32 LE` IEEE 802.3 CRC-32 over `data[..len - 0x34]` + 48-byte ASCII build stamp.

### Rust Design
- Pure `#![no_std]`, zero `unsafe`, zero allocation. Must support BOTH in-memory slices (host tests / RAM buffers) AND header-only parsing for flash drivers (`core0` reads first 256–1024 B from QSPI0/QSPI1, then streams payloads by `(qspi_off + entry.offset, entry.length)`):
  - `pub const QSPI_MAGIC: [u8; 4] = *b"QSPI";`
  - `pub const QSPI_WRAPPER_LEN: usize = 0x20;` / `QSPI_HEADER_LEN: usize = 0x10;` / `QSPI_ENTRY_LEN: usize = 0x20;`
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum QspiError { BadMagic, BadEntrySize, EmptyToc, Truncated, OutOfBounds }`
  - `pub struct QspiHeader { pub qspi_off: usize, pub payload_len: Option<u32>, pub header_size: u32, pub entry_size: u32, pub num_files: u32 }`
  - `pub struct QspiEntry { pub name: [u8; 16], pub offset: u32, pub length: u32, pub checksum: u32, pub reserved: u32 }`
  - `impl QspiHeader`: `pub fn parse(buf: &[u8]) -> Result<Self, QspiError>` (auto-detects `b"QSPI"` at `0x00` or `0x20`; validates `entry_size == 0x20` and `num_files > 0`), `pub fn toc_byte_range(&self) -> (usize, usize)` (`qspi_off + 0x10`, `num_files * 0x20`).
  - `impl QspiEntry`: `pub fn parse(buf: &[u8]) -> Result<Self, QspiError>`, `pub fn abs_offset(&self, qspi_off: usize) -> usize`, `pub fn name_str(&self) -> &str` (trimmed of trailing NULs, fallback `""`), `pub fn matches_name(&self, query: &str) -> bool`.
  - `pub fn qspi_name_eq(toc_name: &[u8; 16], query: &[u8]) -> bool` (exact `FileQspiNameCmpI` semantics).
  - `pub struct QspiArchive<'a> { header: QspiHeader, data: &'a [u8] }`: `parse(&'a [u8])`, `header()`, `len()`, `entry(idx: usize) -> Option<QspiEntry>`, `find(name: &str) -> Option<(usize, QspiEntry)>`, `file_bytes(&self, entry: &QspiEntry) -> Option<&'a [u8]>`, `region_bytes(&self, idx: usize, payload_end_rel: usize) -> Option<&'a [u8]>`, `verify_entry_checksum(&self, idx: usize, payload_end_rel: usize) -> bool`.
  - `pub fn sum16le(region: &[u8]) -> u16` (wrapping sum of LE `u16` chunks; if odd trailing byte, treat high byte as `0x00`).
  - `pub struct StreamCursor { pub base: u32, pub size: u32, pub pos: u32 }` mirroring `FileRecStreamRead` (`next_chunk(max_len) -> Option<(u32, u32)>`, saturating clamp to `size - pos`).

## Goal 2 — `qspi_ver_def.h` `T(a, b)` Macro Parser & `init.lzs` Locator

### Vendor Ground Truth & Pitfalls
- **Doc correction (`update_pack_file_formats.md` §7 was shifted by `0x20`):** The real 123-byte `qspi_ver_def.h` in `RPG69_C0C` & `RPG69_C1C` is **NOT truncated**; it contains 5 complete CRLF-terminated `T(key, val)` entries:
  `TARGET=PCM-EX`, `PRM_VER=0.039`, `QSPI_DATA=0.058`, `PCMEX_WAVE=0.13`, `PCMX_WAVE=0.09`.
- **`SvcInitLateA` (`0x0112_415C`) exact state machine:**
  - Capacity: up to **8** slots (`[VerEntry; 8]`), each `key` and `val` capped at **15 bytes** (`0..=15` chars; hitting a 16th char aborts parsing immediately).
  - Whitespace/control filter: only bytes `0x21..=0x7E` (`> ' '` and `< 0x7F`) advance states `0,1,2,3,6`; spaces/tabs are **stripped** inside `T(a, b)` arguments!
  - States:
    - `0` (line start): `'T'` (`0x54`) → `1`; `'/'` (`0x2F`) → `6`; other ignored.
    - `1` (saw `T`): `'('` (`0x28`) → `2` (reset arg len = 0).
    - `2` (key): `','` (`0x2C`) → if `count >= 8` abort; if `arg_len == 0` → state `4`; else store `key`, reset `arg_len = 0`, → `3`. Else if `arg_len >= 16` abort; else append char.
    - `3` (val): `')'` (`0x29`) → if `arg_len > 0` store `val` and `count += 1`; → `4`. Else if `arg_len >= 16` abort; else append char.
    - `4` (skip to EOL): wait for `'\r'` (`0x0D`) or `'\n'` (`0x0A`) → `5`.
    - `5` (consume EOL): stay while `'\r'` or `'\n'`; on any other byte, transition to `0` and **re-process that byte in state 0**.
    - `6` (saw `/`): `'/'` (`0x2F`) → `4` (skip `//` line comment to EOL).
- **`init.lzs` locator:** Entry `"init.lzs"` in `C0C` (`off = 0x0060_E000`, `len = 969_045`, `csum = 0x6BE9`) is a raw Okumura LZSS stream (no inner wrapper; starts immediately at `qspi_off + offset`, decompressing to a `"PRJ5"` project image). Task 1.1 only locates/validates its TOC entry (`find_init_lzs`); LZSS decompression belongs to Task 3.3.

### Rust Design
- `pub const MAX_VER_ENTRIES: usize = 8;` / `pub const MAX_VER_STR_LEN: usize = 15;`
- `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct QspiVerEntry { key: [u8; 16], key_len: u8, val: [u8; 16], val_len: u8 }` with `key_str(&self) -> &str`, `val_str(&self) -> &str`.
- `pub struct QspiVerTable { entries: [QspiVerEntry; 8], len: usize }` with `pub fn parse(src: &[u8]) -> Self`, `entries(&self) -> &[QspiVerEntry]`, `get(&self, key: &str) -> Option<&str>`.
- Convenience helper on `QspiArchive`: `pub fn find_init_lzs(&self) -> Option<QspiEntry>` (calls `self.find("init.lzs")`).

## Verification & Unit Tests
- **Synthetic wrapped (`+0x20`) & unwrapped (`+0x00`) archive round-trips:** verify `QspiHeader::parse` detects both, reads `num_files` from `+0x0C` (NOT `+0x04`), rejects bad magic / `entry_size != 0x20` / `num_files == 0`.
- **Fixture header tests (exact bytes from `RPG69_C0C` & `RPG69_C1C` headers/TOCs embedded as `const` arrays, no host file I/O required):**
  - `C0C` (12 entries): lookup `"tone_pcmx_cmn.bin"` → matches `"tone_pcmx_cmn.bi"` (`off=0x1000`, `len=1_198_624`, `csum=0x5DFE`); `"kit_pcmx_rpg68.bin"` → matches `"kit_pcmx_rpg68.b"`; `"init.lzs"` → `off=0x60E000`, `len=969_045`, `csum=0x6BE9`; `"qspi_ver_def.h"` → `off=0x60D000`, `len=123`, `csum=0x5235`.
  - `C1C` (16 entries): lookup `"wpf_muse_cmn.bin"`, `"spf_muse_rpg68.bin"` (`"spf_muse_rpg68.b"`), `"wromInfo_KY022.bin"` (`"wromInfo_KY022.b"`), `"metronome.bin"`.
- **`qspi_name_eq` edge vectors:** case-insensitive (`"TONE_PCMX_CMN.BIN"` == `"tone_pcmx_cmn.bi"`), >16-char truncation, control/high bytes normalized to `'_'` (`0x5F`), shorter name mismatch (`"init.lz"` != `"init.lzs"`).
- **`sum16le` test:** odd-length file with trailing zero/non-zero padding inside `[offset_i, next_offset)` matches expected `u16`, proving full-region summation.
- **`QspiVerTable::parse` test:** exact 123-byte `qspi_ver_def.h` literal returns 5 entries (`TARGET`=`PCM-EX`, `PRM_VER`=`0.039`, `QSPI_DATA`=`0.058`, `PCMEX_WAVE`=`0.13`, `PCMX_WAVE`=`0.09`); test `//` comment skipping, LF-only vs CRLF, >8 entries cap, >15-char token abort, empty arg `T(,val)`.
