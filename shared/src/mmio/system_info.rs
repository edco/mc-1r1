//! System Info chip-ID block `0x4000_4000..0x4000_40EC` (register map §1).
//!
//! **Naming-correction notice:** `memmap::QSPI0_BASE` historically claims
//! `0x4000_4000`, but the byte-verified window census (band #719,
//! `docs/mmio_register_map.md` §1) maps `0x4000_4000` to this *System Info*
//! block and the QSPI0 flash controller to `0x4001_0000` (see
//! [`super::qspi0`]). `memmap::QSPI0_BASE` has zero users in driver code;
//! the QSPI0 asset reader (PLAN.md Phase 3) must be built against
//! [`super::qspi0::QSPI0`].
//!
//! Live decode via `docs/probe_results.md` Range C ("strict decode").
//! No runtime accessor is claimed beyond the probe; constants only.

/// System Info window base (register map §1 window index).
pub const SYSTEM_INFO_BASE: usize = 0x4000_4000;
/// Observed window end (register map §1: `0x40004000–0x400040EC`).
pub const SYSTEM_INFO_END: usize = 0x4000_40EC;
