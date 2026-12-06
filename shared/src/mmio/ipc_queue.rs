//! IPC queue SARAM `0x4004_8000` / `0x4004_8128` (register map §5).
//!
//! Two independent 2-slot shared-SARAM windows (`WINDOW_STRIDE = 0x128`,
//! 0x250 bytes total) for Core 0 <-> Core 1 record transport:
//! - Window A (`IPC_QUEUE = 0x4004_8000`): SPSC Core 1 -> Core 0.
//! - Window B (`WINDOW_B  = 0x4004_8128`): SPSC Core 0 -> Core 1.
//!
//! Layout per window (verified against `IpcQueueState 0x6003CAFC`,
//! `IpcSlotPtr 0x6003CAD4`, `IpcSlotFlagSet 0x6003CB14`,
//! `IpcSendPacket 0x60074524`):
//! ```text
//! base + 0x00 : slot 0 flag word (0 = free, nonzero = armed)
//! base + 0x04 : slot 1 flag word (0 = free, nonzero = armed)
//! base + 0x08 : slot 0 record (4 head words + 0x80 B payload)
//! base + 0x98 : slot 1 record (4 head words + 0x80 B payload)
//! ```

/// Window A base (`0x4004_8000`).
pub const IPC_QUEUE: usize = 0x4004_8000;
/// Window B base (`0x4004_8128`).
pub const WINDOW_B: usize = 0x4004_8128;
/// Distance between the two windows (`0x128` bytes; total span `0x250`).
pub const WINDOW_STRIDE: usize = 0x128;

/// Queue cell stride in bytes (`0x90`).
pub const CELL_SIZE: usize = 0x90;
/// Record offset inside each slot (`+0x08`, past the two flag words).
pub const FULL_GATE_OFF: usize = 0x08;
/// Slots per window (`0` and `1`).
pub const SLOT_COUNT: usize = 2;
/// Payload length at slot `+0x18` (`0x80` bytes).
pub const SLOT_DATA_LEN: usize = 0x80;
/// Words in a produced record (4 head + 8 payload = 12 words, `0x30` B).
pub const STAMP_BATCH: usize = 12;

/// Record address of `slot` within window `base` (`base + slot * 0x90 + 8`),
/// or `None` if `slot >= SLOT_COUNT`.
#[inline(always)]
pub const fn slot_record(base: usize, slot: usize) -> Option<usize> {
    if slot >= SLOT_COUNT {
        None
    } else {
        Some(base + slot * CELL_SIZE + FULL_GATE_OFF)
    }
}

/// Returns `true` if `slot` is armed in `flags`; out-of-range slots are false.
#[inline]
pub fn slot_busy(flags: &[u32; SLOT_COUNT], slot: usize) -> bool {
    flags.get(slot).is_some_and(|w| *w != 0)
}

/// Free-slot selector (`IpcQueueState 0x6003CAFC`):
/// `0` = slot 0 free, `1` = slot 1 free, `-1` = both slots armed.
#[inline]
pub const fn queue_state(word0: u32, word1: u32) -> i32 {
    if word0 == 0 {
        0
    } else if word1 == 0 {
        1
    } else {
        -1
    }
}

/// Set or clear a slot's flag word; out-of-range slots are ignored.
#[inline]
pub fn flag_set(flags: &mut [u32; SLOT_COUNT], slot: usize, val: u32) {
    if let Some(f) = flags.get_mut(slot) {
        *f = val;
    }
}

/// Stamp a 12-word consecutive-counter record (`counter..counter + 12`).
#[inline]
pub const fn stamp_batch(counter: u32) -> [u32; STAMP_BATCH] {
    let mut out = [0u32; STAMP_BATCH];
    let mut i = 0;
    while i < STAMP_BATCH {
        out[i] = counter.wrapping_add(i as u32);
        i += 1;
    }
    out
}

/// Zero-initialize both IPC queue windows (`0x4004_8000..0x4004_8250`).
///
/// # Safety
/// Must be called at boot before either core starts using `StockQ`.
pub unsafe fn zero_windows() {
    let mut p = IPC_QUEUE as *mut u32;
    let end = (IPC_QUEUE + 2 * WINDOW_STRIDE) as *mut u32;
    while p < end {
        core::ptr::write_volatile(p, 0);
        p = p.add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_geometry() {
        assert_eq!(WINDOW_B - IPC_QUEUE, WINDOW_STRIDE);
        assert_eq!(slot_record(IPC_QUEUE, 0), Some(IPC_QUEUE + 0x08));
        assert_eq!(slot_record(IPC_QUEUE, 1), Some(IPC_QUEUE + 0x98));
        assert_eq!(slot_record(WINDOW_B, 1), Some(WINDOW_B + 0x98));
        assert_eq!(slot_record(IPC_QUEUE, 2), None);
        assert_eq!(0xA8 + SLOT_DATA_LEN, WINDOW_STRIDE);
    }

    #[test]
    fn queue_accessors() {
        assert!(slot_busy(&[1, 0], 0));
        assert!(!slot_busy(&[1, 0], 1));
        assert!(!slot_busy(&[1, 0], 2));
        assert_eq!(queue_state(0, 9), 0);
        assert_eq!(queue_state(3, 0), 1);
        assert_eq!(queue_state(3, 9), -1);
        let mut flags = [0u32; SLOT_COUNT];
        flag_set(&mut flags, 1, 1);
        flag_set(&mut flags, 7, 1);
        assert_eq!(flags, [0, 1]);
        let b = stamp_batch(0x100);
        assert_eq!(&b[..4], &[0x100, 0x101, 0x102, 0x103]);
        assert_eq!(b[STAMP_BATCH - 1], 0x10B);
    }
}
