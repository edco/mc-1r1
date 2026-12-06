//! Minimal Inter-Core "Hello World" IPC Channel.
//!
//! Uses a dedicated shared-memory slot in the Inter-Core IPC Mailbox SRAM
//! (`0x0114_0000`), which is accessible over the AXI bus matrix by both Core 0
//! and Core 1.
//!
//! NOTE: This initial bring-up channel does NOT yet replicate the stock
//! firmware's full `0x0114_0000` / `0x60F0_0000` / `0x4110_0000` ring protocol.
//! See `mc-1r1/PLAN.md` for the migration path to full stock compatibility.

use core::arch::asm;
use core::sync::atomic::{AtomicU32, Ordering};

/// Offset within `IPC_MBOX_BASE` (`0x0114_0000`) used for the bring-up mailbox.
/// Placed at +0x0800 to avoid colliding with early stock header words at +0x0000.
pub const HELLO_MBOX_ADDR: usize = crate::memmap::IPC_MBOX_BASE + 0x0800;

pub const HELLO_MAGIC: u32 = 0x4D43_3152; // "MC1R"
pub const MAX_MSG_LEN: usize = 64;

#[repr(C)]
pub struct HelloMailbox {
    /// Magic value written by Core 0 on init (`HELLO_MAGIC`).
    pub magic: AtomicU32,
    /// Sequence counter incremented by Core 1 each time a new message is posted.
    pub c1_to_c0_seq: AtomicU32,
    /// Sequence counter acknowledged by Core 0 after reading.
    pub c0_ack_seq: AtomicU32,
    /// Length of the UTF-8/ASCII message in `msg`.
    pub msg_len: AtomicU32,
    /// Fixed-size message buffer.
    pub msg: [u8; MAX_MSG_LEN],
}

impl HelloMailbox {
    /// Returns a reference to the shared mailbox in IPC SRAM.
    ///
    /// # Safety
    /// Caller must ensure both cores agree on `HELLO_MBOX_ADDR` and no other
    /// subsystem is concurrently using `0x0114_0800..0x0114_0850`.
    #[inline]
    pub unsafe fn get() -> &'static mut Self {
        &mut *(HELLO_MBOX_ADDR as *mut Self)
    }

    /// Core 0: Initialize the bring-up mailbox before releasing Core 1.
    pub fn init_core0(&mut self) {
        self.c1_to_c0_seq.store(0, Ordering::Relaxed);
        self.c0_ack_seq.store(0, Ordering::Relaxed);
        self.msg_len.store(0, Ordering::Relaxed);
        for b in self.msg.iter_mut() {
            *b = 0;
        }
        dmb();
        self.magic.store(HELLO_MAGIC, Ordering::Release);
        dsb();
    }

    /// Core 1: Post a message to Core 0 and signal with `SEV`.
    pub fn post_from_core1(&mut self, text: &[u8]) {
        let len = text.len().min(MAX_MSG_LEN);
        for (i, b) in text[..len].iter().enumerate() {
            // Volatile write to shared AXI SRAM.
            unsafe { core::ptr::write_volatile(&mut self.msg[i], *b) };
        }
        self.msg_len.store(len as u32, Ordering::Release);
        dmb();
        let next = self.c1_to_c0_seq.load(Ordering::Relaxed).wrapping_add(1);
        self.c1_to_c0_seq.store(next, Ordering::Release);
        dsb();
        sev();
    }

    /// Core 0: Poll for a new message from Core 1.
    /// Returns `Some(len)` if a new message was copied into `out`.
    pub fn poll_core0(&mut self, out: &mut [u8; MAX_MSG_LEN]) -> Option<usize> {
        if self.magic.load(Ordering::Acquire) != HELLO_MAGIC {
            return None;
        }
        let seq = self.c1_to_c0_seq.load(Ordering::Acquire);
        let ack = self.c0_ack_seq.load(Ordering::Relaxed);
        if seq == ack {
            return None;
        }
        dmb();
        let len = (self.msg_len.load(Ordering::Acquire) as usize).min(MAX_MSG_LEN);
        for i in 0..len {
            out[i] = unsafe { core::ptr::read_volatile(&self.msg[i]) };
        }
        self.c0_ack_seq.store(seq, Ordering::Release);
        Some(len)
    }
}

// ---------------------------------------------------------------------------
// Stock IPC queue transport (Phase 2, ledger #861)
//
// The stock core0<->core1 record-queue window law (register map §5,
// window law #784): a window is 2 slots of 0x90 B; slot 0's first two
// words are the QUEUE WORDS = the slot arm flags. Producer
// (`IpcSendPacket 0x60074524`): `queue_state(flags)` picks the free slot,
// stamps 12 consecutive record words at `slot_record` (4 head + 8
// payload words, the debug-dumper span), then arms the flag. The
// consumer leg (core-box walker mirror): armed flag → copy the record →
// disarm (`IpcSlotFlagSet 0x6003CB14(base, slot, 0)`).
//
// Rust<->Rust pairing uses window A (`ipc_queue::IPC_QUEUE`, zero-filled
// 2 x 0x128 B by the DSP loader #783); wake is polled (the Rust core-1
// heartbeat loop, 1 ms tick) — the stir/semaphore wake legs ride the
// Phase 5 IRQ layer. Since #861 the panel census S word rides THIS path
// (Core 1 stamp counter + continuity marker); `HelloMailbox` keeps the
// bring-up greeting.
// ---------------------------------------------------------------------------

/// Stock queue transport over one window (`ipc_queue::IPC_QUEUE`).
pub struct StockQ {
    /// Window base (A-law call sites use `ipc_queue::IPC_QUEUE`).
    pub base: usize,
}

impl StockQ {
    /// Window A (the core0-side queue window, pool literal `g_dwIpcQueueReg`).
    #[inline(always)]
    pub const fn window_a() -> Self {
        Self {
            base: crate::mmio::ipc_queue::IPC_QUEUE,
        }
    }

    /// Queue state (`IpcQueueState 0x6003CAFC`): `0` = not registered,
    /// `1` = free slot index, `-1` = both slots armed (full).
    #[inline]
    pub unsafe fn state(&self) -> i32 {
        use crate::mmio::ipc_queue::queue_state;
        queue_state(
            crate::mmio::reg_read(self.base),
            crate::mmio::reg_read(self.base + 4),
        )
    }

    /// Producer leg (`IpcSendPacket` law): stamp the 12-word record
    /// `stamp_batch(counter)` at the free slot's record span, DMB, then
    /// arm the slot flag LAST (release ordering). `None` = full.
    #[inline]
    pub unsafe fn post(&self, counter: u32) -> Option<u32> {
        self.post_batch(&crate::mmio::ipc_queue::stamp_batch(counter))
    }

    /// Producer leg with an arbitrary 12-word record (control-plane
    /// messages ride the same window law: 12 consecutive record words,
    /// arm-flag-last with DMB release). `None` = full.
    #[inline]
    pub unsafe fn post_batch(&self, rec: &[u32; 12]) -> Option<u32> {
        use crate::mmio::ipc_queue::{slot_record, SLOT_COUNT};
        let slot = match self.state() {
            s if (0..SLOT_COUNT as i32).contains(&s) => s as usize,
            _ => return None,
        };
        let rec_addr = slot_record(self.base, slot)?;
        for (i, w) in rec.iter().enumerate() {
            crate::mmio::reg_write(rec_addr + i * 4, *w);
        }
        dmb();
        crate::mmio::reg_write(self.base + slot * 4, 1);
        dmb();
        Some(slot as u32)
    }

    /// Consumer leg: scan armed slots, copy the record out, disarm
    /// (`IpcSlotFlagSet` val 0). `Some(counter)` = record word[0].
    #[inline]
    pub unsafe fn recv(&self, out: &mut [u32; 12]) -> Option<u32> {
        use crate::mmio::ipc_queue::{slot_record, STAMP_BATCH};
        for slot in 0..crate::mmio::ipc_queue::SLOT_COUNT {
            let flag = self.base + slot * 4;
            if crate::mmio::reg_read(flag) == 0 {
                continue;
            }
            let rec = slot_record(self.base, slot)?;
            dmb();
            for i in 0..STAMP_BATCH {
                out[i] = crate::mmio::reg_read(rec + i * 4);
            }
            crate::mmio::reg_write(flag, 0);
            dmb();
            return Some(out[0]);
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Control-plane records (hands-free Core 1 deploy, ledger #862)
//
// `c1flash`: Core 0 stages the C1A payload prefix from the card into
// SDRAM staging, posts a C1RELOC record over the queue, and Core 1
// (consumer leg in its heartbeat loop) copies its own images into
// place and jumps the new vectors — the #852 self-reload law applied
// per-core. Record layouts (12 words, word 0 = the tag):
//   C1RELOC: [tag, stage_base, idm_off, idm_len, sd_off, sd_len, 0..]
//   C1ACK:   [tag, 0..] (Core 1's last act before relocating)
// The census task routes tagged records (they are NOT stamps: they
// open a fresh continuity stream instead of gap-marking `E`).
// ---------------------------------------------------------------------------

/// Core 0 -> Core 1: relocate-and-reboot record (see layout above).
pub const C1RELOC_MAGIC: u32 = 0x4331_524C; // "C1RL"
/// Core 1 -> Core 0: relocation acknowledged, jumping.
pub const C1ACK_MAGIC: u32 = 0x4331_414B; // "C1AK"

// ARM core intrinsics, with host no-op fallbacks so the crate is
// host-compilable for the pure-logic unit tests (PLAN §8 law 7(c)).

#[inline(always)]
pub fn dmb() {
    #[cfg(target_arch = "arm")]
    unsafe { asm!("dmb sy", options(nostack, preserves_flags)) };
}

#[inline(always)]
pub fn dsb() {
    #[cfg(target_arch = "arm")]
    unsafe { asm!("dsb sy", options(nostack, preserves_flags)) };
}

#[inline(always)]
pub fn sev() {
    #[cfg(target_arch = "arm")]
    unsafe { asm!("sev", options(nostack, preserves_flags)) };
}

#[inline(always)]
pub fn wfi() {
    #[cfg(target_arch = "arm")]
    unsafe { asm!("wfi", options(nostack, preserves_flags)) };
}

#[inline(always)]
pub fn wfe() {
    #[cfg(target_arch = "arm")]
    unsafe { asm!("wfe", options(nostack, preserves_flags)) };
}

#[cfg(test)]
mod stockq_tests {
    use super::*;
    use crate::mmio::ipc_queue::{stamp_batch, WINDOW_STRIDE};

    #[test]
    fn stockq_window_law_ledger_861() {
        // Stack-backed window: the transport only ever touches `base`,
        // so a local array exercises the full law on the host.
        let mut win = [0u32; WINDOW_STRIDE / 4];
        let q = StockQ {
            base: core::ptr::addr_of_mut!(win) as usize,
        };
        // Fresh (loader-zeroed) window: state 0, post arms slot 0 with
        // the 12-word stamp batch at the slot-0 record span (+0x08).
        assert_eq!(unsafe { q.state() }, 0);
        assert_eq!(unsafe { q.post(0x100) }, Some(0));
        assert_eq!(unsafe { q.state() }, 1);
        let b0 = stamp_batch(0x100);
        for (i, w) in b0.iter().enumerate() {
            assert_eq!(unsafe { crate::mmio::reg_read(q.base + 0x08 + i * 4) }, *w);
        }
        // Second post arms slot 1 (record span +0x98); third: full.
        assert_eq!(unsafe { q.post(0x200) }, Some(1));
        assert_eq!(unsafe { q.state() }, -1);
        assert_eq!(unsafe { q.post(0x300) }, None);
        // Consumer drains slot order, copies the record, disarms last.
        let mut rec = [0u32; 12];
        assert_eq!(unsafe { q.recv(&mut rec) }, Some(0x100));
        assert_eq!(rec, b0);
        // Vendor queue_state quirk: word 0 == 0 short-circuits to 0.
        assert_eq!(unsafe { q.state() }, 0);
        assert_eq!(unsafe { q.recv(&mut rec) }, Some(0x200));
        assert_eq!(rec, stamp_batch(0x200));
        assert_eq!(unsafe { q.recv(&mut rec) }, None);
        assert_eq!(win[0], 0);
        assert_eq!(win[1], 0);
    }

    #[test]
    fn stockq_control_record_ledger_862() {
        // Control-plane records ride the same producer law (arbitrary
        // 12 words, arm-flag-last) and arrive intact.
        let mut win = [0u32; WINDOW_STRIDE / 4];
        let q = StockQ {
            base: core::ptr::addr_of_mut!(win) as usize,
        };
        let rec = [
            C1RELOC_MAGIC,
            0x6010_0000,
            0x0020,
            0x0004_0000,
            0x0004_0020,
            0x0000_04F4,
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        assert_eq!(unsafe { q.post_batch(&rec) }, Some(0));
        let mut out = [0u32; 12];
        assert_eq!(unsafe { q.recv(&mut out) }, Some(C1RELOC_MAGIC));
        assert_eq!(out, rec);
        assert_eq!(unsafe { q.recv(&mut out) }, None);
    }
}
