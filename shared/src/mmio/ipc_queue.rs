//! IPC queue SARAM `0x4004_8000` (register map §5).
//!
//! core0↔core1 shared message queue. Cell = **0x90 bytes**: 16-word head +
//! payload. Head template `[type, 0, -1, 0]` (`type` = `3` when
//! `nType == 0` else `4`, `IpcQueueRegPost 0x0101C198`, ledger #734).
//!
//! Mechanism cells (register map §5 census):
//! - Register queue via ITCM thunk `0x0102602a → FUN_6003CABA`; grab buffer
//!   via thunk `0x01026034 → FUN_6003CAD4`; the post path memcpy's a `0x90`
//!   status message, then posts the kit message cell `(1, 8, slot, 0)`.
//! - **Full gate**: `dwBase + dwIdx*0x90 + 8`, value `0` = full
//!   (boot-tree queue notes).
//! - `IpcQueueRegFillSvc` writes the 5-word head prefix of **four queue
//!   pages** at `+0x000, +0x098, +0x128, +0x1C0`; the `+0x128` page is the
//!   one the core-box (debug page) queue services walk.
//! - Buffers (cross_core §10 `IPCNotifySend`): head `0x4004_8000`, payload
//!   at `0x4004_8128` stride `0x100`; slot struct 0x90 B = `dwSlotHdr` +
//!   `pad[0x8c]`.
//!
//! The per-record field layout rides the CH3 record codec (rec ids
//! 0x226/0x3c9/0x3ca/0x484…, cross_core §13.5) — **codegen item**, resolved
//! while implementing Phase 2; not asserted here.

/// IPC queue window base (pool literal `g_dwIpcQueueReg`, batch #166).
pub const IPC_QUEUE: usize = 0x4004_8000;

/// Queue cell size in bytes (16-word head + payload, register map §5).
pub const CELL_SIZE: usize = 0x90;
/// Full-gate word offset inside a cell; `0` = full (boot-tree queue notes).
pub const FULL_GATE_OFF: usize = 0x08;
/// Head word[0] offset (type 3/4 + filler `-1`, `IpcQueueRegPost`).
pub const HEAD_WORD0_OFF: usize = 0x00;

/// Queue page heads written by `IpcQueueRegFillSvc` (register map §5).
pub const QUEUE_PAGES: [usize; 4] = [0x000, 0x098, 0x128, 0x1C0];
/// Head prefix length (5 words, `IpcQueueRegFillSvc`).
pub const HEAD_PREFIX_WORDS: usize = 5;

/// Payload buffer base (`IPCNotifySend 0x6032E934`, cross_core §10).
pub const PAYLOAD_BASE: usize = 0x4004_8128;
/// Payload stride (`SendPacket 0x60074524` sends `+0x100`-stride payloads).
pub const PAYLOAD_STRIDE: usize = 0x100;

/// Full-gate address of cell `idx`.
#[inline(always)]
pub const fn full_gate(idx: usize) -> usize {
    IPC_QUEUE + idx * CELL_SIZE + FULL_GATE_OFF
}

/// Is cell `idx` full? (gate word == 0, boot-tree queue notes).
#[inline]
pub unsafe fn is_full(idx: usize) -> bool {
    super::reg_read(full_gate(idx)) == 0
}

// ---- Post path (IpcQueueRegPost 0x0101C198 / IPCNotifySend
// ---- 0x6032E934, ledger #734) ---------------------------------------------

/// Head word[0] template law (`IpcQueueRegPost`): `nType == 0 → 3`
/// else `4` (the four stack template words are `type, 0, -1, 0`).
#[inline]
pub const fn head_word0(nType: u32) -> u32 {
    if nType == 0 {
        3
    } else {
        4
    }
}

/// Stamp the head template into the slot cell at `idx` (the memcpy
/// leg of `IpcQueueRegPost`: four template words
/// `[type, 0, -1, 0]` at the cell head).
///
/// SAFETY: raw MMIO into the IPC queue SARAM window.
#[inline]
pub unsafe fn stamp_head(idx: usize, nType: u32) {
    let cell = IPC_QUEUE + idx * CELL_SIZE;
    super::reg_write(cell, head_word0(nType));
    super::reg_write(cell + 4, 0);
    super::reg_write(cell + 8, 0xFFFF_FFFF);
    super::reg_write(cell + 0xC, 0);
}

/// Post the kit notify cell `(1, 8, slot, 0)` for a filled queue slot
/// (App1-side record leg, `IPCNotifySend → MsgWrapTag5Build +
/// KitRecordSendWord 0x603237A6`): enqueue word
/// [`crate::record::kit_notify_word`] on the sample ring with the
/// vendor gate (`KitSampleEnqueue` → `SampleRingSpace > 0x10`),
/// bounded by [`super::SPIN_CAP`] (the vendor spin is unbounded with
/// `McSysTimeSet(2)` yields). `false` = ring stayed full.
///
/// SAFETY: pushes the shared SARAM sample ring; pairs with the
/// consumer advancing `audio_rings::SAMPLE_TAIL` (probe §5.9 #14).
#[inline]
pub unsafe fn notify_slot(slot: u32) -> bool {
    let word = crate::record::kit_notify_word(slot);
    super::spin_until(|| super::audio_rings::sample_ring_push(word))
}

// ---- CH3 relay record (`MsgQueueCtl`, cross_core §10) ---------------------

// Field offsets in the relay ctl block (`QueueRecvSlotBlocking 0x01012ACC`).
/// REMOTE ring data base (u32).
pub const RELAY_R_BASE: usize = 0x08;
/// REMOTE ring read index (u16).
pub const RELAY_R_IDX: usize = 0x0E;
/// REMOTE recv count (u16).
pub const RELAY_R_RECV: usize = 0x10;
/// REMOTE ring capacity (u16).
pub const RELAY_R_CAP: usize = 0x12;
/// REMOTE high-water (u16).
pub const RELAY_R_HIGH: usize = 0x14;
/// REMOTE wrap count (u16).
pub const RELAY_R_WRAP: usize = 0x16;
/// Semaphore id (u32) + mailbox id (u32): kernel-object legs, caller-side.
pub const RELAY_SEM_ID: usize = 0x18;
pub const RELAY_MBOX_ID: usize = 0x1C;
/// LOCAL ring data base (u32).
pub const RELAY_L_BASE: usize = 0x20;
/// LOCAL ring read index (u16).
pub const RELAY_L_IDX: usize = 0x26;
/// LOCAL fill count (u16; empty when `fill == cap`).
pub const RELAY_L_FILL: usize = 0x28;
/// LOCAL ring capacity (u16).
pub const RELAY_L_CAP: usize = 0x2A;
/// Owner-task id (u32): selects the LOCAL leg; Rust caller contract.
pub const RELAY_OWNER: usize = 0x2C;
/// No-block byte (REMOTE fast-empty gate).
pub const RELAY_NOBLOCK: usize = 0x30;

/// LOCAL empty law: `fill == cap` (counter-based, not index adjacency).
#[inline]
pub const fn relay_empty(fill: u16, cap: u16) -> bool {
    fill == cap
}

/// Read-index walk (`slot = idx == 0 ? cap : idx; idx = slot - 1`): walks
/// DOWN from `cap - 1` to `0` then wraps to `cap - 1` (u16, signed in the
/// vendor — same bit law).
#[inline]
pub const fn relay_slot(idx: u16, cap: u16) -> u16 {
    (if idx == 0 { cap } else { idx }) - 1
}

/// Pop one 2-word relay slot from the LOCAL ring
/// (`QueueRecvSlotBlocking 0x01012ACC` local leg): empty gate `fill ==
/// cap`; copy `base + idx*8` two words; `fill++`; idx walks via
/// [`relay_slot`]. `true` = slot copied. The owner-task gate (+0x2C) is
/// caller contract (Rust has no kernel task ids).
///
/// SAFETY: `ctl` must point at a live `MsgQueueCtl` record; `base` must
/// be a live ring.
pub unsafe fn relay_recv_local(ctl: usize, dst: &mut [u32; 2]) -> bool {
    let fill = super::reg_read_u16(ctl + RELAY_L_FILL);
    let cap = super::reg_read_u16(ctl + RELAY_L_CAP);
    if relay_empty(fill, cap) {
        return false;
    }
    let base = super::reg_read(ctl + RELAY_L_BASE) as usize;
    let idx = super::reg_read_u16(ctl + RELAY_L_IDX) as usize;
    dst[0] = super::reg_read(base + idx * 8);
    dst[1] = super::reg_read(base + idx * 8 + 4);
    super::reg_write_u16(ctl + RELAY_L_FILL, fill + 1);
    super::reg_write_u16(ctl + RELAY_L_IDX, relay_slot(super::reg_read_u16(ctl + RELAY_L_IDX), cap));
    true
}

/// Pop one 2-word relay slot from the REMOTE ring (`QueueRecvSlotBlocking`
/// remote leg, ring bookkeeping only): copy `base + idx*8`; `recv++`
/// (u16 wrap); idx walks via [`relay_slot`]; high-water `max(high, recv)`;
/// wrap count `++` when `recv == cap`. Returns the vendor's
/// `recv != cap` flag. The no-block gate (`+0x30` && `recv == cap` →
/// empty), the semaphore `+0x18` acquire and the mailbox `+0x1C` blocking
/// recv are kernel-object machinery — **caller-side legs** in Rust.
///
/// SAFETY: `ctl` must point at a live `MsgQueueCtl` record.
pub unsafe fn relay_recv_remote_ring(ctl: usize, dst: &mut [u32; 2]) -> bool {
    let base = super::reg_read(ctl + RELAY_R_BASE) as usize;
    let idx = super::reg_read_u16(ctl + RELAY_R_IDX) as usize;
    dst[0] = super::reg_read(base + idx * 8);
    dst[1] = super::reg_read(base + idx * 8 + 4);
    let cap = super::reg_read_u16(ctl + RELAY_R_CAP);
    let recv = super::reg_read_u16(ctl + RELAY_R_RECV).wrapping_add(1);
    super::reg_write_u16(ctl + RELAY_R_RECV, recv);
    super::reg_write_u16(ctl + RELAY_R_IDX, relay_slot(super::reg_read_u16(ctl + RELAY_R_IDX), cap));
    if super::reg_read_u16(ctl + RELAY_R_HIGH) < recv {
        super::reg_write_u16(ctl + RELAY_R_HIGH, recv);
    }
    if recv == cap {
        super::reg_write_u16(ctl + RELAY_R_WRAP, super::reg_read_u16(ctl + RELAY_R_WRAP).wrapping_add(1));
    }
    recv != cap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_template_law() {
        // IpcQueueRegPost: nType 0 -> 3, anything else -> 4.
        assert_eq!(head_word0(0), 3);
        assert_eq!(head_word0(1), 4);
        assert_eq!(head_word0(9), 4);
        // Slot cell geometry: full gate at cell head + 8.
        assert_eq!(full_gate(0), IPC_QUEUE + 8);
        assert_eq!(full_gate(2), IPC_QUEUE + 2 * CELL_SIZE + 8);
    }

    #[test]
    fn relay_slot_laws() {
        // Counter-based empty gate.
        assert!(relay_empty(8, 8));
        assert!(!relay_empty(7, 8));
        // idx walks DOWN, wrapping 0 -> cap - 1.
        assert_eq!(relay_slot(5, 8), 4);
        assert_eq!(relay_slot(1, 8), 0);
        assert_eq!(relay_slot(0, 8), 7);
    }
}
