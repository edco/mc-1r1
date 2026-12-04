//! Pure inter-core protocol arithmetic — zero MMIO, zero asm, fully
//! host-testable (PLAN §8 law 7(c): codecs/state machines here, volatile
//! I/O in the `mmio/` leaves).
//!
//! Every rule is byte-verified law from the corpus; the citations ride the
//! items. This module is the single source of truth for the encodings the
//! `mmio/doorbell` leaf layer executes.

// ---- CH5 cmd-ring word encodings (DspCmdRingPush 0x011214C8, #318) --------

/// Ring capacity / index mask (2048 entries).
pub const RING_MASK: u32 = 0x7FF;

/// Encode a ring cmd word: `op | sub << 8 | slot << 0x10`
/// (`DspCmdRingPush 0x011214C8` parameter law).
#[inline]
pub const fn ring_cmd(op: u8, sub: u8, slot: u16) -> u32 {
    (op as u32) | ((sub as u32) << 8) | ((slot as u32) << 0x10)
}

/// Decode a ring cmd word into `(op, sub, slot)`
/// (`DspCmdDrainDispatch 0x01121744`: `op = cmd & 0xff`,
/// `sub = (cmd & 0xffff) >> 8`, `slot = cmd >> 0x10`).
#[inline]
pub const fn ring_cmd_decode(cmd: u32) -> (u8, u8, u16) {
    ((cmd & 0xFF) as u8, ((cmd >> 8) & 0xFF) as u8, (cmd >> 0x10) as u16)
}

/// Encode a doorbell-cell cmd word: `(op << 0x18) | idx` (register map §8,
/// cross_core §5.2 — the word written to `0x4110_2320`, distinct from the
/// ring encoding above; the consumer re-encodes).
#[inline]
pub const fn doorbell_word(op: u8, idx: u16) -> u32 {
    ((op as u32) << 0x18) | idx as u32
}

// ---- CH5 SPSC ring indices (DspCmdRingPush / DspCmdDrainDispatch) ---------

/// Producer/consumer index state of the 2048-entry cmd ring (head at
/// `0x2008_206C`, tail at `0x2008_2070`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingIdx {
    pub head: u32,
    pub tail: u32,
}

impl RingIdx {
    /// Producer full gate: `(head + 1) & 0x7ff == tail` (push drop leg).
    #[inline]
    pub const fn full(self) -> bool {
        (self.head + 1) & RING_MASK == self.tail
    }

    /// Consumer empty gate: `head == tail` (the vendor emptiness law —
    /// the count cell `0x2008_2074` is bookkeeping, not the gate).
    #[inline]
    pub const fn empty(self) -> bool {
        self.head == self.tail
    }

    /// Producer advance after a stored pair.
    #[inline]
    pub const fn pushed(self) -> RingIdx {
        RingIdx { head: (self.head + 1) & RING_MASK, tail: self.tail }
    }

    /// Consumer advance (`tail = (tail+1) & 0x7ff`, drain advance leg).
    #[inline]
    pub const fn popped(self) -> RingIdx {
        RingIdx { head: self.head, tail: (self.tail + 1) & RING_MASK }
    }
}

// ---- CH5 slot-record bit fields (cross_core §5.3, QueueSlot* #311/#312) ---

/// Slot status busy mask: `slot[7] & 0xF000_0000 != 0` = slot busy.
pub const STATUS_BUSY_MASK: u32 = 0xF000_0000;

/// Is a status word busy?
#[inline]
pub const fn slot_busy(status7: u32) -> bool {
    status7 & STATUS_BUSY_MASK != 0
}

/// Arm nibble of `slot[6]`: `word >> 0x1e` (2 = armed-idle, 3 = timed).
#[inline]
pub const fn slot_arm(arm6: u32) -> u32 {
    arm6 >> 0x1e
}

/// Post stamp word: `((status_byte | 4) << 0x1c)` (QueueSlotPostA/C stamp
/// leg, status byte = `g_bMbox2Cur2008203c`; C's u32 truncation ⇒
/// `wrapping_shl`).
#[inline]
pub const fn stamp_word(status_byte: u32) -> u32 {
    (status_byte | 4).wrapping_shl(0x1c)
}

// ---- CH5 timed-post decision (QueueSlotPostTry 0x0111EFFC, #311) ----------

/// Vendor codes: 2 timed-out, 1 posted, 0 busy/guard.
pub const TRY_BUSY: u32 = 0;
pub const TRY_POSTED: u32 = 1;
pub const TRY_TIMEOUT: u32 = 2;

/// The timeout arm: `status == 0x8000_0000 && (timer & 0x3ff) <= bound`
/// → timed out; else posted. Caller has already passed the busy gate and
/// the doorbell spin (`QueueSlotPostTry` steps 1–2).
#[inline]
pub const fn try_arm(status: u32, timer: u32, bound: u32) -> u32 {
    if status == 0x8000_0000 && (timer & 0x3FF) <= bound {
        TRY_TIMEOUT
    } else {
        TRY_POSTED
    }
}

/// Drain-pause release bound (`DspCmdDrainWait 0x01121706`):
/// `int(cnt * 0.25 + 0.5) + 1` = `floor((cnt + 2) / 4) + 1`.
#[inline]
pub const fn drain_release_bound(cnt: u32) -> u32 {
    (cnt + 2) / 4 + 1
}

// ---- CH5 slot-window write family (cross_core §5.3, ledger #746) ----------
//
// `idm1.bin` Capstone read of the `QueueSlot*` writer band
// (`QueueSlotBlkWrite 0x0111EB54` … `QueueParamWordWrite 0x0111ECCC`):
// every leaf is the same skeleton inside a `cpsid i` critical section —
// base = `g_pdwQueueSlotBase` (`g_dwDspLaneAcqKit + 4`), guards
// `base == 0 || idx >= 0x2000 || (base + idx*0x20) == 0`, busy gate
// `word[7] & 0xF000_0000 == 0` (busy → reject counter at ctrl `+0xC`
// `++`, no write), then ONE word leg, then `cpsie i`.
//
// **Stride pinned from bytes**: `adds.w r0, r3, r0, lsl #5` = slot
// stride **0x20** (matches the §5.1 window table `idx*0x20`). The
// decompiler's stride-8 readings in `QueueSlotPostTry` / `QueueSlotPtr`
// are `SmplInfoObjBlk` struct-typing slips — raw bytes rule.

/// Slot capacity (guard `idx >= 0x2000`).
pub const SLOT_COUNT: u32 = 0x2000;

/// Slot stride (bytes), from `lsl #5`.
pub const SLOT_STRIDE: u32 = 0x20;

/// The shift-group law: words 1/2 (offsets `0x04`/`0x08`) are stored
/// **pre-shifted `<< 2`** (`lsls r2, #2` legs in `QueueSlotBlkWrite` and
/// the single-word twins `QueueStampWordWrite 0x0111EBC2` /
/// `QueueSlotPostB 0x0111EF32`); words 0/3/4 (offsets `0x00`/`0x10`/
/// `0x14`, `QueueSlotPostA/C/D`, `QueueParamWordWrite`) store raw.
#[inline]
pub const fn slot_word_shifted(w: u32) -> u32 {
    w << 2
}

/// Is offset `off` in a slot record one of the `<< 2` legs?
#[inline]
pub const fn slot_leg_shifted(off: u32) -> bool {
    off == 0x04 || off == 0x08
}

// ---- CH8 ring accounting (LaneMsgRouteTry 0x011245D4, cross_core §8) ------

/// CH8 audio-ring capacity / wrap mask (`0x3f`, 64 entries).
pub const HW_RING_MASK: u32 = 0x3F;

/// CH8 push full gate: `(head + 1) & 0x3f == tail` → drop leg.
#[inline]
pub const fn hw_ring_full(head: u32, tail: u32) -> bool {
    (head + 1) & HW_RING_MASK == tail
}

/// CH8 occupancy for peak tracking: `(head - tail) & 0x3f`.
#[inline]
pub const fn hw_ring_occupancy(head: u32, tail: u32) -> u32 {
    head.wrapping_sub(tail) & HW_RING_MASK
}

// ---- CH2 handshake marker (cross_core §4) ----------------------------------

/// The CH2 marker threshold: peer ack requires `D0 >= 0x1A4`.
pub const HSK_MARKER: u32 = 0x1A4;

/// Peer-ack test (`IpcHandshakeD0Spin 0x01102974` loop condition).
#[inline]
pub const fn hsk_acked(d0: u32) -> bool {
    d0 >= HSK_MARKER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_cmd_round_trip() {
        let cmd = ring_cmd(4, 0x2A, 0x1FFF);
        assert_eq!(ring_cmd_decode(cmd), (4, 0x2A, 0x1FFF));
        // op lives in the LOW byte of the ring word (drain `cmd & 0xff`).
        assert_eq!(cmd & 0xFF, 4);
        assert_eq!(cmd >> 0x10, 0x1FFF);
    }

    #[test]
    fn ring_encodings_are_distinct() {
        // ring word vs doorbell-cell word: op sits at opposite ends.
        assert_eq!(ring_cmd(3, 0, 7), 3 | (7 << 0x10));
        assert_eq!(doorbell_word(3, 7), 0x300_0007);
    }

    #[test]
    fn slot_window_write_laws() {
        // Bytes-pinned geometry (lsl #5) vs the decompiler stride-8 slip.
        assert_eq!(SLOT_STRIDE, 0x20);
        assert_eq!(SLOT_COUNT, 0x2000);
        // Shift-group law: words 1/2 << 2, words 0/3/4 raw.
        assert_eq!(slot_word_shifted(0x1234_5678), 0x48D1_59E0);
        assert_eq!(slot_word_shifted(1), 4);
        assert!(slot_leg_shifted(0x04));
        assert!(slot_leg_shifted(0x08));
        assert!(!slot_leg_shifted(0x00));
        assert!(!slot_leg_shifted(0x10));
        assert!(!slot_leg_shifted(0x14));
    }

    #[test]
    fn spsc_full_empty_wrap() {
        let mut r = RingIdx { head: 0, tail: 0 };
        assert!(r.empty() && !r.full());
        // fill to full: head advances until (head+1)&0x7ff == tail.
        for _ in 0..2047 {
            assert!(!r.full());
            r = r.pushed();
        }
        assert!(r.full());
        assert_eq!(r.head, 0x7FF);
        // consumer drain wraps to full emptiness.
        for _ in 0..2047 {
            assert!(!r.empty());
            r = r.popped();
        }
        assert!(r.empty());
        assert_eq!(r.head, r.tail);
    }

    #[test]
    fn spsc_full_gate_boundary() {
        // full = head one behind tail mod 2048 (2047 entries usable).
        let r = RingIdx { head: 0x7FE, tail: 0x7FF };
        assert!(r.full());
        let r = RingIdx { head: 0x7FF, tail: 0 };
        assert!(r.full());
    }

    #[test]
    fn slot_bits() {
        assert!(slot_busy(0x8000_0000));
        assert!(slot_busy(0xF000_0000));
        assert!(!slot_busy(0x0FFF_FFFF));
        assert_eq!(slot_arm(2 << 0x1e), 2);
        assert_eq!(slot_arm(3 << 0x1e), 3);
        // stamp law: (byte | 4) << 0x1c in u32 — keeps only the byte's low
        // nibble in the top nibble: cursor 0x3C → (0x3C << 28) = 0xC000_0000.
        assert_eq!(stamp_word(0x3C), 0xC000_0000);
        assert_eq!(stamp_word(0x7), 0x7000_0000);
    }

    #[test]
    fn timed_arm_table() {
        // status 0x8000_0000 with timer within bound → timeout (2).
        assert_eq!(try_arm(0x8000_0000, 0x84, 0x84), TRY_TIMEOUT);
        assert_eq!(try_arm(0x8000_0000, 0x3FF, 0x84), TRY_POSTED);
        // any other status → posted.
        assert_eq!(try_arm(0, 0, 0), TRY_POSTED);
        // timer masked to 10 bits: 0x400 & 0x3ff = 0 <= bound.
        assert_eq!(try_arm(0x8000_0000, 0x400, 0), TRY_TIMEOUT);
    }

    #[test]
    fn drain_release_bounds() {
        // int(cnt*0.25 + 0.5) + 1 table.
        assert_eq!(drain_release_bound(0), 1);
        assert_eq!(drain_release_bound(1), 1); // int(0.75)=0 +1
        assert_eq!(drain_release_bound(2), 2); // int(1.0)=1 +1
        assert_eq!(drain_release_bound(5), 2); // int(1.75)=1 +1
        assert_eq!(drain_release_bound(6), 3); // int(2.0)=2 +1
    }

    #[test]
    fn hw_ring_gates() {
        assert!(hw_ring_full(63, 0)); // (63+1)&0x3f = 0 == tail
        assert!(!hw_ring_full(62, 0));
        assert_eq!(hw_ring_occupancy(0, 62), 2); // wrapped
    }

    #[test]
    fn hsk_threshold() {
        assert!(hsk_acked(0x1A4));
        assert!(hsk_acked(0x999)); // spin test is >=, not ==
        assert!(!hsk_acked(0x1A3));
    }
}
