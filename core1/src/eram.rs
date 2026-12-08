//! Task 4.5 — Core 1 ERAM Hardware Burst Writer & Halfword Reader.
//!
//! Uses BMC ERAM DMA ports:
//! - `0x4110_00E0`: ERAM target address
//! - `0x4110_00F8`: 16-byte / 4-word burst write port
//! - `0x4110_00E8`: halfword readback port

use mc1r1_shared::eram_alloc::ERAM_GUARD_WORDS;
use mc1r1_shared::ipc::dsb;
use mc1r1_shared::mmio;

pub const ERAM_ADDR_REG: usize = 0x4110_00E0;
pub const ERAM_READ_HW_REG: usize = 0x4110_00E8;
pub const ERAM_BURST_WR_REG: usize = 0x4110_00F8;

/// Write `pcm_samples` (16-bit) to ERAM starting at `eram_byte_addr`,
/// flanked by `ERAM_GUARD_WORDS` zeroed words at lead-in and tail.
pub unsafe fn write_sample_with_guards(eram_byte_addr: u32, pcm_samples: &[i16]) {
    mmio::reg_write(ERAM_ADDR_REG, eram_byte_addr);
    for _ in 0..ERAM_GUARD_WORDS {
        mmio::reg_write(ERAM_BURST_WR_REG, 0);
    }
    let mut i = 0usize;
    while i + 1 < pcm_samples.len() {
        let w = (pcm_samples[i] as u16 as u32) | ((pcm_samples[i + 1] as u16 as u32) << 16);
        mmio::reg_write(ERAM_BURST_WR_REG, w);
        i += 2;
    }
    if i < pcm_samples.len() {
        mmio::reg_write(ERAM_BURST_WR_REG, pcm_samples[i] as u16 as u32);
    }
    for _ in 0..ERAM_GUARD_WORDS {
        mmio::reg_write(ERAM_BURST_WR_REG, 0);
    }
    dsb();
}

/// Read `out.len()` 16-bit samples from ERAM via `0x4110_00E8`.
pub unsafe fn read_halfwords(eram_byte_addr: u32, out: &mut [i16]) {
    mmio::reg_write(ERAM_ADDR_REG, eram_byte_addr);
    dsb();
    for dst in out.iter_mut() {
        *dst = (mmio::reg_read(ERAM_READ_HW_REG) & 0xFFFF) as u16 as i16;
    }
}
