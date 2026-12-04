//! Stock-compatible boot contract for Core 0 (CH1 publish + CRT0 seeds).
//!
//! Verified sequence sources:
//! - `KernelMainEntry 0x01008F28` publishes `0x60F0_0000 = 0x60F0_0008`
//!   (head self-link) and `0x60F0_0004 = 0x6100_0000` (Core 1 SDRAM base).
//! - `InitIpcKernelPrep 0x01006044` stores the anchor `0x60F0_0008` into the
//!   RAM cell `0x2000_03E0`, clamps it `>= 0x6000_0000` into `0x60F0_0000`,
//!   stores the end `0x6100_0000` into `0x60F0_0004`.
//! - The vendor CRT0 `ScatterLoadAndLaunchKernel 0x6000_0040` seeds the
//!   `g_pC1IPCBase` cell `0x0114_0000` via the paired 0-length DMA lock-word
//!   writes (destination cell receives `*g_dwDmaLockWordA` — a pointer
//!   value), consumed by Core 1 `LibInitRun` at idm1 `0x0110_0496` as the
//!   AC5 **heap base** (`HeapAreaInit(cell .. 0x0114_2000)`, plate #278).
//!   **Probe item (PLAN §5.9 #7):** the value-seed law is CRT0-derived;
//!   heap base `0` looks anomalous, so the stock consumer may expect a
//!   pointer (self-link `0x0114_0000`). Invisible to the Rust Core 1 (no
//!   AC5 heap); matters only for Rust-Core0-against-stock-Core1.
//!   The same CRT0 zero-initializes the shared-SRAM BSS span
//!   `0x2000_0D3C .. +0x18EB8` (scatter entry 11).
//! - Wave RAM zeroing (PLAN §3.6 item 4): window base `0x6180_0000`,
//!   length `0x0080_0000` = SDRAM top `0x6200_0000` (32 MiB) − base, and
//!   corroborated by the sdram1-side `SdramWipeSweep 0x6100_C678` sweep of
//!   `0x100000` 8-byte writes ending at the wave boundary.
//!   **Probe item:** exact vendor App0_UPD extent (`6002_BF4C` writer).

use crate::memmap::{CORE1_SDRAM_BASE, IPC_CORE1_ANCHOR_PTR, IPC_CORE1_MBOX_ANCHOR, IPC_CORE1_MBOX_HDR, IPC_CORE1_MBOX_TAIL, SDRAM_BASE};
use crate::mmio::{reg_read, reg_write};

/// Core 1 IPC base cell (`g_pC1IPCBase`, idm1 `0x01100496` consumer).
pub const C1_IPC_BASE_CELL: usize = 0x0114_0000;
/// Shared-SRAM BSS zero-init span (vendor CRT0 scatter entry 11).
pub const SHARED_SRAM_BSS: usize = 0x2000_0D3C;
pub const SHARED_SRAM_BSS_LEN: usize = 0x18EB_8;
/// Wave RAM window base (PLAN §3.6 item 4; SDRAM top per memmap).
pub const WAVE_RAM_BASE: usize = 0x6180_0000;
/// Wave RAM length: `0x6200_0000` (32 MiB SDRAM top) − `0x6180_0000` = 8 MiB.
pub const WAVE_RAM_LEN: usize = 0x0080_0000;

/// Publish the CH1 anchor words (KernelMainEntry + InitIpcKernelPrep legs).
/// Call before releasing Core 1.
///
/// # Safety
/// Boot-time exclusive access to the IPC window.
pub unsafe fn publish_anchors() {
    reg_write(IPC_CORE1_MBOX_HDR, IPC_CORE1_MBOX_ANCHOR as u32);
    reg_write(IPC_CORE1_MBOX_TAIL, CORE1_SDRAM_BASE as u32);
    reg_write(IPC_CORE1_ANCHOR_PTR, IPC_CORE1_MBOX_ANCHOR as u32);
    // InitIpcKernelPrep clamp leg: anchor < 0x6000_0000 ⇒ base 0x6000_0000.
    let anchored = reg_read(IPC_CORE1_ANCHOR_PTR);
    reg_write(
        IPC_CORE1_MBOX_HDR,
        anchored.max(SDRAM_BASE as u32),
    );
    reg_write(IPC_CORE1_MBOX_TAIL, CORE1_SDRAM_BASE as u32);
    crate::ipc::dmb();
}

/// Seed `g_pC1IPCBase` (`0x0114_0000`) with its **own address** — the AC5
/// heap base consumed by Core 1 `LibInitRun` (`HeapAreaInit(base ..
/// 0x0114_2000)`, plate #278); a heap starting at the cell itself is the
/// only sane reading of the CRT0 lock-word copy (`*g_dwDmaLockWordA` carries
/// a pointer, not zero). Value law = PLAN §5.9 probe item #7. Must run
/// before Core 1 release.
///
/// # Safety
/// Boot-time exclusive access to the Core 1 IPC SRAM (Core 1 in reset).
pub unsafe fn seed_core1_ipc_base() {
    reg_write(C1_IPC_BASE_CELL, C1_IPC_BASE_CELL as u32);
    crate::ipc::dsb();
}

/// Zero the shared-SRAM BSS span (vendor CRT0 scatter entry 11).
///
/// # Safety
/// Boot-time: no other master owns `0x2000_0D3C..+0x18EB8` yet.
pub unsafe fn zero_shared_sram_bss() {
    let mut p = SHARED_SRAM_BSS as *mut u32;
    let end = p.wrapping_add(SHARED_SRAM_BSS_LEN / 4);
    while p < end {
        core::ptr::write_volatile(p, 0);
        p = p.wrapping_add(1);
    }
}

/// Zero the wave RAM window (PLAN §3.6 item 4 boot contract).
///
/// # Safety
/// Boot-time: Core 1 engine not started; wave RAM ownership is Core 0's at
/// this point (size documented at module header, probe item noted).
pub unsafe fn zero_wave_ram() {
    let mut p = WAVE_RAM_BASE as *mut u32;
    let end = p.wrapping_add(WAVE_RAM_LEN / 4);
    while p < end {
        core::ptr::write_volatile(p, 0);
        p = p.wrapping_add(1);
    }
}
