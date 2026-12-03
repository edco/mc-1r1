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
    /// Ring empty; nothing consumed.
    Idle,
    /// Paused: a timed op (4/6) hit its spin cap → pause byte[0] = 1
    /// (queue halted until [`drain_wait_release`]).
    Paused,
    /// Drained everything available.
    Drained,
}

/// Op dispatch for one ring entry (cross_core §5.4 op table). The `val`
/// word is the producer leaf's status argument.
///
/// Ops 4/6 (`QueueSlotPostTry 0x0111EFFC` / `QueueSlotTimedSendC
/// 0x0111F0B4`): the timed legs are documented (spin cap 1,000,000, the
/// `status == 0x80000000 && (timer & 0x3ff) <= bound` timeout test) but the
/// exact `val` packing of status/bound rides those plates — **probe item**;
/// the consumer reports them busy (the vendor `busy-cnt++ + advance` leg)
/// until the packing is read.
unsafe fn dispatch(cmd: u32, val: u32, slot: u16) -> Post {
    let idx = slot as usize;
    let desc = cmd & 0xFFFF;
    let stamp = (reg_read(MBOX2_CURSOR) | 4) << 0x1c; // stamp-byte leg, op-3 law
    match cmd >> 0x18 {
        // op 1/2: slot free gate (busy → drop-cnt++), stamp + doorbell post.
        1 | 2 => {
            if slot_busy(idx) {
                reg_write(DROP_CNT, reg_read(DROP_CNT).wrapping_add(1));
                return Post::Gate;
            }
            reg_write(slot_cell(idx, STATUS_WORD), stamp);
            reg_write(CMD_WORD, desc | if cmd >> 0x18 == 1 { 0x200_0000 } else { 0x100_0000 });
            Post::Ok
        }
        // op 3: canonical sequence; the stamp byte is the mbox-2 cursor.
        3 => post_canonical(slot, reg_read(MBOX2_CURSOR) as u8),
        // op 5: direct status write, no stamp byte.
        5 => {
            reg_write(slot_cell(idx, STATUS_WORD), val);
            reg_write(CMD_WORD, desc | 0x100_0000);
            Post::Ok
        }
        // op 4/6: timed legs — packing probe item (see doc).
        4 | 6 => Post::Gate,
        // op 7: doorbell spin + idx|0x4000000 (slot busy required).
        7 => {
            if !slot_busy(idx) {
                return Post::Gate;
            }
            if !spin_bit31_clear(CMD_WORD) {
                return Post::Timeout;
            }
            reg_write(CMD_WORD, desc | 0x400_0000);
            Post::Ok
        }
        // op 8: wipe — doorbell spin, CH2 ack legs, REQ-clear spin, clear.
        8 => {
            if !slot_busy(idx) {
                return Post::Gate;
            }
            if !spin_bit31_clear(CMD_WORD) {
                return Post::Timeout;
            }
            if !hsk_ack_wait() {
                return Post::Timeout;
            }
            reg_write(CMD_WORD, desc | 0x400_0000);
            dmb();
            hsk_post();
            for _ in 0..SPIN_CAP {
                if reg_read(REQ_WORD) & 0x8000_0000 == 0 {
                    break;
                }
            }
            slot_wipe(idx);
            Post::Ok
        }
        // op 9: word mailbox (IRQ-guarded by the drain loop, cross_core §5.4).
        9 => {
            let cursor = reg_read(MBOX2_CURSOR) & 3;
            let ptr = reg_read(MBOX_WORD_PTRS + (cursor as usize) * 4) as usize;
            reg_write(ptr, val);
            reg_write(MBOX2_CURSOR, (cursor + 1) & 3);
            reg_write(MBOX_WORD_TOT, reg_read(MBOX_WORD_TOT).wrapping_add(1));
            Post::Ok
        }
        _ => Post::Gate,
    }
}

/// Consume the cmd ring (the vendor stir-kick drain, `DspCmdDrainDispatch
/// 0x01121744`, cross_core §5.4): pause gate → per-entry dispatch → busy /
/// timeout / drop accounting → IRQ-guarded tail advance
/// (`tail = (tail+1) & 0x7ff`, `cnt--`).
pub unsafe fn drain_dispatch() -> Drain {
    // pause byte g_dwDspPostCntB20082068[0] != 0 → queue halted.
    if reg_read(DRAIN_PAUSE) & 0xFF != 0 {
        return Drain::Paused;
    }
    loop {
        let cnt = reg_read(CMD_RING_COUNT);
        if cnt == 0 {
            return Drain::Drained;
        }
        let tail = reg_read(CMD_RING_TAIL);
        let cell = CMD_RING + (tail as usize) * 8;
        let cmd = reg_read(cell);
        let val = reg_read(cell + 4);

        match dispatch(cmd, val, (cmd & 0xFFFF) as u16) {
            Post::Timeout => {
                // timed op spin-cap: pause byte[0] = 1, post-cnt++, stop.
                reg_write(DRAIN_PAUSE, 1);
                reg_write(DRAIN_POST_CNT, reg_read(DRAIN_POST_CNT).wrapping_add(1));
                return Drain::Paused;
            }
            Post::Gate => {
                // vendor busy leg: busy-cnt++ + advance.
                reg_write(DRAIN_BUSY_CNT, reg_read(DRAIN_BUSY_CNT).wrapping_add(1));
            }
            Post::Ok => {}
        }

        // advance under IRQ guard (cross_core §5.4).
        let saved = nvic::irq_off();
        reg_write(CMD_RING_TAIL, (tail + 1) & CMD_RING_MASK);
        reg_write(CMD_RING_COUNT, reg_read(CMD_RING_COUNT).saturating_sub(1));
        nvic::irq_on(saved);
    }
}

/// Pause release (`DspCmdDrainWait 0x01121706`, cross_core §5.4): when the
/// doorbell timer passes `round(cnt * 0.25) + 1`, clear both pause bytes and
/// re-kick the drain; else clear byte[1] only. `stir_vector` is the slot-9
/// DSP-cmd-drain IRQ number (runtime table, cross_core §9).
pub unsafe fn drain_wait_release(stir_vector: u16) {
    let paused = reg_read(DRAIN_PAUSE) & 0xFF != 0;
    // pause bytes [0]/[1] live in the byte cell 0x2008_2068.
    let byte1 = (reg_read(DRAIN_PAUSE) >> 8) & 0xFF;
    if byte1 == 0 {
        return;
    }
    if paused {
        let cnt = reg_read(CMD_RING_COUNT);
        // vendor bound = int(cnt*0.25 + 0.5) + 1 = floor((cnt+2)/4) + 1.
        let bound = (cnt + 2) / 4 + 1;
        if (reg_read(TIMER) & TIMER_MASK) >= bound {
            reg_write(DRAIN_PAUSE, 0); // clear bytes [0] and [1]
            reg_write(DSP_KICK_FLAG, reg_read(DSP_KICK_FLAG) | 1);
            nvic::stir(stir_vector);
            return;
        }
    }
    // clear byte[1] only.
    reg_write(DRAIN_PAUSE, reg_read(DRAIN_PAUSE) & 0xFF);
}
