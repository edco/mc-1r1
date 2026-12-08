//! Task 4.6 — Core 1 IDM/EDM DMA Port Driver (`0x4110_0040`/`0x4110_0050`, `0x4115_8008`/`0x4115_8018`).

use mc1r1_shared::ipc::dsb;
use mc1r1_shared::mmio;

pub const IDM_ADDR_REG: usize = 0x4110_0040;
pub const EDM_ADDR_REG: usize = 0x4110_0050;
pub const IDM_DATA_PORT: usize = 0x4115_8008;
pub const EDM_DATA_PORT: usize = 0x4115_8018;

pub unsafe fn write_idm_block(offset: u32, words: &[u32]) {
    mmio::reg_write(IDM_ADDR_REG, offset);
    for &w in words {
        mmio::reg_write(IDM_DATA_PORT, w);
    }
    dsb();
}

pub unsafe fn write_edm_block(offset: u32, words: &[u32]) {
    mmio::reg_write(EDM_ADDR_REG, offset);
    for &w in words {
        mmio::reg_write(EDM_DATA_PORT, w);
    }
    dsb();
}
