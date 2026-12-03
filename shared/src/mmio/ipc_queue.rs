//! IPC queue SARAM `0x4004_8000` (register map §5).
//!
//! core0↔core1 shared message queue. Cell = **0x90 bytes**: 16-word head +
//! payload. Head word[0] = type (`3` when `nType == 0` else `4`), filler
//! `-1` (`IpcQueueRegPost 0x0101C198`).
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
