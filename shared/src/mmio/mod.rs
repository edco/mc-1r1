//! Per-window MMIO register drivers — one module per hardware window.
//!
//! Source of truth: `docs/mmio_register_map.md` (band #719, per-cell xref
//! census + live probes) and `docs/cross_core_protocol.md` (#713/#716,
//! protocol bodies). Every cell constant carries its register-map section and
//! the verified accessor function address; nothing is asserted beyond what
//! the census documents (unexercised interiors are not claimed, §6/§17 law).
//!
//! Conventions (register-map header): all cells are 32-bit LE registers.
//! Vendor-side law kept faithful: producers gate on the documented busy
//! bits, spin loops are bounded by [`SPIN_CAP`] (the `DspCmdDrainDispatch`
//! 0x01121744 op-4/6 spin cap of 1,000,000 iterations, cross_core §5.4).

pub mod audio_rings;
pub mod audio_router;
pub mod c1_loader;
pub mod cipher;
pub mod doorbell;
pub mod dram_io;
pub mod dsp_channels;
pub mod dsp_drv;
pub mod dsp_lanes;
pub mod ipc_lanes;
pub mod ipc_queue;
pub mod kernel_ctl;
pub mod import_veneer;
pub mod midi_rings;
pub mod nvic;
pub mod qspi0;
pub mod serial_chan;
pub mod sysctrl;
pub mod system_info;

/// Bounded-spin cap shared by every spin leg in this layer.
/// Verified: `DspCmdDrainDispatch 0x01121744` caps op-4/op-6 doorbell spins
/// at 1,000,000 iterations (cross_core_protocol §5.4 drain-loop rules).
pub const SPIN_CAP: u32 = 1_000_000;

/// Volatile 32-bit LE register read (register-map conventions header).
#[inline(always)]
pub unsafe fn reg_read(addr: usize) -> u32 {
    core::ptr::read_volatile(addr as *const u32)
}

/// Volatile 32-bit LE register write (register-map conventions header).
#[inline(always)]
pub unsafe fn reg_write(addr: usize, val: u32) {
    core::ptr::write_volatile(addr as *mut u32, val)
}

/// Volatile 16-bit LE read (kernel `MsgQueueCtl` short fields, §10).
#[inline(always)]
pub unsafe fn reg_read_u16(addr: usize) -> u16 {
    core::ptr::read_volatile(addr as *const u16)
}

/// Volatile 16-bit LE write.
#[inline(always)]
pub unsafe fn reg_write_u16(addr: usize, val: u16) {
    core::ptr::write_volatile(addr as *mut u16, val)
}

/// Volatile 8-bit read.
#[inline(always)]
pub unsafe fn reg_read_u8(addr: usize) -> u8 {
    core::ptr::read_volatile(addr as *const u8)
}

/// Volatile 8-bit write.
#[inline(always)]
pub unsafe fn reg_write_u8(addr: usize, val: u8) {
    core::ptr::write_volatile(addr as *mut u8, val)
}

/// Read-modify-write: set `mask` bits.
#[inline(always)]
pub unsafe fn reg_set(addr: usize, mask: u32) {
    reg_write(addr, reg_read(addr) | mask);
}

/// Read-modify-write: clear `mask` bits.
#[inline(always)]
pub unsafe fn reg_clear(addr: usize, mask: u32) {
    reg_write(addr, reg_read(addr) & !mask);
}

/// Bounded spin until bit31 of the cell at `addr` reads clear.
/// Returns `true` on success, `false` after [`SPIN_CAP`] iterations.
#[inline]
pub unsafe fn spin_bit31_clear(addr: usize) -> bool {
    for _ in 0..SPIN_CAP {
        if reg_read(addr) & 0x8000_0000 == 0 {
            return true;
        }
    }
    false
}

/// Bounded spin until `f()` returns `true` (the vendor unbounded
/// spin/yield loops, e.g. `KitSampleEnqueue` retry). Returns `false`
/// after [`SPIN_CAP`] iterations.
#[inline]
pub unsafe fn spin_until<F: FnMut() -> bool>(mut f: F) -> bool {
    for _ in 0..SPIN_CAP {
        if f() {
            return true;
        }
    }
    false
}
