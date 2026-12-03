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
//! Ack leg: RAM word `0x2009_B9C` **bit 4** is the DSP→core0 handshake
//! (cell in [`crate::sram::DSP_ACK_WORD`]).

use crate::sram::DSP_ACK_WORD;
use super::{reg_clear, reg_read, SPIN_CAP};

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
