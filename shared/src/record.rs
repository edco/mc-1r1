//! CH3 record-word codec (cross_core §13 item 5, ledger #732).
//!
//! The stock kit record path (body rules, verified 2026-12-04):
//!
//! - **Message cell** (`MsgTagBlockWrite` Ghidra `0x60325200`): payload
//!   bytes copied to the cell head (length clamped to **7**), then
//!   cell **byte[7] = type << 1**. `MsgWrapTag5Build 0x60324EA8` =
//!   `MsgBufStateClear` (`0x60325070`, byte[7] = 0) + tag-5 write of
//!   4 payload bytes → byte[7] = `0x0A`.
//! - **Dispatch** (`KitRecordSendWord 0x603237A6`):
//!   `kind = byte[7] >> 1`; `2` → `KitWordRelaySend` (`0x603254C6`) leg
//!   (word cell
//!   `0x2000_0458`); `3` → event-record leg (`EventRecordCopy4`
//!   `0x60324E70`); `5` → the record leg: `RecordHeadCopy4`
//!   (`0x60324EC0`) copies the cell's first 4 bytes into a record
//!   word, then the **kind-stamp remap** (below) → enqueue loop
//!   `while (!KitSampleEnqueue(&rec)) McSysTimeSet(2)`
//!   (`KitSampleEnqueue` Ghidra `0x603235F2`).
//! - **Enqueue gate** (`KitSampleEnqueue` Ghidra `0x603235F2`): pushes
//!   (`SampleRingPush 0x603367B6`) only when
//!   `SampleRingSpace 0x60336846() > 0x10`.
//! - `IPCNotifySend 0x6032E934` kit cell `(1, 8, slot, 0)` → record
//!   word LE `1 | 8<<8 | slot<<16` (high nibble of byte0 = 0 → no
//!   stamp; low nibble 1 ≠ 9 → no ctx gate; straight enqueue).
//!
//! Kind-stamp law (byte0 high nibble, `dwRec >> 4 & 0xf`, remapped
//! onto the same nibble): kinds `1,2,4,5,6,7,8,0xc → 0x10`; `9 →
//! 0x20`; `10 → 0x30`; anything else keeps the word untouched. The
//! gate reads byte0's **low** nibble: code `9` with `*szCtx != 0`
//! skips the enqueue (kit-enqueue-skip leg).
//!
//! The full per-record field maps (rec ids 0x226/0x3c9/0x3ca/0x484…)
//! stay a PLAN §9 codegen item; this module is the wire-level word law
//! every sender rides. The kernel message-slot refcount legs
//! (`AtomicCounterDec`/`SlotFinalizeChain`) are object-model machinery,
//! not wire content, and are not modeled here.

/// `MsgTagBlockWrite` payload clamp: length > 7 becomes 7.
#[inline]
pub const fn tag_write_len(len: u32) -> u32 {
    if len > 7 {
        7
    } else {
        len
    }
}

/// Message cell byte[7] law (`MsgTagBlockWrite`): `type << 1`.
#[inline]
pub const fn tag_byte(kind: u32) -> u8 {
    (kind << 1) as u8
}

/// `KitRecordSendWord` dispatch read: `byte[7] >> 1`.
#[inline]
pub const fn kind_of(b7: u8) -> u32 {
    (b7 >> 1) as u32
}

/// Kind-stamp remap value (byte0 high nibble → stamp word); `None` =
/// keep the record word untouched (the switch default).
#[inline]
pub const fn rec_stamp(hi_nibble: u32) -> Option<u32> {
    match hi_nibble {
        1 | 2 | 4 | 5 | 6 | 7 | 8 | 0xC => Some(0x10),
        9 => Some(0x20),
        10 => Some(0x30),
        _ => None,
    }
}

/// Apply the kind-stamp remap to a record word (kind-5 leg,
/// `KitRecordSendWord` switch on `rec >> 4 & 0xf`).
#[inline]
pub const fn rec_stamp_apply(rec: u32) -> u32 {
    match rec_stamp((rec >> 4) & 0xF) {
        Some(stamp) => rec & 0xFFFF_FF0F | stamp,
        None => rec,
    }
}

/// Kind-5 gate (`kitEnqSkip`): record code `9` + non-zero ctx byte →
/// skip the enqueue (return after unlock).
#[inline]
pub const fn rec_enqueue_skip(rec: u32, ctx_byte: u8) -> bool {
    rec & 0xF == 9 && ctx_byte != 0
}

/// `KitSampleEnqueue` push gate: `SampleRingSpace() > 0x10`.
#[inline]
pub const fn sample_ring_can_push(space: u32) -> bool {
    space > 0x10
}

/// `IPCNotifySend` kit message cell `(1, 8, slot, 0)` as the LE record
/// word (byte0 = 1, byte1 = 8, byte2 = slot).
#[inline]
pub const fn kit_notify_word(slot: u32) -> u32 {
    1 | 8 << 8 | (slot & 0xFF) << 16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_byte_law() {
        // MsgWrapTag5Build: tag 5 -> byte[7] = 10, kind reads back 5.
        assert_eq!(tag_byte(5), 0x0A);
        assert_eq!(kind_of(0x0A), 5);
        assert_eq!(kind_of(tag_byte(3)), 3);
        assert_eq!(tag_write_len(4), 4);
        assert_eq!(tag_write_len(9), 7);
    }

    #[test]
    fn kind_stamp_map() {
        for n in [1u32, 2, 4, 5, 6, 7, 8, 0xC] {
            assert_eq!(rec_stamp(n), Some(0x10));
        }
        assert_eq!(rec_stamp(9), Some(0x20));
        assert_eq!(rec_stamp(10), Some(0x30));
        assert_eq!(rec_stamp(0), None);
        assert_eq!(rec_stamp(3), None);
        assert_eq!(rec_stamp(0xB), None);
    }

    #[test]
    fn stamp_apply_and_gate() {
        // byte0 = 0x59 (kind nibble 5, code 9) -> stamp 0x10 into nibble.
        let rec = 0x1234_0059;
        assert_eq!(rec_stamp_apply(rec), 0x1234_0019);
        // Kind nibble 9 -> 0x20.
        assert_eq!(rec_stamp_apply(0x90), 0x20);
        // Kind nibble 0 -> untouched.
        assert_eq!(rec_stamp_apply(0x05), 0x05);
        // code 9 + ctx nonzero = skip; code 1 = enqueue.
        assert!(rec_enqueue_skip(0x59, 1));
        assert!(!rec_enqueue_skip(0x59, 0));
        assert!(!rec_enqueue_skip(0x01, 1));
        // Ring space gate is strictly greater than 0x10.
        assert!(sample_ring_can_push(0x11));
        assert!(!sample_ring_can_push(0x10));
    }

    #[test]
    fn kit_notify_cell() {
        // IPCNotifySend cell (1, 8, slot=3, 0): LE word.
        assert_eq!(kit_notify_word(3), 0x0003_0801);
        // High nibble of byte0 = 0 -> stamp keeps the word (no remap).
        assert_eq!(rec_stamp_apply(kit_notify_word(3)), kit_notify_word(3));
        // Low nibble 1 != 9 -> never skipped.
        assert!(!rec_enqueue_skip(kit_notify_word(3), 0x20));
    }
}
