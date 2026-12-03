//! QSPI0 dual-CS flash controller `0x4001_0000` (register map §3).
//!
//! Live-probe verified (`docs/probe_results.md` Range C) + band #719 cell
//! census. Both chips are Macronix NOR (JEDEC `0xC2`): 32 MiB (CS0) +
//! 16 MiB (CS1) — `docs/firmware_format_and_contents.md`.
//!
//! **This is the Phase 3 `RPG69_C0A/C0C` asset-reader target** (PLAN.md):
//! the census consumer clusters are the SPID descriptor engine
//! (`QspiDescSubmit` / `QspiSpidXferEngine` / `QspiDescFlush` /
//! `IspOpDispatch`) and the six geometry profile heads (flash/DMA window
//! geometry selector sets, boot-tree DevProbe band).

/// QSPI0 controller base (register map §1/§3 — *not* `0x4000_4000`, see
/// [`super::system_info`] naming-correction notice).
pub const QSPI0: usize = 0x4001_0000;

// ---- Live-probe-verified geometry cells (register map §3 table) ----------

/// Total flash boundary `0x0041_6638` (~4.09 MiB window), live value.
pub const R_FLASH_BOUNDARY: usize = QSPI0 + 0x44;
/// CS1 profile pointer (`0x4001_00E0`), live value.
pub const R_CS1_PROFILE_PTR: usize = QSPI0 + 0x48;
/// Auxiliary cipher-engine links (live: `0x4003_2000 / 0x4264_0000 /
/// 0x4003_0000` — QSPI1, bit-band enable, SDRAM-ctrl clock).
pub const R_CIPHER_LINK0: usize = QSPI0 + 0x70;
pub const R_CIPHER_LINK1: usize = QSPI0 + 0x74;
pub const R_CIPHER_LINK2: usize = QSPI0 + 0x78;

// ---- Geometry profiles (register map §3) --------------------------------
// CS0 profile at `+0x90..0xDC` observed values `C2 / EB / 06 / 100 / 10000
// / D8`: Macronix ID, Fast-Read-Quad opcode, Write-Enable, Page-Program
// 256 B, Block 64 KiB, Block-Erase. The six profile heads select geometry
// sets: CS0 {0x90, 0x200, 0x250, 0x2A0}, CS1 {0xE0, 0x300, 0x350, 0x3A0}.
// Exact per-field offsets inside a profile are NOT claimed (values recorded
// in observation order); per-cell map rides the asset-reader codegen diff.

/// CS0 primary geometry profile head (register map §3 census row).
pub const PROFILE_CS0: usize = QSPI0 + 0x90;
/// CS1 primary geometry profile head (register map §3: `+0xE0`).
pub const PROFILE_CS1: usize = QSPI0 + 0xE0;
/// Additional geometry profile heads (census: 6 profiles per CS pair-set).
pub const PROFILE_HEADS_CS0: [usize; 4] = [0x90, 0x200, 0x250, 0x2A0];
pub const PROFILE_HEADS_CS1: [usize; 4] = [0xE0, 0x300, 0x350, 0x3A0];

/// Observed profile record values (register map §3, in observation order).
pub const PROFILE_OBSERVED: [u32; 6] = [0xC2, 0xEB, 0x06, 0x100, 0x1_0000, 0xD8];

// ---- SPID descriptor engine (census consumer cluster, register map §3) --

/// SPID engine cells — `QspiDescSubmit` / `QspiSpidXferEngine` /
/// `QspiDescFlush` / `IspOpDispatch` per-cell census set.
pub const SPID_CELLS: [usize; 7] = [0x130, 0x134, 0x138, 0x13C, 0x140, 0x144, 0x14C];

// ---- Boot-ROM QSPI boot / flash-program leg (register map §3) -----------

/// `BootRomQspiBootHdlr` / `BootRomQspiSetup` / `BootRomFlashPageProg` leg.
pub const BOOT_LEG_CELLS: [usize; 7] = [0x164, 0x168, 0x16C, 0x170, 0x174, 0x178, 0x17C];

// ---- USB boot descriptor leg (register map §3) ---------------------------

/// `BootRomUsbDescSetup` / `BootRomCodeEngineDispatch` leg (byte offsets;
/// `0x19A` is a halfword cell — census notation).
pub const USB_LEG_CELLS: [usize; 5] = [0x194, 0x198, 0x19A, 0x1A0, 0x1AC];
