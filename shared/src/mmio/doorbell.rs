//! DSP doorbell cells `0x4110_23xx` + slot window `0x4128_0000` (CH5).
//!
//! Full protocol: cross_core §5. The producer side (`QueueSlot*` family,
//! `DspLaneAcq*`, drain dispatcher) is core 1's own ITCM code (image-identity
//! law, cross_core §1); core 0 reaches it through the CH3 relay, never by
//! touching the doorbell cells directly (cross_core §5.5). This module is
//! therefore the **Core 1-side driver surface** for the DSP peripheral, with
//! the shared slot-window view used by both sides.
//!
//! Consumer = the DSP peripheral hardware with runtime PROG-loader payload
//! (cross_core §5.5, ledger #716): the engine accepts/services/clears using
//! the busy gate = doorbell bit31, status = `+0x2340`, REQ clear `+0x2344`.

use crate::ipc::{dmb, dsb};
use crate::memmap::KERNEL_CTL_BASE;
use super::{reg_read, reg_write, spin_bit31_clear, SPIN_CAP};

// ---- Doorbell cells (register map §8 / cross_core §5.2) -------------------

/// Doorbell cell window base (Ghidra block `DSP_Doorbell_41102000`).
pub const DOORBELL_WIN: usize = 0x4110_2000;
/// `g_dwDoorbellCmdWord` — core0→DSP cmd: `(op << 0x18) | slotIdx`;
/// bit31 = doorbell busy (spin clear before posting; DSP clears on accept).
pub const CMD_WORD: usize = DOORBELL_WIN + 0x320;
/// `g_dwDoorbellTimer` — DSP→core free-running 10-bit timer (`& 0x3ff`),
/// timeout-bound compares; init `0x84` (`SvcInitLateD 0x0111EAD4`).
pub const TIMER: usize = DOORBELL_WIN + 0x324;
/// `g_dwSlotIdxReg` — current service slot index (DSP side; read by the
/// sdram1 position-sync loops, cross_core §5.5).
pub const STATUS_IDX: usize = DOORBELL_WIN + 0x340;
/// `g_dwDspDoorbellReq` — armed-request desc word; bit31 = req busy
/// (spun clear in `QueueSlotWipeD`).
pub const REQ_WORD: usize = DOORBELL_WIN + 0x344;
/// Init-time timer load (cross_core §5.1).
pub const TIMER_INIT: u32 = 0x84;
/// 10-bit timer mask (register map §8).
pub const TIMER_MASK: u32 = 0x3FF;

/// DSP busy gate word (`g_dwDspBusyWord` in the KernelCtl aperture).
pub const DSP_BUSY: usize = KERNEL_CTL_BASE + 0x08;

// ---- Slot window (register map §13 / cross_core §5.3) ---------------------

/// Slot window base (`g_pdwQueueSlotBase2008108c`, cross_core §5.1).
pub const SLOT_WIN: usize = 0x4128_0000;
/// 0x2000 slots × 0x20 B.
pub const SLOT_COUNT: usize = 0x2000;
pub const SLOT_STRIDE: usize = 0x20;
/// Word index 6 (offset `0x18`): arm nibble, `word >> 0x1e`.
pub const ARM_WORD: usize = 0x18 / 4;
/// Word index 7 (offset `0x1C`): status word.
pub const STATUS_WORD: usize = 0x1C / 4;
/// Init arm value 2 (armed-idle), timed arm 3 (cross_core §5.3).
pub const ARM_IDLE: u32 = 2;
pub const ARM_TIMED: u32 = 3;
/// Status busy mask: `& 0xF000_0000 != 0` = slot busy.
pub const STATUS_BUSY_MASK: u32 = 0xF000_0000;
/// Timed-post arm-clear value (`QueueSlotTimedSendC`, cross_core §5.3).
pub const STATUS_ARM_TIMED: u32 = 0x8000_0000;

/// Doorbell operation, decoded from the cmd word (`op = cmd >> 0x18`).
/// Producers go through the cmd ring ([`ring_push`]); op table = cross_core §5.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Op {
    /// Stamp slot + doorbell `idx|0x2000000`; gate: slot free (`QueueSlotPostA`).
    PostA = 1,
    /// Stamp + `idx|0x1000000`; gate: slot free (`QueueSlotPostB`).
    PostB = 2,
    /// Arm-spin + DSP-busy spin + `REQ = idx` + stamp + `idx|0x3000000`;
    /// gate: slot busy required (`QueueSlotPostC`, canonical §5.5).
    PostC = 3,
    /// Timed post with CH2 handshake legs (`QueueSlotPostTry`).
    PostTry = 4,
    /// Direct `slot[7] = status` + `idx|0x1000000` (`QueueSlotStatusWriteB`).
    StatusWriteB = 5,
    /// Timed, REQ + busy spin, pass/timeout legs (`QueueSlotTimedSendC`).
    TimedSendC = 6,
    /// Doorbell spin + `idx|0x4000000`; slot busy required (`QueueSlotPostD`).
    PostD = 7,
    /// Wipe: doorbell + CH2 handshake + REQ-clear spin + `slot[7] = 0`
    /// (`QueueSlotWipeD`).
    WipeD = 8,
    /// Word mailbox post (`MboxWordPostB 0x01121424`, IRQ-guarded).
    MboxWord = 9,
}

/// Encode a doorbell cmd word `op<<0x18 | slot` (register map §8).
#[inline]
pub const fn cmd_word(op: Op, slot: u16) -> u32 {
    ((op as u32) << 0x18) | slot as u32
}

/// Outcome of a doorbell post attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Post {
    /// Sequence completed; cmd word accepted.
    Ok,
    /// A bounded spin expired ([`SPIN_CAP`]) — the vendor drain loop counts
    /// this as a busy/timeout leg (cross_core §5.4).
    Timeout,
    /// The op's slot gate was not satisfied (op 3 requires *busy*).
    Gate,
}

/// Address of slot word `w` of slot record `idx` (stride `0x20`).
#[inline]
pub const fn slot_cell(idx: usize, w: usize) -> usize {
    assert!(idx < SLOT_COUNT && w < SLOT_STRIDE / 4);
    SLOT_WIN + idx * SLOT_STRIDE + w * 4
}

/// Fill the slot window with the init template `{0,0,0,2,0,0,0,0}`
/// (`SvcInitLateD 0x0111EAD4`, cross_core §5.1). Core 1 late-init duty.
pub unsafe fn slots_init() {
    for idx in 0..SLOT_COUNT {
        for w in 0..SLOT_STRIDE / 4 {
            reg_write(slot_cell(idx, w), if w == ARM_WORD { ARM_IDLE } else { 0 });
        }
    }
}

/// Op-3 gate predicate: slot must be **busy** (cross_core §5.5 gate line).
#[inline]
pub unsafe fn slot_busy(idx: usize) -> bool {
    reg_read(slot_cell(idx, STATUS_WORD)) & STATUS_BUSY_MASK != 0
}

/// Arm nibble of slot `idx` (`word[6] >> 0x1e`).
#[inline]
pub unsafe fn slot_arm(idx: usize) -> u32 {
    reg_read(slot_cell(idx, ARM_WORD)) >> 0x1e
}

/// The canonical posted-doorbell sequence, op 3 (`QueueSlotPostC
/// 0x0111EF82`, cross_core §5.5):
///
/// ```text
/// gate: slot busy (word7 & 0xf0000000)  else drop++ and bail
/// spin: word6 >> 0x1e == 2            (armed)
/// DMB(0x1f)
/// spin: 41100008 bit31 == 0           (DSP not busy)
/// spin: desc & 0x30000000 == 0
/// spin: 41102320 bit31 == 0           (doorbell idle)
/// 41102344 = desc                     (REQ)
/// slot[7] = ((statusByte|4) << 0x1c)  (stamp)
/// 41102320 = desc | 0x3000000         (CMD: accept IRQ on DSP side)
/// ```
///
/// `status_byte` is the vendor mbox-2 cursor byte (`g_bMbox2Cur2008203c`).
#[inline]
pub unsafe fn post_canonical(idx: u16, status_byte: u8) -> Post {
    if !slot_busy(idx as usize) {
        return Post::Gate;
    }
    // spin: armed-idle
    for _ in 0..SPIN_CAP {
        if slot_arm(idx as usize) == ARM_IDLE {
            break;
        }
    }
    dmb();
    if !spin_bit31_clear(DSP_BUSY) {
        return Post::Timeout;
    }
    let desc = cmd_word(Op::PostC, idx);
    // spin: desc & 0x30000000 == 0 on the REQ cell (cross_core §5.5)
    for _ in 0..SPIN_CAP {
        if reg_read(REQ_WORD) & 0x3000_0000 == 0 {
            break;
        }
    }
    if !spin_bit31_clear(CMD_WORD) {
        return Post::Timeout;
    }
    reg_write(REQ_WORD, desc);
    reg_write(
        slot_cell(idx as usize, STATUS_WORD),
        (status_byte as u32 | 4) << 0x1c,
    );
    reg_write(CMD_WORD, desc | 0x300_0000);
    dsb();
    Post::Ok
}

/// Lane-acquire fast path (`DspLaneAcqKit 0x0111E1D2` + twin, cross_core
/// §5.6): the latency-critical direct doorbell write. **Callers must run
/// with IRQs disabled** (`crate::mmio::nvic::irq_off`); this replicates the
/// vendor IRQ-guarded leg: `REQ = slot`, DMB, DSP-busy spin, free check.
#[inline]
pub unsafe fn lane_acquire(slot: u32) -> bool {
    reg_write(REQ_WORD, slot);
    dmb();
    spin_bit31_clear(DSP_BUSY) && reg_read(slot_cell((slot & 0xffff) as usize, STATUS_WORD)) & STATUS_BUSY_MASK == 0
}

/// Free (wipe) a slot: `slot[7] = 0` (cross_core §5.4 op 8 tail).
#[inline]
pub unsafe fn slot_wipe(idx: usize) {
    reg_write(slot_cell(idx, STATUS_WORD), 0);
}

// ---- Cmd ring producer (cross_core §5.4) ----------------------------------

use crate::mmio::nvic;
use crate::sram::{
    CMD_RING, CMD_RING_COUNT, CMD_RING_ENTRIES, CMD_RING_HEAD, CMD_RING_MASK, DROP_CNT,
    DSP_KICK_FLAG,
};

/// Push an `(cmd, val)` pair onto the DSP cmd ring and kick the consumer
/// (`DspCmdRingPush 0x011214C8` + `DspCmdStirKick 0x01121D10`, cross_core
/// §5.4). All doorbell ops except the lane-acquire fast path ride this ring.
///
/// Ring layout: 2048 entries × 8 B at [`CMD_RING`]; producer index head,
/// consumer index tail (both `& 0x7ff`), count cell. The consumer
/// (`DspCmdDrainDispatch 0x01121744`) advances tail/count under IRQ guard;
/// this producer mirrors at head under IRQ guard.
///
/// `stir_vector` is the DSP-cmd-drain IRQ number — the vendor resolves slot
/// 9 through the runtime table `g_abwIrqSlotVecTbl 0x6108_A4E0`
/// (cross_core §9); Core 1 code owns that mapping.
///
/// Returns `false` (and bumps the drop counter) when the ring is full.
#[inline]
pub unsafe fn ring_push(op: Op, slot: u16, val: u32, stir_vector: u16) -> bool {
    let saved = nvic::irq_off();
    let full = reg_read(CMD_RING_COUNT) >= CMD_RING_ENTRIES as u32;
    let ok = !full;
    if full {
        reg_write(DROP_CNT, reg_read(DROP_CNT).wrapping_add(1));
    } else {
        let head = reg_read(CMD_RING_HEAD);
        reg_write(CMD_RING + (head as usize) * 8, cmd_word(op, slot));
        reg_write(CMD_RING + (head as usize) * 8 + 4, val);
        reg_write(CMD_RING_HEAD, (head + 1) & CMD_RING_MASK);
        reg_write(CMD_RING_COUNT, reg_read(CMD_RING_COUNT).wrapping_add(1));
        reg_write(DSP_KICK_FLAG, reg_read(DSP_KICK_FLAG) | 1);
        nvic::stir(stir_vector);
    }
    nvic::irq_on(saved);
    ok
}

/// Clear the status word to the timed-arm value `0x8000_0000`
/// (`QueueSlotTimedSendC` arm-clear, cross_core §5.3).
#[inline]
pub unsafe fn slot_arm_timed(idx: usize) {
    reg_write(slot_cell(idx, STATUS_WORD), STATUS_ARM_TIMED);
}

/// Current service-slot index reported by the DSP (13-bit frame position
/// extraction `ubfx #0,#0xd`, cross_core §5.5 consumer note).
#[inline]
pub unsafe fn dsp_slot_position() -> u32 {
    reg_read(STATUS_IDX) & 0x1FFF
}

/// Load the doorbell timer at init (`TIMER = 0x84`, cross_core §5.1).
#[inline]
pub unsafe fn timer_init() {
    reg_write(TIMER, TIMER_INIT);
}
