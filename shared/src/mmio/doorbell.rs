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
    /// Doorbell spin + `idx|0x4000000`; slot busy **required**, free →
    /// drop-cnt++ (`QueueSlotPostD 0x0111F150`, #312). Consumer advances
    /// unconditionally (#318).
    PostD = 7,
    /// Wipe: slot busy **required** (free → drop-cnt++, no wipe); doorbell +
    /// CH2 handshake + REQ-clear spin + `slot[7] = 0`
    /// (`QueueSlotWipeD 0x0111F194`, #312).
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

/// Flags nibble law (`QueueSlotFlagsGet 0x0111EE12`, ledger #757):
/// status-word **top nibble**, `word[7] >> 0x1c`. The vendor guards
/// (`pool ptr != 0 && idx < 0x2000` → else 0) are the caller-side
/// `slot_busy`-family checks; the pool-pointer null leg is a
/// runtime-seeded table guard (§5.9 probe).
#[inline]
pub const fn slot_flags_nibble(status: u32) -> u32 {
    status >> 0x1C
}

/// Status flags nibble of slot `idx` (`QueueSlotFlagsGet`).
#[inline]
pub unsafe fn slot_flags(idx: usize) -> u32 {
    slot_flags_nibble(reg_read(slot_cell(idx, STATUS_WORD)))
}

/// Param word (`QueueSlotWordGet 0x0111EE30` twin): slot **word[5]**
/// (`+0x14`), 0 when the pool/index guards fail.
pub const PARAM_WORD: usize = 5;

/// Param word of slot `idx` (`QueueSlotWordGet`).
#[inline]
pub unsafe fn slot_param_word(idx: usize) -> u32 {
    reg_read(slot_cell(idx, PARAM_WORD))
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
        // op-3 gate is slot **busy** required; free → drop-cnt++ + bail
        // (`QueueSlotPostC 0x0111EF82`, cross_core §5.4/§5.5).
        reg_write(DROP_CNT, reg_read(DROP_CNT).wrapping_add(1));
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
        crate::protocol::stamp_word(status_byte as u32),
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
    CMD_RING, CMD_RING_COUNT, CMD_RING_DROP, CMD_RING_HEAD, CMD_RING_HIGH, CMD_RING_MASK,
    CMD_RING_TOT, DROP_CNT, DSP_KICK_FLAG, POST_CNT,
};

/// Encode a **ring** cmd word: `op | sub << 8 | slot << 0x10`
/// (`DspCmdRingPush 0x011214C8` parameter law, ledger #318). Distinct from
/// the doorbell-cell encoding in [`cmd_word`] — the consumer re-encodes.
/// (Encoding lives in [`crate::protocol`], the pure-logic source of truth.)
pub use crate::protocol::ring_cmd;

/// Push an `(cmd, val)` pair onto the DSP cmd ring and kick the consumer
/// (`DspCmdRingPush 0x011214C8` + `DspCmdStirKick 0x01121D10`, cross_core
/// §5.4). All doorbell ops except the lane-acquire fast path ride this ring.
///
/// Verified producer law (#318 decompile): IRQ-guarded; full gate
/// `(head+1) & 0x7ff == tail` → drop-cnt `0x2008_207C`++ + bail; else store
/// `(cmd, val)` at `CMD_RING + head*8`, `head = (head+1) & 0x7ff`,
/// fill-cnt `0x2008_2074`++, tot `0x2008_2080`++, high-water
/// `max(0x2008_2078, cnt)`.
///
/// `stir_vector` is the DSP-cmd-drain IRQ number — the vendor resolves slot
/// 9 through the runtime table `g_abwIrqSlotVecTbl 0x6108_A4E0`
/// (cross_core §9); Core 1 code owns that mapping.
///
/// Returns `false` when the ring was full (drop leg taken).
#[inline]
pub unsafe fn ring_push(cmd: u32, val: u32, stir_vector: u16) -> bool {
    let saved = nvic::irq_off();
    let head1 = (reg_read(CMD_RING_HEAD) + 1) & CMD_RING_MASK;
    let ok = head1 != reg_read(CMD_RING_TAIL);
    if ok {
        reg_write(CMD_RING + (reg_read(CMD_RING_HEAD) as usize) * 8, cmd);
        reg_write(CMD_RING + (reg_read(CMD_RING_HEAD) as usize) * 8 + 4, val);
        reg_write(CMD_RING_HEAD, head1);
        reg_write(CMD_RING_COUNT, reg_read(CMD_RING_COUNT).wrapping_add(1));
        reg_write(CMD_RING_TOT, reg_read(CMD_RING_TOT).wrapping_add(1));
        if reg_read(CMD_RING_COUNT) > reg_read(CMD_RING_HIGH) {
            reg_write(CMD_RING_HIGH, reg_read(CMD_RING_COUNT));
        }
        // DspCmdStirKick leg: kick flag |= 1 + NVIC STIR slot 9.
        reg_write(DSP_KICK_FLAG, reg_read(DSP_KICK_FLAG) | 1);
        nvic::stir(stir_vector);
    } else {
        reg_write(CMD_RING_DROP, reg_read(CMD_RING_DROP).wrapping_add(1));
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

// ---- Cmd ring consumer / drain dispatch (cross_core §5.4) ------------------

use crate::sram::{
    CMD_RING_TAIL, DRAIN_BUSY_CNT, DRAIN_PAUSE, DRAIN_POST_CNT, MBOX2_CURSOR, MBOX_WORD_PTRS,
    MBOX_WORD_TOT,
};
use super::ipc_lanes::{hsk_ack_wait, hsk_post};

/// Result of one drain pass (`DspCmdDrainDispatch 0x01121744`, cross_core
/// §5.4 drain-loop rules).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drain {
    /// Ring empty (`head == tail` gate); nothing consumed.
    Idle,
    /// Timed op returned 2 (timeout arm) → pause byte[0] = 1 + post-cnt++
    /// and the drain **stopped** (queue halted until [`drain_wait_release`]).
    Paused,
    /// Drained everything available.
    Drained,
}

/// Outcome of one dispatched ring entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// Leaf executed; advance.
    Done,
    /// Timed op (4/6) returned 0 (busy gate) → busy-cnt++ + advance.
    Busy,
    /// Timed op (4/6) returned 2 (timeout arm) → pause + stop.
    TimedOut,
}

/// Leaf: `QueueSlotPostA`/`PostB` (ops 1/2, `0x0111EEE2`/`0x0111EF32`,
/// ledger #311): free gate (busy → drop-cnt `0x2008_1094`++ + bail), stamp
/// `slot[7] = (mbox2 cursor byte | 4) << 0x1c`, doorbell bit31 spin, cmd
/// `idx | tag`, post-cnt `0x2008_1090`++.
unsafe fn post_a_b(idx: u16, tag: u32) {
    if slot_busy(idx as usize) {
        reg_write(DROP_CNT, reg_read(DROP_CNT).wrapping_add(1));
        return;
    }
    reg_write(
        slot_cell(idx as usize, STATUS_WORD),
        crate::protocol::stamp_word(reg_read(MBOX2_CURSOR) & 0xFF),
    );
    spin_bit31_clear(CMD_WORD);
    reg_write(CMD_WORD, (idx as u32) | tag);
    reg_write(POST_CNT, reg_read(POST_CNT).wrapping_add(1));
}

/// Leaf: op 4 `QueueSlotPostTry 0x0111EFFC` (#311). Returns vendor codes
/// 1 posted / 2 timed-out / 0 busy-guard.
unsafe fn post_try(idx: u16, status: u32, bound: u32) -> u32 {
    if slot_busy(idx as usize) {
        reg_write(DROP_CNT, reg_read(DROP_CNT).wrapping_add(1));
        return 0;
    }
    // vendor doorbell spin is unbounded here; capped for liveness (deviation
    // noted: on cap exhaustion the entry re-advances via the Busy leg).
    if !spin_bit31_clear(CMD_WORD) {
        return 0;
    }
    if status == 0x8000_0000 && (reg_read(TIMER) & TIMER_MASK) <= bound {
        return 2;
    }
    reg_write(slot_cell(idx as usize, STATUS_WORD), status);
    dmb();
    hsk_ack_wait();
    reg_write(CMD_WORD, (idx as u32) | 0x200_0000);
    hsk_post();
    1
}

/// Leaf: op 5 `QueueSlotStatusWriteB 0x0111F070` (#312) — direct status
/// store, no stamp byte.
unsafe fn status_write_b(idx: u16, status: u32) {
    if slot_busy(idx as usize) {
        reg_write(DROP_CNT, reg_read(DROP_CNT).wrapping_add(1));
        return;
    }
    reg_write(slot_cell(idx as usize, STATUS_WORD), status);
    spin_bit31_clear(CMD_WORD);
    reg_write(CMD_WORD, (idx as u32) | 0x100_0000);
}

/// Leaf: op 6 `QueueSlotTimedSendC 0x0111F0B4` (#312). Vendor codes
/// 1 posted/pass / 2 timed-out / 0 free-guard (slot **busy** required).
unsafe fn timed_send_c(idx: u16, status: u32, bound: u32) -> u32 {
    if !slot_busy(idx as usize) {
        reg_write(DROP_CNT, reg_read(DROP_CNT).wrapping_add(1));
        return 0;
    }
    if slot_arm(idx as usize) != ARM_TIMED {
        reg_write(REQ_WORD, idx as u32);
        dmb();
        spin_bit31_clear(DSP_BUSY);
    }
    // desc = idx: the `(desc & 0x80000000) != 0 -> 1` pass leg is inert for
    // 16-bit slots (plate law), so it never fires here.
    if !spin_bit31_clear(CMD_WORD) {
        return 0;
    }
    if status == 0x8000_0000 && (reg_read(TIMER) & TIMER_MASK) <= bound {
        return 2;
    }
    reg_write(slot_cell(idx as usize, STATUS_WORD), status);
    dmb();
    hsk_ack_wait();
    reg_write(CMD_WORD, (idx as u32) | 0x300_0000);
    hsk_post();
    1
}

/// Leaf: op 9 word mailbox (`MboxWordPostB 0x01121424`, cross_core §5.4):
/// `**(g_adMboxWordPtrs2008202C[cursor]) = val`, cursor `= (cursor+1)&3`,
/// tot `0x2008_2040`++.
unsafe fn mbox_word(val: u32) {
    let cursor = reg_read(MBOX2_CURSOR) & 3;
    let ptr = reg_read(MBOX_WORD_PTRS + (cursor as usize) * 4) as usize;
    reg_write(ptr, val);
    reg_write(MBOX2_CURSOR, (cursor + 1) & 3);
    reg_write(MBOX_WORD_TOT, reg_read(MBOX_WORD_TOT).wrapping_add(1));
}

/// Dispatch one ring entry (`DspCmdDrainDispatch 0x01121744` switch,
/// ledger #318 full decompile): ring cmd word `op = cmd & 0xff`,
/// `slot = cmd >> 0x10`, `sub = (cmd & 0xffff) >> 8`; `val` = status word.
/// Ops 1/2/3/7/8 take only the slot; 5 `(slot, val)`; 4/6 `(slot, val,
/// sub)` timed with the 1,000,000-iteration spin cap; 9 `MboxWordPostB(val)`.
unsafe fn dispatch(op: u8, slot: u16, sub: u8, val: u32) -> Entry {
    if slot > SLOT_COUNT as u16 - 1 {
        return Entry::Done; // vendor idx guard: silent bail, advance.
    }
    match op {
        1 => { post_a_b(slot, 0x200_0000); Entry::Done }
        2 => { post_a_b(slot, 0x100_0000); Entry::Done }
        3 => {
            post_canonical(slot, (reg_read(MBOX2_CURSOR) & 0xFF) as u8);
            Entry::Done
        }
        4 => match post_try(slot, val, sub as u32) {
            1 => Entry::Done,
            2 => Entry::TimedOut,
            _ => Entry::Busy,
        },
        5 => { status_write_b(slot, val); Entry::Done }
        6 => match timed_send_c(slot, val, sub as u32) {
            1 => Entry::Done,
            2 => Entry::TimedOut,
            _ => Entry::Busy,
        },
        // op 7 `QueueSlotPostD 0x0111F150` (#312): busy gate REQUIRED (free
        // → drop-cnt `0x2008_1094`++ + bail); doorbell bit31 spin; cmd =
        // idx | 0x4000000. Consumer advances unconditionally (#318 case 7:
        // no busy-count leg — that is ops 4/6 only), hence `Done` always.
        7 => {
            if !slot_busy(slot as usize) {
                reg_write(DROP_CNT, reg_read(DROP_CNT).wrapping_add(1));
                return Entry::Done;
            }
            if spin_bit31_clear(CMD_WORD) {
                reg_write(CMD_WORD, (slot as u32) | 0x400_0000);
            }
            Entry::Done
        }
        // op 8 `QueueSlotWipeD 0x0111F194` (#312): busy gate REQUIRED (free
        // → drop-cnt++ + bail, slot NOT wiped); doorbell bit31 spin, CH2
        // D0-ack spin, idx|0x4000000, DMB, CH2 C0-post, REQ bit31-clear
        // spin, then slot[7] = 0. Advance is unconditional (#318 case 8).
        8 => {
            if !slot_busy(slot as usize) {
                reg_write(DROP_CNT, reg_read(DROP_CNT).wrapping_add(1));
                return Entry::Done;
            }
            if spin_bit31_clear(CMD_WORD) {
                hsk_ack_wait();
                reg_write(CMD_WORD, (slot as u32) | 0x400_0000);
                dmb();
                hsk_post();
                for _ in 0..SPIN_CAP {
                    if reg_read(REQ_WORD) & 0x8000_0000 == 0 {
                        break;
                    }
                }
                slot_wipe(slot as usize);
            }
            Entry::Done
        }
        // op 9: word mailbox (val).
        9 => { mbox_word(val); Entry::Done }
        _ => Entry::Done,
    }
}

/// Consume the cmd ring (the vendor stir-kick drain, `DspCmdDrainDispatch
/// 0x01121744`, #318): pause byte[0] gate → `head == tail` empty gate →
/// IRQ-guarded pair pop at tail → op dispatch → on timeout pause byte[0]=1 +
/// post-cnt `0x2008_2088`++ + **stop**; on busy busy-cnt `0x2008_2084`++
/// (**ops 4/6 only** — the void leaves 1/2/3/5/7/8/9 advance
/// unconditionally); advance (only while `head != tail`): IRQ-guarded
/// `tail = (tail+1) & 0x7ff`, `cnt--`.
pub unsafe fn drain_dispatch() -> Drain {
    // pause byte g_dwDspPostCntB20082068[0] != 0 → queue halted.
    if reg_read(DRAIN_PAUSE) & 0xFF != 0 {
        return Drain::Paused;
    }
    loop {
        // empty gate: head == tail (the vendor does NOT use the count cell
        // for emptiness — count is bookkeeping only).
        if reg_read(CMD_RING_HEAD) == reg_read(CMD_RING_TAIL) {
            return Drain::Drained;
        }

        // IRQ-guarded pop of the (cmd, val) pair at tail.
        let tail = reg_read(CMD_RING_TAIL);
        let (cmd, val) = {
            let saved = nvic::irq_off();
            let cell = CMD_RING + (tail as usize) * 8;
            let pair = (reg_read(cell), reg_read(cell + 4));
            nvic::irq_on(saved);
            pair
        };
        let op = (cmd & 0xFF) as u8;
        let slot = (cmd >> 0x10) as u16;
        let sub = ((cmd >> 8) & 0xFF) as u8;

        match dispatch(op, slot, sub, val) {
            Entry::TimedOut => {
                reg_write(DRAIN_PAUSE, 1);
                reg_write(DRAIN_POST_CNT, reg_read(DRAIN_POST_CNT).wrapping_add(1));
                return Drain::Paused;
            }
            Entry::Busy => {
                reg_write(DRAIN_BUSY_CNT, reg_read(DRAIN_BUSY_CNT).wrapping_add(1));
            }
            Entry::Done => {}
        }

        // advance leg, guarded (head may have moved during the leaf).
        if reg_read(CMD_RING_HEAD) != reg_read(CMD_RING_TAIL) {
            let saved = nvic::irq_off();
            reg_write(CMD_RING_TAIL, (reg_read(CMD_RING_TAIL) + 1) & CMD_RING_MASK);
            reg_write(CMD_RING_COUNT, reg_read(CMD_RING_COUNT).saturating_sub(1));
            nvic::irq_on(saved);
        }
    }
}

/// Drain pump (`DspCmdDrainWait 0x01121706`, #318 full read-through), run
/// from the tick pump: `target = int(cnt * 0.25 + 0.5) + 1` (fill count
/// `0x2008_2074`); if doorbell timer `0x4110_2324 & 0x3ff >= target`, clear
/// **both** pause bytes ([0]/[1]) and fire `DspCmdStirKick` (kick flag |= 1
/// + IRQ stir); otherwise clear byte [1] only. **No pause gate**: the vendor
/// evaluates the timer target every tick, so this doubles as the periodic
/// drain kick. `stir_vector` is the slot-9 DSP-cmd-drain IRQ number
/// (runtime table, cross_core §9).
pub unsafe fn drain_wait_release(stir_vector: u16) {
    let cnt = reg_read(CMD_RING_COUNT);
    // vendor bound = int(cnt*0.25 + 0.5) + 1 = floor((cnt+2)/4) + 1.
    let bound = (cnt + 2) / 4 + 1;
    if (reg_read(TIMER) & TIMER_MASK) >= bound {
        reg_write(DRAIN_PAUSE, 0); // clear bytes [0] and [1]
        reg_write(DSP_KICK_FLAG, reg_read(DSP_KICK_FLAG) | 1);
        nvic::stir(stir_vector);
        return;
    }
    // clear byte[1] only.
    reg_write(DRAIN_PAUSE, reg_read(DRAIN_PAUSE) & 0xFF);
}
