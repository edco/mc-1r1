//! Core-0 App1_Main import-veneer bands (ledger #787, cross_core §10).
//!
//! The App1_Main image carries **three** contiguous bands of one
//! 10-byte law, `movw ip, lo; movt ip, hi; bx ip` (targets carry the
//! Thumb bit):
//!
//! 1. **App1 → ITCM** band `0x6001_993C..0x6001_A90E` — 406 entries.
//!    Every App1 call into the kernel is one of these, e.g. the memset
//!    import `0x600199D2 → 0x0100FCA2` (#784) and the kernel
//!    VectorInstall thunk `0x60019C52 → 0x01003174` (#785).
//! 2. **Master kernel → App1** table `0x6033_80DC..0x6033_8A28` — 239
//!    entries. This is the link editor's import table for kernel-side
//!    code that calls App1 services.
//! 3. **Kernel-side copy** of (2) in the ITCM load row,
//!    `0x0102_5940..0x0102_628C` — byte-identical, same order, and the
//!    VA mapping obeys the row-delta law
//!    `itcm_va = master_va − 0x5F31_279C` (verified: master
//!    `0x603380DC ↔ 0x01025940`, `0x60338A28 ↔ 0x0102628C`).
//!
//! Consumption law: the kernel-side veneers have **zero BL callers**
//! (fixed 22-bit scanner, `tools/bl_callers.py`). Kernel code reaches
//! them through **pointer tables in RAM**, not direct calls — the same
//! pointer-dispatch pattern as the sdram1 init-table stub (register
//! map §23). Consequence for the #785 gap: the serial-chan
//! registrars (`ChanReg 0x6001E3F4`, `ChanRegExt 0x6001E364`) are
//! **not in the 239-entry kernel import set**, so the kernel never
//! calls them statically; registration arrives via a RAM-resident
//! function pointer that App1 boot code writes. Scanning tool:
//! `tools/thunk_scan.py` (capstone ground truth, self-tested, in
//! `make lint`).

/// App1 → ITCM band bounds (App1-row VAs, 10-byte stride).
pub const APP1_TO_ITCM_LO: u32 = 0x6001_993C;
pub const APP1_TO_ITCM_HI: u32 = 0x6001_A90E;

/// Master kernel → App1 import table (App1-row VAs, 10-byte stride).
pub const MASTER_K2A_LO: u32 = 0x6033_80DC;
pub const MASTER_K2A_HI: u32 = 0x6033_8A28;

/// Kernel-side (ITCM-row) copy of the master table.
pub const ITCM_K2A_LO: u32 = 0x0102_5940;
pub const ITCM_K2A_HI: u32 = 0x0102_628C;

/// VA delta from master-table VA to kernel-side-copy VA
/// (`0x603380DC − 0x01025940`).
pub const K2A_ROW_DELTA: u32 = 0x5F31_279C;

/// Entries in the kernel → App1 table (239; both bands, self-test).
pub const K2A_ENTRIES: usize = (MASTER_K2A_HI - MASTER_K2A_LO) as usize / 10 + 1;

/// Entries in the App1 → ITCM band (406).
pub const APP1_TO_ITCM_ENTRIES: usize =
    (APP1_TO_ITCM_HI - APP1_TO_ITCM_LO) as usize / 10 + 1;

/// Target VA (Thumb bit intact) of a veneer from its two immediates.
pub const fn veneer_target(movw_imm: u32, movt_imm: u32) -> u32 {
    (movt_imm << 16) | movw_imm
}

/// Kernel-side VA of the i-th kernel → App1 veneer (i from the
/// master-table head, stride 10).
pub const fn k2a_itcm_va(index: usize) -> u32 {
    ITCM_K2A_LO + (index as u32) * 10
}

/// Master-table VA of the i-th kernel → App1 veneer.
pub const fn k2a_master_va(index: usize) -> u32 {
    MASTER_K2A_LO + (index as u32) * 10
}

/// Import-table index (both bands are index-aligned, head
/// `0x603380DC` ↔ `0x01025940`) of the `AudioCtl*` (SCB
/// sample-transfer) import block head (ledger #789, register map
/// §27): indices 200..=204 (master `0x603388AC..0x603388D4`,
/// kernel-side veneers `0x01026110..0x01026138`) import
/// `AudioCtlPollStateZeroSvc 0x6001FBA1`, `AudioCtlHwInitCall
/// 0x60020A71`, `AudioCtlStateGet 0x6001F24F`, `AudioCtlCmdPump
/// 0x6001FE19`, `0x6001F9DD` — the kernel's static import face of
/// the core-1 codec consumer chain (#781).
pub const K2A_AUDIOCTL_MASTER_INDEX: usize = 200;

/// The five App1 targets of the block (index order, Thumb bit
/// intact; corpus names of the veneers: index 200 unnamed, 201
/// `WavCtlHandshakeVeneer`, 202 `WavCtlPollVeneer`, 203
/// `WavCtlInitVeneer`, 204 `WavCtlCommandVeneer`). The vendor
/// names the import veneers after the **wave-control** service the
/// kernel imports from App1 — the kernel's static face of the
/// core-1 codec chain (#781/#789).
pub const K2A_AUDIOCTL_TARGETS: [u32; 5] = [
    0x6001_FBA1, // AudioCtlPollStateZeroSvc
    0x6002_0A71, // AudioCtlHwInitCall
    0x6001_F24F, // AudioCtlStateGet
    0x6001_FE19, // AudioCtlCmdPump
    0x6001_F9DD,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_sizes_and_row_delta() {
        assert_eq!(K2A_ENTRIES, 239);
        assert_eq!(APP1_TO_ITCM_ENTRIES, 406);
        // Row-delta law, both ends.
        assert_eq!(MASTER_K2A_LO - K2A_ROW_DELTA, ITCM_K2A_LO);
        assert_eq!(MASTER_K2A_HI - K2A_ROW_DELTA, ITCM_K2A_HI);
        assert_eq!(k2a_itcm_va(0), ITCM_K2A_LO);
        assert_eq!(k2a_master_va(0), MASTER_K2A_LO);
    }

    #[test]
    fn veneer_targets_selftest() {
        // Capstone-verified pairs (tools/thunk_scan.py selftest).
        assert_eq!(veneer_target(0xFCA3, 0x0100), 0x0100_FCA3); // memset (#784)
        assert_eq!(veneer_target(0x3175, 0x0100), 0x0100_3175); // k VectorInstall (#785)
        assert_eq!(veneer_target(0xE851, 0x6001), 0x6001_E851); // App1 VectorInstall
    }

    #[test]
    fn audioctl_import_block_ledger_789() {
        // Block head index 200: master 0x603388AC, kernel-side
        // 0x01026110; AudioCtlCmdPump = index 203: master
        // 0x603388CA, kernel-side 0x0102612E (all four ends verified
        // against the thunk scan; bands are index-aligned).
        assert_eq!(k2a_master_va(K2A_AUDIOCTL_MASTER_INDEX), 0x6033_88AC);
        assert_eq!(k2a_itcm_va(K2A_AUDIOCTL_MASTER_INDEX), 0x0102_6110);
        assert_eq!(k2a_master_va(K2A_AUDIOCTL_MASTER_INDEX + 3), 0x6033_88CA);
        assert_eq!(k2a_itcm_va(K2A_AUDIOCTL_MASTER_INDEX + 3), 0x0102_612E);
        assert_eq!(MASTER_K2A_LO - ITCM_K2A_LO, K2A_ROW_DELTA);
        assert_eq!(MASTER_K2A_HI - ITCM_K2A_HI, K2A_ROW_DELTA);
        // Block targets (index 201/202/203/204 = the WavCtlHandshake/
        // Poll/Init/Command veneers, names from the corpus).
        assert_eq!(
            K2A_AUDIOCTL_TARGETS,
            [0x6001_FBA1, 0x6002_0A71, 0x6001_F24F, 0x6001_FE19, 0x6001_F9DD]
        );
        assert_eq!(veneer_target(0x0A71, 0x6002), K2A_AUDIOCTL_TARGETS[1]);
    }
}
