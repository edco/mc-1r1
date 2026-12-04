//! Audio HW rings + cfg slots `0xE004_3000` (CH8, register map §14).
//!
//! Ring control block (cross_core §8, ledger #323/#324). Two 64-entry data
//! rings with wrap mask `0x3f`: hw ring at `0xE004_3138`, sample ring at
//! `0xE004_3038`. Verified push/pop rules:
//! - Push (`LaneMsgRouteTry 0x011245D4`): `(head+1)&0x3f == tail` →
//!   drop-cnt++ and fail; else store, head++, push-cnt++, peak = max(occupancy).
//! - Pop (`RxMsgPopOne 0x01124690`): `tail = (tail+1)&0x3f`.
//! - CFG slots `0xE004_3238`: 3 slots, stride `0x10`, busy words
//!   `[0x00]/[0x04]/[0x08]` (0 free, 1 claimed), IRQ-guarded first-zero
//!   claim (`SlotBusyAcquireIrq 0x011247C4`); pair slots
//!   `base + idx*0x90 + 8`, idx < 2 (`PairSlotLookup 0x01124838`).
//!
//! `+0x34` is also the ring-cnt3 leg used by the KernelCtl DMA doorbell loop
//! (`Periph110DmaDoorbellLoop 0x0101185E` with KernelCtl `+0x40`/`+0x50`).

use super::{reg_read, reg_write};

/// Ring control block base.
pub const RINGS: usize = 0xE004_3000;

// ---- Control words (cross_core §8 table) ---------------------------------

/// Heartbeat tick (`SdHeartbeatKick 0x0112474E` increments).
pub const HEARTBEAT: usize = RINGS + 0x04;
/// Sample-ring enable (`SdBootPrepB 0x01124736`: clear head/tail/peak/
/// overflow, set 1).
pub const SAMPLE_ENABLE: usize = RINGS + 0x08;
/// Sample ring head/tail/peak/overflow/issued.
pub const SAMPLE_HEAD: usize = RINGS + 0x0C;
pub const SAMPLE_TAIL: usize = RINGS + 0x10;
pub const SAMPLE_PEAK: usize = RINGS + 0x14;
pub const SAMPLE_OVERFLOW: usize = RINGS + 0x18;
pub const SAMPLE_ISSUED: usize = RINGS + 0x1C;
/// HW-ring enable (`SdBootPrepA 0x01124724`: clear `0x24..0x30`, set).
pub const HW_ENABLE: usize = RINGS + 0x20;
/// HW ring head/tail/max-occ/drop/push.
pub const HW_HEAD: usize = RINGS + 0x24;
pub const HW_TAIL: usize = RINGS + 0x28;
pub const HW_MAX_OCC: usize = RINGS + 0x2C;
pub const HW_DROP: usize = RINGS + 0x30;
pub const HW_PUSH: usize = RINGS + 0x34;

// ---- Data rings -----------------------------------------------------------

/// HW data ring base (64 entries, wrap mask `0x3f`).
pub const HW_RING: usize = 0xE004_3138;
/// Sample data ring base (64 entries, wrap mask `0x3f`).
pub const SAMPLE_RING: usize = 0xE004_3038;
/// Ring capacity and wrap mask (cross_core §8).
pub const RING_ENTRIES: usize = 64;
pub const RING_MASK: u32 = 0x3F;

// ---- CFG slots (cross_core §8) -------------------------------------------

/// CFG slot block base: 3 slots, stride `0x10`, busy words `[0x00]/[0x04]/
/// [0x08]` (0 free, 1 claimed).
pub const CFG_SLOTS: usize = 0xE004_3238;
pub const CFG_SLOT_COUNT: usize = 3;
pub const CFG_SLOT_STRIDE: usize = 0x10;
/// Pair slots: `CFG_SLOTS + idx*0x90 + 8`, idx < 2.
pub const PAIR_SLOT_STRIDE: usize = 0x90;
pub const PAIR_SLOT_OFF: usize = 0x08;
pub const PAIR_SLOT_COUNT: usize = 2;

/// Bump the heartbeat counter (`SdHeartbeatKick 0x0112474E`, cross_core §8).
#[inline]
pub unsafe fn heartbeat_kick() {
    reg_write(HEARTBEAT, reg_read(HEARTBEAT).wrapping_add(1));
}

/// Outcome of a ring push (`LaneMsgRouteTry 0x011245D4`, cross_core §8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushResult {
    /// Stored; head advanced, push counter and peak occupancy updated.
    Stored,
    /// Ring full (`(head+1)&0x3f == tail`); drop counter incremented.
    Dropped,
}

/// Push one entry into the hw ring following the vendor accounting rules
/// (cross_core §8 push law). `word` is the msg word stored in the ring.
#[inline]
pub unsafe fn hw_ring_push(word: u32) -> PushResult {
    let head = reg_read(HW_HEAD);
    let tail = reg_read(HW_TAIL);
    if (head + 1) & RING_MASK == tail {
        reg_write(HW_DROP, reg_read(HW_DROP).wrapping_add(1));
        return PushResult::Dropped;
    }
    reg_write(HW_RING + (head as usize) * 4, word);
    reg_write(HW_HEAD, (head + 1) & RING_MASK);
    reg_write(HW_PUSH, reg_read(HW_PUSH).wrapping_add(1));
    let occ = (head.wrapping_sub(tail)) & RING_MASK;
    if occ > reg_read(HW_MAX_OCC) {
        reg_write(HW_MAX_OCC, occ);
    }
    PushResult::Stored
}

/// Pop one entry from the hw ring (`RxMsgPopOne 0x01124690`, cross_core §8).
/// Returns `None` when the ring is empty; caller-side empty test is
/// `head == tail` (the vendor pop advances tail by one unconditionally —
/// the corpus documents the counter leg, so the guard is `Some` only when
/// an entry exists).
#[inline]
pub unsafe fn hw_ring_pop() -> Option<u32> {
    let head = reg_read(HW_HEAD);
    let tail = reg_read(HW_TAIL);
    if head == tail {
        return None;
    }
    let word = reg_read(HW_RING + (tail as usize) * 4);
    reg_write(HW_TAIL, (tail + 1) & RING_MASK);
    Some(word)
}

/// IRQ-guarded first-zero CFG-slot claim (`SlotBusyAcquireIrq 0x011247C4`,
/// cross_core §8). **Callers must run with IRQs disabled**
/// ([`crate::mmio::nvic::irq_off`]). Returns the claimed slot index.
#[inline]
pub unsafe fn cfg_slot_acquire() -> Option<usize> {
    // Busy words live at block offsets `[0x00]/[0x04]/[0x08]` (cross_core §8:
    // "busy words `[0x00]/[0x04]/[0x08]` (0 free, 1 claimed)").
    for w in 0..CFG_SLOT_COUNT {
        let cell = CFG_SLOTS + w * 4;
        if reg_read(cell) == 0 {
            reg_write(cell, 1);
            return Some(w);
        }
    }
    None
}

/// Pair-slot address (`PairSlotLookup 0x01124838`, cross_core §8).
///
/// # Panics
/// If `idx >= PAIR_SLOT_COUNT`.
#[inline]
pub const fn pair_slot(idx: usize) -> usize {
    assert!(idx < PAIR_SLOT_COUNT);
    CFG_SLOTS + idx * PAIR_SLOT_STRIDE + PAIR_SLOT_OFF
}

// ---- CFG-slot accessor family (ledger #792, register map §29) ----------

/// The App1/idm1 accessor family's pair-slot law (ledger #792):
/// `CfgPairPtrA1 0x60096548` (App1) and its idm1 twin `0x01124794`
/// map `idx < 3` → `CFG_SLOTS + idx*0x90 + 0xC` (out-of-range → 0).
/// This is a SECOND window over the block: the `0x01124838` law
/// above (idx < 2, `+8`) coexists with it.
pub const CFG_PAIR_COUNT_A1: usize = 3;
pub const CFG_PAIR_OFF_A1: usize = 0x0C;

/// `CfgPairPtrA1` law.
///
/// # Panics
/// If `idx >= CFG_PAIR_COUNT_A1`.
#[inline]
pub const fn cfg_pair_a1(idx: usize) -> usize {
    assert!(idx < CFG_PAIR_COUNT_A1);
    CFG_SLOTS + idx * PAIR_SLOT_STRIDE + CFG_PAIR_OFF_A1
}

/// Free-slot scan (`CfgFreeScanA1 0x60096578` App1 = idm1
/// `0x01124770`): first busy word equal to 0 wins in order
/// `0,1,2`; all busy → `-1`.
#[inline]
pub const fn cfg_free_scan(busy: [u32; CFG_SLOT_COUNT]) -> i32 {
    if busy[0] == 0 {
        0
    } else if busy[1] == 0 {
        1
    } else if busy[2] == 0 {
        2
    } else {
        -1
    }
}

/// Busy-word accessors (`CfgBusyReadA1 0x60096564` /
/// `CfgBusyWriteA1 0x600965A0` + idm1 twins `0x011247B6`/
/// `0x011247B4`): in-range (`idx < 3`) reads return `busy[idx]`
/// (out-of-range → 0), writes are in-range gated.
#[inline]
pub unsafe fn cfg_busy_read(idx: usize) -> u32 {
    if idx < CFG_SLOT_COUNT {
        reg_read(CFG_SLOTS + idx * 4)
    } else {
        0
    }
}

/// In-range busy write (see `cfg_busy_read`).
#[inline]
pub unsafe fn cfg_busy_write(idx: usize, val: u32) {
    if idx < CFG_SLOT_COUNT {
        reg_write(CFG_SLOTS + idx * 4, val);
    }
}

// ---- Sample ring (SampleRingPush 0x603367B6 / SampleRingSpace
// ---- 0x60336846, ledger #733) --------------------------------------------

/// Ring occupancy law (`SampleRingReadWords 0x6033681A`): `0` when
/// `head == tail`; wrap distance head−tail (head < tail →
/// `0x40 - tail + head`).
#[inline]
pub const fn ring_occ(head: u32, tail: u32) -> u32 {
    if head == tail {
        0
    } else if head < tail {
        (RING_ENTRIES as u32 - tail) + head
    } else {
        head - tail
    }
}

/// Free-space law (`SampleRingSpace 0x60336846`): `0x40 − occ`.
#[inline]
pub const fn ring_space(head: u32, tail: u32) -> u32 {
    RING_ENTRIES as u32 - ring_occ(head, tail)
}

/// Push one word into the **sample ring** (`SampleRingPush 0x603367B6`,
/// the CH3 record feed): full gate `(head+1)&0x3f == tail` → overflow
/// count++ (`SAMPLE_OVERFLOW`) and `false`; else store at
/// `SAMPLE_RING + head*4`, head advance, issued++ (`SAMPLE_ISSUED`),
/// peak = max(peak, occupancy) (`SAMPLE_PEAK`). The record-path
/// enqueue gate (`KitSampleEnqueue`) is `ring_space > 0x10`.
#[inline]
pub unsafe fn sample_ring_push(word: u32) -> bool {
    let head = reg_read(SAMPLE_HEAD);
    let tail = reg_read(SAMPLE_TAIL);
    let next = (head + 1) & RING_MASK;
    if next == tail {
        reg_write(SAMPLE_OVERFLOW, reg_read(SAMPLE_OVERFLOW).wrapping_add(1));
        return false;
    }
    reg_write(SAMPLE_RING + (head as usize) * 4, word);
    reg_write(SAMPLE_HEAD, next);
    reg_write(SAMPLE_ISSUED, reg_read(SAMPLE_ISSUED).wrapping_add(1));
    let occ = ring_occ(next, tail);
    if occ > reg_read(SAMPLE_PEAK) {
        reg_write(SAMPLE_PEAK, occ);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cfg_accessor_family_ledger_792() {
        // Dual pair-slot window: A1 law idx<3, +0xC; 0x01124838 law
        // idx<2, +8 (the windows overlap at stride 0x90).
        assert_eq!(cfg_pair_a1(0), CFG_SLOTS + 0x0C);
        assert_eq!(cfg_pair_a1(2), CFG_SLOTS + 2 * 0x90 + 0x0C);
        assert_eq!(pair_slot(0), cfg_pair_a1(0) - 4);
        // Free-slot scan order 0,1,2; all busy -> -1.
        assert_eq!(cfg_free_scan([0, 1, 1]), 0);
        assert_eq!(cfg_free_scan([1, 0, 1]), 1);
        assert_eq!(cfg_free_scan([1, 1, 0]), 2);
        assert_eq!(cfg_free_scan([1, 1, 1]), -1);
        // Kernel stat accessors (0x0102412C/32/38 read +0x2C/+0x30/
        // +0x34; the 0x0102415C clear leg zeroes exactly push/max-
        // occ/drop) and the idm1 word-0 writer (0x01124748 writes
        // CH8[0]; 0x0112474E bumps +4, the heartbeat).
        assert_eq!(HW_MAX_OCC - RINGS, 0x2C);
        assert_eq!(HW_DROP - RINGS, 0x30);
        assert_eq!(HW_PUSH - RINGS, 0x34);
        assert_eq!(HEARTBEAT - RINGS, 4);
    }

    #[test]
    fn ring_occ_space_laws() {
        // Empty (head == tail) = 0 occupied, full space.
        assert_eq!(ring_occ(0, 0), 0);
        assert_eq!(ring_occ(7, 7), 0);
        assert_eq!(ring_space(0, 0), 0x40);
        // Forward: head > tail.
        assert_eq!(ring_occ(0x0A, 0x02), 8);
        // Wrap: head < tail.
        assert_eq!(ring_occ(0x02, 0x3E), 4);
        // One slot stays free (push gate): max occupancy 0x3F.
        assert_eq!(ring_occ(0x3F, 0), 0x3F);
        assert_eq!(ring_space(0x3F, 0), 1);
        // KitSampleEnqueue gate sample: space > 0x10 (boundary occ 0x30).
        assert!(ring_space(0x2F, 0) > 0x10); // occ 0x2F -> space 0x11: push
        assert!(!(ring_space(0x30, 0) > 0x10)); // occ 0x30 -> space 0x10: bail
    }
}
