//! MIDI rings, shared SRAM (cross_core §9 stir lane 1, ledger #738).
//!
//! Core 1 hosts three lockstep rings behind the MIDI stir lane
//! (`RxByteToMidiRingPush 0x011201B0` = ingest + STIR slot 1). All
//! bodies rule (decompiled 2026-12-04):
//!
//! - **RX byte ring** (`MidiRingIngestByte 0x0111FFBC` /
//!   `MidiRingPopByte 0x01120010`): 512 entries mask `0x1ff`. Push is
//!   IRQ-guarded; FULL (`(wr+1)&0x1ff == rd`) → **reset `wr := rd`,
//!   `cnt := 0`** + log (0x112007C) + over++ (the ring self-synchronizes
//!   by dropping the whole span). Store → wr advance, cnt++, tot++,
//!   high = max. Pop guards `wr != rd`, advances rd, cnt--.
//! - **TX byte ring** (`MidiOutRingPushByte 0x011200A0`): same shape;
//!   FULL = **drop the new byte** only (log 0x1120158 + over++), no
//!   index reset.
//! - **Msg ring** (`MidiMsgRingPush 0x01120514` / `MidiMsgRingPop
//!   0x0112055E`): 1024 words mask `0x3ff`, occupancy mirrored as a
//!   **free** counter — full/empty ride the wr/rd indices, so FREE is
//!   bookkeeping only (no code seeds it: no xref writes a seed; zeroed
//!   RAM makes the fill readout cosmetic); push full = drop + over++
//!   (log 0x11205D8); the HIGH cell tracks the MIN FREE value (fill
//!   high-water = `0x400 − high`, `MidiMsgFillGet 0x011205A4`).
//!   Msg word: `type = word & 0xf`, payload bytes `[1..4]`
//!   (`MidiMsgDrainFwd 0x01120256`): types 4–7 pack word bytes
//!   `[1..4]` into the 3 lanes at `0x2009_56FA/FB/FC` from the byte
//!   idx `_g_adMidiPackRing200956F8`, which RESETS to 0 whenever the
//!   previous msg type ≠ 4. Type 4: 3 bytes, idx += 3, no flush.
//!   Type 5: 1 byte, idx += 1. Type 6: 2 bytes, idx += 2 — its flush
//!   loop starts at lane **1** (skips the first packed byte, vendor
//!   quirk). Type 7: 3 bytes, idx += 3. For 5/6/7, when idx lands on
//!   0 or 4 → sentcnt++, then the packed idx bytes flush to the TX
//!   ring, each byte followed by an ISPR pend of IRQ 21
//!   (`IpcNotifyIrqPendOnly 0x01100FD8`).
//! - Drain tick cell `0x2008_1FBC`: boot mode (`g_bCore1BootModeS !=
//!   0`) drains the msg ring fully, tick += 1 per call; normal mode
//!   tick += 2, first pop, then packs every message until the ring
//!   empties (full drain both modes; the +2 tick is producer pacing).
//!
//! The producer into the RX ring is the stir-lane byte path (DIN MIDI
//! framing arrives from the panel side, §5.5 Sub-CPU framing); the
//! `MidiOut*`/`MidiMsg*` getters at Ghidra `0x6107D7xx` are the idm1
//! export thunks over these same cells.

use super::{reg_read, reg_write};

// ---- Ring data blocks ------------------------------------------------------

/// RX byte ring data (`g_abMidiRxRing200952d0`).
pub const RX_RING: usize = 0x2009_52D0;
/// TX byte ring data (`g_abMidiTxRing200954d0`).
pub const TX_RING: usize = 0x2009_54D0;
/// Msg ring data (`g_adMidiMsgRing200958fc`, word entries).
pub const MSG_RING: usize = 0x2009_58FC;

// ---- RX byte ring cells (0x2008_1F88..) ------------------------------------

pub const RX_WR: usize = 0x2008_1F88;
pub const RX_RD: usize = 0x2008_1F8C;
pub const RX_CNT: usize = 0x2008_1F90;
pub const RX_HIGH: usize = 0x2008_1F94;
pub const RX_OVER: usize = 0x2008_1F98;
pub const RX_TOT: usize = 0x2008_1F9C;

// ---- TX byte ring cells (0x2008_1FA0..) ------------------------------------

pub const TX_WR: usize = 0x2008_1FA0;
pub const TX_RD: usize = 0x2008_1FA4;
pub const TX_CNT: usize = 0x2008_1FA8;
pub const TX_HIGH: usize = 0x2008_1FAC;
pub const TX_TOT: usize = 0x2008_1FB0;
pub const TX_OVER: usize = 0x2008_1FB4;

// ---- Msg ring cells (0x2008_1FC8..) ----------------------------------------

pub const MSG_WR: usize = 0x2008_1FC8;
pub const MSG_RD: usize = 0x2008_1FCC;
/// Free-entry counter (occupancy mirror; seeds to the ring capacity).
pub const MSG_FREE: usize = 0x2008_1FD0;
pub const MSG_HIGH: usize = 0x2008_1FD4;
pub const MSG_OVER: usize = 0x2008_1FD8;
pub const MSG_TOT: usize = 0x2008_1FDC;

// ---- Drain pacing + msg pack state -----------------------------------------

/// Drain tick cell (`g_dwMidiDrainTick20081fbc`): +1 per boot-mode
/// call / +2 per normal call (`MidiMsgDrainFwd 0x01120256`).
pub const DRAIN_TICK: usize = 0x2008_1FBC;
/// Completed pack count (`g_dwMidiMsgSentCnt20081fc0`): ++ when the
/// pack idx lands on 0 or 4 after types 5/6/7.
pub const MSG_SENT_CNT: usize = 0x2008_1FC0;
/// Last msg type byte (`_g_bMidiMsgLastType20081fc4`).
pub const MSG_LAST_TYPE: usize = 0x2008_1FC4;
/// Pack lane write index (`_g_adMidiPackRing200956f8`, byte count).
pub const PACK_IDX: usize = 0x2009_56F8;
/// Pack data lanes for types 4–7 (`+0`, `+1`, `+2` of the word).
pub const PACK_LANES: [usize; 3] = [0x2009_56FA, 0x2009_56FB, 0x2009_56FC];
/// NVIC ISPR (`g_abNVIC_ISPR`, `0xE000_E100`): the pack flush pends
/// bit 21 per byte (`IpcNotifyIrqPendOnly 0x01100FD8`).
pub const NVIC_ISPR: usize = 0xE000_E100;
/// MIDI TX consumer IRQ pended by the pack flush.
pub const MIDI_TX_IRQ: u32 = 21;

/// Byte-ring capacity/wrap (RX + TX).
pub const BYTE_ENTRIES: u32 = 0x200;
pub const BYTE_MASK: u32 = 0x1FF;
/// Msg-ring capacity/wrap.
pub const MSG_ENTRIES: u32 = 0x400;
pub const MSG_MASK: u32 = 0x3FF;

/// Next index law (all three rings): `(i + 1) & mask`.
#[inline]
pub const fn ring_next(i: u32, mask: u32) -> u32 {
    (i + 1) & mask
}

/// Byte-ring full gate: `(wr+1) & mask == rd`.
#[inline]
pub const fn byte_full(wr: u32, rd: u32) -> bool {
    ring_next(wr, BYTE_MASK) == rd
}

/// Msg-ring full gate: `(wr+1) & 0x3ff == rd`.
#[inline]
pub const fn msg_full(wr: u32, rd: u32) -> bool {
    ring_next(wr, MSG_MASK) == rd
}

/// Msg word layout: `type = word & 0xf`.
#[inline]
pub const fn msg_type(word: u32) -> u32 {
    word & 0xF
}

/// Msg word payload byte `i` (data bytes live at word bytes `[1..4]`).
#[inline]
pub const fn msg_byte(word: u32, i: u32) -> u32 {
    (word >> (8 * (i + 1))) & 0xFF
}

/// Msg ring fill mirrors (`MidiMsgFillGet 0x011205A4` /
/// `MidiMsgHighWaterGet 0x011205AE`): `0x400 − free` / `0x400 − high`.
#[inline]
pub const fn msg_fill(free: u32) -> u32 {
    MSG_ENTRIES - free
}

/// Pack byte count per msg type (`MidiMsgDrainFwd`): 4→3, 5→1, 6→2,
/// 7→3; any other type packs nothing.
#[inline]
pub const fn pack_bytes(t: u32) -> u32 {
    match t {
        4 | 7 => 3,
        5 => 1,
        6 => 2,
        _ => 0,
    }
}

/// Pack idx completion gate (types 5/6/7): sentcnt++ when the new idx
/// is 0 or 4.
#[inline]
pub const fn pack_complete(idx: u32) -> bool {
    idx == 0 || idx == 4
}

/// Flush start lane offset (`MidiMsgDrainFwd`): 5/7 push `ni` bytes
/// from lane 0; type 6 pushes `ni` bytes from lane **1** (reads one
/// byte past the packed window, vendor quirk preserved).
#[inline]
pub const fn flush_start(t: u32) -> u32 {
    if t == 6 {
        1
    } else {
        0
    }
}

/// Msg word builder (inverse of `msg_type`/`msg_byte`, the
/// `MsgSend9Packet 0x0112041E` bfi law): `type | b1<<8 | b2<<16 |
/// b3<<24`.
#[inline]
pub const fn msg_word(t: u32, b1: u8, b2: u8, b3: u8) -> u32 {
    t | (b1 as u32) << 8 | (b2 as u32) << 16 | (b3 as u32) << 24
}

/// Chunk type law (`MsgSend9Packet 0x0112041E` disasm): a full 3-byte
/// chunk = type 4; the final 1/2/3-byte tail = types 5/6/7.
#[inline]
pub const fn chunk_type(remaining: usize) -> u32 {
    if remaining > 3 {
        4
    } else {
        4 + remaining as u32
    }
}

/// Packet a byte stream into msg-ring words (`MsgSend9Packet
/// 0x0112041E` lane of `BootSvcPostB 0x01120404`, computed-jump body,
/// disasm-pinned): full 3-byte chunks push type-4 words, the 1..3-byte
/// tail pushes the type-5/6/7 word; then the vendor tail-jumps
/// `IrqSlotStirPulse(0)` (slot 0 — the slot→vector table is Phase 5
/// runtime data, so the kick is the caller's leg). Returns the push
/// count.
///
/// SAFETY: raw shared-RAM msg-ring cells.
pub unsafe fn msg_send9_packet(bytes: &[u8]) -> u32 {
    let mut i = 0usize;
    let mut npush = 0u32;
    while bytes.len() - i > 3 {
        msg_push(msg_word(4, bytes[i], bytes[i + 1], bytes[i + 2]));
        i += 3;
        npush += 1;
    }
    let tail = bytes.len() - i;
    if tail >= 1 {
        let b1 = bytes[i];
        let b2 = if tail >= 2 { bytes[i + 1] } else { 0 };
        let b3 = if tail >= 3 { bytes[i + 2] } else { 0 };
        msg_push(msg_word(chunk_type(tail), b1, b2, b3));
        npush += 1;
    }
    npush
}

/// Ingest one RX byte (`MidiRingIngestByte 0x0111FFBC`, IRQ-guarded).
/// Full → **self-sync reset** `wr := rd` + `cnt := 0` + over++ and
/// `false`; stored → wr/cnt/tot/high legs and `true`. Pair with the
/// stir pulse (cross_core §9 lane 1) at the caller.
///
/// SAFETY: raw shared-RAM cells; runs with IRQs disabled (vendor law).
#[inline]
pub unsafe fn rx_ingest(byte: u8) -> bool {
    let saved = super::nvic::irq_off();
    let wr = reg_read(RX_WR);
    let next = ring_next(wr, BYTE_MASK);
    let rd = reg_read(RX_RD);
    if next == rd {
        reg_write(RX_WR, rd);
        reg_write(RX_CNT, 0);
        reg_write(RX_OVER, reg_read(RX_OVER).wrapping_add(1));
        super::nvic::irq_on(saved);
        return false;
    }
    reg_write(RX_RING + wr as usize, byte as u32);
    reg_write(RX_WR, next);
    let cnt = reg_read(RX_CNT).wrapping_add(1);
    reg_write(RX_CNT, cnt);
    reg_write(RX_TOT, reg_read(RX_TOT).wrapping_add(1));
    if reg_read(RX_HIGH) < cnt {
        reg_write(RX_HIGH, cnt);
    }
    super::nvic::irq_on(saved);
    true
}

/// Pop one RX byte (`MidiRingPopByte 0x01120010`). `None` when
/// `wr == rd`.
///
/// SAFETY: raw shared-RAM cells; runs with IRQs disabled (vendor law).
#[inline]
pub unsafe fn rx_pop() -> Option<u8> {
    if reg_read(RX_WR) == reg_read(RX_RD) {
        return None;
    }
    let saved = super::nvic::irq_off();
    let rd = reg_read(RX_RD);
    let byte = reg_read(RX_RING + rd as usize) as u8;
    reg_write(RX_RD, ring_next(rd, BYTE_MASK));
    reg_write(RX_CNT, reg_read(RX_CNT).wrapping_sub(1));
    super::nvic::irq_on(saved);
    Some(byte)
}

/// Push one TX byte (`MidiOutRingPushByte 0x011200A0`): full = drop
/// the new byte + over++ (NO index reset, unlike the RX ring).
///
/// SAFETY: raw shared-RAM cells; runs with IRQs disabled (vendor law).
#[inline]
pub unsafe fn tx_push(byte: u8) -> bool {
    let saved = super::nvic::irq_off();
    let wr = reg_read(TX_WR);
    let next = ring_next(wr, BYTE_MASK);
    if next == reg_read(TX_RD) {
        reg_write(TX_OVER, reg_read(TX_OVER).wrapping_add(1));
        super::nvic::irq_on(saved);
        return false;
    }
    reg_write(TX_RING + wr as usize, byte as u32);
    reg_write(TX_WR, next);
    let cnt = reg_read(TX_CNT).wrapping_add(1);
    reg_write(TX_CNT, cnt);
    reg_write(TX_TOT, reg_read(TX_TOT).wrapping_add(1));
    if reg_read(TX_HIGH) < cnt {
        reg_write(TX_HIGH, cnt);
    }
    super::nvic::irq_on(saved);
    true
}

/// Push one msg word (`MidiMsgRingPush 0x01120514`): full = drop +
/// over++; store advances wr, decrements the FREE counter, tot++,
/// and the HIGH cell tracks the **min free** seen (the fill
/// high-water is `0x400 − high`, `MidiMsgHighWaterGet 0x011205AE`).
///
/// SAFETY: raw shared-RAM cells; runs with IRQs disabled (vendor law).
#[inline]
pub unsafe fn msg_push(word: u32) -> bool {
    let saved = super::nvic::irq_off();
    let wr = reg_read(MSG_WR);
    let next = ring_next(wr, MSG_MASK);
    if next == reg_read(MSG_RD) {
        reg_write(MSG_OVER, reg_read(MSG_OVER).wrapping_add(1));
        super::nvic::irq_on(saved);
        return false;
    }
    reg_write(MSG_RING + wr as usize, word);
    let free = reg_read(MSG_FREE);
    reg_write(MSG_WR, next);
    reg_write(MSG_FREE, free.wrapping_sub(1));
    reg_write(MSG_TOT, reg_read(MSG_TOT).wrapping_add(1));
    if free < reg_read(MSG_HIGH) {
        reg_write(MSG_HIGH, free);
    }
    super::nvic::irq_on(saved);
    true
}

/// Pop one msg word (`MidiMsgRingPop 0x0112055E`): `wr != rd` guard,
/// advances rd, FREE++.
///
/// SAFETY: raw shared-RAM cells; runs with IRQs disabled (vendor law).
#[inline]
pub unsafe fn msg_pop() -> Option<u32> {
    if reg_read(MSG_WR) == reg_read(MSG_RD) {
        return None;
    }
    let saved = super::nvic::irq_off();
    let rd = reg_read(MSG_RD);
    let word = reg_read(MSG_RING + rd as usize);
    reg_write(MSG_RD, ring_next(rd, MSG_MASK));
    reg_write(MSG_FREE, reg_read(MSG_FREE).wrapping_add(1));
    super::nvic::irq_on(saved);
    Some(word)
}

/// Drain the msg ring (`MidiMsgDrainFwd 0x01120256` law): tick += 1 +
/// full pop drain in boot mode; tick += 2 then pop-and-pack loop in
/// normal mode. Types 4–7 pack lanes (idx reset when last type ≠ 4);
/// types 5/6/7 then flush `ni` TX bytes from lane `flush_start(t)`
/// (`tx_push` + ISPR pend IRQ 21 per byte — the vendor pends after
/// EVERY byte). Returns the number of messages popped.
///
/// SAFETY: raw shared-RAM cells, TX ring pushes, NVIC ISPR pend.
pub unsafe fn msg_drain_fwd(boot_mode: bool) -> u32 {
    let tick = reg_read(DRAIN_TICK);
    if boot_mode {
        reg_write(DRAIN_TICK, tick.wrapping_add(1));
        let mut n = 0;
        while msg_pop().is_some() {
            n += 1;
        }
        return n;
    }
    reg_write(DRAIN_TICK, tick.wrapping_add(2));
    let mut n = 0;
    while let Some(word) = msg_pop() {
        let t = msg_type(word);
        let (b0, b1, b2) = (msg_byte(word, 0), msg_byte(word, 1), msg_byte(word, 2));
        if reg_read(MSG_LAST_TYPE) != 4 {
            reg_write(PACK_IDX, 0);
        }
        let idx = reg_read(PACK_IDX);
        match t {
            4 => {
                reg_write(PACK_LANES[0] + idx as usize, b0);
                reg_write(PACK_LANES[1] + idx as usize, b1);
                reg_write(PACK_LANES[2] + idx as usize, b2);
                reg_write(PACK_IDX, idx + 3);
            }
            5 | 6 | 7 => {
                reg_write(PACK_LANES[0] + idx as usize, b0);
                if t >= 6 {
                    reg_write(PACK_LANES[1] + idx as usize, b1);
                }
                if t == 7 {
                    reg_write(PACK_LANES[2] + idx as usize, b2);
                }
                let ni = idx + pack_bytes(t);
                reg_write(PACK_IDX, ni);
                if pack_complete(ni) {
                    reg_write(MSG_SENT_CNT, reg_read(MSG_SENT_CNT).wrapping_add(1));
                }
                for j in flush_start(t)..(flush_start(t) + ni) {
                    tx_push(reg_read(PACK_LANES[0] + j as usize) as u8);
                    reg_write(NVIC_ISPR, 1 << MIDI_TX_IRQ);
                }
            }
            _ => {}
        }
        reg_write(MSG_LAST_TYPE, t);
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_gates() {
        // Full = next index equals read index; one slot always lost.
        assert!(byte_full(0x1FE, 0x1FF));
        assert!(byte_full(0x1FF, 0x0));
        assert!(!byte_full(0x1FF, 0x1));
        assert!(msg_full(0x3FE, 0x3FF));
        assert!(!msg_full(0x0, 0x2));
        assert_eq!(ring_next(0x1FF, BYTE_MASK), 0);
        assert_eq!(ring_next(0x3FF, MSG_MASK), 0);
    }

    #[test]
    fn msg_word_layout() {
        // type = low nibble; payload bytes 1..4 (data >> 8).
        let w = 0x34_12_55_45u32; // type 5, bytes 0x55, 0x12, 0x34
        assert_eq!(msg_type(w), 5);
        assert_eq!(msg_byte(w, 0), 0x55);
        assert_eq!(msg_byte(w, 1), 0x12);
        assert_eq!(msg_byte(w, 2), 0x34);
        // Fill mirrors off the FREE counter (seed 0x400 = empty).
        assert_eq!(msg_fill(MSG_ENTRIES), 0);
        assert_eq!(msg_fill(0x3FC), 4);
        // Pack laws: byte counts, completion, flush offset.
        assert_eq!(pack_bytes(4), 3);
        assert_eq!(pack_bytes(5), 1);
        assert_eq!(pack_bytes(6), 2);
        assert_eq!(pack_bytes(7), 3);
        assert_eq!(pack_bytes(0), 0);
        assert!(pack_complete(0));
        assert!(pack_complete(4));
        assert!(!pack_complete(2));
        assert_eq!(flush_start(5), 0);
        assert_eq!(flush_start(6), 1);
        assert_eq!(flush_start(7), 0);
        // Producer word + chunk law (MsgSend9Packet bfi legs).
        assert_eq!(msg_word(4, 0x90, 0x3C, 0x00), 0x003C_9004);
        assert_eq!(msg_type(msg_word(5, 0x7F, 0x40, 0)), 5);
        assert_eq!(msg_byte(msg_word(6, 0xAB, 0xCD, 0), 0), 0xAB);
        assert_eq!(msg_byte(msg_word(7, 0, 0, 0x12), 2), 0x12);
        assert_eq!(chunk_type(9), 4);
        assert_eq!(chunk_type(3), 7);
        assert_eq!(chunk_type(2), 6);
        assert_eq!(chunk_type(1), 5);
    }
}
