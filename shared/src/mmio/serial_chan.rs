//! Serial-channel (SCI) ISR dispatch law — CH10 panel/DIN link.
//!
//! Source: `docs/mmio_register_map.md` §18 (registration law, ledger
//! #749) and the dispatch body `IrqChanDispatch 0x60336950`
//! (ledger #775, kernel RAM notation, body rules):
//!
//! - Channel from the ACTIVE ISR number: `n = (ICSR[8:0] - 0x10) & 0xFF`;
//!   `n < 0xC9` ⇒ `chan = (n - 0x18) >> 2` (vector base `0x17 + chan`,
//!   chan 0–1); else `chan = ((n - 0xC9) >> 2) + 2` (base `0xC0 + chan`).
//! - Cell base = `0x4002_1000 + chan * 0x400` for `chan < 10`,
//!   `0x4005_3800 + chan * 0x400` otherwise (dual table blocks;
//!   the §18 "stride 0x100" note is superseded by the dispatch body —
//!   bytes rule).
//! - RX leg: `cell[+4] & 0x3800 != 0` ⇒ byte = `(cell[+4] & 0x3FFF) >> 11`
//!   → `ctlTbl = 0x60A8_5E00 + chan*4`, callback `ctlTbl[+0x10](byte)`;
//!   ack `cell[+4] |= 0x8000`, `cell[+0x14] |= 8 | 2`.
//! - TX leg: while `cell[+0x18] & 0xFF00 != 0`: call `ctlTbl[+8]()`.
//!
//! Known registrations: chan 4 = panel voice link
//! (`IrqChan4VoiceRegSvc 0x01025E90`, header `{0xB301, 0x030C_0803,
//! 0x2000}`); chan 6 = `IrqChan6CbRegSvc 0x6002666C`; chan 7 = LCD
//! (DISPLAY.md). DIN MIDI bytes ride this link (cross_core §9 chain
//! law); the core-1 side DIN bring-up decoded in ledger #793
//! (register map §30): core-1 boot init `0x01102404` calls
//! `DinLaneInit 0x01100F48` (lane = chan 10, cell `0x4005_6000`)
//! then pinmux `0x01100FA0`; RX bytes pump through task
//! `0x01100EE4` → `RxByteToMidiRingPush 0x011201B0` (static BL
//! caller at `0x01100F0A` — corrects the #748 "zero static callers"
//! claim). Panel-MCU-side init remains §5.9 probe #7.

/// Core-1 DIN bring-up (ledger #793, register map §30): pinmux
/// writes fired by the core-1 boot chain `0x01102404` (plain `str`
/// legs, `0x01122972`).
pub const DIN_IRQ: u32 = 22;
pub const DIN_INIT_WRITES: [(u32, u32); 3] = [
    (0x4002_6458, 6),      // DinLaneInit 0x01100F68
    (0x4002_645C, 1),      // DinLaneInit 0x01100F74
    (0x4002_6A78, 0x803),  // 0x01100FA0, boot chain right after
];

/// Table block base for a channel (dispatch body, ledger #775).
#[inline]
pub const fn chan_cell_base(chan: u32) -> u32 {
    if chan < 10 {
        0x4002_1000 + chan * 0x400
    } else {
        0x4005_3800 + chan * 0x400
    }
}

/// Channel from the Cortex-M `ICSR` ACTIVE_VECTNUM bits (mask `0xFF`
/// applied after the `-0x10` exception offset, per the dispatch body).
/// Vendor arithmetic is u32 **wrapping** (the chan-0 low-vector leg
/// underflows the sub — pinned by test).
#[inline]
pub const fn chan_from_icsr(icsr: u32) -> u32 {
    let n = icsr.wrapping_sub(0x10) & 0xFF;
    if n < 0xC9 {
        (n.wrapping_sub(0x18)) >> 2
    } else {
        n.wrapping_sub(0xC9).wrapping_shr(2).wrapping_add(2)
    }
}

/// IRQ vector base for the RX vector (TX = base + 1;
/// `ScbVectorInstall 0x01025DD2` law, §18).
#[inline]
pub const fn chan_vector_base(chan: u32) -> u32 {
    if chan < 2 {
        0x17 + chan
    } else {
        0xC0 + chan
    }
}

/// RX gate: the dispatch runs the RX leg iff `cell[+4] & 0x3800 != 0`.
#[inline]
pub const fn rx_gate(status4: u32) -> bool {
    status4 & 0x3800 != 0
}

/// RX byte decode: `(cell[+4] & 0x3FFF) >> 11` (3-bit data field).
#[inline]
pub const fn rx_byte(status4: u32) -> u32 {
    (status4 & 0x3FFF) >> 11
}

/// RX ack writes: `cell[+4] |= RX_ACK_BIT`, `cell[+0x14] |= 8 | 2`.
pub const RX_ACK_BIT: u32 = 0x8000;
pub const RX_DONE_BITS: u32 = 8 | 2;

/// TX drain gate: loop while `cell[+0x18] & 0xFF00 != 0`.
#[inline]
pub const fn tx_gate(status18: u32) -> bool {
    status18 & 0xFF00 != 0
}

// ---- Registration law (App1 side; ledger #785) ---------------------------
//
// `ChanReg 0x6001E3F4(chan, cfg, ctl)` installs a control object for a
// channel and programs the hardware cell; `ChanRegExt 0x6001E364` is the
// same law for the **extended block**, writing the table entry
// `12 + chan` and computing the vector number into a dead stack slot
// (no vector install). Both are pointer-registered (no BL callers).
//
// Store order: two preset words, then the cfg halfwords mapped into the
// cell (the last write overwrites the `cell[+0]` preset). The control
// object's vtable slots: `+0x00` init(`chan`) (called during
// registration), `+0x04` start(`chan`) (tail-called), `+0x08` TX pump
// (dispatcher), `+0x0C` state ISR(`chan`) (App1 dispatcher
// `0x60023904`), `+0x10` RX byte handler.

/// Control-object table base (pool literal at `0x6001E46C`).
pub const CTL_TBL_BASE: u32 = 0x60A8_5E00;
/// Extended-block registration index in the same table (12).
pub const CTL_TBL_EXT_INDEX: u32 = 0x0C;
/// App1 SCI dispatcher — the handler `ChanReg` installs.
pub const APP1_CHAN_ISR: u32 = 0x6002_3905;
/// Kernel RAM handler installed as the **second** vector entry.
pub const KERNEL_CHAN_ISR: u32 = 0x0102_41B5;
/// State-ISR acknowledge: `cell[+0x14] &= !(0x200 | 0x400)`.
pub const ISR_ACK_BITS: u32 = 0x200 | 0x400;

/// Control-object table slot address for `chan` (primary block).
#[inline(always)]
pub const fn ctl_slot(chan: u32) -> u32 {
    CTL_TBL_BASE + chan * 4
}

/// Control-object table slot address for `chan` in the extended block
/// (`ChanRegExt` writes index `12 + chan`).
#[inline(always)]
pub const fn ctl_slot_ext(chan: u32) -> u32 {
    CTL_TBL_BASE + (CTL_TBL_EXT_INDEX + chan) * 4
}

/// Halfwords in the registration config block (`cfg[+0x00..+0x0E]`).
pub const CFG_HALFWORDS: usize = 7;

/// A registration write: `(cell address, value)`.
pub type RegWrite = (u32, u32);

/// Preset words, in store order: `cell[+0x00] = 0xFFFF_8000`,
/// `cell[+0x14] = 0x0C` (both re-written later by the cfg map).
pub const CELL_PRESETS: [(u32, u32); 2] = [(0x00, 0xFFFF_8000), (0x14, 0x0C)];

/// cfg halfword offset → cell offset, in vendor store order (the last
/// entry re-writes `cell[+0x00]`).
pub const CFG_MAP: [(u32, u32); CFG_HALFWORDS] = [
    (0x04, 0x14),
    (0x08, 0x18),
    (0x02, 0x04),
    (0x06, 0x0C),
    (0x0C, 0xD0),
    (0x0A, 0xC0),
    (0x00, 0x00),
];

/// The full write stream `ChanReg`/`ChanRegExt` performs on the cell.
#[inline]
pub const fn reg_writes(chan: u32, cfg: &[u16; CFG_HALFWORDS]) -> [RegWrite; CFG_HALFWORDS + 2] {
    let base = chan_cell_base(chan);
    let mut out = [(0u32, 0u32); CFG_HALFWORDS + 2];
    out[0] = (base + CELL_PRESETS[0].0, CELL_PRESETS[0].1);
    out[1] = (base + CELL_PRESETS[1].0, CELL_PRESETS[1].1);
    let mut i = 0;
    while i < CFG_HALFWORDS {
        let (co, cell_off) = CFG_MAP[i];
        let half = (co / 2) as usize;
        out[i + 2] = (base + cell_off, cfg[half] as u32);
        i += 1;
    }
    out
}

/// Vector number `ChanReg` installs (the RX vector base + 1, §18 law).
#[inline(always)]
pub const fn reg_vector(chan: u32) -> u32 {
    chan_vector_base(chan) + 1
}

/// `VectorInstall 0x6001E850(vec, handler)`: the vector-table slot
/// address, table base = `VTOR + 0x40` (`VTOR = *(0xE000_ED08)`).
#[inline(always)]
pub const fn vector_slot(vtor: u32, vec: u32) -> u32 {
    vtor + 0x40 + vec * 4
}

/// App1 dispatcher channel law (`0x60023904`): `n = (ICSR - 0x10) &
/// 0xFF`; `n < 0xC8 ⇒ chan = (n - 0x17) >> 2` (8-bit extract), else
/// `chan = 2 + ((n - 0xC8) >> 2)` (u8-truncated). The kernel
/// dispatcher of §18 uses `0x18`/`0xC9` — the two dispatchers differ
/// by one vector slot. Arithmetic is u32 **wrapping** (the `n < 0x17`
/// low legs subtract below zero in the vendor too).
#[inline]
pub const fn chan_from_icsr_app1(icsr: u32) -> u32 {
    let n = icsr.wrapping_sub(0x10) & 0xFF;
    if n < 0xC8 {
        n.wrapping_sub(0x17) >> 2
    } else {
        (2 + ((n - 0xC8) >> 2)) & 0xFF
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serial_chan_laws() {
        // Cell bases (dual blocks, 0x400 stride).
        assert_eq!(chan_cell_base(4), 0x4002_2000);
        assert_eq!(chan_cell_base(7), 0x4002_2C00); // LCD ch7 (DISPLAY.md)
        assert_eq!(chan_cell_base(9), 0x4002_3400);
        assert_eq!(chan_cell_base(10), 0x4005_6000);
        // DIN = chan 10 lane; core-1 bring-up law (ledger #793).
        assert_eq!(DIN_IRQ, 22);
        assert_eq!(DIN_INIT_WRITES.len(), 3);
        assert_eq!(DIN_INIT_WRITES[0], (0x4002_6458, 6));
        assert_eq!(DIN_INIT_WRITES[2], (0x4002_6A78, 0x803));
        // Vector law.
        assert_eq!(chan_vector_base(0), 0x17);
        assert_eq!(chan_vector_base(1), 0x18);
        assert_eq!(chan_vector_base(4), 0xC4);
        // ICSR → channel (u32-wrapping arithmetic, hand-verified):
        // chan 4: vector 0xD4 -> n = 0xC4 < 0xC9 -> (0xC4-0x18)>>2 = 0x2B.
        assert_eq!(chan_from_icsr(0xD4), 0x2B);
        // Registration leg: vector 0xE4 -> n = 0xD4 -> ((0xD4-0xC9)>>2)+2 = 4.
        assert_eq!(chan_from_icsr(0xD4 + 0x10), 4);
        // chan 0: n = 0x07 -> u32 wrap 0xFFFFFFEF >> 2 = 0x3FFFFFFB
        // (vendor garbage leg; the 0x17 vectors are not channel IRQs).
        assert_eq!(chan_from_icsr(0x17), 0x3FFF_FFFB);
        // RX leg.
        assert!(rx_gate(0x2000));
        assert!(!rx_gate(0x07FF));
        assert_eq!(rx_byte(0x1800), 3);
        assert_eq!(RX_ACK_BIT, 0x8000);
        assert_eq!(RX_DONE_BITS, 10);
        // TX leg.
        assert!(tx_gate(0x0100));
        assert!(!tx_gate(0x00FF));
    }

    #[test]
    fn registration_law_ledger_785() {
        // Known chan-4 registration header (module note): the three
        // header words as halfwords.
        let cfg: [u16; CFG_HALFWORDS] = [0xB301, 0x0803, 0x030C, 0x2000, 0, 0, 0];
        let w = reg_writes(4, &cfg);
        let base = 0x4002_2000; // chan_cell_base(4)
        assert_eq!(w[0], (base, 0xFFFF_8000)); // preset
        assert_eq!(w[1], (base + 0x14, 0x0C)); // preset
        assert_eq!(w[2], (base + 0x14, 0x030C)); // cfg[+4] re-writes the preset
        assert_eq!(w[3], (base + 0x18, 0)); // cfg[+8]
        assert_eq!(w[4], (base + 0x04, 0x0803)); // cfg[+2]
        assert_eq!(w[5], (base + 0x0C, 0x2000)); // cfg[+6]
        assert_eq!(w[6], (base + 0xD0, 0)); // cfg[+C]
        assert_eq!(w[7], (base + 0xC0, 0)); // cfg[+A]
        assert_eq!(w[8], (base, 0xB301)); // cfg[+0] final overwrite
        assert_eq!(w.len(), CFG_HALFWORDS + 2);
    }

    #[test]
    fn table_and_vector_law_ledger_785() {
        // Control-object table: primary index = chan, extended index = 12+chan
        // (pool literal 0x6001E3E8 = 0x60A8_5E30).
        assert_eq!(ctl_slot(4), 0x60A8_5E10);
        assert_eq!(ctl_slot_ext(0), 0x60A8_5E30);
        assert_eq!(ctl_slot_ext(0), ctl_slot(CTL_TBL_EXT_INDEX));
        // Vector law: RX vector base + 1, installed at VTOR + 0x40 + vec*4.
        assert_eq!(reg_vector(4), 0xC5);
        assert_eq!(reg_vector(0), 0x18);
        assert_eq!(vector_slot(0x2000_0000, 0xC5), 0x2000_0000 + 0x40 + 0x314);
        // Handlers installed by ChanReg.
        assert_eq!(APP1_CHAN_ISR & !1, 0x6002_3904);
        assert_eq!(KERNEL_CHAN_ISR & !1, 0x0102_41B4);
        assert_eq!(ISR_ACK_BITS, 0x600);
        // App1 dispatcher chan law (one vector slot off the kernel one).
        assert_eq!(chan_from_icsr_app1(0x10 + 0xD0), 4);
        assert_eq!(chan_from_icsr_app1(0x10 + 0x17 + 4 * 4), 4);
        assert_eq!(chan_from_icsr_app1(0x10 + 0xC8), 2);
        assert_eq!(chan_cell_base(10), 0x4005_6000); // the #781 lane window
    }
}
