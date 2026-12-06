//! Read-only QSPI0 (`0x4000_4000`, bit-band `0x4208_0000`) Asset Reader for `RPG69_C0C`.
//!
//! Hardware-verified identical IP block to QSPI1 (`0x4003_2000` in `loader.rs`),
//! already initialized by `App0` (`0x4000_4000 = 0x11`, timing `0x007F_0500`).
//!
//! **SAFETY / MINEFIELD GUARD:**
//! - QSPI0 hosts `App0` (`0x0000_0000..0x000B_FFFF`) and `App1_Main` + `mc-101-boot`
//!   (`0x000C_0000..0x00FF_FFFF`).
//! - This driver implements **ZERO** write or erase opcodes and rejects any read
//!   below [`C0C_FLASH_BASE`] (`0x0100_0000`).
//! - Because `0x0100_0000..0x01FF_FFFF` exceeds the 24-bit (16 MiB) address space,
//!   reads use standard 4-Byte Fast Read (`0x0C` + 4-byte BE address + 1 dummy byte).

#![allow(dead_code)]

use mc1r1_shared::ipc::dsb;

/// QSPI0 controller register base (`0x4000_4000`).
pub const QSPI0_BASE: usize = 0x4000_4000;
/// Bit-band alias base of `0x4000_4000` (`0x4200_0000 + 0x4000 * 32`).
const QSPI0_BB: usize = 0x4208_0000;
const QSPI0_TX_FIFO: usize = QSPI0_BASE + 0x50;
const QSPI0_RX_FIFO: usize = QSPI0_BASE + 0x90;
const QSPI0_FIFO_STAT: usize = QSPI0_BASE + 0x40;

/// Start of read-only `RPG69_C0C` factory content partition on Chip 0 (32 MiB NOR).
pub const C0C_FLASH_BASE: u32 = 0x0100_0000;
/// End of Chip 0 NOR flash (32 MiB).
pub const QSPI0_FLASH_END: u32 = 0x0200_0000;

const CHUNK_SIZE: usize = 256;

#[inline(always)]
unsafe fn rd32(addr: usize) -> u32 {
    core::ptr::read_volatile(addr as *const u32)
}

#[inline(always)]
unsafe fn wr32(addr: usize, val: u32) {
    core::ptr::write_volatile(addr as *mut u32, val);
}

#[inline(always)]
unsafe fn rd8(addr: usize) -> u8 {
    core::ptr::read_volatile(addr as *const u8)
}

#[inline(always)]
unsafe fn wr8(addr: usize, val: u8) {
    core::ptr::write_volatile(addr as *mut u8, val);
}

/// Owned read-only handle to Chip 0 QSPI NOR flash (`0x4000_4000`).
pub struct Qspi0 {
    _private: (),
}

impl Qspi0 {
    pub(crate) const fn new() -> Self {
        Self { _private: () }
    }

    /// Read `dst.len()` bytes from the read-only `RPG69_C0C` region (`>= 0x0100_0000`).
    /// Returns `Err(())` if `flash_addr < 0x0100_0000` or the read overflows 32 MiB.
    pub fn read_c0c(&mut self, flash_addr: u32, dst: &mut [u8]) -> Result<(), ()> {
        let end = flash_addr
            .checked_add(dst.len() as u32)
            .ok_or(())?;
        if flash_addr < C0C_FLASH_BASE || end > QSPI0_FLASH_END {
            return Err(());
        }
        let mut done = 0usize;
        while done < dst.len() {
            let chunk = (dst.len() - done).min(CHUNK_SIZE);
            // SAFETY: Exclusive QSPI0 ownership + range strictly inside >= 0x0100_0000.
            unsafe { qspi0_read_pio_4b(flash_addr + done as u32, &mut dst[done..done + chunk]) };
            done += chunk;
        }
        Ok(())
    }
}

/// Pure PIO 4-Byte Fast Read (`0x0C` + 4-byte BE address + 1 dummy byte = 6 header bytes).
unsafe fn qspi0_read_pio_4b(addr: u32, dst: &mut [u8]) {
    let len = dst.len();
    if len == 0 {
        return;
    }

    // 1. Reset TX/RX FIFOs, single-line PIO mode, disable DMA.
    wr32(QSPI0_BB + 0x9B0, 1);
    wr32(QSPI0_BB + 0x9AC, 1);
    wr8(QSPI0_BASE + 0x3A, rd8(QSPI0_BASE + 0x3A) & !3);
    wr32(QSPI0_BASE + 0x4C, rd32(QSPI0_BASE + 0x4C) & !0x300);
    wr8(QSPI0_BASE + 0x3B, 0); // PIO mode
    wr32(QSPI0_BB + 0x684, 1); // RX enable

    // 2. Program total byte count (6 header bytes for 0x0C 4-Byte Fast Read + len) and assert CS.
    let total = (6 + len) as u16;
    core::ptr::write_volatile((QSPI0_BASE + 0x3C) as *mut u16, total);
    wr32(QSPI0_BB + 0x518, 1);
    wr8(QSPI0_BASE + 0x38, 1); // Assert CS

    // 3. Push 0x0C + 32-bit MSB-first address + 1 dummy byte (6 bytes), then kick shift engine.
    wr32(QSPI0_BB + 0x9A8, 0);
    wr8(QSPI0_TX_FIFO, 0x0C);
    wr8(QSPI0_TX_FIFO, ((addr >> 24) & 0xFF) as u8);
    wr8(QSPI0_TX_FIFO, ((addr >> 16) & 0xFF) as u8);
    wr8(QSPI0_TX_FIFO, ((addr >> 8) & 0xFF) as u8);
    wr8(QSPI0_TX_FIFO, (addr & 0xFF) as u8);
    wr8(QSPI0_TX_FIFO, 0x00); // dummy byte
    wr32(QSPI0_BB + 0x9A8, 1);
    wr8(QSPI0_TX_FIFO, 0x00); // kick 1st data byte

    // Discard 6 header echo bytes from RX FIFO.
    while ((rd32(QSPI0_FIFO_STAT) >> 8) & 0xFF) < 6 {
        core::hint::spin_loop();
    }
    for _ in 0..6 {
        let _ = rd8(QSPI0_RX_FIFO);
    }

    // 4. Clock out and read `len` data bytes.
    let mut tx_sent = 1usize;
    let mut rx_got = 0usize;
    while rx_got < len {
        let stat = rd32(QSPI0_FIFO_STAT);
        let tx_cnt = (stat >> 16) & 0xFF;
        let rx_cnt = (stat >> 8) & 0xFF;
        if tx_sent < len && tx_cnt < 16 {
            wr8(QSPI0_TX_FIFO, 0x00);
            tx_sent += 1;
        }
        if rx_cnt > 0 {
            dst[rx_got] = rd8(QSPI0_RX_FIFO);
            rx_got += 1;
        }
    }

    wr8(QSPI0_BASE + 0x38, 0); // Deassert CS
    dsb();
}
