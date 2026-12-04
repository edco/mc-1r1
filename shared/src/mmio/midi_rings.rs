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

// ---- Event injector + kit translator (register map §20, ledger #780) ----
//
// Kernel `MidiEventInject 0x0101356A` (ITCM row; ctx = shared-SRAM
// device object, pool literals `0x2001_97F0`/`0x2001_95E8`): a
// 4-byte MIDI event leg lands in the ctx byte ring at `+5`, count at
// `wd16[+0x206]`, mode gate at `+4` (ring capacity `0x200`).
// Kit-side translator `MidiKitStatusTranslate 0x0101B0AC` (pointer-
// registered at RAM `0x6029_B2BC`; no BL callers): command nibble
// `2 ⇒ status 0xB0` (CC), `3 ⇒ status 0xD0` (Aftertouch), else the
// byte passes through; the rewritten packet is injected via the
// injector.

/// Kit command byte → injected MIDI status (0 ⇒ the packet is
/// rejected, nothing is injected).
#[inline]
pub const fn kit_status_translate(cmd: u8) -> Option<u8> {
    match cmd >> 4 {
        2 => Some(0xB0),
        3 => Some(0xD0),
        _ => Some(cmd & 0xF0),
    }
}

/// Injector outcome (return value of `MidiEventInject`).
pub const INJECT_OK: u8 = 1;
pub const INJECT_RING: u8 = 3;

/// Byte ring capacity (`wd16[+0x206] + 3 >= 0x200` ⇒ overflow).
pub const INJECT_RING_CAP: u16 = 0x200;

#[derive(Debug, Clone, Default)]
pub struct InjectState {
    /// ctx `+4` gate: 0 = full dispatcher, 1 = pitch-bend-only,
    /// other = closed (`1` accepted only).
    pub mode: u8,
    /// ctx `wd16[+0x206]`: byte-ring write count.
    pub count: u16,
}

impl InjectState {
    /// Pure injector core (chain/vtab legs are I/O, not modeled).
    /// `ev` = 4-byte event; `chain` = the consumer-chain result the
    /// vendor returns for non-ring statuses (mode 0: 0xA8 byte[1] ==
    /// 0xF6, mode 1 non-PB; mode-0 statuses outside the TBB table
    /// (nibbles 2..0xF) always take the chain).
    pub fn inject(&mut self, ev: [u8; 4], chain: u8) -> u8 {
        if self.mode > 1 {
            return 0;
        }
        let nib = ev[0] & 0x0F;
        // Special triple leg (`0x0101364a`/`0x010135e0`, both modes):
        // status 0xB4 + byte[1] == 0xF0 stores the 3 bytes at fixed
        // slots +5/+6/+7 and stamps `wd16[+0x206] := 3` (no append).
        if nib == 4 && ev[1] == 0xF0 {
            self.count = 3;
            return INJECT_OK;
        }
        // TBB dispatch on the LOW nibble `ev[0] & 0xF` (gate 1
        // `tbb @0x0101358a`, gate 2 `tbb @0x010135ac`; note-on 0x90
        // and note-off 0x80 share idx 0):
        //   idx0 drop (return 0), idx4 triple/append, idx5 0xF6-gate
        //   (byte[1] == 0xF6 => chain; else count := 0, return 0),
        //   rest chain (vtab consumer). Gate 2 has no ring-append leg.
        match nib {
            0 => 0,
            4 => {
                if self.mode == 0 {
                    self.append(&ev)
                } else {
                    chain
                }
            }
            5 => {
                if ev[1] == 0xF6 {
                    chain
                } else {
                    self.count = 0;
                    0
                }
            }
            _ => chain,
        }
    }

    /// Ring append leg (`0x01013658..69a`): capacity check
    /// `count + 3 >= 0x200` ⇒ close mode + fail; else bytes 1..4
    /// appended one at a time (store, index++, store, index++, store),
    /// count += 3. No 0xF0 gate on this path.
    fn append(&mut self, ev: &[u8; 4]) -> u8 {
        if self.count.wrapping_add(3) >= INJECT_RING_CAP {
            self.mode = 0; // mode byte := 0 on overflow
            return 0;
        }
        let _ = (ev[1], ev[2], ev[3]); // store legs ring[+5..]
        self.count = self.count.wrapping_add(3);
        INJECT_RING
    }
}

// ---- Event-append preparator (ledger #788) ----
//
// The kit command byte arrives as a 4-byte event; the injector's
// consumer chain (vtab word 0) is the relay-object dispatcher
// (ledger #791, below).

/// Device-ctx init law (`MidiDevCtxInit 0x600A3A7C`, ledger #791,
/// pointer-registered boot init, 0 BL callers / 0 literals — the
/// boot-table family). Per device ctx (A = `0x2001_95E8`, B =
/// `0x2001_95E8+0x208`): `mode(+4) := 0`, `count(wd16[+0x206]) :=
/// 0`, `vtab :=` ROM constant-table pointer (A `0x602A_5788`, B
/// `0x602A_5794`); the A vtab rows `{0x0101B0A1, 0x0101B0A7}` and
/// B row `{0x0101B0A7}` are **relay wrappers**: `movs r0, #9; b
/// RelayObjectDispatchKind 0x01012E18` (band #234 plate law) — the
/// consumer-chain legs of the #780 injector are relay **kind 9** =
/// `QueueRecvSlotBlocking (g_dwSendQVtWord)` + tail
/// `g_pfnEvTailCore1R` (tail path ParseSysexTemplate /
/// DispatchTemplateTickA/B). The translator cell `0x6029_B2BC` (the
/// pointer word `0x0101B0AD` of `MidiKitStatusTranslate`, #780) is
/// written to RAM `0x2000_0CD4` in the same init.
pub const MIDI_CTX_A: u32 = 0x2001_95E8;
pub const MIDI_CTX_B: u32 = 0x2001_97F0; // ctx A + 0x208
pub const MIDI_CTX_VTAB_A: u32 = 0x602A_5788;
pub const MIDI_CTX_VTAB_B: u32 = 0x602A_5794;
pub const MIDI_RELAY_KIND: u8 = 9;
pub const MIDI_TRANSLATOR_CELL: u32 = 0x2000_0CD4;

#[derive(Debug, Clone, Default)]
pub struct MidiDevCtx {
    /// `+4` injector mode gate.
    pub mode: u8,
    /// `wd16[+0x206]` ring count.
    pub count: u16,
    /// word 0: consumer vtable (the relay-kind-9 wrapper table).
    pub vtab: u32,
}

impl MidiDevCtx {
    /// The vendor init state of a device ctx (fresh, relay vtab).
    pub const fn fresh(vtab: u32) -> Self {
        MidiDevCtx { mode: 0, count: 0, vtab }
    }
}

#[cfg(test)]
mod devctx_tests {
    use super::*;

    #[test]
    fn devctx_init_ledger_791() {
        // ctx B sits 0x208 above ctx A (the init's add leg).
        assert_eq!(MIDI_CTX_B - MIDI_CTX_A, 0x208);
        // Fresh ctx = mode 0, count 0, relay vtab (mode 0 = the full
        // dispatcher of the #780 injector law).
        let c = MidiDevCtx::fresh(MIDI_CTX_VTAB_A);
        assert_eq!((c.mode, c.count), (0, 0));
        assert_eq!(c.vtab, MIDI_CTX_VTAB_A);
        // The vtab rows land on RelayObjectDispatchKind (band #234)
        // with arg 9 = QueueRecvSlotBlocking (g_dwSendQVtWord) +
        // tail g_pfnEvTailCore1R.
        assert_eq!(MIDI_RELAY_KIND, 9);
    }
}
//
// `MidiEventAppend 0x010133F6(ev, ctx)` sits directly below the
// injector: dispatch on `ev[0] & 0xF` — `5` appends **3** data bytes,
// `6` appends **2**, `7` performs no append and returns; other
// nibbles return immediately. Capacity gates bail silently
// (`5`: `wd16[+0x206] + 3 >= 0x200`, `6`: `+ 2 >= 0x200`). Ring slots
// start at `ctx + 5`; each byte is stored, then the write count
// `wd16[+0x206]` increments with a `uxth` wrap. The record stamp at
// ctx slot `+6` is the status **nibble** (`lsrs #4`) and slot `+7`
// the full status byte; the ring count is the record's byte count
// (the tail family at `0x010134EE` stamps it literally `:= 3`).
// Completion flows through the ctx vtable word 0.

/// Append-leg lengths by status low nibble (0 = no append leg).
pub const APPEND_LEG_LEN: [u8; 8] = [0, 0, 0, 0, 0, 3, 2, 0];

#[derive(Debug, Clone, Default)]
pub struct AppendState {
    /// ctx `wd16[+0x206]`: byte-ring write count.
    pub count: u16,
    /// ctx slot `+6` stamp: status nibble of the last append.
    pub rec_count: u8,
    /// ctx slot `+7` stamp: status byte of the last append.
    pub rec_status: u8,
}

impl AppendState {
    /// Pure append core (vtable legs are I/O, not modeled). Returns
    /// the number of bytes appended (0 on the silent capacity bail).
    pub fn append(&mut self, ev: [u8; 4]) -> u8 {
        let n = match ev[0] & 0xF {
            5 => 3,
            6 => 2,
            7 => return 0,
            _ => return 0,
        };
        if self.count.wrapping_add(n as u16) >= INJECT_RING_CAP {
            return 0;
        }
        self.rec_count = ev[0] >> 4;
        self.rec_status = ev[0];
        self.count = self.count.wrapping_add(n as u16);
        n
    }
}

/// MIDI status → record map (`DispatchMidiStatusRingEmit
/// 0x60099594`, ledger #796, register map §32): each status byte
/// builds a **record word** `{id: u16, w: u16, dw: u32}` (8 bytes,
/// stack record at the emit call) and hands it to
/// `MsgRingEmitSvc`. Field legs read the 4-byte event `b[0..4]`
/// (`w`/`dw` from bytes 1..3; `u16@+2` = `b[2] | b[3] << 8`,
/// `CONCAT12(b1, u16@+2)` = `b[2] | b[3] << 8 | b[1] << 16`).
pub const STATUS_REC_MAP: [(u8, u16); 13] = [
    (0x81, 5),
    (0x82, 6),
    (0x84, 7),
    (0x8A, 9),
    (0x8D, 0xE),
    (0x8C, 0xF),
    (0x90, 0x10),
    (0x8F, 0x11),
    (0xB5, 0x1A), // (short@+2 == 0 → 0x1B)
    (0xB8, 0x1F),
    (0xBA, 0x20),
    (0xB9, 0x21),
    (0x9D, 0x2A), // (b[3] != 0 → 0x2B with w := b[3])
];

/// The record id for a status byte + event (`b` = 4-byte event):
/// `0xB5` picks `0x1A`/`0x1B` on `(i16)(b[2] | b[3] << 8) != 0`;
/// `0x9D` picks `0x2B` (w := b[3]) when `b[3] != 0`, else `0x2A`
/// (w := b[2] + b[1] * 100). Unmapped statuses → `None` (silent).
pub const fn status_rec_id(status: u8, b2: u8, b3: u8) -> Option<u16> {
    match status {
        0x81 => Some(5),
        0x82 => Some(6),
        0x84 => Some(7),
        0x8A => Some(9),
        0x8D => Some(0xE),
        0x8C => Some(0xF),
        0x90 => Some(0x10),
        0x8F => Some(0x11),
        0xB5 => {
            if (b2 as u16 | ((b3 as u16) << 8)) != 0 {
                Some(0x1A)
            } else {
                Some(0x1B)
            }
        }
        0xB8 => Some(0x1F),
        0xBA => Some(0x20),
        0xB9 => Some(0x21),
        0x9D => {
            if b3 != 0 {
                Some(0x2B)
            } else {
                Some(0x2A)
            }
        }
        _ => None,
    }
}

/// The `w` field leg per status (the `dw` legs are per-status in
/// the register-map §32 table; all arithmetic is the vendor's
/// u16-`uxth` wrapping form).
pub const fn status_rec_w(status: u8, b: [u8; 4]) -> u16 {
    match status {
        0x81 | 0x82 | 0x84 | 0x8A | 0x8F | 0x90 | 0xB5 | 0xBA => b[1] as u16,
        0x9D => b[3] as u16, // record 0x2B leg (0x2A: kit_combo_w)
        0xB9 => b[2] as u16,
        _ => 0, // 0x8C/0x8D/0xB8 carry no w leg
    }
}

/// The 0x9D special: `w := uxth(b[2] + b[1] * 100)` (record 0x2A).
pub const fn kit_combo_w(b: [u8; 4]) -> u16 {
    (b[2] as u16).wrapping_add((b[1] as u16).wrapping_mul(100))
}

// ---- App1 msg ring (ledger #797, register map §33) ----

/// App1 msg-ring base (record slots, RAM data block):
/// `MsgRingEmitSvc 0x6001D938` copies 8-byte records
/// `{id i16, w u16, dw u32}` at `base + count*8`.
pub const MSG_RING_BASE: u32 = 0x605C_4410;
/// Ring control pair (RAM): `+0` head cursor, `+4` write count
/// (`g_dwMsgRingDrainDi` / `g_dwMsgRingDrainDiB`).
pub const MSG_RING_CTL: u32 = 0x602C_AD94;
/// Slots (count modulo-wraps at `0x100`) and record stride.
pub const MSG_RING_SLOTS: u32 = 0x100;
pub const MSG_SLOT_BYTES: u32 = 8;

/// Emit law (`MsgRingEmitSvc`): `next = (count + 1) % 0x100`;
/// `next == head` ⇒ **ring full, record dropped** (no count store);
/// else store the record at `count` and `count := next`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsgEmit {
    Stored,
    Full,
}

/// Pure form of the emit gate (host-testable).
pub const fn msg_emit_gate(head: u32, count: u32) -> (MsgEmit, u32) {
    let next = (count + 1) % MSG_RING_SLOTS;
    if next == head {
        (MsgEmit::Full, count)
    } else {
        (MsgEmit::Stored, next)
    }
}

/// Drain law (`MsgRingDrainDispatchSvc 0x6001DE38`): while
/// `head != count`, copy the record at `head`, `head := (head+1) %
/// 0x100`, dispatch via `MsgCmdDispatchSvc 0x6001DA18` (switch on
/// the record id: idle class {0,1,2,3,4,8,0x18,0x19,0x27,0x28};
/// id 5 sets the note bit `(w&0x7ff)>>3` in the bitmap at
/// `0x605C_40B0`, id 6 clears it).
pub const fn msg_drain_step(head: u32) -> u32 {
    (head + 1) % MSG_RING_SLOTS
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

    #[test]
    fn kit_translate_and_injector() {
        // Translator (ledger #780): nibble 2 => CC, nibble 3 => AT.
        assert_eq!(kit_status_translate(0x25), Some(0xB0));
        assert_eq!(kit_status_translate(0x37), Some(0xD0));
        assert_eq!(kit_status_translate(0x91), Some(0x90));
        // Closed gate.
        let mut closed = InjectState { mode: 2, count: 0 };
        assert_eq!(closed.inject([0x90, 0x3C, 0x7F, 0], 1), 0);
        // Triple leg (both modes): 0xB4 + 0xF0 => count := 3.
        let mut m1 = InjectState { mode: 1, count: 0 };
        assert_eq!(m1.inject([0xB4, 0xF0, 0x40, 0x00], 1), INJECT_OK);
        assert_eq!(m1.count, 3);
        // Mode 0 TBB: idx0 drop (0x80 AND 0x90), idx4 append, idx5 gate.
        let mut m0 = InjectState::default();
        assert_eq!(m0.inject([0x80, 0x3C, 0x00, 0], 1), 0);
        assert_eq!(m0.inject([0x90, 0x3C, 0x7F, 0x40], 1), 0); // low nibble 0 => drop
        assert_eq!(m0.inject([0xA4, 0x40, 0x00, 0x10], 1), INJECT_RING); // idx4 append
        assert_eq!(m0.count, 3);
        assert_eq!(m0.inject([0xB4, 0xF0, 0x11, 0x22], 1), INJECT_OK);
        assert_eq!(m0.count, 3); // triple stamps count := 3
        assert_eq!(m0.inject([0xB5, 0xF6, 0, 0], 7), 7); // idx5 gate -> chain
        assert_eq!(m0.inject([0xB5, 0x01, 0, 0], 7), 0); // idx5 else: count := 0
        assert_eq!(m0.count, 0);
        assert_eq!(m0.inject([0xC3, 0x10, 0, 0], 5), 5); // rest -> chain
        // Ring overflow closes the gate.
        let mut full = InjectState { mode: 0, count: 0x1FE };
        assert_eq!(full.inject([0xA4, 0x10, 0, 0], 1), 0);
        assert_eq!(full.mode, 0);
    }

    #[test]
    fn append_preparator_ledger_788() {
        // Leg-length map (0x010133F6 dispatch).
        assert_eq!(APPEND_LEG_LEN[5], 3);
        assert_eq!(APPEND_LEG_LEN[6], 2);
        assert_eq!(APPEND_LEG_LEN[7], 0);
        // Nibble 5: 3 bytes appended, stamps = nibble + full status.
        let mut s = AppendState::default();
        assert_eq!(s.append([0xC5, 0x11, 0x22, 0x33]), 3);
        assert_eq!(s.count, 3);
        assert_eq!(s.rec_count, 0xC);
        assert_eq!(s.rec_status, 0xC5);
        // Nibble 6: 2 bytes.
        assert_eq!(s.append([0x96, 0x11, 0x22, 0x00]), 2);
        assert_eq!(s.count, 5);
        // Nibble 7 and others: silent, no stamp change.
        assert_eq!(s.append([0xF7, 0, 0, 0]), 0);
        assert_eq!(s.append([0x90, 0, 0, 0]), 0); // low nibble 0: no leg
        assert_eq!(s.count, 5);
        assert_eq!(s.rec_status, 0x96);
        // Capacity gate is the vendor's exact compare: 0x1FC + 3 =
        // 0x1FF < 0x200 appends; 0x1FD + 3 = 0x200 bails silently.
        let mut ok3 = AppendState { count: 0x1FC, ..Default::default() };
        assert_eq!(ok3.append([0xC5, 1, 2, 3]), 3);
        assert_eq!(ok3.count, 0x1FF);
        let mut near = AppendState { count: 0x1FD, ..Default::default() };
        assert_eq!(near.append([0xC5, 1, 2, 3]), 0);
        assert_eq!(near.count, 0x1FD);
        let mut near6 = AppendState { count: 0x1FE, ..Default::default() };
        assert_eq!(near6.append([0x96, 1, 2, 0]), 0); // 0x1FE+2 = 0x200 bails
        assert_eq!(near6.append([0x96, 1, 2, 0x7F]), 0); // count still 0x1FE: bail
        let mut ok2 = AppendState { count: 0x1FD, ..Default::default() };
        assert_eq!(ok2.append([0x96, 1, 2, 0x7F]), 2); // 0x1FD+2 = 0x1FF appends
    }

    #[test]
    fn status_rec_map_ledger_796() {
        // Full tree of DispatchMidiStatusRingEmit (13 statuses).
        assert_eq!(STATUS_REC_MAP.len(), 13);
        assert_eq!(status_rec_id(0x81, 0, 0), Some(5));
        assert_eq!(status_rec_id(0x90, 0, 0), Some(0x10));
        assert_eq!(status_rec_id(0xBA, 0, 0), Some(0x20));
        assert_eq!(status_rec_id(0xB9, 0, 0), Some(0x21));
        assert_eq!(status_rec_id(0x8F, 0, 0), Some(0x11));
        assert_eq!(status_rec_id(0xB8, 0, 0), Some(0x1F));
        // 0xB5 sign-pick leg on the i16 word at bytes 2..3.
        assert_eq!(status_rec_id(0xB5, 0, 0), Some(0x1B));
        assert_eq!(status_rec_id(0xB5, 0, 1), Some(0x1A));
        // 0x9D kit combo: b[3] pick + uxth(b[2] + b[1]*100).
        assert_eq!(status_rec_id(0x9D, 1, 0), Some(0x2A));
        assert_eq!(status_rec_id(0x9D, 1, 5), Some(0x2B));
        assert_eq!(kit_combo_w([0x9D, 12, 7, 0]), 1207);
        // Unmapped statuses are silent.
        assert_eq!(status_rec_id(0xF0, 0, 0), None);
        assert_eq!(status_rec_id(0x83, 0, 0), None);
        // w legs.
        assert_eq!(status_rec_w(0x81, [0x81, 0x40, 0, 0]), 0x40);
        assert_eq!(status_rec_w(0xB9, [0xB9, 3, 9, 0]), 9);
        assert_eq!(status_rec_w(0x8C, [0x8C, 1, 2, 3]), 0); // dw-only
    }

    #[test]
    fn msg_ring_laws_ledger_797() {
        // Emit gate: one slot kept free (next == head -> drop).
        assert_eq!(msg_emit_gate(0, 254), (MsgEmit::Stored, 255));
        assert_eq!(msg_emit_gate(0, 255), (MsgEmit::Full, 255)); // wrap full
        assert_eq!(msg_emit_gate(5, 4), (MsgEmit::Full, 4)); // mid full
        assert_eq!(msg_emit_gate(5, 100), (MsgEmit::Stored, 101));
        // Drain cursor wraps at 0x100.
        assert_eq!(msg_drain_step(255), 0);
        assert_eq!(MSG_RING_SLOTS, 256);
        assert_eq!(MSG_SLOT_BYTES, 8);
        assert_eq!(MSG_RING_BASE, 0x605C_4410);
    }
}
