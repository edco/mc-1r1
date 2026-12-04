//! IPC flag-lane block `0x4005_90xx` (register map §6) + CH2 handshake.
//!
//! The block is **8 lanes × `0x20` stride**; lane *i* base
//! `0x4005_9000 + i*0x20`, valid `i < 8` (accessors
//! `IpcFlagLaneGet8 0x01102554`, boot-tree IPC band). The §6 cell table is
//! the **complete** set of offsets with corpus xrefs — all other lane
//! interiors carry zero refs and are not claimed (register map §6/§17).
//!
//! CH2 post/ack protocol (cross_core §4, bodies in the idm1 band = core 1's
//! own driver code — the addresses below are **Core 1's view**: its own
//! request/marker cells are `+0xC0/+0xC4` (verified pool literal
//! `0x400590C0` @file `0x01102A94`), and the peer (Core 0) marker/echo
//! cells are `+0xD0/+0xD4`. Core 0 answers on the mirrored cells: it
//! drains Core 1's request at `HSK_C0` bit0 and stamps its marker at
//! `HSK_D0`).
//! - Post `IpcHandshakeC0Post 0x01102994`: drain peer-ack bit0
//!   (`while (C0 & 1) C0 &= ~1`), `DMB`, `D4 = 0`, `C4 = 0x1A4`, `C0 |= 1`.
//! - Ack-wait `IpcHandshakeD0Spin 0x01102974`: spin `D0 >= 0x1A4` with a
//!   per-iteration timeout counter, then clear the boot handshake word
//!   `g_dwBootHskWord 0x2008_0218 = 0`.
//!   The marker `0x1A4` + boot-ack word make this the boot-completion
//!   handshake plus a per-transaction lockstep leg for the DSP doorbell.

use crate::ipc::{dmb, dsb};
use crate::sram::BOOT_HSK_WORD;
use super::{reg_clear, reg_read, reg_set, reg_write, SPIN_CAP};

/// Flag-lane window base (register map §6).
pub const IPC_LANE_BASE: usize = 0x4005_9000;
/// Lane stride (8 lanes, `IpcFlagLaneGet8 0x01102554` clamp `i < 8`).
pub const LANE_STRIDE: usize = 0x20;

// ---- Cell map (register map §6 table; complete exercised set) -----------

/// Lane 0 word 0 `g_dwIpcFlagLane00`: bit0 = peer ack; consumer loop
/// `while (lane0 & 1) { clear; … }`. Also read+written by the TX legs
/// (`IpcTxPostClamp`, census addition).
pub const LANE0_PEER_ACK: usize = IPC_LANE_BASE + 0x00;
/// `g_dwIpcTxReadLane0C`: TX read cursor (`TxWr = Read + 1 + len`,
/// `IpcTxPostLegL1 0x01102890`).
pub const TX_READ_LANE: usize = IPC_LANE_BASE + 0x0C;
/// `g_dwIpcTxWrLane20`: TX write cursor post.
pub const TX_WR_LANE: usize = IPC_LANE_BASE + 0x20;
/// Lane-2 word 0: boot-time kick, written by `BootSvcLateKick` alongside
/// the `+0x80` gate leg (census).
pub const LANE2_BOOT_KICK: usize = IPC_LANE_BASE + 0x40;
/// `g_dwIpcStatLane4C`: link status byte (`& 0xFF`, literal `0x0110294C`).
pub const STAT_LANE: usize = IPC_LANE_BASE + 0x4C;
/// `g_dwIpcGateLane80`: core0 IPC gate lane, `|= 8` notify post.
pub const GATE_LANE: usize = IPC_LANE_BASE + 0x80;
/// `g_dwIpcHskLaneC0` (CH2): request/ack bit0, this core's C-lane.
pub const HSK_C0: usize = IPC_LANE_BASE + 0xC0;
/// `g_dwIpcHskWordC4` (CH2): marker word, posted `0x1A4`.
pub const HSK_C4: usize = IPC_LANE_BASE + 0xC4;
/// `g_dwIpcHskWordD0` (CH2): peer marker word, spun `>= 0x1A4`.
pub const HSK_D0: usize = IPC_LANE_BASE + 0xD0;
/// `g_dwIpcHskWordD4` (CH2): peer echo, cleared before post.
pub const HSK_D4: usize = IPC_LANE_BASE + 0xD4;

/// CH2 handshake marker `0x1A4` (cross_core §4).
pub const HSK_MARKER: u32 = 0x1A4;
/// Gate-notify bit on `GATE_LANE` (`|= 8`, register map §6).
pub const GATE_NOTIFY: u32 = 8;
/// CH2 request/ack bit0 (cross_core §4).
pub const HSK_REQUEST: u32 = 1;

/// Post the CH2 handshake request (cross_core §4, `IpcHandshakeC0Post
/// 0x01102994`): drain peer-ack, DMB, clear echo, stamp marker, raise bit0.
#[inline]
pub unsafe fn hsk_post() {
    while reg_read(HSK_C0) & HSK_REQUEST != 0 {
        reg_clear(HSK_C0, HSK_REQUEST);
    }
    dmb();
    reg_write(HSK_D4, 0);
    reg_write(HSK_C4, HSK_MARKER);
    reg_set(HSK_C0, HSK_REQUEST);
    dsb();
}

/// Wait for the peer CH2 ack (cross_core §4, `IpcHandshakeD0Spin
/// 0x01102974`): spin `D0 >= 0x1A4` (bounded per-iteration timeout, see
/// `SPIN_CAP` note in `mmio/mod.rs`), then clear the boot handshake word.
/// Returns `false` on spin timeout.
#[inline]
pub unsafe fn hsk_ack_wait() -> bool {
    for _ in 0..SPIN_CAP {
        if reg_read(HSK_D0) >= HSK_MARKER {
            reg_write(BOOT_HSK_WORD, 0);
            return true;
        }
    }
    false
}

/// Lane status byte (`g_dwIpcStatLane4C & 0xFF`, register map §6).
#[inline]
pub unsafe fn link_status() -> u8 {
    (reg_read(STAT_LANE) & 0xFF) as u8
}

/// Raise the core0 IPC gate notify bit (`|= 8`, register map §6).
#[inline]
pub unsafe fn gate_notify() {
    reg_set(GATE_LANE, GATE_NOTIFY);
}

// ---- CH6 byte-IPC TX legs (census: IpcTxPostClamp 0x0110286A,
// IpcFlagAckCbFire 0x01102568 — writer-side mailbox, ledger #319) ----------

/// TX length clamp ceiling (`IpcTxClampL1 0x011028A2`: len clamped to
/// `0xFFFE`).
pub const TX_LEN_CLAMP: u32 = 0xFFFE;

/// Drain the peer-ack flag on lane 0 (`IpcTxDrainLoopL1 0x01102874`:
/// `while (lane00 & 1) clear`). Returns `true` if an ack was pending
/// (the vendor fires the hw-cb array entry on that leg — cb dispatch is
/// the Phase 5 IRQ layer).
#[inline]
pub unsafe fn tx_drain_ack() -> bool {
    let pending = reg_read(LANE0_PEER_ACK) & HSK_REQUEST != 0;
    while reg_read(LANE0_PEER_ACK) & HSK_REQUEST != 0 {
        reg_clear(LANE0_PEER_ACK, HSK_REQUEST);
    }
    pending
}

/// Post a TX transfer (`IpcTxPostClamp 0x0110286A`, after the ack drain +
/// `DMB`): clamp `len` to `0xFFFE`, write cursor
/// `TX_WR = TX_READ + 1 + len`, raise the request flag on `TX_WR` bit0.
/// Byte payload copy rides the caller's RAM buffer (runtime cb array
/// `0x2008_5F9C` family — Phase 5); this leaf executes the verified
/// cursor/flag law.
#[inline]
pub unsafe fn tx_post_len(len: u32) {
    dmb();
    let len = len.min(TX_LEN_CLAMP);
    let wr = reg_read(TX_READ_LANE).wrapping_add(1).wrapping_add(len);
    reg_write(TX_WR_LANE, wr);
    reg_set(TX_WR_LANE, HSK_REQUEST);
}
