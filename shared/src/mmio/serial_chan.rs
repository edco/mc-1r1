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
//! law); the hardware init lives on the panel MCU side (§5.9 probe #7).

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
}
