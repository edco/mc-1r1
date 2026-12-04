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
//! - Buffers: two queue **windows** — `0x4004_8000` ([`IPC_QUEUE`]) and
//!   `0x4004_8128` ([`WINDOW_B`]), stride [`WINDOW_STRIDE`] (the
//!   `IPCNotifySend` "head/payload" pair is this window pair; the
//!   `0x100` step of `IpcSendPacket 0x60074524` is its **stamp counter**
//!   step, not a buffer stride — ledger #784).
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

/// Second IPC queue window (`0x4004_8128`): picked when the caller
/// object's `[obj + 8] != 0` (window-select law of `IpcSendPacket
/// 0x60074524` / `DspCoreBoxItemListDraw 0x600746D8`, ledger #784). The
/// #734-era name for this address was "payload base".
pub const WINDOW_B: usize = 0x4004_8128;
/// Distance between the two windows (the loader zero-fills
/// `2 * WINDOW_STRIDE = 0x250` bytes from [`IPC_QUEUE`], ledger #783).
pub const WINDOW_STRIDE: usize = 0x128;
/// Producer stamp-counter step (`[obj + 4] += 0x100`, ledger #784; the
/// #734-era docs read this as a buffer stride).
pub const STAMP_STEP: usize = 0x100;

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

// Field offsets in the relay ctl block. The record carries **two consumer
// cursor pairs**: the blocking twin (`QueueRecvSlotBlocking 0x01012ACC`,
// Capstone-pinned `+0x0E`/`+0x26`) and the counted twin
// (`QueueRecvSlotCounted 0x01012B72`, `+0x0C`/`+0x24`); the counters
// (`+0x10`/`+0x28`) are shared — the twins walk them in OPPOSITE
// directions (firmware-image disassembly, ledger #744).
/// REMOTE ring data base (u32).
pub const RELAY_R_BASE: usize = 0x08;
/// REMOTE ring read index (u16, blocking consumer cursor).
pub const RELAY_R_IDX: usize = 0x0E;
/// REMOTE ring read index (u16, COUNTED consumer cursor).
pub const RELAY_R_IDX_COUNTED: usize = 0x0C;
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
/// LOCAL ring read index (u16, blocking consumer cursor).
pub const RELAY_L_IDX: usize = 0x26;
/// LOCAL ring read index (u16, COUNTED consumer cursor).
pub const RELAY_L_IDX_COUNTED: usize = 0x24;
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

/// Consume one LOCAL ring slot the **blocking consumer** way
/// (`QueueRecvSlotBlocking 0x01012ACC` local leg): empty gate
/// `fill == cap`; the vendor `MsgSlotCopy2Words(slot, buf)` leg is
/// **(dst, src) — slot ← caller stamp words** (copier direction
/// disasm-pinned 0x010129AA: `ldrd r1,r2,[r5]; str [r4]…`, ledger
/// #744): the 2 stamp words land in the cursor slot (receipt), the
/// caller reads NOTHING out (the counted twin is the copy-OUT leg);
/// `fill++`; idx walks via [`relay_slot`]. `true` = slot consumed.
/// The owner-task gate (+0x2C) is caller contract (Rust has no kernel
/// task ids).
///
/// SAFETY: `ctl` must point at a live `MsgQueueCtl` record; `base`
/// must be a live ring.
pub unsafe fn relay_recv_local(ctl: usize, stamp: &[u32; 2]) -> bool {
    let fill = super::reg_read_u16(ctl + RELAY_L_FILL);
    let cap = super::reg_read_u16(ctl + RELAY_L_CAP);
    if relay_empty(fill, cap) {
        return false;
    }
    let base = super::reg_read(ctl + RELAY_L_BASE) as usize;
    let idx = super::reg_read_u16(ctl + RELAY_L_IDX) as usize;
    super::reg_write(base + idx * 8, stamp[0]);
    super::reg_write(base + idx * 8 + 4, stamp[1]);
    super::reg_write_u16(ctl + RELAY_L_FILL, fill + 1);
    super::reg_write_u16(ctl + RELAY_L_IDX, relay_slot(super::reg_read_u16(ctl + RELAY_L_IDX), cap));
    true
}

/// Consume one REMOTE ring slot the **blocking consumer** way
/// (`QueueRecvSlotBlocking` remote leg, ring bookkeeping only): the
/// vendor copy leg is slot ← caller **stamp** words (same copier
/// direction law); `recv++` (u16 wrap); idx walks via [`relay_slot`];
/// high-water `max(high, recv)`; wrap count `++` when `recv == cap`.
/// Returns the vendor's `recv != cap` flag. The no-block gate (`+0x30`
/// && `recv == cap` → empty), the semaphore `+0x18` acquire and the
/// mailbox `+0x1C` blocking recv are kernel-object machinery —
/// **caller-side legs** in Rust.
///
/// SAFETY: `ctl` must point at a live `MsgQueueCtl` record.
pub unsafe fn relay_recv_remote_ring(ctl: usize, stamp: &[u32; 2]) -> bool {
    let base = super::reg_read(ctl + RELAY_R_BASE) as usize;
    let idx = super::reg_read_u16(ctl + RELAY_R_IDX) as usize;
    super::reg_write(base + idx * 8, stamp[0]);
    super::reg_write(base + idx * 8 + 4, stamp[1]);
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

/// Pop one slot as the **counted consumer** does
/// (`QueueRecvSlotCounted 0x01012B72` local leg, disasm-pinned): ready
/// gate `fill(+0x28) != 0`; copy `base + idx(+0x24)*8` → dst; the slot
/// is then **reseeded** from the ctl head (`slot := ctl[0..8]` —
/// vendor slot recycling); `fill--`; idx walks via [`relay_slot`].
/// `true` = slot consumed.
///
/// SAFETY: `ctl` must point at a live `MsgQueueCtl` record.
pub unsafe fn relay_recv_counted_local(ctl: usize, dst: &mut [u32; 2]) -> bool {
    let fill = super::reg_read_u16(ctl + RELAY_L_FILL);
    if fill == 0 {
        return false;
    }
    let base = super::reg_read(ctl + RELAY_L_BASE) as usize;
    let idx = super::reg_read_u16(ctl + RELAY_L_IDX_COUNTED) as usize;
    dst[0] = super::reg_read(base + idx * 8);
    dst[1] = super::reg_read(base + idx * 8 + 4);
    super::reg_write(base + idx * 8, super::reg_read(ctl));
    super::reg_write(base + idx * 8 + 4, super::reg_read(ctl + 4));
    super::reg_write_u16(ctl + RELAY_L_FILL, fill - 1);
    let cap = super::reg_read_u16(ctl + RELAY_L_CAP);
    super::reg_write_u16(
        ctl + RELAY_L_IDX_COUNTED,
        relay_slot(super::reg_read_u16(ctl + RELAY_L_IDX_COUNTED), cap),
    );
    true
}

/// Pop one slot as the **counted consumer** does (`QueueRecvSlotCounted`
/// remote leg, ring bookkeeping): gate `recv(+0x10) != 0`; copy
/// `base + idx(+0x0C)*8` → dst; slot reseed from the ctl head;
/// `recv--` (OPPOSITE direction to the blocking twin); idx walks via
/// [`relay_slot`]. `true` = slot consumed. The vendor legs around it —
/// `MailboxRecvBlocking(+0x1C)` before, `MailboxKernStateCheck` +
/// `SignalSemaphoreCount(+0x18, 1)` (sem GIVE) after — are
/// kernel-object machinery, caller-side.
///
/// SAFETY: `ctl` must point at a live `MsgQueueCtl` record.
pub unsafe fn relay_recv_counted_remote_ring(ctl: usize, dst: &mut [u32; 2]) -> bool {
    let recv = super::reg_read_u16(ctl + RELAY_R_RECV);
    if recv == 0 {
        return false;
    }
    let base = super::reg_read(ctl + RELAY_R_BASE) as usize;
    let idx = super::reg_read_u16(ctl + RELAY_R_IDX_COUNTED) as usize;
    dst[0] = super::reg_read(base + idx * 8);
    dst[1] = super::reg_read(base + idx * 8 + 4);
    super::reg_write(base + idx * 8, super::reg_read(ctl));
    super::reg_write(base + idx * 8 + 4, super::reg_read(ctl + 4));
    super::reg_write_u16(ctl + RELAY_R_RECV, recv - 1);
    let cap = super::reg_read_u16(ctl + RELAY_R_CAP);
    super::reg_write_u16(
        ctl + RELAY_R_IDX_COUNTED,
        relay_slot(super::reg_read_u16(ctl + RELAY_R_IDX_COUNTED), cap),
    );
    true
}

// ---- 8-byte msg-slot producer ABI (cross_core §10, ledger #745) ----------

/// Tag byte offset in an 8-byte message slot.
pub const SLOT_TAG_OFF: usize = 7;
/// Max payload bytes for the byte-post kind (`MsgSlotPostBytesTagged`
/// clamp `min(len, 7)`).
pub const SLOT_BYTES_MAX: usize = 7;

/// Slot tag law (`MsgSlotPost2WordsTagged 0x010129F8` /
/// `MsgSlotPostBytesTagged 0x01012A64` bfi legs): `byte7 = kind << 1 |
/// obj_flag` — the 2-word post SETS the object bit (`bfi r0, r6, #1,
/// #7` after `orr #1`), the byte post CLEARS it (`bic #1`). Kind 2 +
/// obj = `5`, kind 3 + bytes = `6`.
#[inline]
pub const fn slot_tag(kind: u32, obj: bool) -> u32 {
    (kind << 1) | obj as u32
}

/// Post a 2-word tagged slot (`MsgSlotPostKind2 0x01012690` →
/// `MsgSlotPost2WordsTagged`, disasm law): `slot[0..8] := src`,
/// `byte7 := slot_tag(2, true)`. The vendor refcount pre-leg (obj-free
/// + `ObjRefDecr` when the live slot carries the object bit) is
/// kernel-object machinery, not modeled — Rust slots are fresh.
///
/// SAFETY: `slot` must point at a live 8-byte msg-slot cell.
pub unsafe fn msg_slot_post2(slot: usize, src: &[u32; 2]) {
    super::reg_write(slot, src[0]);
    super::reg_write(slot + 4, src[1]);
    super::reg_write_u8(slot + SLOT_TAG_OFF, slot_tag(2, true) as u8);
}

/// Post a byte payload into a tagged slot (`MsgSlotPostKind3 0x010126B2`
/// → `MsgSlotPostBytesTagged`, disasm law): `len = min(src.len(), 7)`,
/// `slot[0..len] := src` (byte memcpy), `byte7 := slot_tag(kind,
/// false)` (object bit CLEARED).
///
/// SAFETY: `slot` must point at a live 8-byte msg-slot cell.
pub unsafe fn msg_slot_post_bytes(slot: usize, kind: u32, src: &[u8]) {
    let len = core::cmp::min(src.len(), SLOT_BYTES_MAX);
    for i in 0..len {
        super::reg_write_u8(slot + i, src[i]);
    }
    super::reg_write_u8(slot + SLOT_TAG_OFF, slot_tag(kind, false) as u8);
}

// ---- App1-side window accessors (register map §24, ledger #784) ----------
//
// The vendor accessor family (App1 SDRAM row) treats the queue as a
// 2-deep window whose two **queue words are the slot flags**:
//
// ```text
// base + 0x00 : slot 0 — word 0 = flag/registered word, word 1 = flag
//               word of slot 1, head words at +0x08..+0x18, payload
//               0x80 bytes at +0x18
// base + 0x90 : slot 1 — head words at +0x98..+0xA8, payload at +0xA8
// ```
//
// `IpcQueueWindowInit 0x600A3E5C` clears each window in the stream
// order of [`INIT_CLEARS`] + [`INIT_PAYLOAD_CLEARS`]; slot 0's payload
// leg spills 8 bytes into slot 1's head, which the loop clears next —
// the spill is part of the observed law, not a bug in this table.

/// Slots per window; `slot >= SLOT_COUNT` ⇒ the accessors refuse
/// (`IpcSlotPtr` returns 0).
pub const SLOT_COUNT: usize = 2;
/// Payload length the vendor init zero-fills at slot `+0x18` (via the
/// ITCM memset veneer `0x600199D2 → 0x0100FCA2`, a 32B/16B/8B store).
pub const SLOT_DATA_LEN: usize = 0x80;
/// Words in a produced record (`IpcSendPacket 0x60074524` writes 12
/// consecutive stamps at the record address, then arms the slot).
pub const STAMP_BATCH: usize = 12;

/// A zero leg of the window init: `(offset from window base, length)`.
pub type ClearLeg = (usize, usize);

/// `IpcQueueWindowInit 0x600A3E5C` per window, in vendor stream order:
/// slot 0 flag word, slot 0 head words, slot 1 flag word, slot 1 head
/// words.
pub const INIT_CLEARS: [ClearLeg; 10] = [
    (0x00, 4),
    (0x08, 4),
    (0x0C, 4),
    (0x10, 4),
    (0x14, 4),
    (0x04, 4),
    (0x98, 4),
    (0x9C, 4),
    (0xA0, 4),
    (0xA4, 4),
];

/// The payload legs, in the same order (see the section note).
pub const INIT_PAYLOAD_CLEARS: [ClearLeg; SLOT_COUNT] =
    [(0x18, SLOT_DATA_LEN), (0xA8, SLOT_DATA_LEN)];

/// `IpcSlotPtr 0x6003CAD4(base, slot)`: record address of a slot
/// (`base + slot * 0x90 + 8`), `None` for an out-of-range slot.
#[inline(always)]
pub const fn slot_record(base: usize, slot: usize) -> Option<usize> {
    if slot >= SLOT_COUNT {
        None
    } else {
        Some(base + slot * CELL_SIZE + FULL_GATE_OFF)
    }
}

/// `IpcSlotBusy 0x6003CAE8(base, slot)`: the slot's flag word, i.e.
/// `base[slot * 4] != 0`; out-of-range slots read as not busy.
#[inline]
pub fn slot_busy(flags: &[u32; SLOT_COUNT], slot: usize) -> bool {
    match flags.get(slot) {
        Some(w) => *w != 0,
        None => false,
    }
}

/// `IpcQueueState 0x6003CAFC(base)` over the two queue words (which are
/// the slot flags): `0` = queue not registered, `1` = free (the slot
/// index the producer takes), `-1` = both slots armed.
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

/// `IpcSlotFlagSet 0x6003CB14(base, slot, val)`: arm/disarm a slot;
/// out-of-range slots are ignored (vendor `slot < 2` gate).
#[inline]
pub fn flag_set(flags: &mut [u32; SLOT_COUNT], slot: usize, val: u32) {
    if let Some(f) = flags.get_mut(slot) {
        *f = val;
    }
}

/// The producer record: stamps `counter..=counter + 11`
/// (`IpcSendPacket 0x60074524`: 4 words into the slot head, then 8 words
/// at stride 8 into the payload, i.e. the 12 words at
/// [`slot_record`]`..+0x30` — the same span the debug dumper reads).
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
        // Twin cursors: counted consumer's idx fields sit 2 bytes
        // BELOW the blocking consumer's (two readers, one record).
        assert_eq!(RELAY_R_IDX_COUNTED + 2, RELAY_R_IDX);
        assert_eq!(RELAY_L_IDX_COUNTED + 2, RELAY_L_IDX);
        // Slot tag law: byte7 = kind<<1 | obj-bit.
        assert_eq!(slot_tag(2, true), 5);
        assert_eq!(slot_tag(3, false), 6);
        assert_eq!(slot_tag(5, true), 11);
        assert_eq!(SLOT_BYTES_MAX, 7);
    }

    #[test]
    fn window_law_ledger_784() {
        use crate::mmio::c1_loader::LOAD_TABLE;
        // Two windows, stride 0x128; the DSP loader zero-fill (#783)
        // covers exactly both.
        assert_eq!(WINDOW_B - IPC_QUEUE, WINDOW_STRIDE);
        let loader: usize = LOAD_TABLE
            .iter()
            .filter(|(_, dst, _, _)| *dst as usize == IPC_QUEUE)
            .map(|(_, _, len, _)| *len as usize)
            .sum();
        assert_eq!(loader, 2 * WINDOW_STRIDE);
        // The §5 "queue pages" census is exactly: window A base, slot 1's
        // record address in A, window B base, slot 1's record in B.
        assert_eq!(
            QUEUE_PAGES,
            [
                0x000,
                slot_record(IPC_QUEUE, 1).unwrap() - IPC_QUEUE,
                WINDOW_STRIDE,
                WINDOW_STRIDE + (slot_record(WINDOW_B, 1).unwrap() - WINDOW_B),
            ]
        );
        // The "full gate" word of a cell is the record address.
        assert_eq!(full_gate(1), slot_record(IPC_QUEUE, 1).unwrap());
    }

    #[test]
    fn accessor_law_ledger_784() {
        assert_eq!(slot_record(IPC_QUEUE, 0), Some(IPC_QUEUE + 8));
        assert_eq!(slot_record(WINDOW_B, 1), Some(WINDOW_B + 0x98));
        assert_eq!(slot_record(IPC_QUEUE, 2), None);
        assert!(slot_busy(&[1, 0], 0));
        assert!(!slot_busy(&[1, 0], 1));
        assert!(!slot_busy(&[1, 0], 2));
        // queue_state legs: not registered / free slot 1 / both armed.
        assert_eq!(queue_state(0, 9), 0);
        assert_eq!(queue_state(3, 0), 1);
        assert_eq!(queue_state(3, 9), -1);
        let mut flags = [0u32; SLOT_COUNT];
        flag_set(&mut flags, 1, 1);
        flag_set(&mut flags, 7, 1); // out of range: no write
        assert_eq!(flags, [0, 1]);
        // Producer record: 12 consecutive stamps = the 0x30-byte span.
        let b = stamp_batch(0x100);
        assert_eq!(&b[..4], &[0x100, 0x101, 0x102, 0x103]);
        assert_eq!(b[STAMP_BATCH - 1], 0x10B);
        assert_eq!(STAMP_BATCH * 4, 0x30);
        assert_eq!(STAMP_STEP, 0x100);
    }

    #[test]
    fn init_leg_law_ledger_784() {
        // Six flag/head words per window.
        assert_eq!(INIT_CLEARS.iter().map(|(_, l)| l).sum::<usize>(), 40);
        for (i, (off, len)) in INIT_PAYLOAD_CLEARS.iter().enumerate() {
            assert_eq!(*off, i * CELL_SIZE + 0x18);
            assert_eq!(*len, SLOT_DATA_LEN);
        }
        // Slot 0's payload leg spills into slot 1's head (cleared next);
        // slot 1's leg ends exactly at the window stride.
        assert_eq!(INIT_PAYLOAD_CLEARS[0].0 + INIT_PAYLOAD_CLEARS[0].1, 0x98);
        assert_eq!(
            INIT_PAYLOAD_CLEARS[SLOT_COUNT - 1].0 + INIT_PAYLOAD_CLEARS[SLOT_COUNT - 1].1,
            WINDOW_STRIDE
        );
    }
}
