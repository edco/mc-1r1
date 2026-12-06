//! DSP DRAM-IO PROG/PAGE loader `0x4144_0000` (CH7, register map §12).
//!
//! The core0→DSP program/data DMA mailbox, and the loader of the DSP engine
//! program consumed through the doorbell (cross_core §5.5: engine firmware
//! is runtime-downloaded, not a static image in the dump).
//!
//! Census law: **zero static xrefs** to any `0x4144_xxxx` cell — every
//! access is computed through the RAM base tabs, so no per-cell register
//! layout is recoverable from the xref graph. The layout rides the
//! PROG/PAGE writer code paths (`StackWriteDramIOProg 0x0112C7B4`, twin
//! reader `ReadDramIOProg 0x0112C8A2`) — implement at that boundary, not
//! from a claimed register table.
//!
//! Verified writer semantics (cross_core §7, ledger #335/#336):
//! - small writes (`len < 0x40`): 2-word unrolled copy;
//! - large writes: state 2 → spin `(ack word & 4)` → `&= ~4`, state 1;
//!   enqueue via `DspListIdxClear 0x0112C202` / `DspListedMemcpy 0x0112C0E0`;
//! - NOP fill source word `0x10001` (NOP pair `1 | 1<<0x10`), capacity
//!   `0x21`, chunk `0xFFF`, ctl clear `0x7BFFF000`.
//!
//! Ack leg: RAM word `0x2008_5B9C` **bit 4** is the DSP→core0 handshake
//! (cell in [`crate::sram::DSP_ACK_WORD`]).

use crate::ipc::dsb;
use crate::memmap::KERNEL_CTL_BASE;
use crate::sram::DSP_ACK_WORD;
use super::{reg_clear, reg_read, reg_write, SPIN_CAP};

/// Channel base tabs (cross_core §7):
/// `g_adDspDramIo1BaseTab180 = 0x4144_0000 + chan*0x10000`,
/// `g_adDramIo2BaseTab198  = 0x4144_4000 + chan*0x10000`.
pub const DRAM_IO1_BASE: usize = 0x4144_0000;
pub const DRAM_IO2_BASE: usize = 0x4144_4000;
pub const DRAM_IO_CHAN_STRIDE: usize = 0x1_0000;

/// Small-write threshold (`len < 0x40` = 2-word unrolled copy, cross_core §7).
pub const SMALL_WRITE_MAX: usize = 0x40;
/// NOP fill source word: NOP pair `1 | 1<<0x10`.
pub const NOP_FILL_WORD: u32 = 0x1_0001;
/// Fill capacity / chunk size / ctl-clear mask (cross_core §7 constants).
pub const FILL_CAPACITY: usize = 0x21;
pub const CHUNK: usize = 0xFFF;
pub const CTL_CLEAR_MASK: u32 = 0x7BFF_F000;
/// DSP handshake leg: ack word bit 4 (cross_core §7).
pub const ACK_BIT: u32 = 4;

/// DRAM-IO tab-1 channel base for `chan`.
#[inline]
pub const fn dram_io1(chan: usize) -> usize {
    DRAM_IO1_BASE + chan * DRAM_IO_CHAN_STRIDE
}

/// DRAM-IO tab-2 channel base for `chan`.
#[inline]
pub const fn dram_io2(chan: usize) -> usize {
    DRAM_IO2_BASE + chan * DRAM_IO_CHAN_STRIDE
}

/// Is the DSP PROG ack leg raised? (ack word bit 4, cross_core §7).
#[inline]
pub unsafe fn ack_pending() -> bool {
    reg_read(DSP_ACK_WORD) & ACK_BIT != 0
}

/// Spin for the PROG ack (state-2 leg of `StackWriteDramIOProg`, cross_core
/// §7): wait for bit 4, then clear it. Returns `false` on spin timeout.
#[inline]
pub unsafe fn wait_ack() -> bool {
    for _ in 0..SPIN_CAP {
        if ack_pending() {
            reg_clear(DSP_ACK_WORD, ACK_BIT);
            return true;
        }
    }
    false
}

// ---- Mute-counter pair (`SetDramIOMuteCounter 0x0112D56C` / twin reader
// ---- `GetDramIOMuteCounter 0x0112D5F6`, cross_core §7 ledger #727) ----

/// Area-3/4 base tabs (`g_adDspDramIo3BaseTab1B0` /
/// `g_adDspDramIo4BaseTab1C8`, live-db tab read #727):
/// `0x4144_8000 + chan*0x10_0000` / `0x4144_C000 + chan*0x10_0000` —
/// 6 channels with a **1 MiB stride** (unlike the area-1/2 `0x10000`).
pub const DRAM_IO3_BASE: usize = 0x4144_8000;
pub const DRAM_IO4_BASE: usize = 0x4144_C000;
pub const DRAM_IO34_CHAN_STRIDE: usize = 0x10_0000;

/// Mute-counter gates (#727): channel bound `5`, value bound `0xfffff`.
pub const MUTE_CHAN_MAX: u32 = 5;
pub const MUTE_VAL_MAX: u32 = 0x000F_FFFF;

/// Gate check shared by the setter/reader (pure, host-testable):
/// setter needs `(off & 7) == 0 && (off & 8) == 0` (the odd-step warn
/// bails); the reader only needs `(off & 7) == 0`.
#[inline]
pub fn mute_gates(chan: u32, off: u32, val: u32, setter: bool) -> bool {
    chan <= MUTE_CHAN_MAX && off & 7 == 0 && (!setter || (off & 8 == 0 && val <= MUTE_VAL_MAX))
}

/// Mute-counter word lane: `(off & !7) + 4` (#727).
#[inline]
pub const fn mute_lane(off: u32) -> usize {
    ((off & 0xFFFF_FFF8) + 4) as usize
}

/// Set the DRAM-IO mute counter (`SetDramIOMuteCounter 0x0112D56C`, #727):
/// gates → pick area 4 (`DRAM_IO4_BASE`) vs area 3 (`DRAM_IO3_BASE`) tab →
/// **triple volatile store** of `val` at `base + chan*stride + lane` →
/// KernelCtl status read + DSB. Returns `false` (nothing written) when a
/// gate fails — the vendor fires the C++ assert and returns.
///
/// SAFETY: raw MMIO into the BMC DSP window; caller owns channel access.
#[inline]
pub unsafe fn set_mute_counter(chan: u32, off: u32, val: u32, area4: bool) -> bool {
    if !mute_gates(chan, off, val, true) {
        return false;
    }
    let base = if area4 { DRAM_IO4_BASE } else { DRAM_IO3_BASE };
    let cell = base + (chan as usize) * DRAM_IO34_CHAN_STRIDE + mute_lane(off);
    // The vendor pokes the word three times (mmio triple-poke leg).
    for _ in 0..3 {
        reg_write(cell, val);
    }
    let _ = reg_read(KERNEL_CTL_BASE); // status flush
    dsb();
    true
}

/// Read the DRAM-IO mute counter (`GetDramIOMuteCounter 0x0112D5F6`,
/// #727): gates → spin `KernelCtl+0x08` bit31 (DSP busy) → masked
/// read-back `& 0xfffff` from area 2 (`DRAM_IO2_BASE`) vs area 3
/// (`DRAM_IO3_BASE`) tab. Returns `None` on gate failure (vendor assert +
/// 0) or spin timeout.
///
/// SAFETY: raw MMIO into the BMC DSP window.
#[inline]
pub unsafe fn get_mute_counter(chan: u32, off: u32, area2: bool) -> Option<u32> {
    if !mute_gates(chan, off, 0, false) {
        return None;
    }
    // DSP busy spin: KernelCtl + 0x08 bit31 (`DSP_BUSY`, cross_core §5).
    for _ in 0..SPIN_CAP {
        if reg_read(super::kernel_ctl::DSP_BUSY) & 0x8000_0000 == 0 {
            // Area-2 tab has the 0x10000 stride, area-3 tab the 0x100000.
            let (base, stride) = if area2 {
                (DRAM_IO2_BASE, DRAM_IO_CHAN_STRIDE)
            } else {
                (DRAM_IO3_BASE, DRAM_IO34_CHAN_STRIDE)
            };
            let cell = base + (chan as usize) * stride + mute_lane(off);
            return Some(reg_read(cell) & MUTE_VAL_MAX);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setter_gates() {
        // legal: chan 5, 8-aligned, val bound, no odd-step bit.
        assert!(mute_gates(5, 0x10, MUTE_VAL_MAX, true));
        assert!(!mute_gates(6, 0x10, 0, true)); // chan > 5
        assert!(!mute_gates(0, 3, 0, true)); // off & 7
        assert!(!mute_gates(0, 0, MUTE_VAL_MAX + 1, true)); // val bound
        assert!(!mute_gates(0, 8, 0, true)); // odd-step warn bail
    }

    #[test]
    fn reader_gates() {
        // reader needs only chan bound + 8-alignment (no val/odd-step leg).
        assert!(mute_gates(5, 8, u32::MAX, false));
        assert!(!mute_gates(5, 9, 0, false));
        assert!(!mute_gates(6, 0, 0, false));
    }

    #[test]
    fn lane_arithmetic() {
        // (off & ~7) + 4.
        assert_eq!(mute_lane(0), 4);
        assert_eq!(mute_lane(0x10), 0x14);
        assert_eq!(mute_lane(0x13), 0x14); // low bits masked
    }
}
